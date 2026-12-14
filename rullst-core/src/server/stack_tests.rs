#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::Router;
use crate::lifecycle::ApplicationLifecycle;
use crate::resilience::{RateLimitConfig, RateLimiter, TrafficShield, TrafficShieldConfig};
use crate::security::ClientAddr;
use axum::body::{Body, to_bytes};
use axum::extract::{ConnectInfo, Extension};
use axum::http::{Request, StatusCode};
use std::net::SocketAddr;
use tower::ServiceExt;

const PROXY: &str = "10.0.0.1:443";

async fn echo(
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    Extension(client): Extension<ClientAddr>,
) -> String {
    format!("{peer}|{}", client.via_trusted_proxy())
}

fn application() -> Router {
    Router::new()
        .route("/", axum::routing::get(echo))
        .route("/health", axum::routing::get(echo))
        .route("/ready", axum::routing::get(echo))
}

async fn send(app: &axum::Router, peer: &str, client: &str) -> (StatusCode, String) {
    send_to(app, "/", peer, client).await
}

async fn send_to(app: &axum::Router, path: &str, peer: &str, client: &str) -> (StatusCode, String) {
    let mut request = Request::builder()
        .uri(path)
        .header("x-forwarded-for", client)
        .body(Body::empty())
        .unwrap();
    request
        .extensions_mut()
        .insert(ConnectInfo(peer.parse::<SocketAddr>().unwrap()));
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let body = to_bytes(response.into_body(), 64 * 1024).await.unwrap();
    (status, String::from_utf8(body.to_vec()).unwrap())
}

#[tokio::test]
async fn trusted_proxy_is_the_outermost_server_layer() {
    // TM-CORE-03: the rate limiter, lifecycle and production baseline all run
    // inside the trusted-proxy layer and observe the resolved client.
    let lifecycle = ApplicationLifecycle::new();
    lifecycle.mark_ready().unwrap();
    let app = Server::new(application())
        .rate_limit(RateLimiter::new(RateLimitConfig::new(1.0, 0.001)))
        .with_lifecycle(lifecycle)
        .trusted_proxies(TrustedProxyConfig::new(["10.0.0.0/8"]).unwrap())
        .into_static_app(SecurityConfig::default(), Environment::Production)
        .unwrap();

    let (status, body) = send(&app, PROXY, "203.0.113.10").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "203.0.113.10:0|true");
    assert_eq!(
        send(&app, PROXY, "203.0.113.10").await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(send(&app, PROXY, "203.0.113.20").await.0, StatusCode::OK);

    // Forged headers from a direct client are ignored; it keeps its socket bucket.
    let (status, body) = send(&app, "203.0.113.30:1000", "198.51.100.1").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "203.0.113.30:1000|false");
    assert_eq!(
        send(&app, "203.0.113.30:1001", "198.51.100.2").await.0,
        StatusCode::TOO_MANY_REQUESTS
    );

    // Exact health probes still bypass the exhausted bucket, and they observe
    // the client resolved by the outer trusted-proxy layer.
    for path in ["/health", "/ready", "/health", "/ready"] {
        assert_eq!(
            send_to(&app, path, PROXY, "203.0.113.10").await,
            (StatusCode::OK, "203.0.113.10:0|true".to_string()),
            "{path}"
        );
    }
}

#[tokio::test]
async fn health_probes_bypass_a_critical_shield_behind_a_trusted_proxy() {
    // Zero admitted requests keeps the shield permanently critical.
    let shield = TrafficShield::new(
        TrafficShieldConfig::new()
            .with_db_probe(false)
            .with_max_active_requests(0),
    );
    let app = Server::new(application())
        .shield(shield.clone())
        .rate_limit(RateLimiter::new(RateLimitConfig::new(1.0, 0.001)))
        .trusted_proxies(TrustedProxyConfig::new(["10.0.0.0/8"]).unwrap())
        .into_static_app(SecurityConfig::default(), Environment::Test)
        .unwrap();

    assert_eq!(
        send(&app, PROXY, "203.0.113.10").await.0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    for path in ["/health", "/ready", "/health"] {
        assert_eq!(
            send_to(&app, path, PROXY, "203.0.113.10").await,
            (StatusCode::OK, "203.0.113.10:0|true".to_string()),
            "{path}"
        );
    }
    assert_eq!(
        send_to(&app, "/health/details", PROXY, "203.0.113.10")
            .await
            .0,
        StatusCode::SERVICE_UNAVAILABLE
    );
    shield.shutdown();
}

#[test]
fn toml_policy_applies_unless_the_builder_selects_one() {
    let mut security = SecurityConfig {
        trusted_proxies: vec!["10.0.0.0/8".to_string()],
        ..SecurityConfig::default()
    };

    let mut from_toml = Server::new(Router::new());
    from_toml.resolve_trusted_proxy(&security).unwrap();
    let layer = from_toml
        .trusted_proxy_layer()
        .expect("enabled TOML policy");
    assert!(layer.config().is_trusted("10.1.2.3".parse().unwrap()));

    let mut explicit = Server::new(Router::new()).trusted_proxies(TrustedProxyConfig::default());
    explicit.resolve_trusted_proxy(&security).unwrap();
    assert!(explicit.trusted_proxy_layer().is_none());

    let mut unset = Server::new(Router::new());
    unset
        .resolve_trusted_proxy(&SecurityConfig::default())
        .unwrap();
    assert!(unset.trusted_proxy_layer().is_none());

    security.trusted_proxies = vec!["0.0.0.0/0".to_string()];
    assert!(matches!(
        Server::new(Router::new()).resolve_trusted_proxy(&security),
        Err(ServerError::Configuration(_))
    ));
}

#[tokio::test]
async fn hot_reload_service_resolves_clients_behind_trusted_proxies() {
    use crate::server::hotswap::{ConnectedHotSwap, HotSwapService};
    use std::sync::{Arc, Mutex, RwLock};
    use tower_service::Service;

    let router: axum::Router = application().into();
    let inner = HotSwapService {
        current_router: Arc::new(RwLock::new(router)),
        active_libraries: Arc::new(Mutex::new(Vec::new())),
        hmr_sender: tokio::sync::broadcast::channel(4).0,
        reload_lock: Arc::new(tokio::sync::Mutex::new(())),
        reload_token: Arc::from("0".repeat(64)),
        lib_path: String::new(),
        is_dev: true,
        shield: None,
        limiter: Some(RateLimiter::new(RateLimitConfig::new(1.0, 0.001))),
        lifecycle: None,
        trusted_proxy: Some(crate::security::TrustedProxyLayer::new(
            TrustedProxyConfig::new(["10.0.0.0/8"]).unwrap(),
        )),
        machine_endpoints: None,
        access_log_route_paths: false,
        access_log_recording: crate::server::console::Recording::All,
        security: crate::config::SecurityConfig::default(),
        behavior: crate::config::BehaviorVersion::V13_0,
    };
    let mut connection = ConnectedHotSwap {
        inner,
        peer: PROXY.parse().unwrap(),
    };
    let mut status = async |client: &str| {
        let request = Request::builder()
            .uri("/")
            .header("x-forwarded-for", client)
            .body(Body::empty())
            .unwrap();
        let response = connection.call(request).await.unwrap();
        let status = response.status();
        let body = to_bytes(response.into_body(), 4096).await.unwrap();
        (status, String::from_utf8(body.to_vec()).unwrap())
    };
    assert_eq!(
        status("203.0.113.10").await,
        (StatusCode::OK, "203.0.113.10:0|true".to_string())
    );
    assert_eq!(
        status("203.0.113.10").await.0,
        StatusCode::TOO_MANY_REQUESTS
    );
    assert_eq!(status("203.0.113.20").await.0, StatusCode::OK);

    let health = Request::builder()
        .uri("/health")
        .header("x-forwarded-for", "203.0.113.10")
        .body(Body::empty())
        .unwrap();
    let response = connection.call(health).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
}

#[tokio::test]
async fn development_telemetry_is_mounted_only_for_a_supervised_development_process() {
    const GENERATION: &str = "0123456789abcdef0123456789abcdef";
    let _lock = crate::server::TEST_ENV_LOCK.lock().await;
    let previous = std::env::var_os("RULLST_DEV_GENERATION");
    unsafe { std::env::set_var("RULLST_DEV_GENERATION", GENERATION) };
    let build = |environment| {
        Server::new(application())
            .rate_limit(RateLimiter::new(RateLimitConfig::per_hour(1.0)))
            .into_static_app(SecurityConfig::default(), environment)
            .unwrap()
    };
    let development = build(Environment::Development);
    let staging = build(Environment::Staging);
    let production = build(Environment::Production);
    unsafe {
        match previous {
            Some(value) => std::env::set_var("RULLST_DEV_GENERATION", value),
            None => std::env::remove_var("RULLST_DEV_GENERATION"),
        }
    }

    let poll = |app: &axum::Router| {
        let mut request = Request::builder()
            .uri("/_rullst/dev-telemetry")
            .header("host", "127.0.0.1:3000")
            .body(Body::empty())
            .unwrap();
        request.extensions_mut().insert(ConnectInfo(
            "127.0.0.1:40000".parse::<SocketAddr>().unwrap(),
        ));
        app.clone().oneshot(request)
    };
    let expected = if cfg!(debug_assertions) {
        StatusCode::OK
    } else {
        StatusCode::NOT_FOUND
    };
    // Repeated polls bypass the exhausted rate-limit bucket, like the reload poll.
    // Release builds never mount the route, so the limiter answers a second poll.
    let polls = if cfg!(debug_assertions) { 3 } else { 1 };
    for _ in 0..polls {
        assert_eq!(poll(&development).await.unwrap().status(), expected);
    }
    for app in [&staging, &production] {
        assert_eq!(poll(app).await.unwrap().status(), StatusCode::NOT_FOUND);
    }
}

#[cfg(debug_assertions)]
async fn panics() {
    panic!("stack probe panic");
}

#[cfg(debug_assertions)]
#[tokio::test]
async fn development_telemetry_counts_panics_and_responses_of_outer_layers() {
    const GENERATION: &str = "fedcba9876543210fedcba9876543210";
    let _lock = crate::server::TEST_ENV_LOCK.lock().await;
    let previous = std::env::var_os("RULLST_DEV_GENERATION");
    unsafe { std::env::set_var("RULLST_DEV_GENERATION", GENERATION) };
    let app = Server::new(
        application()
            .route("/stack-probe-panic", axum::routing::get(panics))
            .route("/stack-probe-limited", axum::routing::get(echo)),
    )
    .rate_limit(RateLimiter::new(RateLimitConfig::per_hour(1.0)))
    .into_static_app(SecurityConfig::default(), Environment::Development)
    .unwrap();
    unsafe {
        match previous {
            Some(value) => std::env::set_var("RULLST_DEV_GENERATION", value),
            None => std::env::remove_var("RULLST_DEV_GENERATION"),
        }
    }
    let request = |path: &str| {
        let mut request = Request::builder()
            .uri(path)
            .header("host", "127.0.0.1:3000")
            .body(Body::empty())
            .unwrap();
        request.extensions_mut().insert(ConnectInfo(
            "127.0.0.1:40001".parse::<SocketAddr>().unwrap(),
        ));
        app.clone().oneshot(request)
    };
    // The console turns the panic into a 500; the bucket is then exhausted.
    let panicked = request("/stack-probe-panic").await.unwrap();
    assert_eq!(panicked.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let limited = request("/stack-probe-limited").await.unwrap();
    assert_eq!(limited.status(), StatusCode::TOO_MANY_REQUESTS);

    let poll = request("/_rullst/dev-telemetry").await.unwrap();
    assert_eq!(poll.status(), StatusCode::OK);
    let body = to_bytes(poll.into_body(), 1024 * 1024).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&body).unwrap();
    let recent = body["http"]["recent"].as_array().unwrap();
    let status_of = |path: &str| {
        recent
            .iter()
            .find(|sample| sample["path"] == path)
            .map(|sample| sample["status"].clone())
    };
    assert_eq!(status_of("/stack-probe-panic"), Some(500.into()), "{body}");
    assert_eq!(
        status_of("/stack-probe-limited"),
        Some(429.into()),
        "{body}"
    );
    assert!(body["http"]["server_errors_total"].as_u64().unwrap() >= 1);
}

#[tokio::test]
async fn html_pages_of_the_server_vary_on_hx_request() {
    async fn page(htmx: crate::HtmxRequest) -> axum::response::Html<String> {
        crate::render_page(&htmx, "T", crate::html! { <p>"x"</p> })
    }
    for recording in [
        crate::server::console::Recording::All,
        crate::server::console::Recording::Off,
    ] {
        let mut server = Server::new(Router::new().route("/page", axum::routing::get(page)));
        server.access_log_recording = recording;
        let app = server
            .into_static_app(SecurityConfig::default(), Environment::Production)
            .unwrap();
        vary_on_hx_request(&app).await;
    }
}

async fn vary_on_hx_request(app: &axum::Router) {
    for htmx in [false, true] {
        let mut request = Request::builder().uri("/page");
        if htmx {
            request = request.header("HX-Request", "true");
        }
        let mut request = request.body(Body::empty()).unwrap();
        request
            .extensions_mut()
            .insert(ConnectInfo(PROXY.parse::<SocketAddr>().unwrap()));
        let response = app.clone().oneshot(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            response.headers().get(axum::http::header::VARY).unwrap(),
            "HX-Request",
            "htmx: {htmx}"
        );
    }
}

#[test]
fn a_missing_static_directory_is_named_in_the_startup_warning() {
    let directory = super::working_static_directory();
    assert!(directory.is_absolute(), "{}", directory.display());
    assert_eq!(
        directory,
        std::env::current_dir().unwrap().join("static"),
        "the working directory's static/"
    );

    let warning = super::missing_static_warning(std::path::Path::new("/srv/app/static"));
    assert!(
        warning.contains("no static directory at /srv/app/static,"),
        "{warning}"
    );
    assert!(warning.contains("/static/htmx-2.0.11.min.js"), "{warning}");
    assert!(
        warning.contains("start the server in the directory"),
        "{warning}"
    );
}

/// Lines this test's thread handed to the access log so far.
fn queued_here() -> u64 {
    crate::server::access_log_writer::QUEUED_HERE.with(std::cell::Cell::get)
}

#[tokio::test]
async fn access_log_off_leaves_the_access_log_out_of_the_stack() {
    use crate::server::console::Recording;
    for (recording, lines) in [
        (Recording::All, 1),
        (Recording::Errors, 0),
        (Recording::Off, 0),
    ] {
        let mut server =
            Server::new(Router::new().route("/plain", axum::routing::get(|| async { "ok" })));
        server.access_log_recording = recording;
        let app = server
            .into_static_app(SecurityConfig::default(), Environment::Production)
            .unwrap();
        let before = queued_here();
        let response = app
            .oneshot(Request::get("/plain").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{recording:?}");
        assert_eq!(queued_here() - before, lines, "{recording:?}");
    }
}

#[tokio::test]
async fn behavior_v13_1_shares_security_config_extension_without_owned_clone() {
    use crate::config::BehaviorVersion;
    use axum::extract::Extension;
    use std::sync::Arc;

    for (behavior, expected) in [
        (BehaviorVersion::V13_0, "owned=true|shared=true"),
        (BehaviorVersion::V13_1, "owned=false|shared=true"),
    ] {
        let app = Server::new(Router::new().route(
            "/check",
            axum::routing::get(
                |owned: Option<Extension<SecurityConfig>>,
                 shared: Option<Extension<Arc<SecurityConfig>>>| async move {
                    format!("owned={}|shared={}", owned.is_some(), shared.is_some())
                },
            ),
        ))
        .into_static_app_with_behavior(SecurityConfig::default(), Environment::Production, behavior)
        .unwrap();
        let response = app
            .oneshot(Request::get("/check").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{behavior:?}");
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(body, expected, "{behavior:?}");
    }
}
