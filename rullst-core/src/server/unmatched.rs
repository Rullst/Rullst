//! Paths that no route matches, once the `/static` mount is merged.
//!
//! Axum keeps one fallback when two routers merge. When the application set
//! none, the mount's default `404` answers unmatched paths, outside every
//! layer of the application, the access log included. So the mount writes
//! those access-log lines itself, and `Server` warns at start-up when a
//! `HoneypotLayer`, whose trap paths match no route, is behind that gap.

use super::console::AccessLog;
use axum::body::Body;
use axum::extract::Request;
use axum::response::Response;
use futures_util::FutureExt;
use std::convert::Infallible;
use tower::ServiceExt;

/// Adds the access log to the router that holds only the `/static` mount,
/// for the unmatched paths it answers; its files stay unlogged.
pub(super) fn log_unmatched_paths(assets: axum::Router, log: AccessLog) -> axum::Router {
    assets.layer(axum::middleware::from_fn(
        move |request: Request, next: axum::middleware::Next| async move {
            if is_static_path(request.uri().path()) {
                return next.run(request).await;
            }
            super::console::with_access_log(log, request, |request| next.run(request)).await
        },
    ))
}

/// Whether the `/static` mount routes `path`.
pub(super) fn is_static_path(path: &str) -> bool {
    path == "/static" || path.starts_with("/static/")
}

/// Marks a response as the application's in [`missed_path`].
#[derive(Clone)]
struct Answered;

/// The first of `paths` that no layer of `app` sees once `app` is merged
/// with the `/static` mount: no route matches it and `app` has no fallback of
/// its own, or the mount serves it.
///
/// Asks a copy of `app` in which a layer answers in place of everything
/// inside it, so no request reaches the application, merged with a mount
/// that serves no file.
fn missed_path<'a>(
    app: &axum::Router,
    paths: impl IntoIterator<Item = &'a String>,
) -> Option<&'a str> {
    let answer = tower::layer::layer_fn(|_: axum::routing::Route| {
        tower::service_fn(|_: Request| {
            let mut response = Response::new(Body::empty());
            response.extensions_mut().insert(Answered);
            std::future::ready(Ok::<_, Infallible>(response))
        })
    });
    let mount = tower::service_fn(|_: Request| {
        std::future::ready(Ok::<_, Infallible>(Response::new(Body::empty())))
    });
    let probe = app
        .clone()
        .layer(answer)
        .merge(axum::Router::new().nest_service("/static", mount));
    let missed = |path: &str| {
        // A request cannot carry a path that is not a URI.
        let Ok(uri) = path.parse::<axum::http::Uri>() else {
            return false;
        };
        let mut request = Request::new(Body::empty());
        *request.uri_mut() = uri;
        // The layer and the default fallback answer without waiting.
        matches!(
            probe.clone().oneshot(request).now_or_never(),
            Some(Ok(response)) if response.extensions().get::<Answered>().is_none()
        )
    };
    paths
        .into_iter()
        .map(String::as_str)
        .find(|path| missed(path))
}

/// The start-up warning when a trap path of a `HoneypotLayer` in use does
/// not reach the layers of `app`, about to be merged with the `/static`
/// mount. It does not know which router the layer wraps.
pub(super) fn honeypot_warning(app: &axum::Router) -> Option<String> {
    // Axum wraps a handler that takes the state only when it gets one, and
    // the layer notes its paths when it wraps.
    let app = app.clone().with_state::<()>(());
    let traps = crate::security::honeypot_traps();
    missed_path(&app, traps.iter().flat_map(|paths| paths.iter())).map(warning_text)
}

fn warning_text(path: &str) -> String {
    let (reason, advice) = if is_static_path(path) {
        (
            "Server answers the paths under /static/ itself",
            "Choose a trap path outside /static/",
        )
    } else {
        (
            "no route matches it, and the application has a static/ directory and no fallback \
             of its own",
            "Add `.fallback(|| async { StatusCode::NOT_FOUND })` to the router before the layer",
        )
    };
    format!(
        "HoneypotLayer does not see its trap path {path}: {reason}. A request for such a path \
         gets a plain 404 and nobody is banned. {advice}"
    )
}

#[cfg(test)]
#[path = "unmatched_tests.rs"]
mod tests;
