#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::config::{Environment, SecurityConfig};
use crate::security::{
    MachineEndpoint, MachineEndpointPolicy, apply_security_baseline,
    apply_security_baseline_with_machine_endpoints,
};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request};
use axum::routing::{delete, post};
use tower::ServiceExt;

const TOKEN: &str = "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6";

async fn describe(caller: MachineCaller) -> String {
    format!("{} {:?}", caller.route(), caller.authentication())
}

fn routes() -> Router {
    Router::new()
        .route("/api/a", post(describe))
        // Left out of the policy below, as a forgotten route would be.
        .route("/api/b", delete(describe))
        .route("/api/open", delete(|| async { "deleted" }))
        .nest("/v1", Router::new().route("/c", post(describe)))
}

fn policy() -> MachineEndpointPolicy {
    MachineEndpointPolicy::new(vec![
        MachineEndpoint::bearer(Method::POST, "/api/a", TOKEN).unwrap(),
        MachineEndpoint::bearer(Method::POST, "/v1/c", TOKEN).unwrap(),
    ])
    .unwrap()
}

fn app() -> Router {
    apply_security_baseline_with_machine_endpoints(
        routes(),
        SecurityConfig::default(),
        Environment::Production,
        policy(),
    )
    .unwrap()
}

fn with_token(method: Method, path: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::AUTHORIZATION, format!("Bearer {TOKEN}"))
        .body(Body::empty())
        .unwrap()
}

/// A request with a CSRF cookie and header the client chose itself.
fn with_own_csrf_pair(method: Method, path: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(path)
        .header(header::COOKIE, "rullst_csrf=a")
        .header("x-csrf-token", "a")
        .body(Body::empty())
        .unwrap()
}

async fn text(response: Response) -> String {
    String::from_utf8(to_bytes(response.into_body(), 1024).await.unwrap().to_vec()).unwrap()
}

fn assert_refused(response: &Response) {
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(response.headers()[header::WWW_AUTHENTICATE], "Bearer");
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert_eq!(
        response.extensions().get::<crate::server::Refusal>(),
        Some(&crate::server::Refusal::MACHINE_CALLER)
    );
}

#[tokio::test]
async fn an_authenticated_machine_request_reaches_the_handler() {
    let response = app()
        .oneshot(with_token(Method::POST, "/api/a"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(text(response).await, "/api/a Bearer");

    // Under `nest` the handler sees `/c`; the proof is for `/v1/c`.
    let response = app()
        .oneshot(with_token(Method::POST, "/v1/c"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(text(response).await, "/v1/c Bearer");
}

#[tokio::test]
async fn a_route_left_out_of_the_policy_refuses_a_self_chosen_csrf_pair() {
    // Without the extractor the pair passes the CSRF check, which is not
    // authentication.
    let response = app()
        .oneshot(with_own_csrf_pair(Method::DELETE, "/api/open"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);

    let response = app()
        .oneshot(with_own_csrf_pair(Method::DELETE, "/api/b"))
        .await
        .unwrap();
    assert_refused(&response);
    assert_eq!(text(response).await, "Machine request rejected");

    // A bearer token does not help a route that is not registered.
    let mut request = with_token(Method::DELETE, "/api/b");
    request
        .headers_mut()
        .insert(header::COOKIE, HeaderValue::from_static("rullst_csrf=a"));
    request
        .headers_mut()
        .insert("x-csrf-token", HeaderValue::from_static("a"));
    let response = app().oneshot(request).await.unwrap();
    assert_refused(&response);
    let body = text(response).await;
    assert!(!body.contains(TOKEN), "{body}");
}

#[tokio::test]
async fn without_a_machine_endpoint_policy_every_request_is_refused() {
    let app = apply_security_baseline(
        routes(),
        SecurityConfig::default(),
        Environment::Development,
    )
    .unwrap();
    let response = app
        .clone()
        .oneshot(with_own_csrf_pair(Method::POST, "/api/a"))
        .await
        .unwrap();
    assert_refused(&response);
    let response = app
        .oneshot(with_token(Method::POST, "/api/a"))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN, "the CSRF check");
}

async fn extract(method: Method, uri: &str, proof: Option<MachineAuthenticated>) -> bool {
    let mut request = Request::builder().method(method).uri(uri).body(()).unwrap();
    if let Some(proof) = proof {
        request.extensions_mut().insert(proof);
    }
    let (mut parts, ()) = request.into_parts();
    MachineCaller::from_request_parts(&mut parts, &())
        .await
        .is_ok()
}

#[tokio::test]
async fn a_proof_counts_only_for_its_own_method_and_path() {
    let proof = || {
        Some(MachineAuthenticated::for_tests(
            Method::POST,
            "/api/a",
            "/api/a",
        ))
    };
    assert!(extract(Method::POST, "/api/a", proof()).await);
    assert!(!extract(Method::PUT, "/api/a", proof()).await);
    assert!(!extract(Method::POST, "/api/b", proof()).await);
    assert!(!extract(Method::POST, "/api/a", None).await);

    // A nested handler's URI has lost the prefix; the original URI has not.
    let mut request = Request::builder()
        .method(Method::POST)
        .uri("/c")
        .body(())
        .unwrap();
    request
        .extensions_mut()
        .insert(OriginalUri("/v1/c".parse().unwrap()));
    request
        .extensions_mut()
        .insert(MachineAuthenticated::for_tests(
            Method::POST,
            "/v1/c",
            "/v1/c",
        ));
    let (mut parts, ()) = request.into_parts();
    let caller = MachineCaller::from_request_parts(&mut parts, &())
        .await
        .unwrap();
    assert_eq!(caller.route(), "/v1/c");
    assert_eq!(caller.authentication(), MachineAuthentication::Bearer);
}

#[tokio::test]
async fn the_layer_and_the_extractor_send_the_same_challenge() {
    // A registered route with a wrong token: the machine layer refuses it.
    let request = Request::builder()
        .method(Method::POST)
        .uri("/api/a")
        .header(
            header::AUTHORIZATION,
            "Bearer wrong-token-0123456789abcdefghijklmnop",
        )
        .body(Body::empty())
        .unwrap();
    let layer = app().oneshot(request).await.unwrap();
    assert_eq!(layer.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(layer.headers()[header::WWW_AUTHENTICATE], "Bearer");
    assert_eq!(
        layer.extensions().get::<crate::server::Refusal>(),
        Some(&crate::server::Refusal::MACHINE_ENDPOINT)
    );
    let extractor = app()
        .oneshot(with_own_csrf_pair(Method::DELETE, "/api/b"))
        .await
        .unwrap();
    for name in [header::WWW_AUTHENTICATE, header::CACHE_CONTROL] {
        assert_eq!(
            layer.headers().get(&name),
            extractor.headers().get(&name),
            "{name}"
        );
    }
    assert_eq!(text(layer).await, text(extractor).await);

    // Other refusals of the layer carry no challenge.
    let too_large = crate::security::machine_rejection(StatusCode::PAYLOAD_TOO_LARGE);
    assert!(!too_large.headers().contains_key(header::WWW_AUTHENTICATE));
}

#[test]
fn the_rejection_names_nothing_of_the_request() {
    assert_eq!(
        MachineCallerRejection.to_string(),
        "machine request rejected"
    );
}
