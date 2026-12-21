//! The request-body read deadline ([`crate::Server::request_body_timeout`]).

use crate::server::{Refusal, refused};
use axum::body::{Body, Bytes};
use axum::extract::{Request, State};
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use http_body::{Frame, SizeHint};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::time::{Instant, Sleep};

/// Wraps `app` so that every request body must arrive within `timeout` of
/// the request reaching it. `Server` installs it outside the security
/// baseline, whose WAF and CSRF check read bodies, and inside the log of
/// refused requests, which writes `refused by body-timeout`.
pub(crate) fn apply_body_deadline(app: axum::Router, timeout: Duration) -> axum::Router {
    app.layer(axum::middleware::from_fn_with_state(timeout, body_deadline))
}

async fn body_deadline(State(timeout): State<Duration>, request: Request, next: Next) -> Response {
    let expired = Arc::new(AtomicBool::new(false));
    let deadline = Instant::now() + timeout;
    let flag = Arc::clone(&expired);
    let request = request.map(|body| {
        Body::new(DeadlineBody {
            inner: body,
            deadline,
            sleep: None,
            expired: flag,
        })
    });
    let response = next.run(request).await;
    if expired.load(Ordering::Acquire) {
        return refused(request_timeout(), Refusal::BODY_TIMEOUT);
    }
    response
}

/// `408` with `Connection: close`: the rest of the body is never read, so
/// the connection cannot carry another request.
fn request_timeout() -> Response {
    let mut response = (
        StatusCode::REQUEST_TIMEOUT,
        "Request body not received in time\n",
    )
        .into_response();
    let headers = response.headers_mut();
    headers.insert(header::CONNECTION, HeaderValue::from_static("close"));
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    response
}

/// The error a body read gets once its deadline has passed.
#[derive(Debug)]
struct BodyTimedOut;

impl std::fmt::Display for BodyTimedOut {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("request body not received in time")
    }
}

impl std::error::Error for BodyTimedOut {}

/// A request body that fails once `deadline` (counted from when the request
/// head arrived) has passed while its reader waits for the next part. A
/// part already received is still returned, but the deadline covers the
/// whole body: a body still arriving steadily is cut too, and so is one
/// whose reader starts reading late (a handler that works longer than the
/// deadline before reading a large upload gets `408` however fast the
/// client sends).
struct DeadlineBody {
    inner: Body,
    deadline: Instant,
    /// Created at the first wait, so a body read without waiting never
    /// registers a timer.
    sleep: Option<Pin<Box<Sleep>>>,
    expired: Arc<AtomicBool>,
}

impl http_body::Body for DeadlineBody {
    type Data = Bytes;
    type Error = axum::Error;

    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Self::Data>, Self::Error>>> {
        let this = &mut *self;
        if let Poll::Ready(frame) = Pin::new(&mut this.inner).poll_frame(cx) {
            return Poll::Ready(frame);
        }
        let deadline = this.deadline;
        let sleep = this
            .sleep
            .get_or_insert_with(|| Box::pin(tokio::time::sleep_until(deadline)));
        match sleep.as_mut().poll(cx) {
            Poll::Ready(()) => {
                this.expired.store(true, Ordering::Release);
                Poll::Ready(Some(Err(axum::Error::new(BodyTimedOut))))
            }
            Poll::Pending => Poll::Pending,
        }
    }

    fn is_end_stream(&self) -> bool {
        self.inner.is_end_stream()
    }

    fn size_hint(&self) -> SizeHint {
        self.inner.size_hint()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use http_body::Body as _;

    fn wrapped(body: Body) -> DeadlineBody {
        DeadlineBody {
            inner: body,
            deadline: Instant::now() + Duration::from_secs(60),
            sleep: None,
            expired: Arc::new(AtomicBool::new(false)),
        }
    }

    #[test]
    fn the_wrapper_reports_the_inner_end_and_size() {
        let full = wrapped(Body::from("abc"));
        assert!(!full.is_end_stream());
        assert_eq!(full.size_hint().exact(), Some(3));
        let empty = wrapped(Body::empty());
        assert!(empty.is_end_stream());
        assert_eq!(empty.size_hint().exact(), Some(0));
    }

    #[test]
    fn the_refusal_closes_the_connection_and_is_not_cached() {
        let response = request_timeout();
        assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
        assert_eq!(response.headers()[header::CONNECTION], "close");
        assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
        assert_eq!(
            response.headers()[header::X_CONTENT_TYPE_OPTIONS],
            "nosniff"
        );
        assert_eq!(
            BodyTimedOut.to_string(),
            "request body not received in time"
        );
    }
}
