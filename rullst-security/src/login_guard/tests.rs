//! Unit tests of the in-process login guard.

use super::*;

impl LoginGuard {
    pub(super) fn failure_count(&self) -> usize {
        self.state.lock().unwrap().failures.len()
    }

    pub(super) fn jail_count(&self) -> usize {
        self.state.lock().unwrap().jails.len()
    }

    pub(super) fn insert_jail(&self, identity: &str, expires_at: Instant) {
        self.state
            .lock()
            .unwrap()
            .jails
            .upsert(identity_key(identity), expires_at, ());
    }

    pub(super) fn insert_failure(&self, identity: &str, count: u32, last_attempt: Instant) {
        self.state
            .lock()
            .unwrap()
            .failures
            .upsert(identity_key(identity), last_attempt, count);
    }
}

pub(super) fn past(duration: Duration) -> Instant {
    Instant::now().checked_sub(duration).unwrap()
}

#[test]
fn concurrent_identity_admission_preserves_the_failure_and_jail_limits() {
    for max_failures in [1, 5] {
        for _ in 0..16 {
            let guard = LoginGuard {
                max_identities: 1,
                max_failures,
                ..LoginGuard::default()
            };
            let barrier = std::sync::Barrier::new(16);
            std::thread::scope(|scope| {
                for index in 0..16 {
                    let guard = &guard;
                    let barrier = &barrier;
                    scope.spawn(move || {
                        barrier.wait();
                        guard.record_login_failure(&format!("concurrent-{index}"));
                    });
                }
            });
            assert!(guard.failure_count() <= 1);
            assert!(guard.jail_count() <= 1);
        }
    }
}

#[test]
// TM-AUTH-07: repeated failures receive bounded delay and temporary jailing.
fn test_login_guard_tarpit_and_jail() {
    let guard = LoginGuard::new();
    let ip = "192.168.10.45";

    assert_eq!(guard.record_login_failure(ip), Duration::ZERO);
    assert_eq!(guard.record_login_failure(ip), Duration::from_secs(1));
    assert_eq!(guard.record_login_failure(ip), Duration::from_secs(2));
    assert_eq!(guard.record_login_failure(ip), Duration::from_secs(4));

    // 5th failure triggers jail
    assert_eq!(guard.record_login_failure(ip), Duration::from_secs(5));
    assert!(guard.is_jailed(ip));
    assert!(guard.remaining_jail_time(ip).is_some());

    // Reset on success
    guard.record_login_success(ip);
    assert!(!guard.is_jailed(ip));
}

#[test]
fn test_login_guard_global_and_expired_jail() {
    let global = LoginGuard::global();
    assert_eq!(global.max_failures, 5);

    let guard = LoginGuard::new();
    // Insert expired jail
    guard.insert_jail("expired_user", past(Duration::from_secs(10)));
    assert!(!guard.is_jailed("expired_user"));
    assert!(guard.remaining_jail_time("expired_user").is_none());

    // Insert active jail
    guard.insert_jail("active_user", Instant::now() + Duration::from_secs(100));
    assert!(guard.is_jailed("active_user"));
    assert!(guard.remaining_jail_time("active_user").is_some());
}

#[test]
fn already_jailed_and_capacity_exhaustion_fail_closed() {
    let guard = LoginGuard::new();
    guard.insert_jail("jailed-user", Instant::now() + Duration::from_secs(60));
    assert_eq!(
        guard.record_login_failure("jailed-user"),
        Duration::from_secs(5)
    );

    let mut full_guard = LoginGuard::new();
    full_guard.max_identities = 0;
    assert_eq!(
        full_guard.record_login_failure("new-user"),
        Duration::from_secs(5)
    );
    assert_eq!(full_guard.failure_count(), 0);
    assert_eq!(full_guard.jail_count(), 0);
}

#[test]
fn expired_failure_window_restarts_the_tarpit_sequence() {
    let mut guard = LoginGuard::new();
    guard.window_duration = Duration::from_millis(1);
    guard.insert_failure("window-user", 4, past(Duration::from_secs(1)));
    assert_eq!(guard.record_login_failure("window-user"), Duration::ZERO);
}

#[tokio::test(start_paused = true)]
async fn async_failure_api_applies_the_progressive_delay() {
    let guard = LoginGuard::new();
    assert_eq!(
        guard.record_login_failure_and_wait("async-user").await,
        Duration::ZERO
    );
    assert_eq!(
        guard.record_login_failure_and_wait("async-user").await,
        Duration::from_secs(1)
    );
}

#[tokio::test(start_paused = true)]
async fn async_failure_api_waits_for_the_returned_delay() {
    let guard = LoginGuard::new();
    guard.record_login_failure("waiting-user");
    let started = tokio::time::Instant::now();
    assert_eq!(
        guard.record_login_failure_and_wait("waiting-user").await,
        Duration::from_secs(1)
    );
    assert!(started.elapsed() >= Duration::from_secs(1));
}

#[test]
fn the_global_guard_is_one_shared_instance() {
    let identity = format!("global-guard-{}", rand::random::<u64>());
    for _ in 0..LoginGuard::global().max_failures {
        LoginGuard::global().record_login_failure(&identity);
    }
    assert!(LoginGuard::global().is_jailed(&identity));
    LoginGuard::global().record_login_success(&identity);
}

#[test]
fn jailing_is_recorded_in_security_telemetry() {
    let bans = || SecurityStore::global().snapshot().login_jail_bans;
    let before = bans();
    let guard = LoginGuard {
        max_failures: 1,
        ..LoginGuard::default()
    };
    assert_eq!(guard.record_login_failure("telemetry-user"), JAILED_DELAY);
    assert!(bans() > before);
}
