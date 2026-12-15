//! Anti-Bruteforce Tarpit & Login Jail Security Engine.
//! Provides progressive async delay (tarpit) and temporary in-memory jail bans for repeated auth failures.
//!
//! Both the failure counters and the jails are bounded by
//! [`LoginGuard::max_identities`]. When the failure index is full, a new
//! identity evicts the counter with the oldest last attempt instead of being
//! ignored; when the jail index is full, a new offender evicts the jail that
//! expires soonest. A flood of unrelated identities can therefore shorten the
//! memory of old failures, but it cannot stop a newly observed identity from
//! being counted and jailed. Expired counters and jails are pruned on every
//! operation in time order.
//!
//! **Admission order.** Call [`LoginGuard::try_begin_attempt`] before the
//! password is verified: it counts the attempt, so at most
//! [`LoginGuard::max_failures`] attempts on one identity are verified per
//! jail period, however many arrive at once. Then verify; on success call
//! [`LoginGuard::record_login_success`], on failure wait the returned delay.
//! The older order ([`LoginGuard::is_jailed`], verify,
//! [`LoginGuard::record_login_failure`]) counts an attempt only after it
//! failed, so every attempt of a parallel burst that passed the check is
//! verified.
//!
//! **Known limits.** Anyone who knows an identity can jail it with
//! `max_failures` wrong passwords, and a successful login removes the counter
//! and the jail of its identity, so an address-keyed guard is reset by a
//! login to any account from that address. An identity is hashed as given
//! after trimming: `Alice@example.com` and `alice@example.com` are two
//! identities unless the caller canonicalizes them. Telemetry names a jailed
//! identity by the first 12 hexadecimal digits of its SHA-256 digest, which
//! hides it from a reader of the event but can be matched against a list of
//! known identities.

mod state;

#[cfg(feature = "redis-rate-limit")]
mod redis;
#[cfg(feature = "redis-rate-limit")]
pub use redis::{LoginGuardError, LoginGuardFailure, RedisLoginGuard, RedisLoginGuardMode};

#[cfg(test)]
mod admission_tests;
#[cfg(test)]
mod capacity_tests;
#[cfg(test)]
mod telemetry_tests;

use crate::telemetry::{LiveSecurityEvent, SecurityStore};
use sha2::{Digest, Sha256};
use state::{IdentityKey, TimeOrderedIndex};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

static GLOBAL_LOGIN_GUARD: OnceLock<LoginGuard> = OnceLock::new();

/// Delay returned for jailed identities and for fail-closed states.
const JAILED_DELAY: Duration = Duration::from_secs(5);

/// Whether a login attempt may be verified, as decided by
/// [`LoginGuard::try_begin_attempt`] (and `RedisLoginGuard::try_begin_attempt`).
///
/// Exhaustive on purpose: an attempt is either admitted or refused, and a
/// caller must handle both without a catch-all arm. The variants can gain
/// fields, so match them with `..`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "an attempt that is not admitted must not be verified"]
pub enum LoginAttempt {
    /// The attempt was counted. Verify the credentials now.
    #[non_exhaustive]
    Admitted {
        /// Progressive delay to wait before answering if the verification
        /// fails. Do not also call `record_login_failure` for this attempt.
        failure_delay: Duration,
    },
    /// The identity is jailed, or the guard cannot count. Refuse the attempt
    /// without verifying the credentials.
    #[non_exhaustive]
    Jailed {
        /// Time until the jail ends.
        remaining: Duration,
    },
}

/// What counting one attempt found.
enum Counted {
    /// Nothing can be counted: a poisoned lock or a capacity of zero.
    Unavailable,
    /// The identity was already jailed for this much longer.
    AlreadyJailed(Duration),
    /// This attempt reached the limit, and created the jail unless the jail
    /// duration is zero.
    LimitReached,
    /// The attempt is the `n`-th of its window, below the limit.
    Below(u32),
}

/// Anti-Bruteforce Tarpit and Login Jail Engine.
pub struct LoginGuard {
    /// Failure counters ordered by last attempt and active jails ordered by expiry.
    state: Mutex<LoginState>,
    /// Max failures allowed before triggering temporary jail (default: 5).
    pub max_failures: u32,
    /// Duration of the temporary jail ban (default: 15 minutes).
    pub jail_duration: Duration,
    /// Reset window for consecutive failures (default: 10 minutes).
    pub window_duration: Duration,
    /// Maximum identities retained in either in-memory map.
    ///
    /// At capacity the least recently failed counter, or the jail that expires
    /// soonest, is evicted so that a new identity is still tracked. A value of
    /// zero stores nothing and returns the jailed delay for every failure.
    pub max_identities: usize,
}

struct LoginState {
    /// Consecutive failure counts, ordered by last attempt.
    failures: TimeOrderedIndex<u32>,
    /// Active temporary bans, ordered by expiration.
    jails: TimeOrderedIndex<()>,
}

impl LoginState {
    fn prune_expired(&mut self, now: Instant, window: Duration) {
        self.failures
            .prune_while(|last_attempt| now.saturating_duration_since(last_attempt) >= window);
        self.jails.prune_while(|expires_at| expires_at <= now);
    }
}

impl Default for LoginGuard {
    fn default() -> Self {
        Self {
            state: Mutex::new(LoginState {
                failures: TimeOrderedIndex::new(),
                jails: TimeOrderedIndex::new(),
            }),
            max_failures: 5,
            jail_duration: Duration::from_secs(900), // 15 minutes
            window_duration: Duration::from_secs(600), // 10 minutes
            max_identities: 100_000,
        }
    }
}

impl LoginGuard {
    /// Creates a new LoginGuard instance.
    pub fn new() -> Self {
        Self::default()
    }

    /// Accesses the global static LoginGuard instance.
    pub fn global() -> &'static LoginGuard {
        GLOBAL_LOGIN_GUARD.get_or_init(LoginGuard::new)
    }

    /// Checks if a client IP or user identity is currently jailed.
    pub fn is_jailed(&self, identity: &str) -> bool {
        let Ok(mut state) = self.state.lock() else {
            return true;
        };
        state.prune_expired(Instant::now(), self.window_duration);
        state.jails.contains(&identity_key(identity))
    }

    /// Returns the remaining jail duration for an identity, if jailed.
    pub fn remaining_jail_time(&self, identity: &str) -> Option<Duration> {
        let Ok(mut state) = self.state.lock() else {
            return Some(JAILED_DELAY);
        };
        let now = Instant::now();
        state.prune_expired(now, self.window_duration);
        state
            .jails
            .get(&identity_key(identity))
            .map(|(expires_at, _)| expires_at.saturating_duration_since(now))
    }

    /// Counts a login attempt before its credentials are verified.
    ///
    /// The attempt is counted like a failure, under the same lock as the jail
    /// check, so concurrent attempts on one identity cannot all pass: the
    /// attempt that reaches [`Self::max_failures`] is still admitted and
    /// creates the jail, and every later one is [`LoginAttempt::Jailed`]
    /// until the jail ends or [`Self::record_login_success`] clears it. When
    /// the verification fails, wait `failure_delay` and do not call
    /// [`Self::record_login_failure`], which would count the attempt twice.
    ///
    /// A poisoned lock or a `max_identities` of zero refuses every attempt.
    /// With a zero `jail_duration` no jail can exist, so attempts past the
    /// limit are admitted with the jailed delay.
    pub fn try_begin_attempt(&self, identity: &str) -> LoginAttempt {
        match self.count_attempt(identity) {
            Counted::Unavailable => LoginAttempt::Jailed {
                remaining: JAILED_DELAY,
            },
            Counted::AlreadyJailed(remaining) => LoginAttempt::Jailed { remaining },
            Counted::LimitReached => LoginAttempt::Admitted {
                failure_delay: JAILED_DELAY,
            },
            Counted::Below(count) => LoginAttempt::Admitted {
                failure_delay: Duration::from_secs(progressive_delay_seconds(count)),
            },
        }
    }

    /// Records a failed authentication attempt. Returns the progressive tarpit delay duration.
    ///
    /// A new identity is always counted: at capacity the counter with the
    /// oldest last attempt is evicted. Reaching [`Self::max_failures`] always
    /// creates a jail, evicting the jail that expires soonest when the jail
    /// index is full, and only then clears the identity's failure counter.
    ///
    /// Called after the verification, this counts an attempt only once it has
    /// failed; see [`Self::try_begin_attempt`] for concurrent attempts.
    pub fn record_login_failure(&self, identity: &str) -> Duration {
        match self.count_attempt(identity) {
            Counted::Below(count) => Duration::from_secs(progressive_delay_seconds(count)),
            Counted::Unavailable | Counted::AlreadyJailed(_) | Counted::LimitReached => {
                JAILED_DELAY
            }
        }
    }

    fn count_attempt(&self, identity: &str) -> Counted {
        let Ok(mut state) = self.state.lock() else {
            return Counted::Unavailable;
        };
        if self.max_identities == 0 {
            return Counted::Unavailable;
        }
        let now = Instant::now();
        state.prune_expired(now, self.window_duration);
        let identity_key = identity_key(identity);

        // Check if already jailed
        if let Some((expires_at, _)) = state.jails.get(&identity_key) {
            return Counted::AlreadyJailed(expires_at.saturating_duration_since(now));
        }

        let current_count = match state.failures.get(&identity_key) {
            Some((last_attempt, count))
                if now.saturating_duration_since(last_attempt) <= self.window_duration =>
            {
                count.saturating_add(1)
            }
            // Missing or beyond the window: restart the sequence.
            _ => 1,
        };

        if current_count >= self.max_failures {
            let expires_at = saturating_deadline(now, self.jail_duration);
            if expires_at > now {
                state.jails.make_room(self.max_identities);
                state.jails.upsert(identity_key, expires_at, ());
                state.failures.remove(&identity_key);
                drop(state);
                record_jail_telemetry(identity, self.jail_duration, current_count);
                return Counted::LimitReached;
            }
            // A zero-length jail cannot be created; keep counting instead.
            track_failure(
                &mut state,
                identity_key,
                now,
                current_count,
                self.max_identities,
            );
            return Counted::LimitReached;
        }

        track_failure(
            &mut state,
            identity_key,
            now,
            current_count,
            self.max_identities,
        );
        // Progressive tarpit delay: 1st=0s, 2nd=1s, 3rd=2s, 4th=4s
        Counted::Below(current_count)
    }

    /// Records a failed login and applies the returned progressive delay.
    ///
    /// Prefer this method in authentication handlers so the tarpit cannot be
    /// accidentally reduced to a duration that the caller forgets to await.
    pub async fn record_login_failure_and_wait(&self, identity: &str) -> Duration {
        let delay = self.record_login_failure(identity);
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        delay
    }

    /// Records a successful authentication, resetting the failure history.
    pub fn record_login_success(&self, identity: &str) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let identity_key = identity_key(identity);
        state.failures.remove(&identity_key);
        state.jails.remove(&identity_key);
    }
}

/// Stores a failure counter, evicting the least recently failed identity when full.
fn track_failure(
    state: &mut LoginState,
    identity_key: IdentityKey,
    now: Instant,
    count: u32,
    capacity: usize,
) {
    if !state.failures.contains(&identity_key) {
        state.failures.make_room(capacity);
    }
    state.failures.upsert(identity_key, now, count);
}

fn record_jail_telemetry(identity: &str, jail_duration: Duration, current_count: u32) {
    let store = SecurityStore::global();
    store.inc_login_jail_bans();
    store.push_local_event(jail_event(identity, jail_duration, current_count));
}

/// The live event of a new jail.
///
/// The identity is usually an account name or an e-mail address, and can be
/// a password typed into the wrong field, so the event names it only by the
/// first 12 hexadecimal digits of the SHA-256 digest the guard keys it by
/// (the digest in the Redis key names of `RedisLoginGuard`). An identity that
/// is an IP address is recorded as the event's client address, as other
/// events record their client; any other identity leaves it `unknown`.
fn jail_event(identity: &str, jail_duration: Duration, current_count: u32) -> LiveSecurityEvent {
    let digest_prefix = hex::encode(&identity_key(identity)[..6]);
    LiveSecurityEvent::local(
        "LOGIN_JAIL_TRIGGERED",
        format!(
            "Identity sha256:{} placed in a {}s jail after {} failed login attempts",
            digest_prefix,
            jail_duration.as_secs(),
            current_count
        ),
        identity.trim(),
    )
}

/// Returns `now + duration`, shortening a duration the clock cannot represent.
pub(crate) fn saturating_deadline(now: Instant, duration: Duration) -> Instant {
    let mut duration = duration;
    loop {
        if let Some(deadline) = now.checked_add(duration) {
            return deadline;
        }
        duration /= 2;
    }
}

const fn progressive_delay_seconds(current_count: u32) -> u64 {
    match current_count {
        1 => 0,
        2 => 1,
        3 => 2,
        _ => 4,
    }
}

fn identity_key(identity: &str) -> IdentityKey {
    Sha256::digest(identity.trim().as_bytes()).into()
}

#[cfg(test)]
mod tests;

#[cfg(kani)]
#[cfg_attr(mutants, mutants::skip)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    fn proof_progressive_delay_is_bounded() {
        let current_count: u32 = kani::any();
        let delay = progressive_delay_seconds(current_count);

        assert!(delay <= 4);
        match current_count {
            1 => assert_eq!(delay, 0),
            2 => assert_eq!(delay, 1),
            3 => assert_eq!(delay, 2),
            _ => assert_eq!(delay, 4),
        }
    }
}
