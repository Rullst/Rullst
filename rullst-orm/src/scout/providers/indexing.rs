//! How the HTTP providers wait for an indexing task (13.1).
//!
//! By default a write returns once the engine reports its task done, as in
//! 13.0. Status polls start 10 ms after the first answer and double up to
//! 50 ms, then come every 100 ms, as in 13.0, once 1 second of delay is spent,
//! within the same 10-second budget. `without_indexing_wait` returns once the engine has accepted the task
//! and watches it in the background instead.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::Error;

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
struct TaskPoll {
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
    fn next_delay(&mut self) -> Option<Duration> {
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
    async fn pause(&mut self) -> bool {
        match self.next_delay() {
            Some(delay) => {
                tokio::time::sleep(delay).await;
                true
            }
            None => false,
        }
    }
}

/// What a provider's task status means.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskState {
    Done,
    Pending,
    Failed,
    Unknown,
}

/// A provider that indexes in tasks and reports their status.
pub trait TaskSource: Clone + Send + Sync + 'static {
    const PROVIDER: &'static str;
    /// The field of an accepted write that holds its task ID.
    const TASK_FIELD: &'static str;

    /// One status request for `task`.
    fn status(&self, index: &str, task: u64) -> impl Future<Output = Result<Value, Error>> + Send;

    /// The meaning of the answer's `status` text.
    fn state(status: &str) -> TaskState;
}

/// The task a write was accepted as.
fn task_id<S: TaskSource>(accepted: &Value) -> Result<u64, Error> {
    accepted
        .get(S::TASK_FIELD)
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            Error::Validation(format!(
                "{} response omitted {}",
                S::PROVIDER,
                S::TASK_FIELD
            ))
        })
}

/// Polls `task` until it is done, fails or the budget is spent.
async fn follow<S: TaskSource>(source: &S, index: &str, task: u64) -> Result<(), Error> {
    let provider = S::PROVIDER;
    let mut poll = TaskPoll::default();
    loop {
        let payload = source.status(index, task).await?;
        let status = payload.get("status").and_then(Value::as_str);
        match status.map_or(TaskState::Unknown, S::state) {
            TaskState::Done => return Ok(()),
            TaskState::Failed => {
                return Err(Error::Internal(format!(
                    "{provider} indexing task did not succeed"
                )));
            }
            TaskState::Unknown => {
                return Err(Error::Validation(format!(
                    "{provider} returned an unknown task state"
                )));
            }
            TaskState::Pending => {
                if !poll.pause().await {
                    return Err(Error::Internal(format!(
                        "{provider} indexing task exceeded the bounded wait"
                    )));
                }
            }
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
enum Plan {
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
    fn plan(&self) -> Plan {
        match self {
            Self::Wait => Plan::Inline,
            Self::Background(watchers) => match Arc::clone(watchers).try_acquire_owned() {
                Ok(permit) => Plan::Background(permit),
                Err(_) => Plan::Inline,
            },
        }
    }

    /// Waits for the task of an `accepted` write, or leaves it to a background watcher.
    pub async fn finish<S: TaskSource>(
        &self,
        source: &S,
        index: &str,
        accepted: &Value,
    ) -> Result<(), Error> {
        let task = task_id::<S>(accepted)?;
        match self.plan() {
            Plan::Inline => follow(source, index, task).await,
            Plan::Background(permit) => {
                let source = source.clone();
                let index = index.to_string();
                tokio::spawn(async move {
                    let result = follow(&source, &index, task).await;
                    report(S::PROVIDER, &index, task, result);
                    drop(permit);
                });
                Ok(())
            }
        }
    }

    pub fn waits(&self) -> bool {
        matches!(self, Self::Wait)
    }
}

/// Logs the outcome of a task watched in the background.
fn report(provider: &'static str, index: &str, task: u64, result: Result<(), Error>) {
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
