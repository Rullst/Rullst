//! CPU-bound work for async callers, on a few threads of its own.
//!
//! A freed permit of a semaphore belongs to the first waiting caller, also
//! while nothing polls that caller's future. A program that holds such calls
//! (`buffer_unordered`, `select!`) while it awaits one more can therefore keep
//! every permit and wait for ever, and so does everyone after it. Here a
//! waiting caller owns nothing but its place in the queue: the threads take
//! the next work themselves.
//!
//! The threads are not those of Tokio's blocking pool: a caller already on
//! that pool, as in `Handle::block_on` from `spawn_blocking`, holds one of its
//! threads while it waits, and a queue shared by several runtimes must not end
//! with one of them. Shared by the Rullst crates; not a stable API.

use std::any::Any;
use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tokio::sync::oneshot;

/// Work is due this long after it arrives for each unit of its weight, at most
/// [`LONGEST_DELAY`], and what is due first goes first. So lighter work passes
/// heavier work that arrived shortly before it, and nothing is passed by work
/// that arrives more than [`LONGEST_DELAY`] after it.
const DELAY_PER_WEIGHT: Duration = Duration::from_micros(150);

/// Reached by a weight of about 64 Ki.
const LONGEST_DELAY: Duration = Duration::from_secs(10);

type Work = Box<dyn FnOnce() + Send>;

/// Work that waits for a thread, at most `places` threads at a time.
pub struct WorkQueue {
    thread_name: &'static str,
    places: usize,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// Sorted by turn.
    waiting: VecDeque<(Turn, Work)>,
    arrived: u64,
    /// Threads that run work; while work waits there is at least one.
    threads: usize,
}

/// When work is due, and its number in arrival order.
type Turn = (Instant, u64);

impl State {
    /// Where the work with this turn waits, or where it would.
    fn position(&self, turn: Turn) -> Result<usize, usize> {
        self.waiting.binary_search_by_key(&turn, |(turn, _)| *turn)
    }
}

fn delay(weight: usize) -> Duration {
    let weight = u32::try_from(weight).unwrap_or(u32::MAX);
    DELAY_PER_WEIGHT.saturating_mul(weight).min(LONGEST_DELAY)
}

impl WorkQueue {
    /// A queue whose threads have this name, `places` (at least one) at most.
    #[must_use]
    pub fn new(thread_name: &'static str, places: usize) -> Self {
        Self {
            thread_name,
            places: places.max(1),
            state: Mutex::default(),
        }
    }

    /// Runs `work` on one of the queue's threads. Lighter work goes before
    /// heavier work that arrived up to ten seconds earlier; work of the same
    /// `weight` runs in arrival order.
    ///
    /// `work` receives a function that tells whether the caller still waits.
    /// A caller dropped before its work starts takes it out of the queue; work
    /// that has started runs to its end and keeps its place until then.
    ///
    /// `None` when the work did not finish, because it panicked. When a thread
    /// cannot be started, the calling thread runs what is next until its own
    /// work was taken and another thread is there for the rest.
    pub async fn run<T: Send + 'static>(
        &'static self,
        weight: usize,
        work: impl FnOnce(&dyn Fn() -> bool) -> T + Send + 'static,
    ) -> Option<T> {
        let (reply, result) = oneshot::channel();
        let turn = self.submit(
            weight,
            Box::new(move || {
                let done = work(&|| !reply.is_closed());
                // An error only says that the caller is gone.
                let _ = reply.send(done);
            }),
        );
        let _caller = Caller { queue: self, turn };
        result.await.ok()
    }

    fn submit(&'static self, weight: usize, work: Work) -> Turn {
        let mut state = self.lock();
        // Read under the lock, so a later number never has an earlier time.
        let turn = (Instant::now() + delay(weight), state.arrived);
        state.arrived += 1;
        let (Ok(at) | Err(at)) = state.position(turn);
        state.waiting.insert(at, (turn, work));
        if state.threads == self.places {
            return turn;
        }
        state.threads += 1;
        drop(state);
        let thread = std::thread::Builder::new().name(self.thread_name.to_string());
        if thread.spawn(|| self.work_off(None)).is_err() {
            // Late is better than not at all.
            self.work_off(Some(turn));
        }
        turn
    }

    /// Runs the work that waits, as long as [`WorkQueue::take`] gives some.
    fn work_off(&self, own: Option<Turn>) {
        while let Some(work) = self.take(own) {
            // The caller of work that panics loses its reply.
            if let Err(payload) = catch_unwind(AssertUnwindSafe(work)) {
                // Never dropped here: that panic would end the thread uncounted.
                std::mem::forget(free(payload));
            }
        }
    }

    /// The next work, or `None` and one thread less: when none waits, and for
    /// a caller that runs work itself (`own` is its turn) as soon as its own
    /// work was taken and another thread is there for the rest.
    fn take(&self, own: Option<Turn>) -> Option<Work> {
        let mut state = self.lock();
        if state.threads > 1 && own.is_some_and(|turn| state.position(turn).is_err()) {
            state.threads -= 1;
            return None;
        }
        let Some((_, work)) = state.waiting.pop_front() else {
            state.threads -= 1;
            return None;
        };
        Some(work)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // No work runs under the lock, so a panic cannot leave it half changed.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Frees what a work panicked with. Its `Drop` could panic too, and so could
/// what that panic carries: what is left after a few rounds is returned.
fn free(mut payload: Box<dyn Any + Send>) -> Option<Box<dyn Any + Send>> {
    for _ in 0..4 {
        payload = catch_unwind(AssertUnwindSafe(move || drop(payload))).err()?;
    }
    Some(payload)
}

/// Takes the work of a caller that is dropped out of the queue.
struct Caller {
    queue: &'static WorkQueue,
    turn: Turn,
}

impl Drop for Caller {
    fn drop(&mut self) {
        let mut state = self.queue.lock();
        let at = state.position(self.turn);
        let left = at.ok().and_then(|at| state.waiting.remove(at));
        drop(state);
        // What the work holds is freed outside the lock.
        drop(left);
    }
}

#[cfg(test)]
#[path = "work_queue_tests.rs"]
mod tests;
