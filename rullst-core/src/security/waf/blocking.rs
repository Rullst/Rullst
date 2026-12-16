//! Screening a large body away from the async worker threads, so that one
//! request's scan does not delay the other requests of a worker.

use super::{Rule, Ruleset, screen_body_bytes};
use axum::{body::Bytes, http::HeaderMap};

/// The largest body screened on the worker thread that read it; a larger
/// one is screened on Tokio's blocking pool.
const INLINE_SCREEN_BYTES: usize = 64 * 1024;

/// The rule a complete inspected body breaks, as [`screen_body_bytes`]
/// decides it. A body over 64 KiB is screened on Tokio's blocking pool when
/// this task runs on a Tokio runtime, and in place otherwise.
pub(super) async fn screen_body(
    headers: &HeaderMap,
    bytes: &Bytes,
    rules: Ruleset,
) -> Option<Rule> {
    let runtime = tokio::runtime::Handle::try_current()
        .ok()
        .filter(|_| screens_off_worker(bytes.len()));
    let Some(runtime) = runtime else {
        return screen_body_bytes(headers, bytes, rules);
    };
    let (headers, bytes) = (headers.clone(), bytes.clone());
    verdict(
        runtime
            .spawn_blocking(move || screen_body_bytes(&headers, &bytes, rules))
            .await,
    )
}

/// Whether a body of `length` bytes is screened on the blocking pool. It
/// chooses where the body is screened, never the verdict.
#[cfg_attr(mutants, mutants::skip)]
fn screens_off_worker(length: usize) -> bool {
    length > INLINE_SCREEN_BYTES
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
                        screen_body(&headers, &body, rules).await,
                        Some(Rule::Body),
                        "{length} {rules:?} {content_type}"
                    );
                    let body = body_ending_with(passed, length);
                    assert_eq!(screen_body(&headers, &body, rules).await, None);
                }
            }
        }
        let body = Bytes::from(vec![0xff; INLINE_SCREEN_BYTES + 1]);
        assert_eq!(
            screen_body(&headers("text/plain"), &body, Ruleset::V13_1).await,
            Some(Rule::BodyNotUtf8)
        );
    }

    #[test]
    fn a_large_body_is_screened_in_place_outside_a_runtime() {
        let body = body_ending_with("; cat /etc/hosts", INLINE_SCREEN_BYTES + 1);
        let headers = headers("text/plain");
        let screening = std::pin::pin!(screen_body(&headers, &body, Ruleset::V13_0));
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
}
