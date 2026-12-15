//! Atomic Redis rate limiting with an explicit deterministic offline mode.

use super::RateLimitError;
use crate::telemetry::SecurityStore;
use connection::SharedConnection;
use dashmap::DashMap;
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub(crate) mod connection;

const MAX_WINDOW: Duration = Duration::from_secs(24 * 60 * 60);
const MAX_CLIENT_KEY_BYTES: usize = 1024;
/// Most client keys the process-local offline mode tracks at once.
const MAX_OFFLINE_KEYS: usize = 16_384;
const REDIS_FIXED_WINDOW_SCRIPT: &str = r#"
local current = redis.call('INCR', KEYS[1])
if current == 1 then
    redis.call('PEXPIRE', KEYS[1], ARGV[1])
end
local ttl = redis.call('PTTL', KEYS[1])
return { current, ttl }
"#;

/// Runtime mode selected by [`RedisRateLimiter`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RedisRateLimitMode {
    /// Atomic shared Redis counter with a server-side expiry.
    Distributed,
    /// Deterministic process-local fallback for empty or `mock_*` URLs.
    OfflineMock,
}

/// Result of consuming one request from a bounded window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct RateLimitDecision {
    /// Whether the request is within the configured budget.
    pub allowed: bool,
    /// Requests left in the current window.
    pub remaining: u64,
    /// Time until the current window expires.
    pub retry_after: Duration,
}

#[derive(Clone)]
enum Backend {
    /// One lazily opened multiplexed connection shared by every clone.
    Redis(Arc<SharedConnection>),
    OfflineMock(Arc<OfflineStore>),
}

/// Bounded process-local counters of the offline mode.
struct OfflineStore {
    entries: DashMap<String, (Instant, u64)>,
    /// Serializes admission of new keys and records the last expiry sweep.
    last_sweep: Mutex<Instant>,
}

impl OfflineStore {
    fn new() -> Self {
        Self {
            entries: DashMap::new(),
            last_sweep: Mutex::new(Instant::now()),
        }
    }

    /// Admits `key` into the table. While it is full, expired windows are
    /// reclaimed at most once per `min(window, 1 s)`; a new key is refused
    /// when no slot is free.
    fn admit(&self, key: &str, now: Instant, window: Duration) -> bool {
        let Ok(mut last_sweep) = self.last_sweep.lock() else {
            return false;
        };
        if self.entries.contains_key(key) {
            return true;
        }
        if self.entries.len() >= MAX_OFFLINE_KEYS
            && now.saturating_duration_since(*last_sweep) >= window.min(Duration::from_secs(1))
        {
            self.entries
                .retain(|_, (start, _)| now.saturating_duration_since(*start) < window);
            *last_sweep = now;
        }
        if self.entries.len() >= MAX_OFFLINE_KEYS {
            return false;
        }
        self.entries.insert(key.to_string(), (now, 0));
        true
    }
}

/// Atomic fixed-window limiter shared through Redis.
///
/// A limiter and its clones share one lazily opened multiplexed connection
/// instead of opening a connection per check. The connection is replaced
/// after a command that broke it, that got no reply within the client's
/// response timeout or that Redis refused with `READONLY` (a primary demoted
/// to replica): that check returns its error and the next one reconnects.
/// Empty and `mock_*` URLs select an explicit process-local fallback so offline
/// tests remain deterministic. That fallback tracks at most 16,384 client keys
/// and denies a new key while every tracked window is still active.
/// Production startup should call [`Self::require_distributed`] to reject
/// that mode.
#[derive(Clone)]
pub struct RedisRateLimiter {
    max_requests: u64,
    window: Duration,
    window_ms: i64,
    key_prefix: String,
    backend: Backend,
}

impl RedisRateLimiter {
    /// Builds a limiter without opening a network connection.
    ///
    /// Redis expires windows with millisecond precision, so `window` must be
    /// at least 1 ms (and at most 24 hours); a fractional millisecond is
    /// truncated in both modes.
    pub fn new(
        redis_url: impl Into<String>,
        key_prefix: impl Into<String>,
        max_requests: u64,
        window: Duration,
    ) -> Result<Self, RateLimitError> {
        if max_requests == 0 || max_requests > i64::MAX as u64 {
            return Err(RateLimitError::InvalidConfiguration("max_requests"));
        }
        if window.is_zero() || window > MAX_WINDOW {
            return Err(RateLimitError::InvalidConfiguration("window"));
        }
        // `PEXPIRE key 0` deletes the counter, so every Redis check of a
        // sub-millisecond window would fail with an invalid response.
        let window_ms = i64::try_from(window.as_millis())
            .ok()
            .filter(|window_ms| *window_ms > 0)
            .ok_or(RateLimitError::InvalidConfiguration("window"))?;
        let window = Duration::from_millis(window_ms.unsigned_abs());
        let key_prefix = key_prefix.into();
        if key_prefix.is_empty()
            || key_prefix.len() > 128
            || !key_prefix
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'-' | b'_'))
        {
            return Err(RateLimitError::InvalidConfiguration("key_prefix"));
        }

        let redis_url = redis_url.into();
        let backend = if redis_url.is_empty() || redis_url.starts_with("mock_") {
            Backend::OfflineMock(Arc::new(OfflineStore::new()))
        } else {
            Backend::Redis(Arc::new(SharedConnection::new(
                redis::Client::open(redis_url)
                    .map_err(|error| RateLimitError::Backend(error.to_string()))?,
            )))
        };
        Ok(Self {
            max_requests,
            window,
            window_ms,
            key_prefix,
            backend,
        })
    }

    /// Reports whether checks use Redis or the explicit offline fallback.
    pub fn mode(&self) -> RedisRateLimitMode {
        match self.backend {
            Backend::Redis(_) => RedisRateLimitMode::Distributed,
            Backend::OfflineMock(_) => RedisRateLimitMode::OfflineMock,
        }
    }

    /// Fails startup when this instance is not backed by shared Redis state.
    pub fn require_distributed(&self) -> Result<(), RateLimitError> {
        if self.mode() == RedisRateLimitMode::Distributed {
            Ok(())
        } else {
            Err(RateLimitError::OfflineMockIsNotDistributed)
        }
    }

    /// Atomically consumes one request budget for a client-derived key.
    pub async fn check(&self, client_key: &str) -> Result<RateLimitDecision, RateLimitError> {
        if client_key.is_empty() || client_key.len() > MAX_CLIENT_KEY_BYTES {
            return Err(RateLimitError::InvalidConfiguration("client_key"));
        }
        let redis_key = self.redis_key(client_key);
        let decision = match &self.backend {
            Backend::Redis(shared) => self.check_redis(shared, &redis_key).await?,
            Backend::OfflineMock(store) => self.check_offline(store, &redis_key),
        };
        if !decision.allowed {
            SecurityStore::global().inc_rate_limit_blocks();
        }
        Ok(decision)
    }

    fn redis_key(&self, client_key: &str) -> String {
        let digest = Sha256::digest(client_key.as_bytes());
        format!("{}:{}", self.key_prefix, hex::encode(digest))
    }

    async fn check_redis(
        &self,
        shared: &SharedConnection,
        redis_key: &str,
    ) -> Result<RateLimitDecision, RateLimitError> {
        let mut handle = shared
            .connection()
            .await
            .map_err(|error| RateLimitError::Backend(error.to_string()))?;
        let (current, ttl_ms): (i64, i64) = redis::cmd("EVAL")
            .arg(REDIS_FIXED_WINDOW_SCRIPT)
            .arg(1)
            .arg(redis_key)
            .arg(self.window_ms)
            .query_async(&mut handle.connection)
            .await
            .map_err(|error| {
                shared.discard_if_broken(handle.generation, &error);
                RateLimitError::Backend(error.to_string())
            })?;
        if current <= 0 || ttl_ms < 0 {
            return Err(RateLimitError::InvalidBackendResponse);
        }
        Ok(self.decision(current as u64, Duration::from_millis(ttl_ms as u64)))
    }

    fn check_offline(&self, store: &OfflineStore, redis_key: &str) -> RateLimitDecision {
        let now = Instant::now();
        if !store.entries.contains_key(redis_key) && !store.admit(redis_key, now, self.window) {
            return RateLimitDecision {
                allowed: false,
                remaining: 0,
                retry_after: self.window,
            };
        }
        let mut entry = store
            .entries
            .entry(redis_key.to_string())
            .or_insert((now, 0));
        if now.saturating_duration_since(entry.0) >= self.window {
            *entry = (now, 0);
        }
        entry.1 = entry.1.saturating_add(1);
        let retry_after = self
            .window
            .saturating_sub(now.saturating_duration_since(entry.0));
        self.decision(entry.1, retry_after)
    }

    fn decision(&self, current: u64, retry_after: Duration) -> RateLimitDecision {
        RateLimitDecision {
            allowed: current <= self.max_requests,
            remaining: self.max_requests.saturating_sub(current),
            retry_after,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod connection_tests;

#[cfg(test)]
mod tests {
    use super::*;

    // TM-ACADEMY-12: offline credentials remain explicit and cannot be
    // mistaken for the distributed abuse-control boundary required in production.
    #[tokio::test]
    async fn offline_mode_is_explicit_deterministic_and_shared_across_clones() {
        let first =
            RedisRateLimiter::new("mock_rate_limit", "rullst:test", 2, Duration::from_secs(60))
                .expect("mock limiter");
        let second = first.clone();
        assert_eq!(first.mode(), RedisRateLimitMode::OfflineMock);
        assert!(matches!(
            first.require_distributed(),
            Err(RateLimitError::OfflineMockIsNotDistributed)
        ));
        assert!(first.check("learner-7").await.expect("first check").allowed);
        assert!(
            second
                .check("learner-7")
                .await
                .expect("second check")
                .allowed
        );
        assert!(!first.check("learner-7").await.expect("third check").allowed);
    }

    #[test]
    fn configuration_and_redis_key_material_fail_closed() {
        assert!(
            RedisRateLimiter::new(
                "mock_rate_limit",
                "unsafe prefix",
                1,
                Duration::from_secs(1)
            )
            .is_err()
        );
        let limiter =
            RedisRateLimiter::new("mock_rate_limit", "rullst:test", 1, Duration::from_secs(1))
                .expect("mock limiter");
        let key = limiter.redis_key("sensitive@example.com");
        assert!(key.starts_with("rullst:test:"));
        assert!(!key.contains("sensitive@example.com"));
        assert!(REDIS_FIXED_WINDOW_SCRIPT.contains("redis.call('INCR'"));
        assert!(REDIS_FIXED_WINDOW_SCRIPT.contains("redis.call('PEXPIRE'"));
    }

    #[tokio::test]
    async fn offline_mode_tracks_a_bounded_number_of_client_keys() {
        let limiter =
            RedisRateLimiter::new("", "rullst:test", 5, Duration::from_secs(60)).expect("mock");
        let Backend::OfflineMock(store) = &limiter.backend else {
            panic!("empty URL selects the offline mode");
        };
        assert!(limiter.check("tracked").await.expect("check").allowed);
        for index in 1..MAX_OFFLINE_KEYS {
            store
                .entries
                .insert(format!("active-{index}"), (Instant::now(), 1));
        }
        let denied = limiter.check("new-client").await.expect("check");
        assert!(!denied.allowed);
        assert_eq!(store.entries.len(), MAX_OFFLINE_KEYS);
        // Keys that are already tracked keep their own budget.
        assert!(limiter.check("tracked").await.expect("check").allowed);

        // Expired windows are reclaimed for new keys.
        let expired = Instant::now() - Duration::from_secs(120);
        for mut entry in store.entries.iter_mut() {
            entry.value_mut().0 = expired;
        }
        *store.last_sweep.lock().unwrap() = expired;
        assert!(limiter.check("new-client").await.expect("check").allowed);
        assert_eq!(store.entries.len(), 1);
    }

    #[test]
    fn sub_millisecond_windows_are_rejected_for_both_modes() {
        for url in ["mock_rate_limit", "redis://127.0.0.1:6379/"] {
            for window in [Duration::from_nanos(1), Duration::from_micros(999)] {
                assert_eq!(
                    RedisRateLimiter::new(url, "rullst:test", 10, window).err(),
                    Some(RateLimitError::InvalidConfiguration("window"))
                );
            }
            let limiter =
                RedisRateLimiter::new(url, "rullst:test", 10, Duration::from_micros(1_500))
                    .expect("one whole millisecond");
            assert_eq!(limiter.window_ms, 1);
            assert_eq!(limiter.window, Duration::from_millis(1));
        }
    }

    #[test]
    fn windows_of_up_to_one_day_are_accepted_for_both_modes() {
        for url in ["mock_rate_limit", "redis://127.0.0.1:6379/"] {
            let limiter = RedisRateLimiter::new(url, "rullst:test", 1, Duration::from_secs(86_400))
                .expect("a one-day window");
            assert_eq!(limiter.window_ms, 86_400_000);
            assert_eq!(
                RedisRateLimiter::new(url, "rullst:test", 1, Duration::from_millis(86_400_001))
                    .err(),
                Some(RateLimitError::InvalidConfiguration("window"))
            );
        }
    }

    #[tokio::test]
    async fn client_keys_hold_between_1_and_1024_bytes() {
        let limiter =
            RedisRateLimiter::new("mock_rate_limit", "rullst:test", 5, Duration::from_secs(60))
                .expect("mock limiter");
        for key in [String::new(), "k".repeat(1_025)] {
            assert_eq!(
                limiter.check(&key).await.err(),
                Some(RateLimitError::InvalidConfiguration("client_key"))
            );
        }
        for key in ["k".to_owned(), "k".repeat(1_024)] {
            assert!(limiter.check(&key).await.expect("bounded key").allowed);
        }
    }

    #[tokio::test]
    async fn every_denied_check_is_counted_as_a_block() {
        let blocks = || SecurityStore::global().snapshot().rate_limit_blocks;
        let limiter =
            RedisRateLimiter::new("mock_rate_limit", "rullst:test", 1, Duration::from_secs(60))
                .expect("mock limiter");
        assert!(
            limiter
                .check("blocked-client")
                .await
                .expect("check")
                .allowed
        );
        let before = blocks();
        for _ in 0..100 {
            assert!(
                !limiter
                    .check("blocked-client")
                    .await
                    .expect("check")
                    .allowed
            );
        }
        // Concurrent tests can add blocks but never remove them.
        assert!(blocks() >= before + 100);
    }

    #[test]
    fn a_table_with_free_slots_is_not_swept() {
        let store = OfflineStore::new();
        let window = Duration::from_secs(60);
        let start = Instant::now();
        store.entries.insert("expired".to_owned(), (start, 1));
        *store.last_sweep.lock().unwrap() = start;
        assert!(store.admit("new", start + Duration::from_secs(120), window));
        assert!(store.entries.contains_key("expired"));
        assert_eq!(store.entries.len(), 2);
        assert_eq!(*store.last_sweep.lock().unwrap(), start);
    }

    #[test]
    fn a_full_table_reclaims_exactly_the_windows_that_have_ended() {
        let store = OfflineStore::new();
        let window = Duration::from_secs(60);
        let start = Instant::now();
        let now = start + window;
        // One window ends exactly now; every other one is still active.
        store.entries.insert("ended".to_owned(), (start, 1));
        for index in 1..MAX_OFFLINE_KEYS {
            store.entries.insert(
                format!("active-{index}"),
                (start + Duration::from_secs(1), 1),
            );
        }
        *store.last_sweep.lock().unwrap() = start;
        assert!(store.admit("new", now, window));
        assert!(!store.entries.contains_key("ended"));
        assert!(store.entries.contains_key("active-1"));
        assert_eq!(store.entries.len(), MAX_OFFLINE_KEYS);
    }
}
