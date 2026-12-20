#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Which health probes `Server::rate_limit` lets through without a token:
//! only bare ones. A probe with a body or a large head would otherwise be
//! read and screened by the WAF with no budget at all, in either order.

use super::*;
use crate::Router;
use crate::config::BehaviorVersion;
use crate::resilience::{RateLimitConfig, RateLimiter};
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tower::ServiceExt;

fn application() -> Router {
    Router::new()
        .route("/", axum::routing::get(|| async { "home" }))
        .route("/health", axum::routing::get(|| async { "live" }))
}

fn limited(behavior: BehaviorVersion) -> axum::Router {
    Server::new(application())
        .rate_limit(RateLimiter::new(RateLimitConfig::per_hour(1.0)))
        .into_static_app_with_behavior(SecurityConfig::default(), Environment::Production, behavior)
        .unwrap()
}

async fn status(app: &axum::Router, mut request: Request<Body>) -> StatusCode {
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.9:4000".parse::<SocketAddr>().unwrap(),
    ));
    app.clone().oneshot(request).await.unwrap().status()
}

fn get(uri: &str) -> Request<Body> {
    Request::get(uri).body(Body::empty()).unwrap()
}

/// A body that records whether anything polled it.
fn watched(text: &'static str) -> (Body, Arc<AtomicBool>) {
    let read = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&read);
    let stream = futures_util::stream::once(async move {
        flag.store(true, Ordering::SeqCst);
        Ok::<_, std::convert::Infallible>(axum::body::Bytes::from_static(text.as_bytes()))
    });
    (Body::from_stream(stream), read)
}

#[tokio::test]
async fn a_probe_with_a_body_takes_a_token_in_both_orders() {
    for (behavior, screened) in [
        (BehaviorVersion::V13_0, true),
        (BehaviorVersion::V13_1, false),
    ] {
        let app = limited(behavior);
        assert_eq!(status(&app, get("/")).await, StatusCode::OK);
        // A bare probe still passes the exhausted bucket.
        assert_eq!(status(&app, get("/health")).await, StatusCode::OK);
        let (body, read) = watched("plain words");
        let probe = Request::get("/health")
            .header(header::CONTENT_TYPE, "text/plain")
            .body(body)
            .unwrap();
        assert_eq!(
            status(&app, probe).await,
            StatusCode::TOO_MANY_REQUESTS,
            "{behavior:?}"
        );
        // 13.0 screens it before the limiter; 13.1 never reads it.
        assert_eq!(read.load(Ordering::SeqCst), screened, "{behavior:?}");
    }
}

#[tokio::test]
async fn a_probe_with_a_large_head_takes_a_token() {
    for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
        let app = limited(behavior);
        assert_eq!(status(&app, get("/")).await, StatusCode::OK);
        assert_eq!(status(&app, get("/health?full=1")).await, StatusCode::OK);
        let long = format!("/health?q={}", "a".repeat(8 * 1024));
        assert_eq!(
            status(&app, get(&long)).await,
            StatusCode::TOO_MANY_REQUESTS,
            "{behavior:?}"
        );
        let cookies = Request::get("/health")
            .header(header::COOKIE, format!("pad={}", "b".repeat(8 * 1024)))
            .body(Body::empty())
            .unwrap();
        assert_eq!(
            status(&app, cookies).await,
            StatusCode::TOO_MANY_REQUESTS,
            "{behavior:?}"
        );
    }
}

/// The status line of `request` sent over a new connection to `address`.
async fn exchange(address: SocketAddr, request: &str) -> String {
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    // The server closes the connection (`Connection: close`). A refusal sent
    // before the body was read may end in a reset instead: keep what came.
    let mut response = Vec::new();
    let mut chunk = [0_u8; 1024];
    while let Ok(read) = stream.read(&mut chunk).await {
        if read == 0 {
            break;
        }
        response.extend_from_slice(&chunk[..read]);
    }
    let response = String::from_utf8_lossy(&response);
    response.lines().next().unwrap_or_default().to_owned()
}

#[tokio::test]
async fn over_http_1_1_only_a_probe_without_a_body_is_exempt() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = limited(BehaviorVersion::V13_1);
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
    });
    let request = |line: &str, headers: &str, body: &str| {
        format!("{line} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n{headers}\r\n{body}")
    };
    assert_eq!(
        exchange(address, &request("GET /", "", "")).await,
        "HTTP/1.1 200 OK"
    );
    assert_eq!(
        exchange(address, &request("GET /", "", "")).await,
        "HTTP/1.1 429 Too Many Requests"
    );
    // No body, or `Content-Length: 0`: exempt.
    for headers in ["", "Content-Length: 0\r\n"] {
        assert_eq!(
            exchange(address, &request("GET /health", headers, "")).await,
            "HTTP/1.1 200 OK",
            "{headers:?}"
        );
    }
    // A declared body, even an empty chunked one, takes a token.
    for (headers, body) in [
        ("Content-Type: text/plain\r\nContent-Length: 5\r\n", "hello"),
        (
            "Content-Type: text/plain\r\nTransfer-Encoding: chunked\r\n",
            "0\r\n\r\n",
        ),
    ] {
        let sent = request("GET /health", headers, body);
        assert_eq!(
            exchange(address, &sent).await,
            "HTTP/1.1 429 Too Many Requests",
            "{headers:?}"
        );
    }
    server.abort();
}
