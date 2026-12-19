//! The facade modules cover what applications used to import from `axum`
//! directly: reading a body (`body::to_bytes`), rewriting responses
//! (`middleware::map_response`) and the router type `Router::nest_axum` takes
//! (`routing::AxumRouter`). `rullst` re-exports these modules unchanged.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use rullst_core::Router;
use rullst_core::body::{Body, Bytes, to_bytes};
use rullst_core::http::{HeaderValue, Request, StatusCode};
use rullst_core::middleware::{map_response, map_response_with_state};
use rullst_core::response::Response;
use rullst_core::routing::{AxumRouter, get};
use rullst_core::web::tower::ServiceExt;

async fn tag(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert("x-tagged", HeaderValue::from_static("yes"));
    response
}

async fn tag_with(
    rullst_core::extract::State(value): rullst_core::extract::State<&'static str>,
    mut response: Response,
) -> Response {
    response
        .headers_mut()
        .insert("x-state", HeaderValue::from_static(value));
    response
}

#[tokio::test]
async fn facade_paths_read_bodies_map_responses_and_nest_axum_routers() {
    let api: AxumRouter = AxumRouter::new().route("/ping", get(|| async { "pong" }));
    let app = Router::new()
        .nest_axum("/api", api)
        .layer(map_response(tag))
        .layer(map_response_with_state("state", tag_with))
        .into_axum();

    let response = app
        .oneshot(Request::get("/api/ping").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()["x-tagged"], "yes");
    assert_eq!(response.headers()["x-state"], "state");
    let body: Bytes = to_bytes(response.into_body(), 1024).await.unwrap();
    assert_eq!(body, Bytes::from_static(b"pong"));
}

#[tokio::test]
async fn to_bytes_refuses_a_body_over_its_limit() {
    let body = Body::from("0123456789");
    assert!(to_bytes(body, 4).await.is_err());
}
