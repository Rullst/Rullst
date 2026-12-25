use crate::telemetry::SecurityStore;
use dashmap::DashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

mod peer;
pub use peer::{PeerRateLimiter, peer_rate_limit_middleware, rate_limit_middleware};
#[cfg(test)]
use peer::{ipv6_48_prefix_key, peer_rate_limit_key};

#[cfg(feature = "redis-rate-limit")]
pub(crate) use redis::connection::SharedConnection;
#[cfg(feature = "redis-rate-limit")]
mod redis;
#[cfg(feature = "redis-rate-limit")]
pub use redis::{RateLimitDecision, RedisRateLimitMode, RedisRateLimiter};

static RATE_LIMIT_STORE: OnceLock<DashMap<String, (Instant, AtomicU64)>> = OnceLock::new();
static RATE_LIMIT_ADMISSION: OnceLock<Mutex<AdmissionState>> = OnceLock::new();
const MAX_RATE_LIMIT_IDENTITIES: usize = 16_384;
const MAX_RATE_LIMIT_KEY_BYTES: usize = 256;

#[derive(Debug)]
struct AdmissionState {
    last_cleanup: Instant,
    longest_window: Duration,
}

impl Default for AdmissionState {
    fn default() -> Self {
        Self {
            last_cleanup: Instant::now(),
            longest_window: Duration::ZERO,
        }
    }
}

/// Process-global store used by [`is_rate_limited`]; private, so its entries
/// change only through it.
///
/// Entries are keyed by client key and policy (see [`is_rate_limited`]), not
/// by the client key alone.
fn global_rate_limit_store() -> &'static DashMap<String, (Instant, AtomicU64)> {
    RATE_LIMIT_STORE.get_or_init(DashMap::new)
}

/// Supported rate limiting backend strategies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum RateLimitBackend {
    /// Bounded process-local fixed window using DashMap.
    #[default]
    Memory,
    /// Reserved distributed mode. Construction currently returns
    /// [`RateLimitError::DistributedBackendUnsupported`].
    Distributed,
}

/// Unsupported or invalid rate-limit backend configuration.
#[derive(Debug, Clone, thiserror::Error, PartialEq, Eq)]
#[non_exhaustive]
pub enum RateLimitError {
    /// No distributed backend is implemented in this release.
    #[error("distributed rate limiting is not implemented; configure a real shared backend")]
    DistributedBackendUnsupported,
    /// A distributed limiter configuration is invalid.
    #[error("invalid distributed rate-limit configuration: {0}")]
    InvalidConfiguration(&'static str),
    /// An IPv6 /48 ceiling outside 120 to 4,096 requests per minute, from
    /// [`PeerRateLimiter::try_with_ipv6_48_per_minute`] or the `[security]`
    /// setting `rate_limit_ipv6_48_per_minute`. Added in 13.1.0.
    #[error(
        "rate_limit_ipv6_48_per_minute = {0} must be between 120 (the per-client limit) and 4096"
    )]
    Ipv6PrefixCeilingOutOfRange(u64),
    /// A shared backend operation failed.
    #[error("distributed rate-limit backend failed: {0}")]
    Backend(String),
    /// The backend returned a value outside the versioned protocol.
    #[error("distributed rate-limit backend returned an invalid response")]
    InvalidBackendResponse,
    /// A deterministic offline mock was used where a shared backend is required.
    #[error("offline rate-limit mock is process-local and not distributed")]
    OfflineMockIsNotDistributed,
}

/// Configurable builder for application rate limiters.
/// Each shared local store retains at most 16,384 identities with keys up to
/// 256 bytes. Invalid/zero budgets and exhausted admission fail closed.
#[derive(Debug, Clone)]
pub struct RateLimiter {
    /// Maximum accepted requests in one window.
    pub max_requests: u64,
    /// Fixed rate-limit window duration.
    pub window: Duration,
    /// Selected backend mode.
    pub backend: RateLimitBackend,
    store: Arc<DashMap<String, (Instant, AtomicU64)>>,
    admission: Arc<Mutex<AdmissionState>>,
}

impl Default for RateLimiter {
    fn default() -> Self {
        Self {
            max_requests: 120,
            window: Duration::from_secs(60),
            backend: RateLimitBackend::Memory,
            store: Arc::new(DashMap::new()),
            admission: Arc::new(Mutex::new(AdmissionState::default())),
        }
    }
}

impl RateLimiter {
    /// Creates a new RateLimiter with specified max requests and duration window.
    pub fn new(max_requests: u64, window: Duration) -> Self {
        Self {
            max_requests,
            window,
            backend: RateLimitBackend::Memory,
            store: Arc::new(DashMap::new()),
            admission: Arc::new(Mutex::new(AdmissionState::default())),
        }
    }

    /// Attempts to configure a distributed backend.
    pub fn try_with_distributed(self) -> Result<Self, RateLimitError> {
        Err(RateLimitError::DistributedBackendUnsupported)
    }

    /// Checks if a client IP or key has exceeded the rate limit.
    pub fn check(&self, key: &str) -> bool {
        self.check_as(key, Charge::Count).is_err()
    }

    /// How long `key` stays refused because its budget is used up; zero when
    /// it is not, or when the key is not tracked. Unlike [`Self::check`] it
    /// counts nothing, tracks no new key and records no block.
    fn exhausted_for(&self, key: &str) -> Duration {
        let Some(entry) = self.store.get(key) else {
            return Duration::ZERO;
        };
        let (start, count) = entry.value();
        if count.load(Ordering::Relaxed) < self.max_requests {
            return Duration::ZERO;
        }
        window_left(*start, self.window, Instant::now())
    }

    fn check_as(&self, key: &str, charge: Charge) -> Result<(), Refused> {
        if self.backend == RateLimitBackend::Distributed {
            return Err(Refused { retry_after: None });
        }
        is_rate_limited_in(
            &self.store,
            &self.admission,
            key,
            self.max_requests,
            self.window,
            StoreKey::Client,
            charge,
        )
    }
}

/// A refused check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Refused {
    /// Time until the key's window ends, when its budget is used up. `None`
    /// for the other refusals, which no state says the end of: an invalid
    /// limit or key, and a full table, where a key that is not tracked waits
    /// for another client's window to end.
    retry_after: Option<Duration>,
}

/// Time until a window of `window` that started at `start` ends.
fn window_left(start: Instant, window: Duration, now: Instant) -> Duration {
    window.saturating_sub(now.saturating_duration_since(start))
}

/// Whether an admitted check uses up one request of the window.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Charge {
    /// The request is admitted against this budget.
    Count,
    /// Only ask whether the budget is used up; another limiter decides first.
    Peek,
}

/// Bounded in-memory fixed-window IP rate limiter checking request rates.
///
/// This legacy helper shares one process-global store across all callers.
/// Each `(client_ip, max_requests, window_duration)` combination has its own
/// budget: callers that use different policies for the same key neither share
/// a count nor reset each other's window. All policies share the global
/// 16,384-entry capacity, and each entry is reclaimed once its own policy's
/// window has ended. Prefer one [`RateLimiter`] instance per policy.
pub fn is_rate_limited(client_ip: &str, max_requests: u64, window_duration: Duration) -> bool {
    is_rate_limited_in(
        global_rate_limit_store(),
        RATE_LIMIT_ADMISSION.get_or_init(|| Mutex::new(AdmissionState::default())),
        client_ip,
        max_requests,
        window_duration,
        StoreKey::ClientAndPolicy,
        Charge::Count,
    )
    .is_err()
}

/// How a validated client key maps to a store entry.
#[derive(Clone, Copy)]
enum StoreKey {
    /// One policy owns the store, so the client key is sufficient.
    Client,
    /// Several policies share the store; scope the entry to the policy.
    ClientAndPolicy,
}

impl StoreKey {
    fn entry_key(self, client_ip: &str, max_requests: u64, window_duration: Duration) -> String {
        match self {
            Self::Client => client_ip.to_string(),
            // The numeric prefix is unambiguous for any client key.
            Self::ClientAndPolicy => format!(
                "{max_requests}/{}ns/{client_ip}",
                window_duration.as_nanos()
            ),
        }
    }

    /// Window after which the entry stored under `entry_key` has expired.
    ///
    /// A shared store holds entries of several policies, so each one expires
    /// after the window encoded in its own key. Keys that do not carry a
    /// policy (a single-policy store) fall back to the longest window seen.
    fn entry_window(self, entry_key: &str, longest_window: Duration) -> Duration {
        match self {
            Self::Client => longest_window,
            Self::ClientAndPolicy => policy_window(entry_key).unwrap_or(longest_window),
        }
    }
}

/// Parses the window of a `{max_requests}/{nanos}ns/{client}` key.
fn policy_window(entry_key: &str) -> Option<Duration> {
    let (_, policy_and_client) = entry_key.split_once('/')?;
    let (nanos, _) = policy_and_client.split_once("ns/")?;
    let nanos = nanos.parse::<u128>().ok()?;
    let secs = u64::try_from(nanos / 1_000_000_000).ok()?;
    let subsec = u32::try_from(nanos % 1_000_000_000).ok()?;
    Some(Duration::new(secs, subsec))
}

fn is_rate_limited_in(
    store: &DashMap<String, (Instant, AtomicU64)>,
    admission: &Mutex<AdmissionState>,
    client_ip: &str,
    max_requests: u64,
    window_duration: Duration,
    store_key: StoreKey,
    charge: Charge,
) -> Result<(), Refused> {
    if max_requests == 0
        || window_duration.is_zero()
        || client_ip.is_empty()
        || client_ip.len() > MAX_RATE_LIMIT_KEY_BYTES
    {
        return Err(record_block(None));
    }
    // Serialize capacity checks and insertion across clones. A len check
    // outside this lock can over-admit concurrent new identities.
    let Ok(mut admission) = admission.lock() else {
        return Err(record_block(None));
    };
    let now = Instant::now();
    admission.longest_window = admission.longest_window.max(window_duration);
    if now.saturating_duration_since(admission.last_cleanup)
        >= admission.longest_window.min(Duration::from_secs(1))
    {
        // The legacy global API can serve differing windows. Each entry
        // expires after its own policy's window, so short-window entries do not
        // occupy capacity for the longest window any caller has used.
        let longest_window = admission.longest_window;
        store.retain(|key, (start, _)| {
            now.saturating_duration_since(*start) < store_key.entry_window(key, longest_window)
        });
        admission.last_cleanup = now;
    }
    let entry_key = store_key.entry_key(client_ip, max_requests, window_duration);
    if !store.contains_key(&entry_key) && store.len() >= MAX_RATE_LIMIT_IDENTITIES {
        return Err(record_block(None));
    }

    let mut entry = store
        .entry(entry_key)
        .or_insert_with(|| (now, AtomicU64::new(0)));

    let (start_time, count) = entry.value_mut();
    if now.saturating_duration_since(*start_time) >= window_duration {
        *start_time = now;
        count.store(0, Ordering::Relaxed);
    }
    let current = count.load(Ordering::Relaxed);
    if current >= max_requests {
        let left = window_left(*start_time, window_duration, now);
        return Err(record_block(Some(left)));
    }
    if charge == Charge::Count {
        count.store(current + 1, Ordering::Relaxed);
    }
    Ok(())
}

fn record_block(retry_after: Option<Duration>) -> Refused {
    SecurityStore::global().inc_rate_limit_blocks();
    Refused { retry_after }
}

#[cfg(test)]
mod peer_tests;
#[cfg(test)]
mod tests;
