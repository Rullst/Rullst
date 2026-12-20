#![allow(clippy::unwrap_used, clippy::expect_used)]
//! Where `Server::rate_limit` decides: under `[app] behavior = "13.1"` before
//! the WAF screens a request and CSRF reads its body, so a request it refuses
//! has nothing of its body read; under `"13.0"` after them, as 13.0.0 did.

use super::*;
use crate::Router;
use crate::config::BehaviorVersion;
use crate::resilience::{RateLimitConfig, RateLimiter};
use axum::body::{Body, Bytes};
use axum::extract::ConnectInfo;
use axum::http::{HeaderMap, Request, StatusCode, header};
use axum::response::Response;
use http_body::Frame;
use std::convert::Infallible;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use tower::ServiceExt;

const PROXY: &str = "10.0.0.1:443";

/// A request body that records whether anything read it.
struct Watched {
    read: Arc<AtomicBool>,
    data: Option<Bytes>,
}

impl http_body::Body for Watched {
    type Data = Bytes;
    type Error = Infallible;

    fn poll_frame(
        self: Pin<&mut Self>,
        _: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Infallible>>> {
        let this = self.get_mut();
        this.read.store(true, Ordering::SeqCst);
        Poll::Ready(this.data.take().map(|data| Ok(Frame::data(data))))
    }
}

/// `data` as a body, and the flag that says whether it was read.
fn watched(data: impl Into<Bytes>) -> (Body, Arc<AtomicBool>) {
    let read = Arc::new(AtomicBool::new(false));
    let body = Body::new(Watched {
        read: Arc::clone(&read),
        data: Some(data.into()),
    });
    (body, read)
}

fn application() -> Router {
    Router::new()
        .route("/", axum::routing::get(|| async { "home" }))
        .route("/health", axum::routing::get(|| async { "live" }))
        .route(
            "/items",
            axum::routing::post(|body: Bytes| async move { body }),
        )
}

fn limited(
    limit: f64,
    security: SecurityConfig,
    environment: Environment,
    behavior: BehaviorVersion,
) -> axum::Router {
    Server::new(application())
        .rate_limit(RateLimiter::new(RateLimitConfig::per_hour(limit)))
        .into_static_app_with_behavior(security, environment, behavior)
        .unwrap()
}

async fn send(app: &axum::Router, mut request: Request<Body>) -> Response {
    request.extensions_mut().insert(ConnectInfo(
        "203.0.113.9:4000".parse::<SocketAddr>().unwrap(),
    ));
    app.clone().oneshot(request).await.unwrap()
}

async fn text(response: Response) -> String {
    let body = axum::body::to_bytes(response.into_body(), 4096)
        .await
        .unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}

async fn get(app: &axum::Router, uri: &str) -> StatusCode {
    send(app, Request::get(uri).body(Body::empty()).unwrap())
        .await
        .status()
}

/// A write to `/items`. It carries a CSRF cookie and no `X-CSRF-Token`
/// header, so CSRF reads a form body to look for `_token`.
fn post(body: Body, content_type: &str) -> Request<Body> {
    Request::post("/items")
        .header(header::CONTENT_TYPE, content_type)
        .header(header::COOKIE, "rullst_csrf=0123456789abcdefABCDEF")
        .body(body)
        .unwrap()
}

/// A text body of `length` bytes that ends with a WAF signature.
fn malicious(length: usize) -> String {
    let signature = "; cat /etc/hosts";
    let mut body = "a ".repeat(length / 2);
    body.truncate(length - signature.len());
    body.push_str(signature);
    body
}

#[tokio::test]
async fn under_13_1_a_rate_limited_request_has_no_body_read_or_screened() {
    // Without and with a CORS policy, which splits the baseline in two.
    let cors = SecurityConfig {
        cors_allow_origins: vec!["https://app.example.com".to_owned()],
        ..SecurityConfig::default()
    };
    for (environment, security) in [
        Environment::Production,
        Environment::Staging,
        Environment::Development,
        Environment::Test,
    ]
    .into_iter()
    .flat_map(|environment| {
        [
            (environment, SecurityConfig::default()),
            (environment, cors.clone()),
        ]
    }) {
        // A small body, screened inline, and one screened on the blocking
        // pool, in each media type the WAF or CSRF reads.
        for (length, content_type) in [
            (64, "text/plain"),
            (128 * 1024, "text/plain"),
            (64, "application/x-www-form-urlencoded"),
        ] {
            let with_cors = !security.cors_allow_origins.is_empty();
            let app = limited(1.0, security.clone(), environment, BehaviorVersion::V13_1);
            assert_eq!(get(&app, "/").await, StatusCode::OK);
            let (body, read) = watched(malicious(length));
            let response = send(&app, post(body, content_type)).await;
            assert_eq!(
                response.status(),
                StatusCode::TOO_MANY_REQUESTS,
                "{environment:?} {with_cors} {length} {content_type}"
            );
            assert!(
                !read.load(Ordering::SeqCst),
                "{environment:?} {with_cors} {length} {content_type}"
            );
        }
    }
}

#[tokio::test]
async fn under_13_0_the_waf_and_csrf_read_the_body_before_the_limiter_refuses() {
    // The WAF (staging and production) screens the body.
    let app = limited(
        1.0,
        SecurityConfig::default(),
        Environment::Production,
        BehaviorVersion::V13_0,
    );
    assert_eq!(get(&app, "/").await, StatusCode::OK);
    let (body, read) = watched(malicious(64));
    let response = send(&app, post(body, "text/plain")).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(read.load(Ordering::SeqCst));
    // In test, where the WAF does not run, CSRF reads a form body.
    let app = limited(
        1.0,
        SecurityConfig::default(),
        Environment::Test,
        BehaviorVersion::V13_0,
    );
    assert_eq!(get(&app, "/").await, StatusCode::OK);
    let (body, read) = watched("name=value");
    let response = send(&app, post(body, "application/x-www-form-urlencoded")).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert!(read.load(Ordering::SeqCst));
}

#[tokio::test]
async fn under_13_1_the_limiter_also_precedes_head_screening() {
    for (behavior, refused) in [
        (BehaviorVersion::V13_0, StatusCode::FORBIDDEN),
        (BehaviorVersion::V13_1, StatusCode::TOO_MANY_REQUESTS),
    ] {
        let app = limited(
            1.0,
            SecurityConfig::default(),
            Environment::Production,
            behavior,
        );
        assert_eq!(get(&app, "/").await, StatusCode::OK);
        assert_eq!(get(&app, "/?q=1%20union%20select%202").await, refused);
    }
}

#[tokio::test]
async fn under_13_1_admitted_requests_still_pass_the_waf_and_csrf_and_count() {
    let app = limited(
        3.0,
        SecurityConfig::default(),
        Environment::Production,
        BehaviorVersion::V13_1,
    );
    // The WAF refuses a signature in the body; it took a token.
    let (body, read) = watched(malicious(64));
    assert_eq!(
        send(&app, post(body, "text/plain")).await.status(),
        StatusCode::FORBIDDEN
    );
    assert!(read.load(Ordering::SeqCst));
    // CSRF refuses a clean write without its token; it took a token too.
    let (body, _) = watched("plain words");
    let response = send(&app, post(body, "text/plain")).await;
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    assert_eq!(text(response).await, "Invalid or missing CSRF token");
    assert_eq!(get(&app, "/").await, StatusCode::OK);
    assert_eq!(get(&app, "/").await, StatusCode::TOO_MANY_REQUESTS);
    // Exact health probes still take no token.
    assert_eq!(get(&app, "/health").await, StatusCode::OK);
}

#[tokio::test]
async fn the_refusal_keeps_the_security_and_cors_headers() {
    let origin = "https://app.example.com";
    let cors = SecurityConfig {
        cors_allow_origins: vec![origin.to_owned()],
        ..SecurityConfig::default()
    };
    for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
        for security in [SecurityConfig::default(), cors.clone()] {
            let with_cors = !security.cors_allow_origins.is_empty();
            let app = limited(1.0, security, Environment::Production, behavior);
            assert_eq!(get(&app, "/").await, StatusCode::OK);
            let response = send(
                &app,
                Request::get("/")
                    .header(header::ORIGIN, origin)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await;
            assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
            let headers: &HeaderMap = response.headers();
            assert_eq!(
                headers.get(header::X_CONTENT_TYPE_OPTIONS).unwrap(),
                "nosniff",
                "{behavior:?}"
            );
            assert!(headers.contains_key(header::CONTENT_SECURITY_POLICY));
            assert_eq!(
                headers.get(header::ACCESS_CONTROL_ALLOW_ORIGIN).is_some(),
                with_cors,
                "{behavior:?}"
            );
            assert_eq!(
                text(response).await,
                "Rate limit exceeded. Please try again later."
            );
        }
    }
}

#[tokio::test]
async fn the_client_key_is_the_same_in_both_orders() {
    for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
        let app = Server::new(application())
            .rate_limit(RateLimiter::new(RateLimitConfig::per_hour(1.0)))
            .trusted_proxies(crate::security::TrustedProxyConfig::new(["10.0.0.0/8"]).unwrap())
            .into_static_app_with_behavior(
                SecurityConfig::default(),
                Environment::Production,
                behavior,
            )
            .unwrap();
        let from = |client: &str, peer: &str| {
            let mut request = Request::get("/")
                .header("x-forwarded-for", client)
                .body(Body::empty())
                .unwrap();
            request
                .extensions_mut()
                .insert(ConnectInfo(peer.parse::<SocketAddr>().unwrap()));
            app.clone().oneshot(request)
        };
        // Behind the trusted proxy each forwarded client has its own bucket.
        assert_eq!(
            from("203.0.113.10", PROXY).await.unwrap().status(),
            StatusCode::OK
        );
        assert_eq!(
            from("203.0.113.10", PROXY).await.unwrap().status(),
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(
            from("203.0.113.20", PROXY).await.unwrap().status(),
            StatusCode::OK,
            "{behavior:?}"
        );
        // A direct client's forged header is ignored: its socket is the key.
        assert_eq!(
            from("198.51.100.1", "203.0.113.30:1000")
                .await
                .unwrap()
                .status(),
            StatusCode::OK
        );
        assert_eq!(
            from("198.51.100.2", "203.0.113.30:1001")
                .await
                .unwrap()
                .status(),
            StatusCode::TOO_MANY_REQUESTS,
            "{behavior:?}"
        );
    }
}

/// A webhook verifier that counts its calls and accepts every request.
#[derive(Clone, Default)]
struct Verifier(Arc<std::sync::atomic::AtomicUsize>);

#[async_trait::async_trait]
impl crate::security::MachineRequestVerifier for Verifier {
    async fn verify(
        &self,
        request: axum::extract::Request,
    ) -> Result<axum::extract::Request, crate::security::MachineEndpointError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok(request)
    }
}

#[tokio::test]
async fn under_13_1_a_rate_limited_webhook_is_not_verified_or_read() {
    for (behavior, verified) in [
        (BehaviorVersion::V13_0, true),
        (BehaviorVersion::V13_1, false),
    ] {
        let verifier = Verifier::default();
        let policy = crate::security::MachineEndpointPolicy::new(vec![
            crate::security::MachineEndpoint::signed_webhook(
                axum::http::Method::POST,
                "/items",
                verifier.clone(),
            )
            .unwrap(),
        ])
        .unwrap();
        let app = Server::new(application())
            .rate_limit(RateLimiter::new(RateLimitConfig::per_hour(1.0)))
            .with_machine_endpoints(policy)
            .into_static_app_with_behavior(
                SecurityConfig::default(),
                Environment::Production,
                behavior,
            )
            .unwrap();
        assert_eq!(get(&app, "/").await, StatusCode::OK);
        // A provider sends no cookie.
        let (body, _) = watched(r#"{"event":"paid"}"#);
        let delivery = Request::post("/items")
            .header(header::CONTENT_TYPE, "application/json")
            .body(body)
            .unwrap();
        let response = send(&app, delivery).await;
        assert_eq!(
            response.status(),
            StatusCode::TOO_MANY_REQUESTS,
            "{behavior:?}"
        );
        // 13.0 verified the signature, which may read the body, first.
        assert_eq!(
            verifier.0.load(Ordering::SeqCst) > 0,
            verified,
            "{behavior:?}"
        );
    }
}
