//! Atomic Redis-backed login failure counter, tarpit, and jail with an explicit offline mode.

use super::{
    JAILED_DELAY, LoginAttempt, LoginGuard, progressive_delay_seconds, record_jail_telemetry,
};
use crate::rate_limit::SharedConnection;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use std::time::Duration;

const DEFAULT_MAX_FAILURES: u32 = 5;
const DEFAULT_WINDOW_DURATION: Duration = Duration::from_secs(600);
const DEFAULT_JAIL_DURATION: Duration = Duration::from_secs(900);
const MAX_DURATION: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_KEY_PREFIX_BYTES: usize = 128;
const MAX_IDENTITY_BYTES: usize = 1024;
/// Script status for an identity that was jailed before the attempt.
const ALREADY_JAILED: i64 = 2;

const REDIS_RECORD_FAILURE_SCRIPT: &str = r#"
local jail_ttl = redis.call('PTTL', KEYS[2])
if jail_ttl > 0 then
    return { 2, 0, jail_ttl }
end
local count = redis.call('INCR', KEYS[1])
redis.call('PEXPIRE', KEYS[1], ARGV[2])
if count >= tonumber(ARGV[1]) then
    redis.call('SET', KEYS[2], '1', 'PX', ARGV[3])
    redis.call('DEL', KEYS[1])
    return { 1, count, tonumber(ARGV[3]) }
end
return { 0, count, 0 }
"#;

/// Runtime mode selected by [`RedisLoginGuard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RedisLoginGuardMode {
    /// Atomic shared Redis counters and temporary bans with server-side expiry.
    Distributed,
    /// Deterministic process-local fallback for empty or `mock_*` URLs.
    OfflineMock,
}

/// Errors returned by [`RedisLoginGuard`] configuration and backend operations.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum LoginGuardError {
    /// A distributed login-guard configuration value is invalid.
    #[error("invalid distributed login-guard configuration: {0}")]
    InvalidConfiguration(&'static str),
    /// The identity is empty or longer than 1,024 bytes after trimming. The
    /// identity usually comes from the request, so treat this as a failed
    /// login, not as a server error.
    #[error("login-guard identity is empty or longer than 1,024 bytes")]
    InvalidIdentity,
    /// A shared backend operation failed.
    #[error("distributed login-guard backend failed: {0}")]
    Backend(String),
    /// The backend returned a value outside the expected protocol.
    #[error("distributed login-guard backend returned an invalid response")]
    InvalidBackendResponse,
    /// A deterministic offline mock was used where a shared backend is required.
    #[error("offline login-guard mock is process-local and not distributed")]
    OfflineMockIsNotDistributed,
}

/// Outcome of recording a failed authentication attempt with [`RedisLoginGuard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct LoginGuardFailure {
    /// Progressive tarpit delay (or jailed delay) to apply before answering.
    pub delay: Duration,
    /// Whether the identity is currently inside the temporary login jail.
    pub jailed: bool,
    /// Remaining jail ban duration reported by the store, if jailed.
    pub remaining_jail: Option<Duration>,
}

#[derive(Clone)]
enum Backend {
    /// One lazily opened multiplexed connection shared by every clone.
    Redis(Arc<SharedConnection>),
    OfflineMock(Arc<LoginGuard>),
}

/// Atomic anti-bruteforce tarpit and login jail shared through Redis.
///
/// A guard and its clones share one lazily opened multiplexed connection
/// instead of opening a connection per check. The connection is replaced
/// after a command that broke it, that got no reply within the client's
/// response timeout or that Redis refused with `READONLY` (a primary demoted
/// to replica). Empty and `mock_*` URLs select an explicit bounded
/// process-local [`LoginGuard`] fallback so offline tests remain
/// deterministic. Production startup should call
/// [`Self::require_distributed`] to reject that mode.
///
/// **Order of calls.** Call [`Self::try_begin_attempt`] before verifying the
/// password, then [`Self::record_login_success`] or wait the returned delay.
/// One script counts the attempt and checks the jail, so at most
/// `max_failures` attempts on one identity are verified per jail period
/// across all instances, however many arrive at once. [`Self::is_jailed`]
/// followed by [`Self::record_login_failure`] counts an attempt only after it
/// failed and lets a whole parallel burst be verified.
///
/// **Redis outages.** While Redis is unreachable every method returns
/// `Err(LoginGuardError::Backend)`, after at most the client's connection
/// timeout (1 s) or response timeout (500 ms). The guard does not choose for
/// the caller: propagate the error and refuse the login to fail closed.
/// `is_jailed(..).await.unwrap_or(false)` turns the guard off for as long as
/// the outage lasts.
///
/// **Identities.** An identity is trimmed, must then be 1 to 1,024 bytes
/// ([`LoginGuardError::InvalidIdentity`] otherwise) and is hashed as given:
/// `Alice@example.com` and `alice@example.com` are two identities unless the
/// caller canonicalizes them. Anyone who knows an identity can jail it on
/// every instance with `max_failures` wrong passwords, and a successful login
/// deletes the counter and the jail of its identity, so an address-keyed
/// guard is reset by a login to any account from that address.
///
/// **Redis memory.** Each identity with a failure holds one key for
/// `window_duration` and each jail one key for `jail_duration`; key length is
/// bounded (prefix plus a SHA-256 digest) but, unlike [`LoginGuard`], the
/// number of keys is not. Under `maxmemory` with an eviction policy a flood
/// of identities can evict jails; with `noeviction` it makes the script fail
/// with an error. Bound the number of identities upstream with a rate limit
/// on the login route.
#[derive(Clone)]
pub struct RedisLoginGuard {
    max_failures: u32,
    window_ms: i64,
    jail_duration: Duration,
    jail_ms: i64,
    key_prefix: String,
    backend: Backend,
}

impl RedisLoginGuard {
    /// Builds a guard with the default policy (5 failures within 10 minutes,
    /// 15-minute jail) without opening a network connection.
    pub fn new(
        redis_url: impl Into<String>,
        key_prefix: impl Into<String>,
    ) -> Result<Self, LoginGuardError> {
        Self::with_policy(
            redis_url,
            key_prefix,
            DEFAULT_MAX_FAILURES,
            DEFAULT_WINDOW_DURATION,
            DEFAULT_JAIL_DURATION,
        )
    }

    /// Builds a guard with explicit failure and ban thresholds without opening
    /// a network connection.
    ///
    /// Redis expires counters and jails with millisecond precision, so both
    /// `window_duration` and `jail_duration` must be at least 1 ms (and at most
    /// 24 hours); fractional milliseconds are truncated in both modes.
    pub fn with_policy(
        redis_url: impl Into<String>,
        key_prefix: impl Into<String>,
        max_failures: u32,
        window_duration: Duration,
        jail_duration: Duration,
    ) -> Result<Self, LoginGuardError> {
        if max_failures == 0 {
            return Err(LoginGuardError::InvalidConfiguration("max_failures"));
        }
        let (window_duration, window_ms) = validate_duration(window_duration, "window_duration")?;
        let (jail_duration, jail_ms) = validate_duration(jail_duration, "jail_duration")?;

        let key_prefix = key_prefix.into();
        if key_prefix.is_empty()
            || key_prefix.len() > MAX_KEY_PREFIX_BYTES
            || !key_prefix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'-' | b'_'))
        {
            return Err(LoginGuardError::InvalidConfiguration("key_prefix"));
        }

        let redis_url = redis_url.into();
        let backend = if redis_url.is_empty() || redis_url.starts_with("mock_") {
            Backend::OfflineMock(Arc::new(LoginGuard {
                max_failures,
                jail_duration,
                window_duration,
                ..LoginGuard::default()
            }))
        } else {
            Backend::Redis(Arc::new(SharedConnection::new(
                redis::Client::open(redis_url)
                    .map_err(|error| LoginGuardError::Backend(error.to_string()))?,
            )))
        };

        Ok(Self {
            max_failures,
            window_ms,
            jail_duration,
            jail_ms,
            key_prefix,
            backend,
        })
    }

    /// Reports whether checks use Redis or the explicit offline fallback.
    pub fn mode(&self) -> RedisLoginGuardMode {
        match self.backend {
            Backend::Redis(_) => RedisLoginGuardMode::Distributed,
            Backend::OfflineMock(_) => RedisLoginGuardMode::OfflineMock,
        }
    }

    /// Fails startup when this instance is not backed by shared Redis state.
    pub fn require_distributed(&self) -> Result<(), LoginGuardError> {
        if self.mode() == RedisLoginGuardMode::Distributed {
            Ok(())
        } else {
            Err(LoginGuardError::OfflineMockIsNotDistributed)
        }
    }

    /// Checks whether a client IP or user identity is currently jailed.
    pub async fn is_jailed(&self, identity: &str) -> Result<bool, LoginGuardError> {
        Ok(self.remaining_jail_time(identity).await?.is_some())
    }

    /// Returns the remaining jail duration for an identity, if jailed.
    pub async fn remaining_jail_time(
        &self,
        identity: &str,
    ) -> Result<Option<Duration>, LoginGuardError> {
        let trimmed = validate_identity(identity)?;
        match &self.backend {
            Backend::Redis(shared) => {
                let (_, jail_key) = self.redis_keys(trimmed);
                let mut handle = shared
                    .connection()
                    .await
                    .map_err(|error| LoginGuardError::Backend(error.to_string()))?;
                let ttl_ms: i64 = redis::cmd("PTTL")
                    .arg(&jail_key)
                    .query_async(&mut handle.connection)
                    .await
                    .map_err(|error| {
                        shared.discard_if_broken(handle.generation, &error);
                        LoginGuardError::Backend(error.to_string())
                    })?;
                parse_pttl_reply(ttl_ms)
            }
            Backend::OfflineMock(local) => Ok(local.remaining_jail_time(trimmed)),
        }
    }

    /// Counts a login attempt before its credentials are verified.
    ///
    /// One script checks the jail and counts the attempt, so concurrent
    /// attempts on one identity, on any instance, cannot all pass: the attempt
    /// that reaches `max_failures` is still admitted and creates the jail, and
    /// every later one is [`LoginAttempt::Jailed`] until the jail expires or
    /// [`Self::record_login_success`] deletes it. When the verification fails,
    /// wait `failure_delay` and do not call [`Self::record_login_failure`],
    /// which would count the attempt twice.
    ///
    /// ```
    /// # use rullst_security::{LoginAttempt, LoginGuardError, RedisLoginGuard};
    /// # tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(async {
    /// // An empty or `mock_*` URL selects the process-local test mode.
    /// let guard = RedisLoginGuard::new("mock_login", "app:login")?;
    /// // `?` fails closed: while Redis is unreachable the login is refused.
    /// match guard.try_begin_attempt("alice@example.com").await? {
    ///     LoginAttempt::Jailed { .. } => { /* refuse without verifying */ }
    ///     LoginAttempt::Admitted { failure_delay, .. } => {
    ///         // Verify the password now. If it is wrong, wait `failure_delay`.
    ///         assert!(failure_delay.is_zero());
    ///         guard.record_login_success("alice@example.com").await?;
    ///     }
    /// }
    /// # Ok::<(), LoginGuardError>(())
    /// # }).unwrap();
    /// ```
    pub async fn try_begin_attempt(&self, identity: &str) -> Result<LoginAttempt, LoginGuardError> {
        let trimmed = validate_identity(identity)?;
        match &self.backend {
            Backend::Redis(shared) => {
                let (status, count, ttl_ms) = self.count_attempt(shared, trimmed).await?;
                let failure =
                    parse_failure_reply(status, count, ttl_ms, trimmed, self.jail_duration)?;
                Ok(match (status, failure.remaining_jail) {
                    // The jail existed before this attempt.
                    (ALREADY_JAILED, Some(remaining)) => LoginAttempt::Jailed { remaining },
                    // Counted, including the attempt that created the jail.
                    _ => LoginAttempt::Admitted {
                        failure_delay: failure.delay,
                    },
                })
            }
            Backend::OfflineMock(local) => Ok(local.try_begin_attempt(trimmed)),
        }
    }

    /// Records a failed authentication attempt and returns the tarpit delay and
    /// jail state.
    ///
    /// Called after the verification, this counts an attempt only once it has
    /// failed; see [`Self::try_begin_attempt`] for concurrent attempts.
    pub async fn record_login_failure(
        &self,
        identity: &str,
    ) -> Result<LoginGuardFailure, LoginGuardError> {
        let trimmed = validate_identity(identity)?;
        match &self.backend {
            Backend::Redis(shared) => {
                let (status, count, ttl_ms) = self.count_attempt(shared, trimmed).await?;
                parse_failure_reply(status, count, ttl_ms, trimmed, self.jail_duration)
            }
            Backend::OfflineMock(local) => {
                let delay = local.record_login_failure(trimmed);
                let remaining_jail = local.remaining_jail_time(trimmed);
                Ok(LoginGuardFailure {
                    delay,
                    jailed: remaining_jail.is_some(),
                    remaining_jail,
                })
            }
        }
    }

    /// Runs the counting script: the jail check, the increment and, at the
    /// limit, the jail, as one atomic `EVAL`.
    async fn count_attempt(
        &self,
        shared: &SharedConnection,
        trimmed_identity: &str,
    ) -> Result<(i64, i64, i64), LoginGuardError> {
        let (fail_key, jail_key) = self.redis_keys(trimmed_identity);
        let mut handle = shared
            .connection()
            .await
            .map_err(|error| LoginGuardError::Backend(error.to_string()))?;
        redis::cmd("EVAL")
            .arg(REDIS_RECORD_FAILURE_SCRIPT)
            .arg(2)
            .arg(&fail_key)
            .arg(&jail_key)
            .arg(self.max_failures)
            .arg(self.window_ms)
            .arg(self.jail_ms)
            .query_async(&mut handle.connection)
            .await
            .map_err(|error| {
                shared.discard_if_broken(handle.generation, &error);
                LoginGuardError::Backend(error.to_string())
            })
    }

    /// Records a failed login and awaits the returned progressive delay.
    pub async fn record_login_failure_and_wait(
        &self,
        identity: &str,
    ) -> Result<LoginGuardFailure, LoginGuardError> {
        let outcome = self.record_login_failure(identity).await?;
        if !outcome.delay.is_zero() {
            tokio::time::sleep(outcome.delay).await;
        }
        Ok(outcome)
    }

    /// Records a successful authentication, clearing any active failure counter
    /// or jail for `identity`.
    pub async fn record_login_success(&self, identity: &str) -> Result<(), LoginGuardError> {
        let trimmed = validate_identity(identity)?;
        match &self.backend {
            Backend::Redis(shared) => {
                let (fail_key, jail_key) = self.redis_keys(trimmed);
                let mut handle = shared
                    .connection()
                    .await
                    .map_err(|error| LoginGuardError::Backend(error.to_string()))?;
                let _: i64 = redis::cmd("DEL")
                    .arg(&fail_key)
                    .arg(&jail_key)
                    .query_async(&mut handle.connection)
                    .await
                    .map_err(|error| {
                        shared.discard_if_broken(handle.generation, &error);
                        LoginGuardError::Backend(error.to_string())
                    })?;
                Ok(())
            }
            Backend::OfflineMock(local) => {
                local.record_login_success(trimmed);
                Ok(())
            }
        }
    }

    fn redis_keys(&self, trimmed_identity: &str) -> (String, String) {
        let hash = hex::encode(Sha256::digest(trimmed_identity.as_bytes()));
        (
            format!("{}:fail:{{{hash}}}", self.key_prefix),
            format!("{}:jail:{{{hash}}}", self.key_prefix),
        )
    }
}

fn validate_duration(
    duration: Duration,
    field: &'static str,
) -> Result<(Duration, i64), LoginGuardError> {
    if duration > MAX_DURATION {
        return Err(LoginGuardError::InvalidConfiguration(field));
    }
    // `PEXPIRE`/`SET PX 0` would delete or reject keys immediately.
    let ms = i64::try_from(duration.as_millis())
        .ok()
        .filter(|ms| *ms > 0)
        .ok_or(LoginGuardError::InvalidConfiguration(field))?;
    Ok((Duration::from_millis(ms.unsigned_abs()), ms))
}

/// Trims the identity and bounds what is hashed for every call.
fn validate_identity(identity: &str) -> Result<&str, LoginGuardError> {
    let trimmed = identity.trim();
    if trimmed.is_empty() || trimmed.len() > MAX_IDENTITY_BYTES {
        return Err(LoginGuardError::InvalidIdentity);
    }
    Ok(trimmed)
}

fn parse_pttl_reply(ttl_ms: i64) -> Result<Option<Duration>, LoginGuardError> {
    if ttl_ms > 0 {
        Ok(Some(Duration::from_millis(ttl_ms.unsigned_abs())))
    } else if ttl_ms == -2 || ttl_ms == 0 {
        Ok(None)
    } else {
        Err(LoginGuardError::InvalidBackendResponse)
    }
}

fn parse_failure_reply(
    status: i64,
    count: i64,
    ttl_ms: i64,
    identity: &str,
    jail_duration: Duration,
) -> Result<LoginGuardFailure, LoginGuardError> {
    match status {
        0 => {
            let attempt =
                u32::try_from(count).map_err(|_| LoginGuardError::InvalidBackendResponse)?;
            if attempt == 0 || ttl_ms != 0 {
                return Err(LoginGuardError::InvalidBackendResponse);
            }
            Ok(LoginGuardFailure {
                delay: Duration::from_secs(progressive_delay_seconds(attempt)),
                jailed: false,
                remaining_jail: None,
            })
        }
        1 => {
            let attempt =
                u32::try_from(count).map_err(|_| LoginGuardError::InvalidBackendResponse)?;
            if attempt == 0 || ttl_ms <= 0 {
                return Err(LoginGuardError::InvalidBackendResponse);
            }
            let remaining = Duration::from_millis(ttl_ms.unsigned_abs());
            record_jail_telemetry(identity, jail_duration, attempt);
            Ok(LoginGuardFailure {
                delay: JAILED_DELAY,
                jailed: true,
                remaining_jail: Some(remaining),
            })
        }
        ALREADY_JAILED => {
            if ttl_ms <= 0 {
                return Err(LoginGuardError::InvalidBackendResponse);
            }
            Ok(LoginGuardFailure {
                delay: JAILED_DELAY,
                jailed: true,
                remaining_jail: Some(Duration::from_millis(ttl_ms.unsigned_abs())),
            })
        }
        _ => Err(LoginGuardError::InvalidBackendResponse),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod admission_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
