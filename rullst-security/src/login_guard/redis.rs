//! Atomic Redis-backed login failure counter, tarpit, and jail with an explicit offline mode.

use super::{JAILED_DELAY, LoginGuard, progressive_delay_seconds, record_jail_telemetry};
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
/// A guard and its clones share one lazily opened multiplexed connection and
/// reconnect after a connection-level failure instead of opening a connection
/// per check. Empty and `mock_*` URLs select an explicit bounded process-local
/// [`LoginGuard`] fallback so offline tests remain deterministic. Production
/// startup should call [`Self::require_distributed`] to reject that mode.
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

    /// Records a failed authentication attempt and returns the tarpit delay and
    /// jail state.
    pub async fn record_login_failure(
        &self,
        identity: &str,
    ) -> Result<LoginGuardFailure, LoginGuardError> {
        let trimmed = validate_identity(identity)?;
        match &self.backend {
            Backend::Redis(shared) => {
                let (fail_key, jail_key) = self.redis_keys(trimmed);
                let mut handle = shared
                    .connection()
                    .await
                    .map_err(|error| LoginGuardError::Backend(error.to_string()))?;
                let (status, count, ttl_ms): (i64, i64, i64) = redis::cmd("EVAL")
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
                    })?;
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

fn validate_identity(identity: &str) -> Result<&str, LoginGuardError> {
    if identity.len() > MAX_IDENTITY_BYTES {
        return Err(LoginGuardError::InvalidConfiguration("identity"));
    }
    let trimmed = identity.trim();
    if trimmed.is_empty() {
        return Err(LoginGuardError::InvalidConfiguration("identity"));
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
        2 => {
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
mod tests;
