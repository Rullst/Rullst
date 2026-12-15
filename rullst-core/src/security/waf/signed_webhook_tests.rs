//! Signed-webhook machine endpoints: authenticated before body inspection,
//! and only then exempt from it.

use super::*;
use crate::config::{Environment, SecurityConfig};
use crate::security::{
    MachineEndpoint, MachineEndpointError, MachineEndpointPolicy, MachineRequestVerifier,
};
use axum::{
    Router,
    body::{Bytes, to_bytes},
    http::{Method, Request},
    routing::post,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use tower::ServiceExt;

/// A provider event whose payer-typed strings carry body signatures.
const EVENT: &str = r#"{"data":{"object":{"customer_name":"ACME; cat food","line1":"x'--"}}}"#;
const WAF_REFUSAL: &[u8] = b"Access Denied: Malicious pattern detected by Rullst Shield WAF.";
const MACHINE_REFUSAL: &[u8] = b"Machine request rejected";
const BEARER: &str = "0123456789abcdefghijklmnopqrstuvwxyz";

/// Accepts a request with `x-signature: valid`, counting every call.
#[derive(Clone, Default)]
struct Signature(Arc<AtomicUsize>);

#[async_trait::async_trait]
impl MachineRequestVerifier for Signature {
    async fn verify(
        &self,
        request: axum::extract::Request,
    ) -> Result<axum::extract::Request, MachineEndpointError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        if request
            .headers()
            .get("x-signature")
            .map(HeaderValue::as_bytes)
            == Some(b"valid")
        {
            Ok(request)
        } else {
            Err(MachineEndpointError::Unauthorized)
        }
    }
}

fn policy(calls: &Signature) -> MachineEndpointPolicy {
    MachineEndpointPolicy::new(vec![
        MachineEndpoint::signed_webhook(Method::POST, "/billing/webhook", calls.clone()).unwrap(),
        MachineEndpoint::signed_webhook(Method::PUT, "/hooks/{provider}", calls.clone()).unwrap(),
        MachineEndpoint::address_token(Method::POST, "/callbacks/{token}", calls.clone()).unwrap(),
        MachineEndpoint::mutual_tls(Method::POST, "/internal/sync", calls.clone()).unwrap(),
        MachineEndpoint::verified_bearer(Method::POST, "/api/import", calls.clone()).unwrap(),
        MachineEndpoint::bearer(Method::POST, "/api/notes", BEARER).unwrap(),
    ])
    .unwrap()
}

/// Echoes the body, and whether the multipart marker reached the handler.
async fn echo(request: axum::extract::Request) -> Response {
    let marked = request
        .extensions()
        .get::<MultipartFieldInspection>()
        .is_some();
    let mut response = Response::new(request.into_body());
    let marked = if marked { "yes" } else { "no" };
    response
        .headers_mut()
        .insert("x-multipart-marked", HeaderValue::from_static(marked));
    response
}

fn routes() -> Router {
    Router::new()
        .route("/billing/webhook", post(echo).put(echo))
        // rullst-access: machine — test fixture registered as a signed webhook.
        .route("/hooks/{provider}", axum::routing::put(echo))
        // rullst-access: machine — test fixture registered as an address-token endpoint.
        .route("/callbacks/{token}", post(echo))
        .route("/internal/sync", post(echo))
        .route("/api/import", post(echo))
        .route("/api/notes", post(echo))
        .route("/legacy/webhook", post(echo))
        .route("/items", post(echo))
}

fn baseline(environment: Environment, calls: &Signature) -> Router {
    let security = SecurityConfig {
        csrf_signed_webhook_paths: vec!["/legacy/webhook".to_owned()],
        ..Default::default()
    };
    crate::security::apply_security_baseline_with_machine_endpoints(
        routes(),
        security,
        environment,
        policy(calls),
    )
    .unwrap()
}

fn delivery(method: Method, uri: &str, signature: &str, body: impl Into<Body>) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-signature", signature)
        .body(body.into())
        .unwrap()
}

async fn answer(app: &Router, request: Request<Body>) -> (StatusCode, Bytes) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    (status, body)
}

#[test]
fn only_a_signed_webhook_endpoint_verifies_the_body() {
    let policy = policy(&Signature::default());
    let request = |method: Method, path: &str| {
        Request::builder()
            .method(method)
            .uri(path)
            .body(Body::empty())
            .unwrap()
    };
    for (method, path, expected) in [
        (Method::POST, "/billing/webhook", true),
        (Method::POST, "/billing/webhook?attempt=2", true),
        (Method::PUT, "/hooks/stripe", true),
        // Another method or path of the same routes.
        (Method::PUT, "/billing/webhook", false),
        (Method::POST, "/hooks/stripe", false),
        (Method::POST, "/billing/webhook/", false),
        (Method::POST, "/billing", false),
        // Endpoints whose credential does not cover the body.
        (Method::POST, "/callbacks/abc", false),
        (Method::POST, "/internal/sync", false),
        (Method::POST, "/api/import", false),
        (Method::POST, "/api/notes", false),
        (Method::POST, "/items", false),
    ] {
        let request = request(method.clone(), path);
        assert_eq!(
            policy.verifies_body_signature(&request),
            expected,
            "{method} {path}"
        );
        assert!(
            signed_webhook_policy(&request).is_none(),
            "no policy extension: {method} {path}"
        );
        let mut request = request;
        request.extensions_mut().insert(policy.clone());
        assert_eq!(signed_webhook_policy(&request).is_some(), expected);
    }
}

#[tokio::test]
async fn a_verified_webhook_reaches_its_handler_with_its_body_uninspected() {
    let calls = Signature::default();
    let app = baseline(Environment::Production, &calls);
    for (method, uri) in [
        (Method::POST, "/billing/webhook"),
        (Method::PUT, "/hooks/stripe"),
    ] {
        let before = calls.0.load(Ordering::SeqCst);
        let (status, body) = answer(&app, delivery(method, uri, "valid", EVENT)).await;
        assert_eq!((status, &body[..]), (StatusCode::OK, EVENT.as_bytes()));
        // Verified once: the CSRF layer inside finds the proof.
        assert_eq!(calls.0.load(Ordering::SeqCst), before + 1, "{uri}");
    }
    // Neither its encoding nor its text is the WAF's to check.
    let encoded = Request::post("/billing/webhook")
        .header(header::CONTENT_TYPE, "text/plain")
        .header(header::CONTENT_ENCODING, "gzip")
        .header("x-signature", "valid")
        .body(Body::from(vec![0xff, 0xfe]))
        .unwrap();
    let (status, body) = answer(&app, encoded).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, &[0xff, 0xfe][..]));
}

#[tokio::test]
async fn an_unverified_webhook_never_reaches_the_handler() {
    let calls = Signature::default();
    let app = baseline(Environment::Production, &calls);
    for body in [EVENT, r#"{"ok":true}"#] {
        let request = delivery(Method::POST, "/billing/webhook", "forged", body);
        let (status, body) = answer(&app, request).await;
        assert_eq!(
            (status, &body[..]),
            (StatusCode::UNAUTHORIZED, MACHINE_REFUSAL)
        );
    }
    // A browser's ambient credentials are refused before the verifier runs.
    let before = calls.0.load(Ordering::SeqCst);
    let mut with_cookie = delivery(Method::POST, "/billing/webhook", "valid", EVENT);
    with_cookie
        .headers_mut()
        .insert(header::COOKIE, HeaderValue::from_static("session=1"));
    let (status, _) = answer(&app, with_cookie).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(calls.0.load(Ordering::SeqCst), before);
    // The machine layer's own bound replaces the WAF's.
    let large = vec![b'a'; 1024 * 1024 + 1];
    let request = delivery(Method::POST, "/billing/webhook", "valid", large);
    let (status, _) = answer(&app, request).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
}

#[tokio::test]
async fn the_request_line_and_headers_of_a_webhook_stay_inspected() {
    let calls = Signature::default();
    let app = baseline(Environment::Production, &calls);
    let mut blocked_agent = delivery(Method::POST, "/billing/webhook", "valid", EVENT);
    blocked_agent
        .headers_mut()
        .insert(header::USER_AGENT, HeaderValue::from_static("GPTBot/1.0"));
    let mut referer = delivery(Method::POST, "/billing/webhook", "valid", EVENT);
    referer.headers_mut().insert(
        header::REFERER,
        HeaderValue::from_static("https://x.example/?q=<script>"),
    );
    for request in [
        delivery(
            Method::POST,
            "/billing/webhook?q=%3Cscript%3E",
            "valid",
            EVENT,
        ),
        delivery(Method::PUT, "/hooks/..%2f..%2fetc%2fpasswd", "valid", EVENT),
        blocked_agent,
        referer,
    ] {
        let (status, _) = answer(&app, request).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    // Refused before the verifier was asked.
    assert_eq!(calls.0.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn every_other_body_stays_inspected() {
    let calls = Signature::default();
    let app = baseline(Environment::Production, &calls);
    let mut bearer = delivery(Method::POST, "/api/notes", "valid", EVENT);
    bearer.headers_mut().insert(
        header::AUTHORIZATION,
        HeaderValue::from_str(&format!("Bearer {BEARER}")).unwrap(),
    );
    for (name, request) in [
        // The address is the credential; the body is unsigned.
        (
            "address token",
            delivery(Method::POST, "/callbacks/abc", "valid", EVENT),
        ),
        (
            "mutual TLS",
            delivery(Method::POST, "/internal/sync", "valid", EVENT),
        ),
        (
            "verified bearer",
            delivery(Method::POST, "/api/import", "valid", EVENT),
        ),
        ("bearer", bearer),
        // Only the handler checks this route's signature.
        (
            "csrf_signed_webhook_paths",
            delivery(Method::POST, "/legacy/webhook", "valid", EVENT),
        ),
        // Another method of the webhook's path is an ordinary request.
        (
            "other method",
            delivery(Method::PUT, "/billing/webhook", "valid", EVENT),
        ),
        ("ordinary", delivery(Method::POST, "/items", "valid", EVENT)),
    ] {
        let (status, body) = answer(&app, request).await;
        assert_eq!(
            (status, &body[..]),
            (StatusCode::FORBIDDEN, WAF_REFUSAL),
            "{name}"
        );
    }
    // Refused before any verifier was asked.
    assert_eq!(calls.0.load(Ordering::SeqCst), 0);
    // The same requests with a harmless body are authenticated and served.
    for uri in ["/callbacks/abc", "/internal/sync", "/api/import"] {
        let request = delivery(Method::POST, uri, "valid", r#"{"ok":true}"#);
        assert_eq!(answer(&app, request).await.0, StatusCode::OK, "{uri}");
    }
    let legacy = delivery(Method::POST, "/legacy/webhook", "valid", r#"{"ok":true}"#);
    assert_eq!(answer(&app, legacy).await.0, StatusCode::OK);
}

#[tokio::test]
async fn waf_middleware_alone_authenticates_before_it_skips_inspection() {
    let calls = Signature::default();
    // No CSRF layer: nothing but the WAF would check the signature.
    let app = routes()
        .layer(axum::middleware::from_fn(waf_middleware))
        .layer(axum::Extension(policy(&calls)));
    let verified = delivery(Method::POST, "/billing/webhook", "valid", EVENT);
    let (status, body) = answer(&app, verified).await;
    assert_eq!((status, &body[..]), (StatusCode::OK, EVENT.as_bytes()));
    let forged = delivery(Method::POST, "/billing/webhook", "forged", EVENT);
    let (status, body) = answer(&app, forged).await;
    assert_eq!(
        (status, &body[..]),
        (StatusCode::UNAUTHORIZED, MACHINE_REFUSAL)
    );
    assert_eq!(calls.0.load(Ordering::SeqCst), 2);
    let ordinary = delivery(Method::POST, "/items", "valid", EVENT);
    assert_eq!(
        answer(&app, ordinary).await,
        (StatusCode::FORBIDDEN, Bytes::from_static(WAF_REFUSAL))
    );
    // Without the policy the same route is an ordinary one.
    let plain = routes().layer(axum::middleware::from_fn(waf_middleware));
    let request = delivery(Method::POST, "/billing/webhook", "valid", EVENT);
    assert_eq!(answer(&plain, request).await.0, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn multipart_fields_of_a_signed_webhook_are_not_marked() {
    let multipart = |method: Method, uri: &str| {
        Request::builder()
            .method(method)
            .uri(uri)
            .header(header::CONTENT_TYPE, "multipart/form-data; boundary=x")
            .header("x-signature", "valid")
            .body(Body::empty())
            .unwrap()
    };
    for environment in [Environment::Production, Environment::Development] {
        let app = baseline(environment, &Signature::default());
        for (method, uri, marked) in [
            (Method::POST, "/billing/webhook", "no"),
            (Method::PUT, "/hooks/stripe", "no"),
            (Method::POST, "/callbacks/abc", "yes"),
            (Method::POST, "/legacy/webhook", "yes"),
        ] {
            let response = app.clone().oneshot(multipart(method, uri)).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK, "{environment:?} {uri}");
            assert_eq!(
                response.headers()["x-multipart-marked"],
                marked,
                "{environment:?} {uri}"
            );
        }
    }
}

#[tokio::test]
async fn development_reports_nothing_for_a_signed_webhook_body() {
    #[derive(Clone, Default)]
    struct Capture(Arc<std::sync::Mutex<Vec<u8>>>);
    impl std::io::Write for Capture {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let calls = Signature::default();
    let app = baseline(Environment::Development, &calls);
    for (uri, signature, expected, reported) in [
        ("/billing/webhook", "valid", StatusCode::OK, false),
        // The CSRF layer authenticates the request in development.
        (
            "/billing/webhook",
            "forged",
            StatusCode::UNAUTHORIZED,
            false,
        ),
        (
            "/billing/webhook?q=%3Cscript%3E",
            "valid",
            StatusCode::OK,
            true,
        ),
        ("/callbacks/abc", "valid", StatusCode::OK, true),
        ("/legacy/webhook", "valid", StatusCode::OK, true),
    ] {
        let capture = Capture::default();
        let writer = capture.clone();
        let subscriber = tracing_subscriber::fmt()
            .without_time()
            .with_ansi(false)
            .with_writer(move || writer.clone())
            .finish();
        let guard = tracing::subscriber::set_default(subscriber);
        let request = delivery(Method::POST, uri, signature, EVENT);
        let (status, _) = answer(&app, request).await;
        drop(guard);
        let logs = String::from_utf8_lossy(&capture.0.lock().unwrap()).into_owned();
        assert_eq!(status, expected, "{uri} {signature}");
        assert_eq!(
            logs.contains("rullst::security::waf"),
            reported,
            "{uri} {signature}: {logs}"
        );
    }
}
