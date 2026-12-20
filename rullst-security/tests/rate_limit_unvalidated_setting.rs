//! A published configuration whose IPv6 /48 ceiling was never validated makes
//! `rate_limit_middleware` refuse every request. The middleware reads the
//! published configuration once per process, so this binary holds one test.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use rullst_core::config::RullstConfig;
use rullst_security::rate_limit_middleware;
use std::net::SocketAddr;
use tower::ServiceExt;

#[tokio::test]
async fn an_unvalidated_ceiling_fails_closed() {
    let config =
        RullstConfig::from_toml("[security]\nrate_limit_ipv6_48_per_minute = 0\n").unwrap();
    assert!(config.validate().is_err());
    // `set_global` does not validate; a `Server` would have refused to start.
    RullstConfig::set_global(config).unwrap();

    let app = axum::Router::new()
        .route("/", axum::routing::get(|| async { StatusCode::OK }))
        .layer(axum::middleware::from_fn(rate_limit_middleware));
    for peer in ["192.0.2.50:443", "[2001:db8:72:1::1]:443"] {
        let mut request = Request::get("/").body(Body::empty()).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(peer.parse::<SocketAddr>().unwrap()));
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(
            response.status(),
            StatusCode::INTERNAL_SERVER_ERROR,
            "{peer}"
        );
    }
}
