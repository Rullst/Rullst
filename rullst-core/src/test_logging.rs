//! Log capture for tests that run beside others in one process.
//!
//! `tracing` asks the active subscribers once whether a call site is wanted
//! and keeps the answer. While only one subscriber exists it asks the default
//! of the thread that reaches the call site first, whichever thread that
//! subscriber belongs to. A test on another thread has none, so a warning it
//! reaches first is off for the whole process, and the test that captures the
//! same warning a moment later finds nothing. With a second subscriber alive
//! `tracing` asks all of them instead.

use tracing::subscriber::{DefaultGuard, NoSubscriber, set_default};
use tracing::{Dispatch, Subscriber};

/// Keeps the capture; dropping it ends both subscribers.
#[must_use]
pub(crate) struct Capturing {
    _default: DefaultGuard,
    _second: Dispatch,
}

/// [`set_default`] for this thread, seeing every event of it whatever tests
/// on other threads reach first.
pub(crate) fn capture(subscriber: impl Subscriber + Send + Sync + 'static) -> Capturing {
    let default = set_default(subscriber);
    let second = Dispatch::new(NoSubscriber::new());
    // For a call site another thread was registering meanwhile.
    tracing::callsite::rebuild_interest_cache();
    Capturing {
        _default: default,
        _second: second,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tracing_subscriber::layer::{Context, Layer, SubscriberExt};

    struct Count(Arc<AtomicUsize>);

    impl<S: tracing::Subscriber> Layer<S> for Count {
        fn on_event(&self, _: &tracing::Event<'_>, _: Context<'_, S>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn event() {
        tracing::warn!("reached on another thread first");
    }

    /// Alone in its process (`cargo test <name>`), this fails with
    /// `set_default` in place of `capture`.
    #[test]
    fn an_event_another_thread_reached_first_is_captured() {
        let count = Arc::new(AtomicUsize::new(0));
        let layer = Count(Arc::clone(&count));
        let _capturing = super::capture(tracing_subscriber::registry().with(layer));
        std::thread::spawn(event).join().expect("event thread");
        assert_eq!(count.load(Ordering::SeqCst), 0);
        event();
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }
}
