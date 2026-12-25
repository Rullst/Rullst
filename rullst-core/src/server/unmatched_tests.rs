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
fn a_trap_path_is_missed_when_only_the_mount_would_answer_it() {
    let routes = || axum::Router::new().route("/", get(|| async { "home" }));
    let own = || async { StatusCode::NOT_FOUND };
    let traps = ["/.env", "/.git/config"].map(String::from);
    for (app, missed) in [
        (routes(), Some("/.env")),
        // rullst-access: public — test fixture: routes that match some unknown paths only.
        (routes().route("/{page}", get(own)), Some("/.git/config")),
        // rullst-access: public — test fixture: routes that match some unknown paths only.
        (routes().route("/{a}/{*rest}", get(own)), Some("/.env")),
        (routes().route("/.env", get(own)), Some("/.git/config")),
        (
            axum::Router::new().nest("/api", routes().fallback(own)),
            Some("/.env"),
        ),
        (
            routes()
                .route("/.env", get(own))
                .route("/.git/config", axum::routing::post(own)),
            None,
        ),
        (routes().fallback(own), None),
        (routes().fallback_service(get(own)), None),
        // rullst-access: public — test fixture: a route for every path.
        (routes().route("/{*rest}", get(own)), None),
        (axum::Router::new().merge(routes().fallback(own)), None),
    ] {
        let app = guarded(app);
        assert_eq!(missed_path(&app, &traps), missed, "{app:?}");
        assert_eq!(missed_path(&app, &[]), None);
    }
}

#[test]
fn the_mount_takes_the_traps_below_it_and_an_impossible_path_is_not_missed() {
    let app = axum::Router::new().fallback(|| async { StatusCode::NOT_FOUND });
    let traps = ["/.env", "/static/.env"].map(String::from);
    assert_eq!(missed_path(&app, &traps), Some("/static/.env"));
    let routed = app.route("/static/.env", get(|| async { StatusCode::NOT_FOUND }));
    assert_eq!(missed_path(&guarded(routed), &traps), None);
    let impossible = ["/a b".to_string()];
    assert_eq!(missed_path(&axum::Router::new(), &impossible), None);
}

#[test]
fn the_warning_names_the_path_and_what_to_change() {
    let unmatched = warning_text("/.git/config");
    assert!(unmatched.contains("its trap path /.git/config: no route matches it"));
    assert!(unmatched.contains(".fallback("), "{unmatched}");
    let mounted = warning_text("/static/.env");
    assert!(mounted.contains("its trap path /static/.env: Server answers"));
    assert!(!mounted.contains(".fallback("), "{mounted}");
}

#[test]
fn a_missed_trap_of_a_layer_in_use_is_warned_about() {
    let _guard = crate::security::TEST_TRAPS_LOCK
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let app = axum::Router::new().route("/", get(|| async { "home" }));
    assert_eq!(honeypot_warning(&app), None);
    let traps = std::sync::Arc::new(vec!["/.env".to_string()]);
    crate::security::note_honeypot_layer(&traps);
    assert_eq!(honeypot_warning(&app), Some(warning_text("/.env")));
    let answered = app.fallback(|| async { StatusCode::NOT_FOUND });
    assert_eq!(honeypot_warning(&answered), None);
}
