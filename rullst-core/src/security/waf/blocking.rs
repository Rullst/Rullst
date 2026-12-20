//! Screening a large body away from the async worker threads, so that one
//! request's scan does not delay the other requests of a worker.

use super::{Rule, Ruleset, screen_body_bytes};
use axum::{body::Bytes, http::HeaderMap};
use std::sync::OnceLock;
use tokio::sync::Semaphore;

/// The largest body screened on the worker thread that read it; a larger
/// one is screened on Tokio's blocking pool.
const INLINE_SCREEN_BYTES: usize = 64 * 1024;

/// How many large bodies the process screens at once.
static SCREENING_PERMITS: OnceLock<Semaphore> = OnceLock::new();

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
        off_worker(move || screen_body_bytes(&headers, &bytes, rules, &exempt)).await
    } else {
        screen_body_bytes(headers, bytes, rules, &exempt)
    }
}

/// Whether a body of `length` bytes is screened on the blocking pool.
fn screens_off_worker(length: usize) -> bool {
    length > INLINE_SCREEN_BYTES
}

/// One permit per available CPU (at least two): each screening on the
/// blocking pool holds one until it finishes, so large bodies wait for a
/// permit instead of filling the pool that Argon2 hashing and file access
/// share, and at most that many body copies exist at once.
fn screening_permits() -> &'static Semaphore {
    SCREENING_PERMITS.get_or_init(|| {
        let cpus = std::thread::available_parallelism().map_or(2, std::num::NonZeroUsize::get);
        Semaphore::new(cpus.clamp(2, 1024))
    })
}

/// Runs `screen` on Tokio's blocking pool once a screening permit is free,
/// or in place without a Tokio runtime. The permit is released when
/// `screen` returns, even if the request was dropped meanwhile.
async fn off_worker(screen: impl FnOnce() -> Option<Rule> + Send + 'static) -> Option<Rule> {
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return screen();
    };
    let Ok(permit) = screening_permits().acquire().await else {
        return Some(Rule::BodyInspectionFailed);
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
        let elsewhere =
            off_worker(move || (std::thread::current().id() != caller).then_some(Rule::Body)).await;
        assert_eq!(elsewhere, Some(Rule::Body));
    }

    #[tokio::test]
    async fn large_bodies_wait_for_a_screening_permit() {
        let permits = screening_permits();
        let all = std::thread::available_parallelism()
            .map_or(2, std::num::NonZeroUsize::get)
            .clamp(2, 1024);
        let held = permits
            .acquire_many(u32::try_from(all).unwrap())
            .await
            .unwrap();
        let screened = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let flag = std::sync::Arc::clone(&screened);
        let waiting = tokio::spawn(off_worker(move || {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
            None
        }));
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        assert!(!screened.load(std::sync::atomic::Ordering::SeqCst));
        drop(held);
        assert_eq!(waiting.await.unwrap(), None);
        assert!(screened.load(std::sync::atomic::Ordering::SeqCst));
    }
}
