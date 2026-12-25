//! Screening a large body away from the async worker threads, so that one
//! request's scan does not delay the other requests of a worker.

use super::{Rule, Ruleset, screen_body_bytes};
use axum::{body::Bytes, http::HeaderMap};
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use tokio::sync::{OwnedSemaphorePermit, Semaphore, TryAcquireError};

/// The largest body, or screened part of a request head ([`super::head`]),
/// screened on the worker thread that read it; a larger one is screened on
/// Tokio's blocking pool.
const INLINE_SCREEN_BYTES: usize = 64 * 1024;

/// How long a large body may wait for a screening permit: one that has
/// waited this long when a permit reaches it is refused with `503`
/// ([`Rule::BodyScreeningBusy`]) instead of being screened.
///
/// The slowest crafted 1 MiB bodies found, measured through the middleware on
/// one laptop under the 13.1 rules: about 250 ms as text (a prefix that needs
/// every pass of the detector, calls that take nearly the whole `budget`, then
/// `&&` and a quote by turns), and about 460 ms as JSON that does not parse,
/// which is read as a whole and string by string (`scan_cost_tests`). At that
/// rate a permit screens some 11 to 20 of them in five seconds: a wait that
/// long means the screening slots are saturated, not that a burst of
/// legitimate uploads is queued. Each waiting request holds its body (at most
/// 1 MiB) in memory; the bound keeps that memory from growing while a client
/// keeps sending bodies faster than they can be screened.
pub(super) const SCREENING_WAIT: Duration = Duration::from_secs(5);

/// How many large bodies the process screens at once.
static SCREENING_PERMITS: OnceLock<Arc<Semaphore>> = OnceLock::new();

/// The rule a complete inspected body breaks, as [`screen_body_bytes`]
/// decides it with the route's `exempt` fields. A body over 64 KiB is
/// screened on Tokio's blocking pool when this task runs on a Tokio runtime,
/// and in place otherwise.
pub(super) async fn screen_body(
    headers: &HeaderMap,
    bytes: &Bytes,
    rules: Ruleset,
    exempt: Vec<String>,
) -> Option<Rule> {
    if screens_off_worker(bytes.len()) {
        let (headers, bytes) = (headers.clone(), bytes.clone());
        off_worker(screening_permits(), SCREENING_WAIT, move || {
            screen_body_bytes(&headers, &bytes, rules, &exempt)
        })
        .await
    } else {
        screen_body_bytes(headers, bytes, rules, &exempt)
    }
}

/// Whether a body, or the screened part of a head, of `length` bytes is
/// screened on the blocking pool.
pub(super) fn screens_off_worker(length: usize) -> bool {
    length > INLINE_SCREEN_BYTES
}

/// One permit per available CPU (at least two): each screening on the
/// blocking pool holds one until it finishes, so large bodies wait for a
/// permit instead of filling the pool that Argon2 hashing and file access
/// share, and at most that many body copies exist at once.
pub(super) fn screening_permits() -> &'static Arc<Semaphore> {
    SCREENING_PERMITS.get_or_init(|| Arc::new(Semaphore::new(permit_count())))
}

/// The number of screening permits: one per available CPU, at least two.
pub(super) fn permit_count() -> usize {
    std::thread::available_parallelism()
        .map_or(2, std::num::NonZeroUsize::get)
        .clamp(2, 1024)
}

/// Runs `screen` on Tokio's blocking pool once one of `permits` is free, or
/// in place without a Tokio runtime. A request that had to wait, and has
/// waited `wait` or longer when a permit reaches it, is refused with
/// [`Rule::BodyScreeningBusy`] and `screen` does not run.
///
/// A request dropped while it waits leaves the semaphore's queue with
/// nothing taken. Once the permit is taken it moves into the blocking task
/// and is released when `screen` returns, even if the request was dropped
/// meanwhile, so the permits count the screenings that run.
pub(super) async fn off_worker(
    permits: &Arc<Semaphore>,
    wait: Duration,
    screen: impl FnOnce() -> Option<Rule> + Send + 'static,
) -> Option<Rule> {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return screen();
    };
    let permit = match acquire(permits, wait).await {
        Ok(permit) => permit,
        Err(rule) => return Some(rule),
    };
    verdict(
        runtime
            .spawn_blocking(move || {
                let verdict = screen();
                drop(permit);
                verdict
            })
            .await,
    )
}

/// A permit of `permits`, for a request that may wait `wait` for one.
///
/// A permit free now is taken at once; the semaphore is fair, so a request
/// never takes one ahead of those already waiting. Otherwise the request
/// waits in arrival order, and a permit that reaches it after `wait` is
/// handed straight back (to the next request in line). The deadline is
/// checked when a permit arrives rather than by a timer: no timer is
/// registered per waiting request, and no Tokio timer is needed, so this
/// cannot fail on a runtime built without one. Its cost is precision: a
/// request whose `wait` has passed is refused when the next permit is
/// released, that is when the first of the screenings running at its
/// deadline ends (each is bounded by the 1 MiB body it screens), and the
/// expired requests ahead of it are refused in turn without being screened.
///
/// A permit belongs to the first waiting request until its future is polled.
/// The server polls every request it holds. An application that calls its own
/// router with many large requests and stops polling them, for example in a
/// route, can keep every permit; `wait` does not help then, because no permit
/// arrives, and all clients wait until the application goes on.
async fn acquire(permits: &Arc<Semaphore>, wait: Duration) -> Result<OwnedSemaphorePermit, Rule> {
    match Arc::clone(permits).try_acquire_owned() {
        Ok(permit) => return Ok(permit),
        Err(TryAcquireError::Closed) => return Err(Rule::BodyInspectionFailed),
        Err(TryAcquireError::NoPermits) => {}
    }
    let queued = tokio::time::Instant::now();
    let Ok(permit) = Arc::clone(permits).acquire_owned().await else {
        return Err(Rule::BodyInspectionFailed);
    };
    if queued.elapsed() >= wait {
        // Dropping the permit hands it to the next request in line.
        drop(permit);
        return Err(Rule::BodyScreeningBusy);
    }
    Ok(permit)
}

/// The verdict of a screening task. A task that did not finish (it
/// panicked, or the runtime is shutting down) refuses the body.
fn verdict(joined: Result<Option<Rule>, tokio::task::JoinError>) -> Option<Rule> {
    joined.unwrap_or(Some(Rule::BodyInspectionFailed))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use axum::http::{HeaderValue, header};

    fn headers(content_type: &'static str) -> HeaderMap {
        let mut headers = HeaderMap::new();
        headers.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
        headers
    }

    /// `text` at the end of a body of `length` bytes.
    fn body_ending_with(text: &str, length: usize) -> Bytes {
        let mut body = "a ".repeat(length / 2);
        body.truncate(length - text.len());
        body.push_str(text);
        Bytes::from(body)
    }

    #[tokio::test]
    async fn bodies_on_both_sides_of_the_threshold_get_the_same_verdicts() {
        for length in [
            1024,
            INLINE_SCREEN_BYTES,
            INLINE_SCREEN_BYTES + 1,
            1024 * 1024,
        ] {
            for rules in [Ruleset::V13_0, Ruleset::V13_1] {
                for (content_type, refused, passed) in [
                    ("text/plain", "; cat /etc/hosts", "; a cat"),
                    (
                        "application/json",
                        r#"{"q":"1 union select 2"}"#,
                        r#"{"q":"union"}"#,
                    ),
                ] {
                    let headers = headers(content_type);
                    let body = body_ending_with(refused, length);
                    assert_eq!(
                        screen_body(&headers, &body, rules, Vec::new()).await,
                        Some(Rule::Body),
                        "{length} {rules:?} {content_type}"
                    );
                    let body = body_ending_with(passed, length);
                    assert_eq!(screen_body(&headers, &body, rules, Vec::new()).await, None);
                }
            }
        }
        let body = Bytes::from(vec![0xff; INLINE_SCREEN_BYTES + 1]);
        assert_eq!(
            screen_body(&headers("text/plain"), &body, Ruleset::V13_1, Vec::new()).await,
            Some(Rule::BodyNotUtf8)
        );
    }

    #[test]
    fn a_large_body_is_screened_in_place_outside_a_runtime() {
        let body = body_ending_with("; cat /etc/hosts", INLINE_SCREEN_BYTES + 1);
        let headers = headers("text/plain");
        let screening = std::pin::pin!(screen_body(&headers, &body, Ruleset::V13_0, Vec::new()));
        let mut context = std::task::Context::from_waker(std::task::Waker::noop());
        // Without a runtime nothing is awaited: the first poll decides.
        assert_eq!(
            std::future::Future::poll(screening, &mut context),
            std::task::Poll::Ready(Some(Rule::Body))
        );
    }

    #[tokio::test]
    async fn a_screening_task_that_fails_refuses_the_body() {
        let failed = tokio::spawn(async { panic!("screening failed") }).await;
        assert_eq!(verdict(failed), Some(Rule::BodyInspectionFailed));
        assert_eq!(verdict(Ok(None)), None);
        assert_eq!(verdict(Ok(Some(Rule::Body))), Some(Rule::Body));
    }

    #[test]
    fn only_a_body_over_64_kib_leaves_the_worker() {
        assert!(!screens_off_worker(INLINE_SCREEN_BYTES));
        assert!(screens_off_worker(INLINE_SCREEN_BYTES + 1));
        assert!(!screens_off_worker(65_536));
        assert!(screens_off_worker(65_537));
    }

    #[tokio::test]
    async fn a_large_body_is_screened_on_another_thread() {
        let caller = std::thread::current().id();
        let elsewhere = off_worker(&permits(2), SCREENING_WAIT, move || {
            (std::thread::current().id() != caller).then_some(Rule::Body)
        })
        .await;
        assert_eq!(elsewhere, Some(Rule::Body));
    }

    #[test]
    fn the_process_screens_one_body_per_cpu_and_at_least_two() {
        let cpus = std::thread::available_parallelism().map_or(2, std::num::NonZeroUsize::get);
        assert_eq!(permit_count(), cpus.clamp(2, 1024));
        assert!(screening_permits().available_permits() <= permit_count());
        assert_eq!(SCREENING_WAIT, Duration::from_secs(5));
    }

    fn permits(count: usize) -> Arc<Semaphore> {
        Arc::new(Semaphore::new(count))
    }

    /// A screening that records that it ran.
    fn recorded() -> (
        Arc<std::sync::atomic::AtomicBool>,
        impl FnOnce() -> Option<Rule> + Send + 'static,
    ) {
        let ran = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = Arc::clone(&ran);
        (ran, move || {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
            None
        })
    }

    #[tokio::test(start_paused = true)]
    async fn a_body_waits_for_a_permit_until_one_is_free() {
        let permits = permits(2);
        let held = Arc::clone(&permits).acquire_many_owned(2).await.unwrap();
        let (ran, screen) = recorded();
        let waiting = tokio::spawn({
            let permits = Arc::clone(&permits);
            async move { off_worker(&permits, SCREENING_WAIT, screen).await }
        });
        // Just short of the deadline it is still waiting, unscreened.
        tokio::time::sleep(SCREENING_WAIT - Duration::from_millis(1)).await;
        assert!(!waiting.is_finished());
        assert!(!ran.load(std::sync::atomic::Ordering::SeqCst));
        drop(held);
        assert_eq!(waiting.await.unwrap(), None);
        assert!(ran.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(permits.available_permits(), 2);
    }

    /// `off_worker` with `permits` and `wait`, spawned, and whether its
    /// screening ran.
    fn queued(
        permits: &Arc<Semaphore>,
        wait: Duration,
    ) -> (
        tokio::task::JoinHandle<Option<Rule>>,
        Arc<std::sync::atomic::AtomicBool>,
    ) {
        let (ran, screen) = recorded();
        let permits = Arc::clone(permits);
        let task = tokio::spawn(async move { off_worker(&permits, wait, screen).await });
        (task, ran)
    }

    #[tokio::test(start_paused = true)]
    async fn a_body_that_waited_past_the_deadline_is_refused_unscreened() {
        let permits = permits(2);
        let held = Arc::clone(&permits).acquire_many_owned(2).await.unwrap();
        let (waiting, ran) = queued(&permits, SCREENING_WAIT);
        tokio::time::sleep(SCREENING_WAIT).await;
        // Refused when a permit reaches it, not before: no timer runs.
        assert!(!waiting.is_finished());
        drop(held);
        assert_eq!(waiting.await.unwrap(), Some(Rule::BodyScreeningBusy));
        assert!(!ran.load(std::sync::atomic::Ordering::SeqCst));
        // The refused request kept no permit.
        assert_eq!(permits.available_permits(), 2);
        let (ran, screen) = recorded();
        assert_eq!(off_worker(&permits, SCREENING_WAIT, screen).await, None);
        assert!(ran.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[tokio::test(start_paused = true)]
    async fn an_expired_request_hands_its_permit_to_the_next_in_line() {
        let permits = permits(1);
        let held = Arc::clone(&permits).acquire_owned().await.unwrap();
        let (first, first_ran) = queued(&permits, SCREENING_WAIT);
        tokio::time::sleep(Duration::from_secs(3)).await;
        let (second, second_ran) = queued(&permits, SCREENING_WAIT);
        tokio::time::sleep(Duration::from_secs(2)).await;
        // One permit frees: the first request has waited five seconds and
        // is refused, the second, after two, is screened.
        drop(held);
        assert_eq!(first.await.unwrap(), Some(Rule::BodyScreeningBusy));
        assert_eq!(second.await.unwrap(), None);
        assert!(!first_ran.load(std::sync::atomic::Ordering::SeqCst));
        assert!(second_ran.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(permits.available_permits(), 1);
    }

    #[test]
    fn the_wait_needs_no_tokio_timer() {
        // `enable_time` is not called: a timer would panic here.
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(async {
            let permits = permits(2);
            for (wait, expected) in [
                (Duration::ZERO, Some(Rule::BodyScreeningBusy)),
                (SCREENING_WAIT, None),
            ] {
                let held = Arc::clone(&permits).acquire_many_owned(2).await.unwrap();
                let (waiting, ran) = queued(&permits, wait);
                tokio::task::yield_now().await;
                drop(held);
                assert_eq!(waiting.await.unwrap(), expected, "{wait:?}");
                assert_eq!(
                    ran.load(std::sync::atomic::Ordering::SeqCst),
                    expected.is_none()
                );
                assert_eq!(permits.available_permits(), 2);
            }
        });
    }

    #[tokio::test(start_paused = true)]
    async fn a_free_permit_is_taken_without_waiting() {
        let permits = permits(2);
        let _held = Arc::clone(&permits).acquire_owned().await.unwrap();
        let started = tokio::time::Instant::now();
        let (ran, screen) = recorded();
        assert_eq!(off_worker(&permits, Duration::ZERO, screen).await, None);
        assert!(ran.load(std::sync::atomic::Ordering::SeqCst));
        assert_eq!(started.elapsed(), Duration::ZERO);
        assert_eq!(permits.available_permits(), 1);
    }

    #[tokio::test]
    async fn a_closed_semaphore_refuses_the_body_as_not_inspected() {
        let permits = permits(2);
        permits.close();
        let (ran, screen) = recorded();
        assert_eq!(
            off_worker(&permits, SCREENING_WAIT, screen).await,
            Some(Rule::BodyInspectionFailed)
        );
        assert!(!ran.load(std::sync::atomic::Ordering::SeqCst));
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_dropped_while_it_waits_releases_its_place() {
        let permits = permits(2);
        let held = Arc::clone(&permits).acquire_many_owned(2).await.unwrap();
        let (ran, screen) = recorded();
        let waiting = tokio::spawn({
            let permits = Arc::clone(&permits);
            async move { off_worker(&permits, SCREENING_WAIT, screen).await }
        });
        tokio::task::yield_now().await;
        // The client went away (the connection task is dropped).
        waiting.abort();
        assert!(waiting.await.unwrap_err().is_cancelled());
        drop(held);
        assert_eq!(permits.available_permits(), 2);
        assert!(!ran.load(std::sync::atomic::Ordering::SeqCst));
        // Both permits can be taken at once: nothing was handed to the
        // dropped waiter.
        assert!(Arc::clone(&permits).try_acquire_many_owned(2).is_ok());
    }

    #[tokio::test]
    async fn a_request_dropped_during_screening_releases_the_permit_when_it_ends() {
        let permits = permits(2);
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (finish_tx, finish_rx) = std::sync::mpsc::channel::<()>();
        let screening = tokio::spawn({
            let permits = Arc::clone(&permits);
            async move {
                off_worker(&permits, SCREENING_WAIT, move || {
                    started_tx.send(()).unwrap();
                    finish_rx.recv().unwrap();
                    None
                })
                .await
            }
        });
        tokio::task::spawn_blocking(move || started_rx.recv().unwrap())
            .await
            .unwrap();
        screening.abort();
        assert!(screening.await.unwrap_err().is_cancelled());
        // The screening still runs, and still holds its permit.
        assert_eq!(permits.available_permits(), 1);
        finish_tx.send(()).unwrap();
        let all = tokio::time::timeout(
            Duration::from_secs(30),
            Arc::clone(&permits).acquire_many_owned(2),
        )
        .await;
        assert!(all.unwrap().is_ok());
    }
}
