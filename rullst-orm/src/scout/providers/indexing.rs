//! How the HTTP providers wait for an indexing task (13.1).
//!
//! By default a write returns once the engine reports its task done, as in
//! 13.0. Status polls start 10 ms after the first answer and double up to
//! 50 ms, then come every 100 ms, as in 13.0, once 1 second of delay is spent,
//! within the same 10-second budget. `without_indexing_wait` returns once the engine has accepted the task
//! and watches it in the background instead.

use std::sync::Arc;
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// First delay between two status polls of one task.
const FIRST_DELAY: Duration = Duration::from_millis(10);
/// Longest delay between two status polls of a task that may finish soon.
const LONGEST_DELAY: Duration = Duration::from_millis(50);
/// Delay spent on one task after which its engine counts as behind.
const BEHIND_AFTER: Duration = Duration::from_secs(1);
/// Delay between polls of an engine that is behind: 13.0's fixed interval.
const BEHIND_DELAY: Duration = Duration::from_millis(100);
/// Total time spent sleeping between polls before a task counts as stuck.
const BUDGET: Duration = Duration::from_secs(10);
/// Tasks one engine watches in the background at the same time.
pub const BACKGROUND_WATCHERS: usize = 64;

/// The polling schedule of one task.
#[derive(Debug)]
pub struct TaskPoll {
    budget: Duration,
    waited: Duration,
    next: Option<Duration>,
}

impl Default for TaskPoll {
    fn default() -> Self {
        Self::with_budget(BUDGET)
    }
}

impl TaskPoll {
    fn with_budget(budget: Duration) -> Self {
        Self {
            budget,
            waited: Duration::ZERO,
            next: None,
        }
    }

    /// The delay before the next poll, or `None` once the budget is spent.
    pub fn next_delay(&mut self) -> Option<Duration> {
        let delay = self.next.unwrap_or(FIRST_DELAY);
        let waited = self.waited.checked_add(delay)?;
        if waited > self.budget {
            return None;
        }
        self.waited = waited;
        self.next = Some(if waited >= BEHIND_AFTER {
            BEHIND_DELAY
        } else {
            delay.saturating_mul(2).min(LONGEST_DELAY)
        });
        Some(delay)
    }

    /// Sleeps before the next poll; `false` once the budget is spent.
    pub async fn pause(&mut self) -> bool {
        match self.next_delay() {
            Some(delay) => {
                tokio::time::sleep(delay).await;
                true
            }
            None => false,
        }
    }
}

/// Whether a write waits for its indexing task.
#[derive(Clone, Debug)]
pub enum IndexingWait {
    /// Wait until the task is done (the default).
    Wait,
    /// Return once the task is accepted; watch it in the background.
    Background(Arc<Semaphore>),
}

/// What one write does about its task.
#[derive(Debug)]
pub enum Plan {
    /// Wait for the task before returning.
    Inline,
    /// Return now; the permit is held by the background watcher.
    Background(OwnedSemaphorePermit),
}

impl IndexingWait {
    pub fn background(watchers: usize) -> Self {
        Self::Background(Arc::new(Semaphore::new(watchers)))
    }

    /// A background permit, or `Inline` when waiting is configured or every
    /// watcher is busy (then the write waits, as without the setting).
    pub fn plan(&self) -> Plan {
        match self {
            Self::Wait => Plan::Inline,
            Self::Background(watchers) => match Arc::clone(watchers).try_acquire_owned() {
                Ok(permit) => Plan::Background(permit),
                Err(_) => Plan::Inline,
            },
        }
    }

    pub fn waits(&self) -> bool {
        matches!(self, Self::Wait)
    }
}

/// Logs the outcome of a task watched in the background.
pub fn report(provider: &'static str, index: &str, task: u64, result: Result<(), crate::Error>) {
    match result {
        Ok(()) => tracing::debug!(provider, index, task, "Scout indexing task finished"),
        Err(error) => tracing::warn!(
            provider,
            index,
            task,
            error = %error,
            "Scout indexing task did not finish; the search index may lack this write"
        ),
    }
}

#[cfg(test)]
#[path = "indexing_tests.rs"]
mod tests;
