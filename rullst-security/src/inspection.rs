//! Reading large request bodies on Tokio's blocking pool, so that one body
//! does not hold up the other requests of an async worker.

use std::sync::{Arc, LazyLock};
use tokio::sync::Semaphore;

/// The largest body inspected on the async worker, as in the Core WAF. On a
/// 4-CPU runner the prompt filter took 0.7 to 2.7 ms for 64 KiB and up to 42
/// ms for 1 MiB.
pub(crate) const MAX_INLINE_BYTES: usize = 64 * 1024;

/// How many large bodies the process inspects at once, for all layers of this
/// crate together: one per available CPU, so that they do not fill the
/// blocking pool other work shares.
pub(crate) static INSPECTIONS: LazyLock<Arc<Semaphore>> =
    LazyLock::new(|| Arc::new(Semaphore::new(inspection_places())));

pub(crate) fn inspection_places() -> usize {
    let cpus = std::thread::available_parallelism().map_or(2, std::num::NonZeroUsize::get);
    cpus.clamp(2, 1024)
}

/// Whether a body of `length` bytes leaves the calling thread: it is large
/// and there is a Tokio runtime to take it.
pub(crate) fn leaves_worker(length: usize) -> bool {
    length > MAX_INLINE_BYTES && tokio::runtime::Handle::try_current().is_ok()
}

/// Runs `inspect` on the blocking pool once a place is free; the others wait
/// in arrival order. A freed place belongs to the first of them until its
/// future is polled. The server polls every request it holds (an HTTP/1
/// connection its one request, an HTTP/2 stream in a task of its own), so only
/// a program that calls a router itself and does not poll can keep one. `None` when it did not finish (it panicked, or the
/// runtime is shutting down): the caller refuses the body.
pub(crate) async fn on_pool<T: Send + 'static>(
    inspect: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    // The semaphore is never closed; if it were, the body is still read.
    let permit = Arc::clone(&INSPECTIONS).acquire_owned().await.ok();
    tokio::task::spawn_blocking(move || {
        // Released when the inspection ends, even if the request is gone.
        let _permit = permit;
        inspect()
    })
    .await
    .ok()
}
