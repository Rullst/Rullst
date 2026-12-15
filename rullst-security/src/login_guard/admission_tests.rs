//! Admission of attempts before their credentials are verified.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

fn admitted(delay_seconds: u64) -> LoginAttempt {
    LoginAttempt::Admitted {
        failure_delay: Duration::from_secs(delay_seconds),
    }
}

#[test]
fn a_parallel_burst_is_admitted_up_to_the_limit() {
    let guard = LoginGuard::new();
    let barrier = std::sync::Barrier::new(50);
    let verified = AtomicUsize::new(0);
    std::thread::scope(|scope| {
        for _ in 0..50 {
            scope.spawn(|| {
                barrier.wait();
                if let LoginAttempt::Admitted { .. } = guard.try_begin_attempt("burst@example.com")
                {
                    verified.fetch_add(1, Ordering::SeqCst);
                    // The password verification, which fails.
                    std::thread::sleep(Duration::from_millis(20));
                }
            });
        }
    });
    assert_eq!(verified.load(Ordering::SeqCst), 5);
    assert!(guard.is_jailed("burst@example.com"));
}

#[test]
fn attempts_are_counted_until_the_one_that_creates_the_jail() {
    let guard = LoginGuard::new();
    let identity = "  frank@example.com ";
    for delay in [0, 1, 2, 4] {
        assert_eq!(guard.try_begin_attempt(identity), admitted(delay));
        assert!(!guard.is_jailed(identity));
    }
    // The fifth attempt is still verified, and the jail exists while it is.
    assert_eq!(guard.try_begin_attempt(identity), admitted(5));
    assert!(guard.is_jailed(identity));
    assert_eq!(guard.failure_count(), 0);

    let LoginAttempt::Jailed { remaining, .. } = guard.try_begin_attempt("frank@example.com")
    else {
        panic!("a jailed identity was admitted");
    };
    assert!(remaining > Duration::from_secs(890) && remaining <= Duration::from_secs(900));

    // A correct password among the admitted attempts clears the jail.
    guard.record_login_success(identity);
    assert_eq!(guard.try_begin_attempt(identity), admitted(0));
}

#[test]
fn admission_and_recorded_failures_share_one_counter() {
    let guard = LoginGuard {
        max_failures: 3,
        ..LoginGuard::default()
    };
    assert_eq!(guard.try_begin_attempt("gina"), admitted(0));
    assert_eq!(guard.record_login_failure("gina"), Duration::from_secs(1));
    assert_eq!(guard.try_begin_attempt("gina"), admitted(5));
    assert!(guard.is_jailed("gina"));
    assert_eq!(guard.record_login_failure("gina"), Duration::from_secs(5));
}

#[test]
fn a_guard_that_cannot_count_refuses_every_attempt() {
    let guard = LoginGuard {
        max_identities: 0,
        ..LoginGuard::default()
    };
    assert_eq!(
        guard.try_begin_attempt("henry"),
        LoginAttempt::Jailed {
            remaining: Duration::from_secs(5)
        }
    );
    assert_eq!(guard.failure_count(), 0);

    let poisoned = LoginGuard::new();
    std::thread::scope(|scope| {
        let _ = scope
            .spawn(|| {
                let _held = poisoned.state.lock().expect("first lock");
                panic!("poison the guard");
            })
            .join();
    });
    assert_eq!(
        poisoned.try_begin_attempt("henry"),
        LoginAttempt::Jailed {
            remaining: Duration::from_secs(5)
        }
    );
    assert_eq!(
        poisoned.record_login_failure("henry"),
        Duration::from_secs(5)
    );
}

#[test]
fn without_a_jail_duration_attempts_past_the_limit_get_the_jailed_delay() {
    let guard = LoginGuard {
        max_failures: 2,
        jail_duration: Duration::ZERO,
        ..LoginGuard::default()
    };
    assert_eq!(guard.try_begin_attempt("irene"), admitted(0));
    for _ in 0..3 {
        assert_eq!(guard.try_begin_attempt("irene"), admitted(5));
    }
    assert!(!guard.is_jailed("irene"));
    assert_eq!(guard.jail_count(), 0);
    assert_eq!(guard.record_login_failure("irene"), Duration::from_secs(5));
}

#[test]
fn an_existing_jail_reports_its_remaining_time() {
    let guard = LoginGuard::new();
    guard.insert_jail("jack", Instant::now() + Duration::from_secs(100));
    let LoginAttempt::Jailed { remaining, .. } = guard.try_begin_attempt("jack") else {
        panic!("a jailed identity was admitted");
    };
    assert!(remaining > Duration::from_secs(95) && remaining <= Duration::from_secs(100));
    assert_eq!(guard.record_login_failure("jack"), Duration::from_secs(5));
}
