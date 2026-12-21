#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
//! Where `Server::shield` admits: under `[app] behavior = "13.1"` inside the
//! security baseline, before the WAF screens a request and CSRF reads its
//! body, and before the rate limiter; under `"13.0"` after the baseline and
//! lifecycle admission, as 13.0.0 did.

use super::*;
use crate::Router;
use crate::config::BehaviorVersion;
use crate::resilience::{RateLimitConfig, RateLimiter, TrafficShield, TrafficShieldConfig};
use axum::body::{Body, Bytes};
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode, header};
use axum::response::Response;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tower::ServiceExt;

fn application() -> Router {
    Router::new()
        .route("/", axum::routing::get(|| async { "home" }))
        .route("/health", axum::routing::get(|| async { "live" }))
        .route(
            "/items",
            axum::routing::post(|body: Bytes| async move { body }),
        )
        .route(
            "/panic",
            axum::routing::get(|| async {
                panic!("handler failed");
                #[allow(unreachable_code)]
                ""
            }),
        )
        .route(
            "/forever",
            axum::routing::get(std::future::pending::<&'static str>),
        )
}

/// A shield that sheds every request when `shed`, and otherwise admits
/// them without pausing (no lag or database limit is reached in a test).
fn shield(shed: bool) -> TrafficShield {
    TrafficShield::new(
        TrafficShieldConfig::new()
            .with_db_probe(false)
            .with_max_event_loop_lag(Duration::from_secs(3600))
            .with_max_active_requests(if shed { 0 } else { 1000 }),
    )
}

fn shielded(server: Server, behavior: BehaviorVersion) -> axum::Router {
    server
        .into_static_app_with_behavior(SecurityConfig::default(), Environment::Production, behavior)
        .unwrap()
}

async fn send(app: &axum::Router, mut request: Request<Body>) -> Response {
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.9:4000".parse::<SocketAddr>().unwrap(),
    ));
    app.clone().oneshot(request).await.unwrap()
}

/// A text body that records whether anything read it.
fn watched(text: &'static str) -> (Body, Arc<AtomicBool>) {
    let read = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&read);
    let stream = futures_util::stream::once(async move {
        flag.store(true, Ordering::SeqCst);
        Ok::<_, std::io::Error>(Bytes::from_static(text.as_bytes()))
    });
    (Body::from_stream(stream), read)
}

fn post(body: Body) -> Request<Body> {
    Request::post("/items")
        .header(header::CONTENT_TYPE, "text/plain")
        .body(body)
        .unwrap()
}

#[tokio::test]
async fn under_13_1_a_shed_request_has_no_body_read_and_13_0_is_unchanged() {
    for (behavior, read_first) in [
        (BehaviorVersion::V13_0, true),
        (BehaviorVersion::V13_1, false),
    ] {
        let shield = shield(true);
        let app = shielded(Server::new(application()).shield(shield.clone()), behavior);
        let (body, read) = watched("plain words");
        let response = send(&app, post(body)).await;
        // 13.0 screens the body, then CSRF refuses the write without its
        // token before the shield would shed it.
        let expected = if read_first {
            StatusCode::FORBIDDEN
        } else {
            StatusCode::SERVICE_UNAVAILABLE
        };
        assert_eq!(response.status(), expected, "{behavior:?}");
        assert_eq!(read.load(Ordering::SeqCst), read_first, "{behavior:?}");
        // The secure headers are around the refusal in both orders.
        assert_eq!(
            response
                .headers()
                .get(header::X_CONTENT_TYPE_OPTIONS)
                .unwrap(),
            "nosniff"
        );
        // A head with a WAF signature: 13.0 screens it before shedding.
        let refused = send(
            &app,
            Request::get("/?q=1%20union%20select%202")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .status();
        assert_eq!(refused, expected, "{behavior:?}");
        // Exact health probes bypass the shield in both orders.
        let probe = send(&app, Request::get("/health").body(Body::empty()).unwrap()).await;
        assert_eq!(probe.status(), StatusCode::OK, "{behavior:?}");
        let probe = send(&app, Request::head("/ready").body(Body::empty()).unwrap()).await;
        assert_ne!(probe.status(), StatusCode::SERVICE_UNAVAILABLE);
        // Only the exact probe paths.
        let other = send(
            &app,
            Request::get("/health/details").body(Body::empty()).unwrap(),
        )
        .await;
        assert_eq!(other.status(), StatusCode::SERVICE_UNAVAILABLE);
        shield.shutdown();
    }
}

#[tokio::test]
async fn under_13_1_the_shield_admits_before_the_limiter_and_counts_until_the_end() {
    // A shedding shield answers before the limiter takes a token.
    let shield_on = shield(true);
    let app = shielded(
        Server::new(application())
            .shield(shield_on.clone())
            .rate_limit(RateLimiter::new(RateLimitConfig::per_hour(1.0))),
        BehaviorVersion::V13_1,
    );
    for _ in 0..3 {
        let response = send(&app, Request::get("/").body(Body::empty()).unwrap()).await;
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    }
    shield_on.shutdown();

    // An admitted request the limiter refuses is no longer counted.
    let shield = shield(false);
    let app = shielded(
        Server::new(application())
            .shield(shield.clone())
            .rate_limit(RateLimiter::new(RateLimitConfig::per_hour(1.0))),
        BehaviorVersion::V13_1,
    );
    let get = |uri: &'static str| send(&app, Request::get(uri).body(Body::empty()).unwrap());
    assert_eq!(get("/").await.status(), StatusCode::OK);
    assert_eq!(shield.active_requests(), 0);
    assert_eq!(get("/").await.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(shield.active_requests(), 0);
    shield.shutdown();
}

#[tokio::test]
async fn under_13_1_the_shield_count_is_released_on_every_exit() {
    let shield = shield(false);
    let app = shielded(
        Server::new(application())
            .shield(shield.clone())
            .request_body_timeout(Duration::from_millis(100)),
        BehaviorVersion::V13_1,
    );
    let spawn = |request: Request<Body>| {
        let app = app.clone();
        tokio::spawn(async move { send(&app, request).await })
    };

    // A handler that panics.
    let panicked = spawn(Request::get("/panic").body(Body::empty()).unwrap()).await;
    assert!(panicked.unwrap_err().is_panic());
    assert_eq!(shield.active_requests(), 0);

    // A client that goes away while its request is being handled.
    let waiting = spawn(Request::get("/forever").body(Body::empty()).unwrap());
    let counted = async {
        while shield.active_requests() == 0 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(5), counted)
        .await
        .unwrap();
    assert_eq!(shield.active_requests(), 1);
    waiting.abort();
    assert!(waiting.await.unwrap_err().is_cancelled());
    assert_eq!(shield.active_requests(), 0);

    // A body that stops arriving: the WAF's read fails at the deadline.
    let stalled =
        Body::from_stream(futures_util::stream::pending::<Result<Bytes, std::io::Error>>());
    let response = spawn(post(stalled)).await.unwrap();
    assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
    assert_eq!(shield.active_requests(), 0);
    shield.shutdown();
}

/// What a client that sent half of its body saw within its patience.
#[derive(Debug, PartialEq, Eq)]
enum Seen {
    /// The status line of a response.
    Answer(String),
    /// The connection was closed or reset: the server answered without
    /// reading the rest of the body, and on Windows the reset can discard
    /// the response before the client reads it.
    Closed,
    /// Nothing.
    Nothing,
}

/// Sends the head of a 1 MiB `text/plain` `POST` and half its body to
/// `app` over a loopback connection, and returns what arrives within
/// `patience`.
async fn half_a_body(app: axum::Router, patience: Duration) -> Seen {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move {
        axum::serve(
            listener,
            app.into_make_service_with_connect_info::<SocketAddr>(),
        )
        .await
    });
    let (mut reader, mut writer) = tokio::net::TcpStream::connect(address)
        .await
        .unwrap()
        .into_split();
    let length = 1024 * 1024;
    let head = format!(
        "POST /items HTTP/1.1\r\nHost: localhost\r\nContent-Type: text/plain\r\nContent-Length: {length}\r\n\r\n"
    );
    // Written beside the read: a server that answers early may close the
    // connection before it takes all of this.
    let sender = tokio::spawn(async move {
        let _ = writer.write_all(head.as_bytes()).await;
        let _ = writer.write_all(&vec![b'a'; length / 2]).await;
        writer
    });
    let mut answer = vec![0; 64];
    let read = tokio::time::timeout(patience, reader.read(&mut answer)).await;
    server.abort();
    sender.abort();
    match read {
        Err(_) => Seen::Nothing,
        Ok(Ok(0) | Err(_)) => Seen::Closed,
        Ok(Ok(read)) => String::from_utf8_lossy(&answer[..read])
            .lines()
            .next()
            .map_or(Seen::Closed, |line| Seen::Answer(line.to_owned())),
    }
}

#[tokio::test]
async fn under_13_1_a_shed_request_is_answered_before_its_body_arrives() {
    let shield = shield(true);
    let app = shielded(
        Server::new(application()).shield(shield.clone()),
        BehaviorVersion::V13_1,
    );
    let started = std::time::Instant::now();
    let seen = half_a_body(app, Duration::from_secs(5)).await;
    // The status itself is checked without a socket in the first test.
    assert!(
        matches!(&seen, Seen::Closed)
            || seen == Seen::Answer("HTTP/1.1 503 Service Unavailable".to_owned()),
        "{seen:?} after {:?}",
        started.elapsed()
    );
    shield.shutdown();

    // 13.0 reads the whole body (the WAF screens it) before the shield: no
    // answer while half of it is missing.
    let shield = self::shield(true);
    let app = shielded(
        Server::new(application()).shield(shield.clone()),
        BehaviorVersion::V13_0,
    );
    assert_eq!(
        half_a_body(app, Duration::from_millis(500)).await,
        Seen::Nothing
    );
    shield.shutdown();
}
