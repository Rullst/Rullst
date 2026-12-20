//! How the WAF learns `[app] behavior`: a request extension or the global
//! configuration for `waf_middleware` and the public baseline, and the
//! version `Server` passes for its own baseline.

use super::*;
use crate::config::{BehaviorVersion, Environment, SecurityConfig};
use axum::{
    Router,
    body::{Bytes, to_bytes},
    http::Request,
    routing::post,
};
use std::sync::{Arc, Mutex};
use tower::ServiceExt;

/// A query that only the rules added in 13.1.0 refuse.
const ADDED_QUERY: &str = "/items?icon=%3Csvg%3E";
/// A path that only the second decoding pass of 13.1.0 refuses.
const ADDED_PATH: &str = "/files/..%252f..%252fetc%252fpasswd";
/// A query that 13.0.0 refused.
const REFUSED_QUERY: &str = "/items?q=%3Cscript%3E";

fn routes() -> Router {
    Router::new()
        .route("/items", post(|body: Bytes| async move { body }))
        .fallback(|| async { "file" })
}

/// A CSRF token the baseline accepts.
const CSRF: &str = "behavior-tests-csrf-token";

fn post_to(uri: &str, content_type: &str, body: &'static str) -> Request<Body> {
    Request::post(uri)
        .header(header::CONTENT_TYPE, content_type)
        .header(header::COOKIE, format!("rullst_csrf={CSRF}"))
        .header("x-csrf-token", CSRF)
        .body(Body::from(body))
        .unwrap()
}

async fn status_of(app: &Router, request: Request<Body>) -> StatusCode {
    app.clone().oneshot(request).await.unwrap().status()
}

/// The statuses of the three probes, and of a body only 13.1.0 refuses.
async fn decisions(app: &Router) -> [StatusCode; 4] {
    [
        status_of(app, post_to(ADDED_QUERY, "text/plain", "fine")).await,
        status_of(app, post_to(ADDED_PATH, "text/plain", "fine")).await,
        status_of(app, post_to("/items", "text/plain", "window.onload = init")).await,
        status_of(app, post_to(REFUSED_QUERY, "text/plain", "fine")).await,
    ]
}

const AS_13_0: [StatusCode; 4] = [
    StatusCode::OK,
    StatusCode::OK,
    StatusCode::OK,
    StatusCode::FORBIDDEN,
];
const AS_13_1: [StatusCode; 4] = [StatusCode::FORBIDDEN; 4];

#[test]
fn a_rule_set_follows_the_behavior_version() {
    assert_eq!(Ruleset::of(BehaviorVersion::V13_0), Ruleset::V13_0);
    assert_eq!(Ruleset::of(BehaviorVersion::V13_1), Ruleset::V13_1);
    assert!(!Ruleset::V13_0.adds_13_1());
    assert!(Ruleset::V13_1.adds_13_1());

    let mut request = Request::new(Body::empty());
    // No extension: the process-global configuration, whose default is 13.0.
    assert_eq!(
        Ruleset::of_request(&request),
        Ruleset::of(crate::config::RullstConfig::global().app.behavior)
    );
    request.extensions_mut().insert(BehaviorVersion::V13_1);
    assert_eq!(Ruleset::of_request(&request), Ruleset::V13_1);
    request.extensions_mut().insert(BehaviorVersion::V13_0);
    assert_eq!(Ruleset::of_request(&request), Ruleset::V13_0);
}

#[tokio::test]
async fn waf_middleware_reads_the_version_from_a_request_extension() {
    let waf = || routes().layer(axum::middleware::from_fn(waf_middleware));
    let on = |behavior: BehaviorVersion| waf().layer(axum::Extension(behavior));
    assert_eq!(decisions(&on(BehaviorVersion::V13_0)).await, AS_13_0);
    assert_eq!(decisions(&on(BehaviorVersion::V13_1)).await, AS_13_1);
    // Without the extension: the global `[app] behavior`, by default 13.0.
    assert_eq!(decisions(&waf()).await, AS_13_0);
}

#[tokio::test]
async fn the_public_baseline_reads_the_version_as_waf_middleware_does() {
    let owned = || {
        crate::security::apply_security_baseline(
            routes(),
            SecurityConfig::default(),
            Environment::Production,
        )
        .unwrap()
    };
    let shared = || {
        crate::security::apply_security_baseline_shared(
            routes(),
            Arc::new(SecurityConfig::default()),
            Environment::Production,
        )
        .unwrap()
    };
    for baseline in [owned, shared] {
        assert_eq!(decisions(&baseline()).await, AS_13_0);
        let opted_in = baseline().layer(axum::Extension(BehaviorVersion::V13_1));
        assert_eq!(decisions(&opted_in).await, AS_13_1);
        let explicit = baseline().layer(axum::Extension(BehaviorVersion::V13_0));
        assert_eq!(decisions(&explicit).await, AS_13_0);
    }
}

fn server_baseline(environment: Environment, behavior: BehaviorVersion) -> Router {
    crate::security::apply_server_baseline_with_behavior(
        routes(),
        SecurityConfig::default(),
        environment,
        false,
        behavior,
        None,
    )
    .unwrap()
}

#[tokio::test]
async fn the_server_baseline_uses_the_version_it_was_given() {
    let on_13_0 = server_baseline(Environment::Production, BehaviorVersion::V13_0);
    let on_13_1 = server_baseline(Environment::Production, BehaviorVersion::V13_1);
    assert_eq!(decisions(&on_13_0).await, AS_13_0);
    assert_eq!(decisions(&on_13_1).await, AS_13_1);
    // The project's setting, not a request extension, decides for `Server`.
    let outer = on_13_0.layer(axum::Extension(BehaviorVersion::V13_1));
    assert_eq!(decisions(&outer).await, AS_13_0);
    let outer = on_13_1.layer(axum::Extension(BehaviorVersion::V13_0));
    assert_eq!(decisions(&outer).await, AS_13_1);
}

/// The status of `request` and the WAF `tracing` lines written while it ran.
async fn logged(app: Router, request: Request<Body>) -> (StatusCode, String) {
    #[derive(Clone, Default)]
    struct Capture(Arc<Mutex<Vec<u8>>>);
    impl std::io::Write for Capture {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let capture = Capture::default();
    let writer = capture.clone();
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    let guard = tracing::subscriber::set_default(subscriber);
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    to_bytes(response.into_body(), 1024).await.unwrap();
    drop(guard);
    let logs = String::from_utf8_lossy(&capture.0.lock().unwrap())
        .lines()
        .filter(|line| line.contains("rullst::security::waf"))
        .map(|line| format!("{line}\n"))
        .collect();
    (status, logs)
}

#[tokio::test]
async fn development_reports_what_the_same_version_would_refuse() {
    for (behavior, rule_added) in [
        (BehaviorVersion::V13_0, false),
        (BehaviorVersion::V13_1, true),
    ] {
        let app = server_baseline(Environment::Development, behavior);
        for (request, rule) in [
            (
                post_to(ADDED_QUERY, "text/plain", "fine"),
                "query-signature",
            ),
            (post_to(ADDED_PATH, "text/plain", "fine"), "path-traversal"),
            (
                post_to("/items", "text/plain", "window.onload = init"),
                "body-signature",
            ),
            (
                post_to("/items", "application/json", r#"{"icon":"<svg/>"}"#),
                "body-signature",
            ),
        ] {
            let (status, logs) = logged(app.clone(), request).await;
            assert_eq!(status, StatusCode::OK);
            assert_eq!(
                logs.contains(&format!("rule=\"{rule}\"")),
                rule_added,
                "{behavior}: {logs}"
            );
            assert_eq!(logs.is_empty(), !rule_added, "{behavior}: {logs}");
        }
        let (_, logs) = logged(app, post_to(REFUSED_QUERY, "text/plain", "fine")).await;
        assert!(
            logs.contains("rule=\"query-signature\""),
            "{behavior}: {logs}"
        );
    }
}

#[tokio::test]
async fn multipart_fields_are_marked_with_the_rules_of_the_request() {
    let marker = |request: axum::extract::Request| async move {
        format!(
            "{:?}",
            request.extensions().get::<MultipartFieldInspection>()
        )
    };
    let multipart = || {
        Request::post("/upload")
            .header(header::CONTENT_TYPE, "multipart/form-data; boundary=x")
            .header(header::COOKIE, format!("rullst_csrf={CSRF}"))
            .header("x-csrf-token", CSRF)
            .body(Body::empty())
            .unwrap()
    };
    for (environment, behavior, expected) in [
        (
            Environment::Production,
            BehaviorVersion::V13_0,
            "Some(Enforce(V13_0))",
        ),
        (
            Environment::Production,
            BehaviorVersion::V13_1,
            "Some(Enforce(V13_1))",
        ),
        (
            Environment::Development,
            BehaviorVersion::V13_0,
            "Some(Report(V13_0))",
        ),
        (
            Environment::Development,
            BehaviorVersion::V13_1,
            "Some(Report(V13_1))",
        ),
        (Environment::Test, BehaviorVersion::V13_1, "None"),
    ] {
        let app = crate::security::apply_server_baseline_with_behavior(
            Router::new().route("/upload", post(marker)),
            SecurityConfig::default(),
            environment,
            false,
            behavior,
            None,
        )
        .unwrap();
        let response = app.oneshot(multipart()).await.unwrap();
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(&body[..], expected.as_bytes(), "{environment:?} {behavior}");
    }
    let standalone = Router::new()
        .route("/upload", post(marker))
        .layer(axum::middleware::from_fn(waf_middleware))
        .layer(axum::Extension(BehaviorVersion::V13_1));
    let response = standalone.oneshot(multipart()).await.unwrap();
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    assert_eq!(&body[..], b"Some(Enforce(V13_1))");
}
