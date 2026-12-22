#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::nexus::types::NexusState;
use axum::http::HeaderMap;

#[test]
fn outbox_name_validation_accepts_slugs_and_rejects_invalid_names() {
    for valid in ["billing", "a", "orders_v2", "0-main", &"a".repeat(64)] {
        assert!(validate_outbox_name(valid), "{valid}");
    }
    for invalid in [
        "",
        "-leading-dash",
        "_leading_underscore",
        "Upper",
        "has space",
        "a/b",
        "a..b",
        "a.b",
        &"a".repeat(65),
    ] {
        assert!(!validate_outbox_name(invalid), "{invalid}");
    }
}

#[tokio::test]
async fn disabled_notice_renders_shell_fragment_and_retry_alert() {
    let state = Arc::new(NexusState::new(Vec::new(), "Acme"));
    let full = disabled::page_html(&state, &HeaderMap::new());
    assert!(full.contains("<!DOCTYPE html>"));
    assert!(full.contains("nexus-webhooks"));
    assert!(full.contains("Outgoing webhooks not enabled"));

    let mut hx = HeaderMap::new();
    hx.insert("hx-request", axum::http::HeaderValue::from_static("true"));
    let fragment = disabled::page_html(&state, &hx);
    assert!(!fragment.contains("<!DOCTYPE html>"));
    assert!(fragment.contains("nexus-webhooks"));

    let retry = disabled::retry_html();
    assert!(retry.contains("nexus-alert-err"));
    assert!(retry.contains("nexus-webhooks"));

    let (page_status, axum::response::Html(page_body)) =
        disabled::page(axum::extract::State(state), HeaderMap::new()).await;
    assert_eq!(page_status, axum::http::StatusCode::NOT_FOUND);
    assert!(page_body.contains("nexus-webhooks"));

    let (retry_status, axum::response::Html(retry_body)) = disabled::retry().await;
    assert_eq!(retry_status, axum::http::StatusCode::NOT_FOUND);
    assert!(retry_body.contains("nexus-webhooks"));
}

#[cfg(not(feature = "webhooks"))]
#[tokio::test]
async fn disabled_webhook_routes_return_feature_notice_on_get_and_post() {
    use crate::nexus::{Nexus, NexusVerifiedTls};
    use axum::{
        body::{Body, to_bytes},
        http::{Method, Request, StatusCode, header},
    };
    use base64::Engine as _;
    use tower::ServiceExt;

    const USER: &str = "nexus-disabled-admin";
    const PASS: &str = "unique-disabled-panel-pass-2026!";
    let credentials = base64::engine::general_purpose::STANDARD.encode(format!("{USER}:{PASS}"));
    let make_req = |method: Method, uri: &str| {
        Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, "localhost:3000")
            .header(header::ORIGIN, "http://localhost:3000")
            .header(header::AUTHORIZATION, format!("Basic {credentials}"))
    };
    let with_loopback = |mut req: Request<Body>| {
        req.extensions_mut()
            .insert(NexusVerifiedTls::from_trusted_tls_termination());
        req.extensions_mut()
            .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
                [127, 0, 0, 1],
                45001,
            ))));
        req
    };

    let app = Nexus::new()
        .with_brand("Acme")
        .with_auth(USER, PASS)
        .try_build()
        .unwrap();

    let get_res = app
        .clone()
        .oneshot(with_loopback(
            make_req(Method::GET, "/webhooks")
                .body(Body::empty())
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(get_res.status(), StatusCode::NOT_FOUND);
    let csrf_cookie = get_res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .find_map(|v| v.to_str().ok())
        .and_then(|raw| raw.split(';').next())
        .unwrap()
        .to_string();
    let csrf_value = csrf_cookie
        .strip_prefix("rullst_csrf=")
        .unwrap()
        .to_string();
    let get_body = String::from_utf8(
        to_bytes(get_res.into_body(), 128 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(get_body.contains("Outgoing webhooks not enabled"));
    assert!(get_body.contains("nexus-webhooks"));

    let post_res = app
        .oneshot(with_loopback(
            make_req(Method::POST, "/webhooks/billing/retry")
                .header(header::COOKIE, &csrf_cookie)
                .header("x-csrf-token", &csrf_value)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("delivery_id=msg_1"))
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(post_res.status(), StatusCode::NOT_FOUND);
    let post_body = String::from_utf8(
        to_bytes(post_res.into_body(), 128 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap();
    assert!(post_body.contains("nexus-alert-err"));
    assert!(post_body.contains("nexus-webhooks"));
}

#[cfg(feature = "webhooks")]
mod enabled_tests {
    use super::*;
    use crate::nexus::{Nexus, NexusBuildError, NexusVerifiedTls};
    use axum::{
        body::{Body, to_bytes},
        http::{Request, StatusCode, header},
    };
    use base64::Engine as _;
    use rullst_messaging::{
        MessagingKeyring, MessagingStorageKey, SystemClock,
        webhooks::{
            WebhookConfig, WebhookDeliveryState, WebhookDestination, WebhookError, WebhookOutbox,
            WebhookSigningKey,
        },
    };
    use std::path::PathBuf;
    use tower::ServiceExt;

    fn test_outbox_path(label: &str) -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "rullst-nexus-webhooks-{label}-{}-{nonce}.sqlite",
            std::process::id()
        ))
    }

    async fn open_test_outbox(label: &str, namespace: &str) -> (WebhookOutbox, PathBuf) {
        let path = test_outbox_path(label);
        let url = format!("sqlite://{}?mode=rwc", path.display());
        let dest = WebhookDestination::loopback_test("http://127.0.0.1:9/hook").unwrap();
        let config = WebhookConfig::new(namespace, dest, 100).unwrap();
        let signing = WebhookSigningKey::new("k1", "mock_test_key").unwrap();
        let keyring =
            MessagingKeyring::new(MessagingStorageKey::try_new("s1", [0x22_u8; 32]).unwrap());
        let outbox = WebhookOutbox::open(url, config, signing, keyring, SystemClock)
            .await
            .unwrap();
        (outbox, path)
    }

    fn cleanup_sqlite(path: &std::path::Path) {
        for suffix in ["", "-wal", "-shm"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }

    const TEST_USER: &str = "nexus-webhook-admin";
    const TEST_PASS: &str = "unique-webhook-panel-pass-2026!";

    fn local_request(method: axum::http::Method, uri: &str) -> axum::http::request::Builder {
        let credentials =
            base64::engine::general_purpose::STANDARD.encode(format!("{TEST_USER}:{TEST_PASS}"));
        Request::builder()
            .method(method)
            .uri(uri)
            .header(header::HOST, "localhost:3000")
            .header(header::ORIGIN, "http://localhost:3000")
            .header(header::AUTHORIZATION, format!("Basic {credentials}"))
    }

    fn with_loopback(mut req: Request<Body>) -> Request<Body> {
        req.extensions_mut()
            .insert(NexusVerifiedTls::from_trusted_tls_termination());
        req.extensions_mut()
            .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
                [127, 0, 0, 1],
                45000,
            ))));
        req
    }

    #[test]
    fn helpers_cover_delivery_id_state_badges_and_error_mapping() {
        assert!(handlers::valid_delivery_id("msg_123-abc"));
        assert!(!handlers::valid_delivery_id(""));
        assert!(!handlers::valid_delivery_id("bad id"));
        assert!(!handlers::valid_delivery_id("bad\nid"));
        assert!(!handlers::valid_delivery_id(&"x".repeat(129)));

        assert_eq!(
            views::state_badge(WebhookDeliveryState::Pending),
            ("Pending", "nexus-badge-pending")
        );
        assert_eq!(
            views::state_badge(WebhookDeliveryState::InFlight),
            ("In Flight", "nexus-badge-tokio")
        );
        assert_eq!(
            views::state_badge(WebhookDeliveryState::Delivered),
            ("Delivered", "nexus-badge-verified")
        );
        assert_eq!(
            views::state_badge(WebhookDeliveryState::DeadLettered),
            ("Dead Letter", "nexus-badge-dead")
        );
        assert_eq!(
            views::state_badge(WebhookDeliveryState::Cancelled),
            ("Cancelled", "nexus-badge-cancelled")
        );

        assert_eq!(
            handlers::retry_error_response(&WebhookError::InvalidInput("x")).0,
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            handlers::retry_error_response(&WebhookError::InvalidLease).0,
            StatusCode::CONFLICT
        );
        assert_eq!(
            handlers::retry_error_response(&WebhookError::Timeout).0,
            StatusCode::GATEWAY_TIMEOUT
        );
        assert_eq!(
            handlers::retry_error_response(&WebhookError::Storage).0,
            StatusCode::INTERNAL_SERVER_ERROR
        );
    }

    #[tokio::test]
    async fn registry_rejects_invalid_duplicate_and_excess_outboxes() {
        let (outbox, path) = open_test_outbox("registry", "billing").await;
        assert!(matches!(
            WebhookRegistry::try_new(vec![("Bad Name".into(), None, outbox.clone())]),
            Err(NexusBuildError::InvalidWebhookOutbox)
        ));
        assert!(matches!(
            WebhookRegistry::try_new(vec![
                ("billing".into(), None, outbox.clone()),
                ("billing".into(), None, outbox.clone()),
            ]),
            Err(NexusBuildError::InvalidWebhookOutbox)
        ));
        let empty_registry = WebhookRegistry::try_new(Vec::new()).unwrap();
        assert_eq!(empty_registry.len(), 0);
        let at_limit: Vec<_> = (0..MAX_WEBHOOK_OUTBOXES)
            .map(|i| (format!("outbox-{i}"), None, outbox.clone()))
            .collect();
        let exact = WebhookRegistry::try_new(at_limit).unwrap();
        assert_eq!(exact.len(), MAX_WEBHOOK_OUTBOXES);
        let too_many: Vec<_> = (0..=MAX_WEBHOOK_OUTBOXES)
            .map(|i| (format!("outbox-{i}"), None, outbox.clone()))
            .collect();
        assert!(matches!(
            WebhookRegistry::try_new(too_many),
            Err(NexusBuildError::InvalidWebhookOutbox)
        ));
        let valid =
            WebhookRegistry::try_new(vec![("billing".into(), None, outbox.clone())]).unwrap();
        assert_eq!(valid.len(), 1);
        assert!(valid.get("billing", TenantScope::Untenanted).is_some());
        assert!(valid.get("missing", TenantScope::Untenanted).is_none());
        let empty_html = views::render_webhooks_content(&[], None, None);
        assert!(empty_html.contains("0 Outboxes"));
        assert!(empty_html.contains("No outgoing webhook outboxes attached"));
        outbox.close().await;
        cleanup_sqlite(&path);
    }

    #[tokio::test]
    async fn webhooks_panel_renders_live_status_and_retries_dead_letters() {
        let (outbox, path) = open_test_outbox("flow", "billing").await;

        let pending_receipt = outbox
            .enqueue(
                "evt-pending",
                "invoice.created",
                br#"{"secret":"never-shown"}"#.to_vec(),
            )
            .await
            .unwrap();
        let dead_receipt = outbox
            .enqueue(
                "evt-dead",
                "invoice.failed",
                br#"{"secret":"also-hidden"}"#.to_vec(),
            )
            .await
            .unwrap();
        let cancelled_receipt = outbox
            .enqueue("evt-cancel", "invoice.voided", br#"{}"#.to_vec())
            .await
            .unwrap();
        outbox
            .cancel(cancelled_receipt.id().as_str())
            .await
            .unwrap();

        // Mark `dead_receipt` as dead-lettered directly in the outbox SQLite file
        // so the panel observes a real dead letter without needing an HTTP receiver.
        {
            let pool =
                rullst_orm::_sqlx::SqlitePool::connect(&format!("sqlite://{}", path.display()))
                    .await
                    .unwrap();
            rullst_orm::_sqlx::query(
                "UPDATE rullst_messaging_deliveries
                 SET state = 'dead', available_at_ms = NULL, ack_token = NULL,
                     consumer_name = NULL, lease_expires_at_ms = NULL,
                     attempt = 10, failure_code = 'webhook.receiver_500',
                     dead_lettered_at_ms = 1700000000000
                 WHERE sequence IN (
                     SELECT sequence FROM rullst_messaging_messages WHERE message_id = ?
                 )",
            )
            .bind(dead_receipt.id().as_str())
            .execute(&pool)
            .await
            .unwrap();
            pool.close().await;
        }

        let app = Nexus::new()
            .with_brand("Acme")
            .with_auth(TEST_USER, TEST_PASS)
            .with_webhook_outbox("billing", outbox.clone())
            .try_build()
            .unwrap();

        // 1. GET /webhooks renders live counts, recent deliveries, CSRF token, and zero secrets/inline styles.
        let get_res = app
            .clone()
            .oneshot(with_loopback(
                local_request(axum::http::Method::GET, "/webhooks")
                    .body(Body::empty())
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(get_res.status(), StatusCode::OK);
        let csrf_cookie = get_res
            .headers()
            .get_all(header::SET_COOKIE)
            .iter()
            .find_map(|v| v.to_str().ok())
            .and_then(|raw| raw.split(';').next())
            .unwrap()
            .to_string();
        let csrf_value = csrf_cookie
            .strip_prefix("rullst_csrf=")
            .unwrap()
            .to_string();

        let body = to_bytes(get_res.into_body(), 256 * 1024).await.unwrap();
        let html = String::from_utf8(body.to_vec()).unwrap();
        assert!(html.contains("Outgoing Webhooks"));
        assert!(html.contains("1 Outbox"));
        assert!(html.contains("Queued for dispatch"));
        assert!(html.contains("Leased by a worker"));
        assert!(html.contains("Acknowledged by receiver"));
        assert!(html.contains("Dead Letters"));
        // The count includes dead letters whose window has ended.
        assert!(html.contains("Retry within the delivery window"));
        assert!(html.contains("Permanently fenced"));
        assert!(html.contains("invoice.created"));
        assert!(html.contains("invoice.failed"));
        assert!(html.contains("invoice.voided"));
        assert!(html.contains("webhook.receiver_500"));
        assert!(html.contains(pending_receipt.id().as_str()));
        assert!(html.contains(dead_receipt.id().as_str()));
        // Payloads and destination URLs must NEVER appear in Nexus HTML.
        assert!(!html.contains("never-shown"));
        assert!(!html.contains("also-hidden"));
        assert!(!html.contains("127.0.0.1:9"));
        // Strict CSP hygiene: no inline style attributes or script tags.
        assert!(!html.contains(" style=\""));
        assert!(!html.contains("<style"));
        // Only the dead-lettered delivery gets a Retry form.
        assert_eq!(html.matches("/nexus/webhooks/billing/retry").count(), 2);

        // 2. POST retry without CSRF fails closed (403).
        let no_csrf = app
            .clone()
            .oneshot(with_loopback(
                local_request(axum::http::Method::POST, "/webhooks/billing/retry")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from(format!(
                        "delivery_id={}",
                        dead_receipt.id().as_str()
                    )))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(no_csrf.status(), StatusCode::FORBIDDEN);

        // 3. POST retry with valid CSRF re-queues the dead-lettered delivery.
        let retry_res = app
            .clone()
            .oneshot(with_loopback(
                local_request(axum::http::Method::POST, "/webhooks/billing/retry")
                    .header(header::COOKIE, &csrf_cookie)
                    .header("x-csrf-token", &csrf_value)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from(format!(
                        "delivery_id={}",
                        dead_receipt.id().as_str()
                    )))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(retry_res.status(), StatusCode::OK);
        let retry_html = String::from_utf8(
            to_bytes(retry_res.into_body(), 256 * 1024)
                .await
                .unwrap()
                .to_vec(),
        )
        .unwrap();
        assert!(retry_html.contains("Queued delivery"));
        let summary_after = outbox.delivery_summary().await.unwrap();
        assert_eq!(summary_after.dead_lettered(), 0);
        assert_eq!(summary_after.pending(), 2);
        assert_eq!(summary_after.cancelled(), 1);

        // 4. Retrying a cancelled delivery returns 409 Conflict and never revives it.
        let retry_cancelled = app
            .clone()
            .oneshot(with_loopback(
                local_request(axum::http::Method::POST, "/webhooks/billing/retry")
                    .header(header::COOKIE, &csrf_cookie)
                    .header("x-csrf-token", &csrf_value)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from(format!(
                        "delivery_id={}",
                        cancelled_receipt.id().as_str()
                    )))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(retry_cancelled.status(), StatusCode::CONFLICT);
        assert_eq!(outbox.delivery_summary().await.unwrap().cancelled(), 1);

        // 4b. Outbox limit bounds (0 and 101 rejected by WebhookOutbox::recent_deliveries).
        assert!(matches!(
            outbox.recent_deliveries(0).await,
            Err(WebhookError::InvalidInput("delivery limit"))
        ));
        assert!(matches!(
            outbox.recent_deliveries(101).await,
            Err(WebhookError::InvalidInput("delivery limit"))
        ));
        assert_eq!(outbox.recent_deliveries(10).await.unwrap().len(), 3);
        assert_eq!(outbox.namespace(), "billing");

        // 5. Unknown outbox returns 404.
        let unknown = app
            .oneshot(with_loopback(
                local_request(axum::http::Method::POST, "/webhooks/missing/retry")
                    .header(header::COOKIE, &csrf_cookie)
                    .header("x-csrf-token", &csrf_value)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("delivery_id=msg_1"))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(unknown.status(), StatusCode::NOT_FOUND);

        outbox.close().await;
        cleanup_sqlite(&path);
    }
}
