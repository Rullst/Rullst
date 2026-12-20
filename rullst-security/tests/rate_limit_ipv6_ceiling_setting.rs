//! The `[security]` setting `rate_limit_ipv6_48_per_minute` reaches
//! `rate_limit_middleware` from a `Rullst.toml` file. The middleware reads the
//! published configuration once per process, so this binary holds one test.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use rullst_core::config::RullstConfig;
use rullst_security::rate_limit_middleware;
use std::net::SocketAddr;
use tower::ServiceExt;

fn request_from(peer: &str) -> Request<Body> {
    let mut request = Request::get("/").body(Body::empty()).unwrap();
    request
        .extensions_mut()
        .insert(ConnectInfo(peer.parse::<SocketAddr>().unwrap()));
    request
}

#[tokio::test]
async fn the_ipv6_48_ceiling_of_rullst_toml_reaches_the_middleware() {
    let directory = std::env::temp_dir().join(format!(
        "rullst-security-ipv6-ceiling-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("Rullst.toml");
    std::fs::write(&path, "[security]\nrate_limit_ipv6_48_per_minute = 240\n").unwrap();
    // What `Server` does at startup: parse, validate, publish.
    let config = RullstConfig::load_from_file(path.to_str().unwrap())
        .await
        .unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    config.validate().unwrap();
    RullstConfig::set_global(config).unwrap();

    let app = axum::Router::new()
        .route("/", axum::routing::get(|| async { StatusCode::OK }))
        .layer(axum::middleware::from_fn(rate_limit_middleware));
    // 240 distinct /64s of one /48, one request each, then a 241st: the
    // default ceiling of 480 would admit it.
    for subnet in 0..240_u32 {
        let response = app
            .clone()
            .oneshot(request_from(&format!("[2001:db8:70:{subnet:x}::1]:443")))
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "subnet {subnet}");
    }
    let over = app
        .clone()
        .oneshot(request_from("[2001:db8:70:f0::1]:443"))
        .await
        .unwrap();
    assert_eq!(over.status(), StatusCode::TOO_MANY_REQUESTS);
    // The per-client limit of 120 and other /48s are unchanged.
    for request in 0..121_u32 {
        let response = app
            .clone()
            .oneshot(request_from("[2001:db8:71:1::1]:443"))
            .await
            .unwrap();
        let expected = if request < 120 {
            StatusCode::OK
        } else {
            StatusCode::TOO_MANY_REQUESTS
        };
        assert_eq!(response.status(), expected, "request {request}");
    }
}
