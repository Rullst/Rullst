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

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Mutex, MutexGuard, PoisonError};
use tokio::sync::oneshot;

/// The lightest work goes first, except that one take in this many is the
/// oldest: work with `n` older ones before it is taken after at most
/// `4 * (n + 1)` takes, however much lighter work keeps arriving.
const OLDEST_EVERY: u64 = 4;

type Work = Box<dyn FnOnce() + Send>;

/// Work that waits for a thread, at most `places` threads at a time.
pub struct WorkQueue {
    thread_name: &'static str,
    places: usize,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    /// In arrival order, so sorted by `id`.
    waiting: VecDeque<Waiting>,
    arrived: u64,
    taken: u64,
    /// Threads that run work; while work waits there is at least one.
    threads: usize,
}

struct Waiting {
    id: u64,
    weight: usize,
    work: Work,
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

    /// Runs `work` on one of the queue's threads. Lighter work goes first,
    /// within a bound; work of the same `weight` runs in arrival order.
    ///
    /// `work` receives a function that tells whether the caller still waits.
    /// A caller dropped before its work starts takes it out of the queue; work
    /// that has started runs to its end and keeps its place until then.
    ///
    /// `None` when the work did not finish, because it panicked. When no
    /// thread can be started and none runs, the work that waits runs on the
    /// calling thread.
    pub async fn run<T: Send + 'static>(
        &'static self,
        weight: usize,
        work: impl FnOnce(&dyn Fn() -> bool) -> T + Send + 'static,
    ) -> Option<T> {
        let (reply, result) = oneshot::channel();
        let id = self.submit(
            weight,
            Box::new(move || {
                let done = work(&|| !reply.is_closed());
                // An error only says that the caller is gone.
                let _ = reply.send(done);
            }),
        );
        let _caller = Caller { queue: self, id };
        result.await.ok()
    }

    fn submit(&'static self, weight: usize, work: Work) -> u64 {
        let mut state = self.lock();
        let id = state.arrived;
        state.arrived += 1;
        state.waiting.push_back(Waiting { id, weight, work });
        if state.threads == self.places {
            return id;
        }
        state.threads += 1;
        drop(state);
        let thread = std::thread::Builder::new().name(self.thread_name.to_string());
        if thread.spawn(|| self.work_off()).is_err() {
            self.without_a_thread();
        }
        id
    }

    /// Gives back the place of a thread that could not be started. The other
    /// threads take the work that waits; without one, this thread does.
    fn without_a_thread(&self) {
        let mut state = self.lock();
        if state.threads > 1 {
            state.threads -= 1;
            return;
        }
        drop(state);
        self.work_off();
    }

    /// Runs the work that waits, until none does.
    fn work_off(&self) {
        while let Some(work) = self.take() {
            // The caller of work that panics loses its reply.
            let _ = catch_unwind(AssertUnwindSafe(work));
        }
    }

    /// The next work, or `None` and one thread less.
    fn take(&self) -> Option<Work> {
        let mut state = self.lock();
        let next = if state.taken.is_multiple_of(OLDEST_EVERY) {
            Some(0)
        } else {
            // The first of the lightest, which is the oldest of them.
            let weights = state.waiting.iter().map(|waiting| waiting.weight);
            weights
                .enumerate()
                .min_by_key(|(_, weight)| *weight)
                .map(|(at, _)| at)
        };
        let Some(next) = next.and_then(|at| state.waiting.remove(at)) else {
            state.threads -= 1;
            return None;
        };
        state.taken += 1;
        Some(next.work)
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // No work runs under the lock, so a panic cannot leave it half changed.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Takes the work of a caller that is dropped out of the queue.
struct Caller {
    queue: &'static WorkQueue,
    id: u64,
}

impl Drop for Caller {
    fn drop(&mut self) {
        let mut state = self.queue.lock();
        let at = state
            .waiting
            .binary_search_by_key(&self.id, |waiting| waiting.id);
        let left = at.ok().and_then(|at| state.waiting.remove(at));
        drop(state);
        // What the work holds is freed outside the lock.
        drop(left);
    }
}

#[cfg(test)]
#[path = "work_queue_tests.rs"]
mod tests;
