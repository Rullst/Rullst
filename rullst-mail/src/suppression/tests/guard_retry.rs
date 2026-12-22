//! The guard repeats a lookup the store could not answer, and only that.

use super::*;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

/// Answers each lookup with the next scripted result, then with `None`.
struct Scripted {
    results: Mutex<Vec<Result<Option<SuppressionRecord>, SuppressionError>>>,
    lookups: AtomicUsize,
}

impl Scripted {
    fn new(mut results: Vec<Result<Option<SuppressionRecord>, SuppressionError>>) -> Self {
        results.reverse();
        Self {
            results: Mutex::new(results),
            lookups: AtomicUsize::new(0),
        }
    }
}

impl SuppressionStore for Scripted {
    async fn lookup(
        &self,
        _recipient: &str,
    ) -> Result<Option<SuppressionRecord>, SuppressionError> {
        self.lookups.fetch_add(1, Ordering::SeqCst);
        self.results
            .lock()
            .expect("script")
            .pop()
            .unwrap_or(Ok(None))
    }
}

fn message() -> Message {
    Message::new()
        .to("alice@example.com")
        .subject("Notice")
        .text("Hello.")
}

const BUSY: SuppressionError = SuppressionError::StorageUnavailable("pool wait");

#[tokio::test(start_paused = true)]
async fn an_unavailable_store_is_asked_again_before_the_message_fails() {
    let (driver, inbox) = MemoryDriver::isolated();
    let guard = SuppressionGuard::new(driver, Scripted::new(vec![Err(BUSY), Err(BUSY)]));
    let started = tokio::time::Instant::now();
    guard.send(&message()).await.expect("third lookup answers");
    assert_eq!(guard.store().lookups.load(Ordering::SeqCst), 3);
    assert_eq!(started.elapsed(), Duration::from_millis(1_200));
    assert_eq!(inbox.lock().expect("inbox").len(), 1);

    let (driver, inbox) = MemoryDriver::isolated();
    let guard = SuppressionGuard::new(driver, Scripted::new(vec![Err(BUSY); 3]));
    assert_eq!(
        guard.send(&message()).await,
        Err(MailError::SuppressionUnavailable)
    );
    assert_eq!(guard.store().lookups.load(Ordering::SeqCst), 3);
    assert!(inbox.lock().expect("inbox").is_empty());
}

#[tokio::test(start_paused = true)]
async fn other_answers_are_not_retried() {
    let at = unix_time().expect("clock");
    let record = InMemorySuppressionStore::new(4, 4).expect("store");
    let suppressed = record
        .record(event(
            "fixture",
            "e1",
            "alice@example.com",
            SuppressionReason::HardBounce,
            at,
        ))
        .await
        .expect("record");
    for (result, expected) in [
        (
            Ok(Some(suppressed)),
            MailError::SuppressedRecipient {
                reason: SuppressionReason::HardBounce.as_str(),
            },
        ),
        (
            Err(SuppressionError::CorruptStorage("fixture")),
            MailError::SuppressionUnavailable,
        ),
    ] {
        let (driver, inbox) = MemoryDriver::isolated();
        let guard = SuppressionGuard::new(driver, Scripted::new(vec![result]));
        assert_eq!(guard.send(&message()).await, Err(expected));
        assert_eq!(guard.store().lookups.load(Ordering::SeqCst), 1);
        assert!(inbox.lock().expect("inbox").is_empty());
    }
}

/// Never answers, so only the budget ends the check.
struct Silent;

impl SuppressionStore for Silent {
    async fn lookup(
        &self,
        _recipient: &str,
    ) -> Result<Option<SuppressionRecord>, SuppressionError> {
        std::future::pending().await
    }
}

#[tokio::test(start_paused = true)]
async fn the_retries_end_within_their_budget() {
    let started = tokio::time::Instant::now();
    assert_eq!(
        retry::lookup(&Silent, "alice@example.com").await,
        Err(SuppressionError::StorageUnavailable(
            "lookup retry deadline"
        ))
    );
    assert_eq!(started.elapsed(), Duration::from_secs(15));
}

/// Spends `first` on its first lookup and reports the store busy; later
/// lookups answer `None` at once.
struct SlowThenFree {
    first: Duration,
    lookups: AtomicUsize,
}

impl SuppressionStore for SlowThenFree {
    async fn lookup(
        &self,
        _recipient: &str,
    ) -> Result<Option<SuppressionRecord>, SuppressionError> {
        if self.lookups.fetch_add(1, Ordering::SeqCst) == 0 {
            tokio::time::sleep(self.first).await;
            return Err(BUSY);
        }
        Ok(None)
    }
}

#[tokio::test(start_paused = true)]
async fn a_pause_is_taken_only_when_it_ends_before_the_budget() {
    // The first pause is 200 ms. Ending 1 ms before the 15 s budget, it is
    // taken and the next lookup answers.
    let store = SlowThenFree {
        first: Duration::from_millis(14_799),
        lookups: AtomicUsize::new(0),
    };
    assert_eq!(retry::lookup(&store, "alice@example.com").await, Ok(None));
    assert_eq!(store.lookups.load(Ordering::SeqCst), 2);

    // Ending exactly at the budget, it is not taken: the busy answer stands.
    let store = SlowThenFree {
        first: Duration::from_millis(14_800),
        lookups: AtomicUsize::new(0),
    };
    assert_eq!(retry::lookup(&store, "alice@example.com").await, Err(BUSY));
    assert_eq!(store.lookups.load(Ordering::SeqCst), 1);
}
