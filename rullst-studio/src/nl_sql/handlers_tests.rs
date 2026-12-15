#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use tower::ServiceExt;

/// Posts a form body of exactly `bytes` bytes to the unprotected router,
/// whose handlers answer 403 once the body has been read.
async fn post_of(path: &str, field: &str, bytes: usize) -> StatusCode {
    let body = format!("{field}={}", "a".repeat(bytes - field.len() - 1));
    assert_eq!(body.len(), bytes);
    router(
        #[cfg(feature = "ai")]
        None,
    )
    .unwrap()
    .oneshot(
        Request::post(path)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap(),
    )
    .await
    .unwrap()
    .status()
}

#[tokio::test]
async fn form_bodies_are_read_up_to_sixteen_kibibytes() {
    for (path, field) in [("/draft", "sql"), ("/execute", "sql")] {
        assert_ne!(
            post_of(path, field, 16_384).await,
            StatusCode::PAYLOAD_TOO_LARGE,
            "{path}"
        );
        assert_eq!(
            post_of(path, field, 16_385).await,
            StatusCode::PAYLOAD_TOO_LARGE,
            "{path}"
        );
    }
}
