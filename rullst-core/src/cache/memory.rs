//! When an insertion would exceed a bound, expired entries are dropped first
//! and then the oldest insertions are evicted until the store is back at three
//! quarters of both limits, which amortizes eviction work. A memoized call
//! whose entry is not cached simply runs uncached.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

mod exact_json;
mod key;
mod memo_value;
mod readable_floats;
// Used by `#[memoize]`.
#[doc(hidden)]
pub use exact_json::is_exact_json;
use key::Key;
// Used by `#[memoize]`.
#[doc(hidden)]
pub use key::MemoKey;
use memo_value::Memo;
// Used by `#[memoize]`.
#[doc(hidden)]
pub use memo_value::MemoValue;

/// Maximum number of memoized entries kept by the process.
const MAX_ENTRIES: usize = 4_096;
/// Maximum key plus value bytes of one memoized entry.
const MAX_ENTRY_BYTES: usize = 256 * 1024;
/// Maximum key plus value bytes of all memoized entries.
const MAX_TOTAL_BYTES: usize = 32 * 1024 * 1024;
/// Lifetime of a memoized entry.
const TTL: Duration = Duration::from_secs(3600);

static GLOBAL_MEMO_CACHE: OnceLock<MemoStore> = OnceLock::new();

fn get_cache() -> &'static MemoStore {
    GLOBAL_MEMO_CACHE.get_or_init(|| {
        MemoStore::new(Limits {
            max_entries: MAX_ENTRIES,
            max_entry_bytes: MAX_ENTRY_BYTES,
            max_total_bytes: MAX_TOTAL_BYTES,
            ttl: TTL,
        })
    })
}

/// Retrieve a value from the global memoize cache.
pub fn get(key: &str) -> Option<String> {
    match get_cache().get(&Key::named(key))? {
        Memo::Text(text) => Some(text.to_string()),
        // Only `remember` stores one, under a key no caller can name.
        Memo::Value(_) => None,
    }
}

/// Store a value in the global memoize cache for one hour.
///
/// The entry is skipped when its key plus value exceeds 256 KiB; the oldest
/// entries are evicted when the store would exceed 4,096 entries or 32 MiB.
pub fn set(key: &str, value: &str) {
    get_cache().set(Key::named(key).into_owned(), Memo::Text(value.into()));
}

/// The result stored for `key`. Support for the `#[memoize]` expansion only.
// Used by `#[memoize]`.
#[doc(hidden)]
pub fn recall<T: MemoValue>(key: &MemoKey) -> Option<T> {
    T::from_memo(&get_cache().get(&key.0)?)
}

/// Stores `result` for `key`, unless reading it back would change it. Support
/// for the `#[memoize]` expansion only.
// Used by `#[memoize]`.
#[doc(hidden)]
pub fn remember<T: MemoValue>(key: MemoKey, result: &T) {
    if let Some(memo) = result.to_memo() {
        get_cache().set(key.0, memo);
    }
}

#[derive(Clone, Copy)]
struct Limits {
    max_entries: usize,
    max_entry_bytes: usize,
    max_total_bytes: usize,
    ttl: Duration,
}

struct Entry {
    value: Memo,
    expires_at: Instant,
    inserted: u64,
    bytes: usize,
}

impl Entry {
    fn is_live(&self, now: Instant) -> bool {
        now < self.expires_at
    }
}

#[derive(Default)]
struct State {
    entries: HashMap<Key<'static>, Entry>,
    total_bytes: usize,
    next_insertion: u64,
}

impl State {
    fn remove(&mut self, key: &Key<'static>) {
        if let Some(entry) = self.entries.remove(key) {
            self.total_bytes = self.total_bytes.saturating_sub(entry.bytes);
        }
    }

    fn retain(&mut self, keep: impl Fn(&Entry) -> bool) {
        self.entries.retain(|_, entry| keep(entry));
        self.total_bytes = self.entries.values().map(|entry| entry.bytes).sum();
    }

    fn fits(&self, limits: &Limits, bytes: usize) -> bool {
        self.entries.len() < limits.max_entries
            && self.total_bytes.saturating_add(bytes) <= limits.max_total_bytes
    }

    /// Evicts the oldest insertions until the store and the new entry fit
    /// within three quarters of both limits.
    fn evict_oldest(&mut self, limits: &Limits, bytes: usize) {
        let entry_target = limits.max_entries - limits.max_entries / 4;
        let byte_target = limits.max_total_bytes - limits.max_total_bytes / 4;
        let mut order: Vec<(u64, usize)> = self
            .entries
            .values()
            .map(|entry| (entry.inserted, entry.bytes))
            .collect();
        order.sort_unstable();

        let mut remaining_entries = self.entries.len();
        let mut remaining_bytes = self.total_bytes;
        let mut newest_evicted = None;
        for (inserted, entry_bytes) in order {
            if remaining_entries < entry_target
                && remaining_bytes.saturating_add(bytes) <= byte_target
            {
                break;
            }
            remaining_entries -= 1;
            remaining_bytes = remaining_bytes.saturating_sub(entry_bytes);
            newest_evicted = Some(inserted);
        }
        if let Some(newest_evicted) = newest_evicted {
            self.retain(|entry| entry.inserted > newest_evicted);
        }
    }
}

struct MemoStore {
    state: Mutex<State>,
    limits: Limits,
}

impl MemoStore {
    fn new(limits: Limits) -> Self {
        Self {
            state: Mutex::new(State::default()),
            limits,
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        // Every update leaves the map and byte count consistent, so a panic
        // in another thread cannot leave a state that is unsafe to reuse.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn get(&self, key: &Key<'_>) -> Option<Memo> {
        let mut state = self.state();
        // Shortened, so that a borrowed key can be looked up.
        let entries: &HashMap<Key<'_>, Entry> = &state.entries;
        let entry = entries.get(key)?;
        if entry.is_live(Instant::now()) {
            return Some(entry.value.clone());
        }
        state.remove(&key.clone().into_owned());
        None
    }

    fn set(&self, key: Key<'static>, value: Memo) {
        let bytes = key.bytes().saturating_add(value.bytes());
        let expires_at = Instant::now().checked_add(self.limits.ttl);
        let mut state = self.state();
        // A replaced or skipped key never keeps its previous value.
        state.remove(&key);
        let Some(expires_at) = expires_at else {
            return;
        };
        if bytes > self.limits.max_entry_bytes || bytes > self.limits.max_total_bytes {
            return;
        }
        if !state.fits(&self.limits, bytes) {
            let now = Instant::now();
            state.retain(|entry| entry.is_live(now));
        }
        if !state.fits(&self.limits, bytes) {
            state.evict_oldest(&self.limits, bytes);
        }
        if !state.fits(&self.limits, bytes) {
            return;
        }
        let inserted = state.next_insertion;
        state.next_insertion = inserted.wrapping_add(1);
        state.total_bytes = state.total_bytes.saturating_add(bytes);
        state.entries.insert(
            key,
            Entry {
                value,
                expires_at,
                inserted,
                bytes,
            },
        );
    }

    #[cfg(test)]
    fn usage(&self) -> (usize, usize) {
        let state = self.state();
        (state.entries.len(), state.total_bytes)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    impl MemoStore {
        fn put(&self, key: &str, value: &str) {
            self.set(Key::named(key).into_owned(), Memo::Text(value.into()));
        }

        fn text(&self, key: &str) -> Option<String> {
            match self.get(&Key::named(key))? {
                Memo::Text(text) => Some(text.to_string()),
                Memo::Value(value) => Some(value.to_string()),
            }
        }
    }

    fn store(max_entries: usize, max_total_bytes: usize) -> MemoStore {
        MemoStore::new(Limits {
            max_entries,
            max_entry_bytes: 64,
            max_total_bytes,
            ttl: TTL,
        })
    }

    #[test]
    fn entry_count_is_bounded_and_oldest_entries_are_evicted_first() {
        let store = store(8, 1_024);
        for index in 0..100 {
            store.put(&format!("key-{index}"), "value");
            let (entries, _) = store.usage();
            assert!(entries <= 8, "{entries} entries after insert {index}");
        }
        // The newest insertion is always kept; the oldest were evicted.
        assert_eq!(store.text("key-99").as_deref(), Some("value"));
        assert_eq!(store.text("key-0"), None);
    }

    #[test]
    fn total_bytes_are_bounded() {
        let store = store(1_000, 100);
        for index in 0..50 {
            store.put(&format!("k{index:02}"), "0123456789");
            let (_, bytes) = store.usage();
            assert!(bytes <= 100, "{bytes} bytes after insert {index}");
        }
        assert_eq!(store.text("k49").as_deref(), Some("0123456789"));
    }

    #[test]
    fn oversized_entries_are_skipped_and_replace_stale_values() {
        let store = store(8, 1_024);
        store.put("key", "small");
        store.put("key", &"x".repeat(100));
        assert_eq!(store.text("key"), None);
        store.put(&"k".repeat(100), "v");
        assert_eq!(store.usage(), (0, 0));
    }

    #[test]
    fn replacing_a_key_keeps_the_byte_count_exact() {
        let store = store(8, 1_024);
        store.put("key", "first");
        store.put("key", "second value");
        assert_eq!(store.usage(), (1, "key".len() + "second value".len()));
        assert_eq!(store.text("key").as_deref(), Some("second value"));
    }

    #[test]
    fn expired_entries_are_not_returned_and_are_reclaimed_before_eviction() {
        let store = MemoStore::new(Limits {
            max_entries: 2,
            max_entry_bytes: 64,
            max_total_bytes: 1_024,
            ttl: Duration::ZERO,
        });
        store.put("a", "1");
        store.put("b", "2");
        assert_eq!(store.usage(), (2, 4));
        // Both expired entries are reclaimed instead of evicting by age.
        store.put("c", "3");
        assert_eq!(store.usage(), (1, 2));
        assert_eq!(store.text("c"), None);
        assert_eq!(store.usage(), (0, 0));
    }

    #[test]
    fn an_entry_ends_at_its_expiry() {
        let now = Instant::now();
        let entry = |expires_at| Entry {
            value: Memo::Text("1".into()),
            expires_at,
            inserted: 0,
            bytes: 1,
        };
        assert!(entry(now + Duration::from_nanos(1)).is_live(now));
        assert!(!entry(now).is_live(now));
    }

    #[test]
    fn a_full_store_evicts_its_oldest_entries_down_to_three_quarters() {
        let store = store(8, 1_024);
        for index in 0..8 {
            store.put(&format!("key-{index}"), "value");
        }
        // Nothing is evicted before a bound is reached.
        assert_eq!(store.usage(), (8, 80));
        store.put("key-8", "value");
        // Down to 5 of 8 entries, then the new one.
        assert_eq!(store.usage(), (6, 60));
        for index in 0..3 {
            assert_eq!(store.text(&format!("key-{index}")), None);
        }
        for index in 3..9 {
            assert_eq!(
                store.text(&format!("key-{index}")).as_deref(),
                Some("value")
            );
        }
    }

    #[test]
    fn a_byte_bound_store_evicts_down_to_three_quarters_of_its_bytes() {
        let store = store(1_000, 100);
        for index in 0..7 {
            store.put(&format!("k{index:02}"), "0123456789");
        }
        assert_eq!(store.usage(), (7, 91));
        store.put("k07", "0123456789");
        // 65 of 75 bytes with the new entry.
        assert_eq!(store.usage(), (5, 65));
        assert_eq!(store.text("k02"), None);
        assert_eq!(store.text("k03").as_deref(), Some("0123456789"));
    }

    #[test]
    fn entries_may_fill_the_entry_and_total_limits_exactly() {
        let store = MemoStore::new(Limits {
            max_entries: 8,
            max_entry_bytes: 64,
            max_total_bytes: 64,
            ttl: TTL,
        });
        store.put("k", &"x".repeat(63));
        assert_eq!(store.usage(), (1, 64));
        store.put("k", &"x".repeat(64));
        assert_eq!(store.usage(), (0, 0));
    }
}
