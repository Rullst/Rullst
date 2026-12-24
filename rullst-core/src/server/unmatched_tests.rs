#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::server::console::Recording;
use axum::http::StatusCode;
use axum::routing::get;

fn log(recording: Recording) -> AccessLog {
    AccessLog {
        log_health_probes: true,
        route_paths: false,
        recording,
    }
}

/// `app` with the access log and a `/static` mount, composed as `Server`
/// does.
fn served(app: axum::Router, root: &std::path::Path) -> axum::Router {
    let log = log(Recording::All);
    let app = app.layer(axum::middleware::from_fn_with_state(
        log,
        crate::server::console::access_log_and_vary_middleware,
    ));
    crate::server::static_cache::mount_static_assets_logged_at(app, root, log)
}

/// The status of `path` and the lines it wrote, without the elapsed time.
async fn request(app: &axum::Router, path: &str) -> (StatusCode, Vec<String>) {
    let lines =
        || crate::server::access_log_writer::LINES_HERE.with(|lines| lines.borrow().clone());
    let before = lines().len();
    let request = Request::builder().uri(path).body(Body::empty()).unwrap();
    let status = app.clone().oneshot(request).await.unwrap().status();
    let written = lines()[before..]
        .iter()
        .map(|line| line.split(" (").next().unwrap().to_string())
        .collect();
    (status, written)
}

fn static_root() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(root.path().join("static")).unwrap();
    std::fs::write(root.path().join("static/site.css"), "main{}").unwrap();
    root
}

#[tokio::test]
async fn an_unmatched_path_has_one_line_with_and_without_an_own_fallback() {
    let root = static_root();
    let routes = || axum::Router::new().route("/", get(|| async { "home" }));
    let own = routes().fallback(|| async { StatusCode::NOT_FOUND });
    for (kind, app) in [("default", routes()), ("own", own)] {
        let app = served(app, root.path());
        for (path, status) in [
            ("/", 200),
            ("/.env", 404),
            ("/missing/page", 404),
            ("/staticfile", 404),
        ] {
            assert_eq!(
                request(&app, path).await,
                (
                    StatusCode::from_u16(status).unwrap(),
                    vec![format!("[HTTP] GET {path} -> {status}")]
                ),
                "{kind}"
            );
        }
        // Static files are not logged, found or not.
        for (path, status) in [
            ("/static/site.css", StatusCode::OK),
            ("/static/missing.css", StatusCode::NOT_FOUND),
            ("/static", StatusCode::NOT_FOUND),
        ] {
            assert_eq!(request(&app, path).await, (status, vec![]), "{kind} {path}");
        }
    }
}

#[test]
fn only_the_mount_and_what_is_below_it_are_static_paths() {
    for path in ["/static", "/static/", "/static/css/site.css"] {
        assert!(is_static_path(path), "{path}");
    }
    for path in ["/", "/statics", "/a/static/b", "/Static/site.css"] {
        assert!(!is_static_path(path), "{path}");
    }
}

/// A layer that must not run while the server asks.
fn guarded(app: axum::Router) -> axum::Router {
    app.layer(axum::middleware::from_fn(
        |request: Request, _next: axum::middleware::Next| async move {
            panic!("the application's layer ran for {}", request.uri());
            #[allow(unreachable_code)]
            Response::new(Body::empty())
        },
    ))
}

#[test]
fn a_fallback_or_a_route_for_every_path_answers_unmatched_ones() {
    let routes = || axum::Router::new().route("/", get(|| async { "home" }));
    let own = || async { StatusCode::NOT_FOUND };
    for (app, answers) in [
        (routes(), false),
        // rullst-access: public — test fixture: routes that match some unknown paths only.
        (routes().route("/{page}", get(own)), false),
        (
            axum::Router::new().nest("/api", routes().fallback(own)),
            false,
        ),
        (routes().fallback(own), true),
        (routes().fallback_service(get(own)), true),
        // rullst-access: public — test fixture: a route for every path.
        (routes().route("/{*rest}", get(own)), true),
        (axum::Router::new().merge(routes().fallback(own)), true),
    ] {
        let app = guarded(app);
        assert_eq!(answers_unmatched_paths(&app), answers, "{app:?}");
        assert_eq!(honeypot_warning(&app, true).is_none(), answers);
        assert_eq!(honeypot_warning(&app, false), None);
    }
}
