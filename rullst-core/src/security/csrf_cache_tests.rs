//! The responses a first `GET` withholds the CSRF cookie from, by
//! `[app] behavior`: under `"13.0"`, the `public` or `s-maxage` ones; under
//! `"13.1"`, every one that a shared cache may store.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::config::{Environment, SecurityConfig};
use axum::{Extension, Router, body::Body, http::Request, routing::get};
use tower::ServiceExt;

/// `Cache-Control` values of a response, and whether a first visit gets the
/// cookie under `"13.0"` and under `"13.1"`.
const CASES: [(&[&str], bool, bool); 14] = [
    (&[], true, true),
    (&["max-age=60"], true, false),
    (&["no-cache"], true, false),
    (&["must-revalidate"], true, false),
    (&[""], true, false),
    (&["public, max-age=60"], false, false),
    (&["s-maxage=60"], false, false),
    (&["private, max-age=60"], true, true),
    (&["No-Store"], true, true),
    (&["max-age=60", "private"], true, true),
    (&["private=\"Set-Cookie\", max-age=60"], true, true),
    (&["private=\"X-Id, set-cookie\", max-age=60"], true, true),
    (&["private=\"X-Id\", max-age=60"], true, false),
    (&["no-cache=\"X-Id, private\", max-age=60"], true, false),
];

/// Answers `/case?n=<n>` with the `Cache-Control` values of `CASES[n]`.
fn routes() -> Router {
    Router::new().route(
        "/case",
        get(
            |axum::extract::Query(case): axum::extract::Query<Case>| async move {
                let n = case.n;
                let mut response = "page".into_response();
                for value in CASES[n].0 {
                    response.headers_mut().append(
                        header::CACHE_CONTROL,
                        header::HeaderValue::from_static(value),
                    );
                }
                response
            },
        ),
    )
}

#[derive(serde::Deserialize)]
struct Case {
    n: usize,
}

/// Whether a first `GET /case?n=<n>` sets the cookie, and the response's
/// `Cache-Control` values.
async fn first_visit(app: &Router, n: usize) -> (bool, Vec<String>) {
    let response = app
        .clone()
        .oneshot(
            Request::get("/case?n=".to_owned() + &n.to_string())
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK, "{:?}", CASES[n].0);
    let cookies: Vec<_> = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .collect();
    assert!(cookies.len() <= 1, "{cookies:?}");
    let labels = response
        .headers()
        .get_all(header::CACHE_CONTROL)
        .iter()
        .map(|value| value.to_str().unwrap().to_owned())
        .collect();
    let set = cookies
        .first()
        .is_some_and(|cookie| cookie.to_str().unwrap().starts_with("rullst_csrf="));
    (set, labels)
}

/// Asserts the cookie of every case under `behavior`, for the middleware
/// on its own.
async fn assert_cases(app: &Router, behavior: BehaviorVersion) {
    for (n, (values, under_13_0, under_13_1)) in CASES.iter().enumerate() {
        let expected = match behavior {
            BehaviorVersion::V13_0 => *under_13_0,
            _ => *under_13_1,
        };
        let (set, _) = first_visit(app, n).await;
        assert_eq!(set, expected, "{behavior}: {values:?}");
    }
}

#[tokio::test]
async fn the_middleware_reads_the_behavior_from_the_request() {
    for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
        let app = routes()
            .layer(axum::middleware::from_fn(csrf_middleware))
            .layer(Extension(behavior));
        assert_cases(&app, behavior).await;
    }
}

#[tokio::test]
async fn the_server_baseline_uses_the_behavior_it_was_given() {
    for (behavior, other) in [
        (BehaviorVersion::V13_0, BehaviorVersion::V13_1),
        (BehaviorVersion::V13_1, BehaviorVersion::V13_0),
    ] {
        let app = super::super::apply_server_baseline_with_behavior(
            routes(),
            SecurityConfig::default(),
            Environment::Production,
            false,
            behavior,
            None,
        )
        .unwrap()
        // The project's `[app] behavior` wins over a request extension.
        .layer(Extension(other));
        assert_cases(&app, behavior).await;
        // A response without `Cache-Control` leaves the baseline `no-store`.
        assert_eq!(
            first_visit(&app, 0).await,
            (true, vec!["no-store".to_owned()])
        );
    }
}

#[tokio::test]
async fn a_withheld_cookie_still_leaves_the_handler_a_token() {
    // The handler renders the token either way; without the cookie, a form
    // on a storable page cannot be submitted, so it keeps `no-store` or
    // sets `private`.
    let app = Router::new()
        .route(
            "/",
            get(|token: Option<Extension<CsrfToken>>| async move {
                (
                    [(header::CACHE_CONTROL, "max-age=60")],
                    token.map_or("none", |_| "token"),
                )
            }),
        )
        .layer(axum::middleware::from_fn(csrf_middleware))
        .layer(Extension(BehaviorVersion::V13_1));
    let response = app
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert!(!response.headers().contains_key(header::SET_COOKIE));
    let body = axum::body::to_bytes(response.into_body(), 64)
        .await
        .unwrap();
    assert_eq!(&body[..], b"token");
}

/// Whether a first `GET /` to `app` sets the cookie.
async fn first_answer(app: Router) -> bool {
    let response = app
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .any(|cookie| cookie.to_str().unwrap().starts_with("rullst_csrf="))
}

/// Answers `GET /` with `status` and an optional `Cache-Control`.
fn answering(status: StatusCode, cache_control: Option<&'static str>) -> Router {
    Router::new().route(
        "/",
        get(move || async move {
            let mut response = status.into_response();
            if let Some(value) = cache_control {
                response.headers_mut().insert(
                    header::CACHE_CONTROL,
                    header::HeaderValue::from_static(value),
                );
            }
            response
        }),
    )
}

#[tokio::test]
async fn a_304_never_sets_the_cookie_under_either_behavior() {
    for behavior in [BehaviorVersion::V13_0, BehaviorVersion::V13_1] {
        for cache_control in [None, Some("private"), Some("no-store")] {
            let standalone = |status| {
                answering(status, cache_control)
                    .layer(axum::middleware::from_fn(csrf_middleware))
                    .layer(Extension(behavior))
            };
            assert!(
                !first_answer(standalone(StatusCode::NOT_MODIFIED)).await,
                "{behavior}: {cache_control:?}"
            );
            assert!(
                first_answer(standalone(StatusCode::OK)).await,
                "{behavior}: {cache_control:?}"
            );
            let server = |status| {
                super::super::apply_server_baseline_with_behavior(
                    answering(status, cache_control),
                    SecurityConfig::default(),
                    Environment::Production,
                    false,
                    behavior,
                    None,
                )
                .unwrap()
            };
            assert!(
                !first_answer(server(StatusCode::NOT_MODIFIED)).await,
                "{behavior}: {cache_control:?}"
            );
            assert!(
                first_answer(server(StatusCode::OK)).await,
                "{behavior}: {cache_control:?}"
            );
        }
    }
}

#[tokio::test]
async fn a_withheld_cookie_is_logged_at_debug_level() {
    #[derive(Clone, Default)]
    struct Capture(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);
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
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(move || writer.clone())
        .finish();
    let _guard = tracing::subscriber::set_default(subscriber);
    let app = |status, cache_control| {
        answering(status, cache_control)
            .layer(axum::middleware::from_fn(csrf_middleware))
            .layer(Extension(BehaviorVersion::V13_1))
    };
    // Tests on other threads register the call sites concurrently, and a
    // call site registered while this subscriber was being installed can
    // keep an interest computed without it, so the first round registers
    // them and the cache is rebuilt before the round that is checked.
    for round in 0..2 {
        tracing::callsite::rebuild_interest_cache();
        capture.0.lock().unwrap().clear();
        assert!(
            first_answer(app(StatusCode::OK, Some("private"))).await,
            "{round}"
        );
        assert!(
            !first_answer(app(StatusCode::NOT_MODIFIED, None)).await,
            "{round}"
        );
        assert!(
            !first_answer(app(StatusCode::OK, Some("max-age=60"))).await,
            "{round}"
        );
    }
    let logs = String::from_utf8(capture.0.lock().unwrap().clone()).unwrap();
    let lines: Vec<&str> = logs
        .lines()
        .filter(|line| line.contains("CSRF cookie withheld"))
        .collect();
    assert_eq!(lines.len(), 2, "{logs}");
    assert!(lines.iter().all(|line| line.contains("DEBUG")), "{logs}");
    assert!(
        lines
            .iter()
            .all(|line| line.contains("path=\"/\"") || line.contains("path=/")),
        "{logs}"
    );
    assert!(
        lines[0].contains("status=304")
            && lines[0].contains("a 304 response")
            && !lines[0].contains("no-store"),
        "{logs}"
    );
    assert!(
        lines[1].contains("status=200")
            && lines[1].contains("shared cache")
            && lines[1].contains("no-store or private"),
        "{logs}"
    );
}
