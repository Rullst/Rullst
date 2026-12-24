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

/// Marks a response as the application's in [`answers_unmatched_paths`].
#[derive(Clone)]
struct Answered;

/// Whether the layers of `app` see a path that none of its ordinary routes
/// matches: it has a fallback of its own or a route for every path.
///
/// Asks a copy of `app` in which a layer answers in place of everything
/// inside it, so nothing of the application runs, merged with a router
/// without a fallback, as the `/static` mount is.
pub(super) fn answers_unmatched_paths(app: &axum::Router) -> bool {
    let answer = tower::layer::layer_fn(|_: axum::routing::Route| {
        tower::service_fn(|_: Request| {
            let mut response = Response::new(Body::empty());
            response.extensions_mut().insert(Answered);
            std::future::ready(Ok::<_, Infallible>(response))
        })
    });
    let probe = app.clone().layer(answer).merge(axum::Router::new());
    let mut request = Request::new(Body::empty());
    // Deep enough that only a wildcard route matches it.
    *request.uri_mut() =
        axum::http::Uri::from_static("/_rullst/unmatched/path/that/no/route/declares");
    match probe.oneshot(request).now_or_never() {
        Some(Ok(response)) => response.extensions().get::<Answered>().is_some(),
        // Not reached: the layer and the default fallback are always ready.
        Some(Err(never)) => match never {},
        None => true,
    }
}

/// The start-up warning when the process built a `HoneypotLayer`
/// (`honeypot`) and the layers of `app`, about to be merged with the
/// `/static` mount, do not see unmatched paths.
pub(super) fn honeypot_warning(app: &axum::Router, honeypot: bool) -> Option<&'static str> {
    (honeypot && !answers_unmatched_paths(app)).then_some(
        "HoneypotLayer does not see the paths that no route matches, so trap paths such as \
         /.env get a plain 404 and nobody is banned: the application has a static/ directory \
         and no fallback of its own. Add \
         `.fallback(|| async { StatusCode::NOT_FOUND })` to the router before the layer",
    )
}

#[cfg(test)]
#[path = "unmatched_tests.rs"]
mod tests;
