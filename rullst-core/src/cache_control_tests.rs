#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::config::{Environment, SecurityConfig};
use axum::body::Body;
use axum::response::IntoResponse;
use axum::routing::get;
use tower::ServiceExt;

#[test]
fn policies_render_whole_seconds() {
    assert_eq!(
        CacheControl::public(Duration::from_secs(300)).header_value(),
        "public, max-age=300"
    );
    assert_eq!(
        CacheControl::private(Duration::from_millis(1_999)).header_value(),
        "private, max-age=1"
    );
    assert_eq!(
        CacheControl::public(Duration::ZERO).header_value(),
        "public, max-age=0"
    );
}

#[test]
fn a_handler_can_return_a_policy_with_its_response() {
    let response = (CacheControl::private(Duration::from_secs(60)), "body").into_response();
    assert_eq!(
        response.headers()[header::CACHE_CONTROL],
        "private, max-age=60"
    );
}

#[test]
fn only_successful_and_not_modified_responses_without_a_policy_are_labelled() {
    let value = HeaderValue::from_static("public, max-age=5");
    for (status, labelled) in [
        (StatusCode::OK, true),
        (StatusCode::PARTIAL_CONTENT, true),
        (StatusCode::NOT_MODIFIED, true),
        (StatusCode::FOUND, false),
        (StatusCode::NOT_FOUND, false),
        (StatusCode::INTERNAL_SERVER_ERROR, false),
    ] {
        let mut headers = HeaderMap::new();
        label(status, &mut headers, value.clone());
        assert_eq!(
            headers.contains_key(header::CACHE_CONTROL),
            labelled,
            "{status}"
        );
    }
    let mut headers = HeaderMap::new();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    label(StatusCode::OK, &mut headers, value);
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
}

/// An inner service whose readiness is fixed, to observe what the layer
/// reports.
#[derive(Clone)]
struct Readiness(Poll<Result<(), &'static str>>);

impl tower_service::Service<Request<()>> for Readiness {
    type Response = Response<()>;
    type Error = &'static str;
    type Future = std::future::Ready<Result<Response<()>, &'static str>>;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<Result<(), &'static str>> {
        self.0
    }

    fn call(&mut self, _: Request<()>) -> Self::Future {
        std::future::ready(Ok(Response::new(())))
    }
}

#[test]
fn the_layer_reports_the_inner_services_readiness() {
    use tower_layer::Layer;
    use tower_service::Service;
    let mut context = Context::from_waker(std::task::Waker::noop());
    let layer = public(Duration::from_secs(1));
    let mut pending = layer.layer(Readiness(Poll::Pending));
    assert_eq!(pending.poll_ready(&mut context), Poll::Pending);
    let mut failing = layer.layer(Readiness(Poll::Ready(Err("overloaded"))));
    assert_eq!(
        failing.poll_ready(&mut context),
        Poll::Ready(Err("overloaded"))
    );
    let mut ready = layer.layer(Readiness(Poll::Ready(Ok(()))));
    assert_eq!(ready.poll_ready(&mut context), Poll::Ready(Ok(())));
}

#[test]
fn shared_caching_needs_public_or_s_maxage_without_private_or_no_store() {
    for (values, shared) in [
        (&["public, max-age=60"][..], true),
        (&["max-age=60, S-MAXAGE=600"], true),
        (&["max-age=60", "Public"], true),
        (&["private, max-age=60"], false),
        (&["public, no-store"], false),
        (&["public", "private"], false),
        (&["max-age=60"], false),
        (&["no-cache"], false),
        (&["publicity"], false),
        (&[], false),
    ] {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(header::CACHE_CONTROL, HeaderValue::from_static(value));
        }
        assert_eq!(allows_shared_caching(&headers), shared, "{values:?}");
    }
}

#[test]
fn shared_caches_may_store_any_label_without_no_store_or_a_private_set_cookie() {
    for (values, storable) in [
        (&["max-age=60"][..], true),
        (&["no-cache"], true),
        (&["must-revalidate"], true),
        (&["public"], true),
        (&[""], true),
        (&["privately"], true),
        (&["max-age=60", "public"], true),
        (&["private=\"X-Id\""], true),
        (&["private=x-set-cookie"], true),
        // A comma or `private` inside a quoted argument is not a directive.
        (&["no-cache=\"X-Id, private\""], true),
        (&["ext=\"a\\\", private\", max-age=60"], true),
        (&[], false),
        (&["private"], false),
        (&[" PRIVATE , max-age=60"], false),
        (&["public, no-store"], false),
        (&["no-store=1"], false),
        (&["max-age=60", "private"], false),
        (&["private=\"Set-Cookie\""], false),
        (&["private=set-cookie"], false),
        (&["private=\"X-Id, SET-COOKIE\", max-age=60"], false),
        (&["ext=\"a\\\\\", private"], false),
        // A backslash escapes only inside quotes.
        (&["max-age=60\\, private"], false),
        (&["private = \"Set-Cookie\""], false),
        (&["private=\" set-cookie , X-Id \""], false),
        // A malformed `private` argument covers no field.
        (&["private=x\"set-cookie\""], true),
        (&["private=\"Set-Cookie"], true),
        (&["private=Set-Cookie\""], true),
        (&["private=\"Set-\\Cookie\""], true),
        (&["private=\"Set-Cookie\"\"\""], true),
        (&["private=\""], true),
        (&["private=set-cookie x"], true),
        (&["private=set-cookie;"], true),
        (&["private="], true),
        // An unquoted argument with a byte outside a token covers no field,
        // even where a comma inside its quotes would leave `Set-Cookie` alone.
        (&["private=x\",set-cookie,\""], true),
        (&["private=/\", SET-COOKIE ,\""], true),
        (&["private=@\",set-cookie,\""], true),
        (&["private=a b\",set-cookie,\""], true),
    ] {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(header::CACHE_CONTROL, HeaderValue::from_static(value));
        }
        assert_eq!(shared_caches_may_store(&headers), storable, "{values:?}");
    }
}

fn app(environment: Environment) -> axum::Router {
    crate::security::apply_security_baseline(routes(), SecurityConfig::default(), environment)
        .unwrap()
}

fn routes() -> axum::Router {
    axum::Router::new()
        .route(
            "/calendar.ics",
            get(|| async { "BEGIN:VCALENDAR" }).layer(public(Duration::from_secs(300))),
        )
        .route(
            "/report",
            get(|| async { "report" }).layer(private(Duration::from_secs(3600))),
        )
        .route(
            "/missing",
            get(|| async { StatusCode::NOT_FOUND }).layer(public(Duration::from_secs(300))),
        )
        .route(
            "/own",
            get(|| async { ([(header::CACHE_CONTROL, "no-cache")], "own") })
                .layer(public(Duration::from_secs(300))),
        )
}

async fn head(app: &axum::Router, path: &str) -> (StatusCode, HeaderMap) {
    let response = app
        .clone()
        .oneshot(Request::get(path).body(Body::empty()).unwrap())
        .await
        .unwrap();
    (response.status(), response.headers().clone())
}

#[tokio::test]
async fn behind_the_production_baseline_policies_replace_no_store_only_where_set() {
    let app = app(Environment::Production);
    let (status, headers) = head(&app, "/calendar.ics").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=300");
    // A publicly cacheable response never sets the per-visitor CSRF cookie.
    assert!(!headers.contains_key(header::SET_COOKIE));

    let (_, headers) = head(&app, "/report").await;
    assert_eq!(headers[header::CACHE_CONTROL], "private, max-age=3600");
    let cookie = headers[header::SET_COOKIE].to_str().unwrap();
    assert!(cookie.starts_with("rullst_csrf="), "{cookie}");

    let (status, headers) = head(&app, "/missing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");

    let (_, headers) = head(&app, "/own").await;
    assert_eq!(headers[header::CACHE_CONTROL], "no-cache");
}

#[tokio::test]
async fn the_layer_works_without_the_baseline_too() {
    let app = routes();
    let (_, headers) = head(&app, "/calendar.ics").await;
    assert_eq!(headers[header::CACHE_CONTROL], "public, max-age=300");
    let (_, headers) = head(&app, "/missing").await;
    assert!(!headers.contains_key(header::CACHE_CONTROL));
}
