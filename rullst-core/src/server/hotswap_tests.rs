#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::sync::{Arc, Mutex, RwLock};
use std::task::Poll;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use tower_service::Service;

use super::*;

const TEST_RELOAD_TOKEN: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";

fn service(router: axum::Router) -> HotSwapService {
    HotSwapService {
        current_router: Arc::new(RwLock::new(router)),
        active_libraries: Arc::new(Mutex::new(Vec::new())),
        hmr_sender: tokio::sync::broadcast::channel(4).0,
        reload_lock: Arc::new(tokio::sync::Mutex::new(())),
        reload_token: Arc::from(TEST_RELOAD_TOKEN),
        lib_path: "/definitely/missing/rullst-app".to_owned(),
        is_dev: true,
        shield: None,
        limiter: None,
        lifecycle: None,
        trusted_proxy: None,
        machine_endpoints: None,
        access_log_route_paths: false,
        access_log_recording: crate::server::console::Recording::All,
        security: crate::config::SecurityConfig::default(),
        behavior: crate::config::BehaviorVersion::V13_0,
    }
}

async fn body_text(response: axum::response::Response) -> String {
    let body = to_bytes(response.into_body(), 64 * 1024)
        .await
        .expect("bounded response body");
    String::from_utf8(body.to_vec()).expect("UTF-8 fixture response")
}

#[tokio::test]
async fn forwards_normal_requests_and_reports_missing_reload_library() {
    let router = axum::Router::new().route("/ok", axum::routing::get(|| async { "ready" }));
    let mut service = service(router);

    let response = service
        .call(Request::builder().uri("/ok").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_text(response).await, "ready");

    let response = service
        .call(
            Request::builder()
                .method("POST")
                .uri("/_rullst/internal/reload_dylib")
                .header(RELOAD_TOKEN_HEADER, TEST_RELOAD_TOKEN)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(body_text(response).await.contains("Dylib not found"));
    assert!(service.active_libraries.lock().unwrap().is_empty());
}

#[tokio::test]
async fn reload_endpoint_rejects_missing_and_incorrect_tokens() {
    // The same length as the real token, one character different, and the
    // real token with a suffix.
    let same_length = format!("{}0", &TEST_RELOAD_TOKEN[..63]);
    let extended = format!("{TEST_RELOAD_TOKEN}0");
    for token in [
        None,
        Some("incorrect-token"),
        Some(same_length.as_str()),
        Some(extended.as_str()),
    ] {
        let mut service = service(axum::Router::new());
        let mut request = Request::builder()
            .method("POST")
            .uri("/_rullst/internal/reload_dylib");
        if let Some(token) = token {
            request = request.header(RELOAD_TOKEN_HEADER, token);
        }
        let response = service
            .call(request.body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert!(body_text(response).await.is_empty());
    }
}

#[tokio::test]
async fn hmr_channel_is_reserved_and_requires_a_websocket_upgrade() {
    let router = axum::Router::new().route(
        "/_rullst_hmr",
        axum::routing::get(|| async { "application shadow" }),
    );
    let mut service = service(router);
    let response = service
        .call(
            Request::builder()
                .uri("/_rullst_hmr")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(response.status().is_client_error());
    assert!(!body_text(response).await.contains("application shadow"));
}

#[test]
fn retained_library_generation_limit_is_bounded() {
    assert!(!generation_limit_reached(MAX_HOT_RELOAD_GENERATIONS - 1));
    assert!(generation_limit_reached(MAX_HOT_RELOAD_GENERATIONS));
}

#[tokio::test]
async fn poisoned_router_lock_recovers_and_keeps_serving() {
    let router = axum::Router::new().route("/health", axum::routing::get(|| async { "healthy" }));
    let mut service = service(router);
    let current = Arc::clone(&service.current_router);
    let _ = std::thread::spawn(move || {
        let _guard = current.write().unwrap();
        panic!("poison test-only router lock");
    })
    .join();

    let response = service
        .call(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_text(response).await, "healthy");
}

#[tokio::test]
async fn panic_and_cancellation_errors_become_bounded_error_responses() {
    let string_panic = tokio::spawn(async {
        std::panic::panic_any(String::from("owned panic message"));
    })
    .await
    .unwrap_err();
    let response = HotSwapService::handle_panic_error(
        string_panic,
        Default::default(),
        true,
        ("GET", "/probe"),
    )
    .await
    .unwrap();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    let page = body_text(response).await;
    assert!(page.contains("owned panic message"));
    // The prompt quotes the request; this server serves no recorded context.
    assert!(page.contains("Request: GET /probe"), "{page}");
    assert!(!page.contains("/_rullst/errors/") && !page.contains("cargo rullst ai"));

    let opaque_panic = tokio::spawn(async { std::panic::panic_any(7_u8) })
        .await
        .unwrap_err();
    let response =
        HotSwapService::handle_panic_error(opaque_panic, Default::default(), true, ("GET", "/"))
            .await
            .unwrap();
    assert!(
        body_text(response)
            .await
            .contains("Unhandled application panic")
    );

    let cancelled = tokio::spawn(std::future::pending::<()>());
    cancelled.abort();
    let response = HotSwapService::handle_panic_error(
        cancelled.await.unwrap_err(),
        Default::default(),
        true,
        ("GET", "/"),
    )
    .await
    .unwrap();
    assert!(
        body_text(response)
            .await
            .contains("Request task was cancelled or aborted")
    );
}

#[tokio::test]
async fn service_readiness_and_fallback_error_response_are_infallible() {
    let mut service = service(axum::Router::new());
    let readiness = std::future::poll_fn(|context| {
        let result =
            <HotSwapService as Service<axum::extract::Request>>::poll_ready(&mut service, context);
        match result {
            Poll::Ready(result) => Poll::Ready(result),
            Poll::Pending => Poll::Pending,
        }
    })
    .await;
    assert!(readiness.is_ok());

    let response = HotSwapService::handle_oneshot_error().unwrap();
    assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
    assert!(body_text(response).await.is_empty());
}

#[tokio::test]
async fn application_lifecycle_also_gates_hot_swapped_routes() {
    let router = axum::Router::new().route("/ok", axum::routing::get(|| async { "ready" }));
    let mut service = service(router);
    let lifecycle = crate::lifecycle::ApplicationLifecycle::new();
    service.lifecycle = Some(lifecycle.clone());

    let starting = service
        .call(Request::builder().uri("/ok").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(starting.status(), StatusCode::SERVICE_UNAVAILABLE);

    lifecycle.mark_ready().unwrap();
    let ready = service
        .call(Request::builder().uri("/ok").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(ready.status(), StatusCode::OK);

    crate::lifecycle::tests::bounded_begin_draining(&lifecycle).unwrap();
    let draining = service
        .call(Request::builder().uri("/ok").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(draining.status(), StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn escaped_panics_show_details_only_to_loopback_peers() {
    async fn panics() -> &'static str {
        panic!("hot swap secret payload");
    }
    let router = axum::Router::new().route("/panic", axum::routing::get(panics));
    for (peer, host, visible) in [
        ("192.168.1.7:4000", "127.0.0.1:4000", false),
        ("127.0.0.1:4000", "myapp.test", false),
        ("127.0.0.1:4000", "127.0.0.1:4000", true),
    ] {
        let mut connected = ConnectedHotSwap {
            inner: service(router.clone()),
            peer: peer.parse().unwrap(),
        };
        let response = connected
            .call(
                Request::builder()
                    .uri("/panic")
                    .header("host", host)
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(
            body_text(response)
                .await
                .contains("hot swap secret payload"),
            visible,
            "{peer} {host}"
        );
    }
}

#[tokio::test]
async fn machine_endpoint_policy_authenticates_hot_swapped_routes() {
    use crate::security::{MachineEndpoint, MachineEndpointPolicy};
    use axum::http::{Method, header};

    const MACHINE_TOKEN: &str = "hot-reload-machine-token-0123456789abcdef";
    let router = axum::Router::new().route(
        "/webhooks/billing",
        axum::routing::post(|| async { "processed" }),
    );
    let mut service = service(router);
    service.machine_endpoints = Some(
        MachineEndpointPolicy::new(vec![
            MachineEndpoint::bearer(Method::POST, "/webhooks/billing", MACHINE_TOKEN).unwrap(),
        ])
        .unwrap(),
    );
    let request = |authorization: Option<&str>| {
        let mut builder = Request::post("/webhooks/billing");
        if let Some(value) = authorization {
            builder = builder.header(header::AUTHORIZATION, value);
        }
        builder.body(Body::empty()).unwrap()
    };

    for authorization in [None, Some("Bearer wrong-machine-token-0123456789abcdef")] {
        let response = service.call(request(authorization)).await.unwrap();
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert!(!body_text(response).await.contains("processed"));
    }

    let response = service
        .call(request(Some(&format!("Bearer {MACHINE_TOKEN}"))))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_text(response).await, "processed");
}

#[tokio::test]
async fn hmr_websocket_forwards_reload_messages_to_the_browser() {
    use futures_util::StreamExt;
    use tokio_tungstenite::tungstenite::Message;

    let service = service(axum::Router::new());
    let sender = service.hmr_sender.clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let server = tokio::spawn(async move { axum::serve(listener, service).await });
    let deadline = std::time::Duration::from_secs(5);

    let (mut socket, _) = tokio::time::timeout(
        deadline,
        tokio_tungstenite::connect_async(format!("ws://{address}/_rullst_hmr")),
    )
    .await
    .expect("handshake within the deadline")
    .expect("HMR handshake");
    assert_eq!(sender.send("reload".to_string()).unwrap(), 1);
    let message = tokio::time::timeout(deadline, socket.next())
        .await
        .expect("message within the deadline");
    assert!(
        matches!(&message, Some(Ok(Message::Text(text))) if text.as_str() == "reload"),
        "{message:?}"
    );
    server.abort();
}

#[tokio::test]
async fn access_log_off_leaves_the_access_log_out_of_hot_swapped_routes() {
    use crate::server::console::Recording;
    let queued = || crate::server::access_log_writer::QUEUED_HERE.with(std::cell::Cell::get);
    for (recording, lines) in [(Recording::All, 1), (Recording::Off, 0)] {
        let router = axum::Router::new().route("/ok", axum::routing::get(|| async { "ready" }));
        let mut service = service(router);
        service.access_log_recording = recording;
        let before = queued();
        let response = service
            .call(Request::builder().uri("/ok").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK, "{recording:?}");
        assert_eq!(queued() - before, lines, "{recording:?}");
    }
}

/// `cargo rullst dev` logs the requests its security baseline refuses
/// (#845), unless the access log is off.
#[tokio::test]
async fn refused_hot_swapped_requests_are_access_logged() {
    use crate::server::console::Recording;
    let lines =
        || crate::server::access_log_writer::LINES_HERE.with(|lines| lines.borrow().clone());
    for (recording, written) in [(Recording::All, 1), (Recording::Off, 0)] {
        let router =
            axum::Router::new().route("/submit", axum::routing::post(|| async { "saved" }));
        let mut service = service(router);
        service.access_log_recording = recording;
        let before = lines().len();
        let response = service
            .call(Request::post("/submit").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN, "{recording:?}");
        let written_lines = lines()[before..].to_vec();
        assert_eq!(
            written_lines.len(),
            written,
            "{recording:?} {written_lines:?}"
        );
        if let [line] = written_lines.as_slice() {
            assert!(line.starts_with("[HTTP] POST /submit -> 403 ("), "{line}");
            assert!(line.ends_with(" ms) refused by csrf"), "{line}");
        }
    }
}

#[tokio::test]
async fn hot_swapped_routes_run_behind_the_development_security_baseline() {
    let router = axum::Router::new()
        .route(
            "/page",
            axum::routing::get(|| async { axum::response::Html("page") }),
        )
        .route("/write", axum::routing::post(|| async { "written" }));
    let mut service = service(router);
    let page = service
        .call(Request::builder().uri("/page").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(page.status(), StatusCode::OK);
    assert!(
        page.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("'nonce-")
    );
    assert!(
        page.headers()["set-cookie"]
            .to_str()
            .unwrap()
            .starts_with("rullst_csrf=")
    );
    assert!(!page.headers().contains_key("strict-transport-security"));
    let refused = service
        .call(Request::post("/write").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(refused.status(), StatusCode::FORBIDDEN);
    let accepted = service
        .call(
            Request::post("/write")
                .header("cookie", "rullst_csrf=hotswaptesttoken")
                .header("x-csrf-token", "hotswaptesttoken")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(accepted.status(), StatusCode::OK);
}

#[tokio::test]
async fn hotswap_behavior_v13_1_shares_security_config_extension() {
    let router = axum::Router::new().route(
        "/check",
        axum::routing::get(
            |owned: Option<axum::extract::Extension<crate::config::SecurityConfig>>,
             shared: Option<axum::extract::Extension<Arc<crate::config::SecurityConfig>>>| async move {
                format!("owned={}|shared={}", owned.is_some(), shared.is_some())
            },
        ),
    );
    let mut service = service(router);
    service.behavior = crate::config::BehaviorVersion::V13_1;
    let response = service
        .call(Request::get("/check").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(body_text(response).await, "owned=false|shared=true");
}
