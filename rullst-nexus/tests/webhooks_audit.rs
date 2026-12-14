#![cfg(feature = "webhooks")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use base64::Engine as _;
use rullst_messaging::{
    MessagingKeyring, MessagingStorageKey, SystemClock,
    webhooks::{WebhookConfig, WebhookDestination, WebhookOutbox, WebhookSigningKey},
};
use rullst_nexus::{Nexus, NexusVerifiedTls, create_nexus_audit_table, recent_nexus_audits};
use std::path::PathBuf;
use tower::ServiceExt;

const USER: &str = "nexus-audit-admin";
const PASS: &str = "unique-webhook-audit-pass-2026!";

fn temp_sqlite_path(label: &str) -> PathBuf {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "rullst-nexus-webhooks-audit-{label}-{}-{nonce}.sqlite",
        std::process::id()
    ))
}

fn cleanup_sqlite(path: &std::path::Path) {
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
}

fn authed_request(method: Method, uri: &str) -> axum::http::request::Builder {
    let credentials = base64::engine::general_purpose::STANDARD.encode(format!("{USER}:{PASS}"));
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
            45010,
        ))));
    req
}

async fn mark_dead(path: &std::path::Path, message_id: &str) {
    let pool = rullst_orm::_sqlx::SqlitePool::connect(&format!("sqlite://{}", path.display()))
        .await
        .unwrap();
    rullst_orm::_sqlx::query(
        "UPDATE rullst_messaging_deliveries
         SET state = 'dead', available_at_ms = NULL, ack_token = NULL,
             consumer_name = NULL, lease_expires_at_ms = NULL,
             attempt = 3, failure_code = 'webhook.receiver_500',
             dead_lettered_at_ms = 1700000000000
         WHERE sequence IN (
             SELECT sequence FROM rullst_messaging_messages WHERE message_id = ?
         )",
    )
    .bind(message_id)
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;
}

#[tokio::test]
async fn webhook_retry_records_audit_row_only_when_required_audit_is_enabled() {
    let orm_path = temp_sqlite_path("orm");
    let orm_url = format!("sqlite://{}?mode=rwc", orm_path.display());
    rullst_orm::Orm::init(&orm_url).await.unwrap();
    create_nexus_audit_table().await.unwrap();

    let path = temp_sqlite_path("required");
    let url = format!("sqlite://{}?mode=rwc", path.display());
    let dest = WebhookDestination::loopback_test("http://127.0.0.1:9/hook").unwrap();
    let config = WebhookConfig::new("audit-ns", dest, 100).unwrap();
    let signing = WebhookSigningKey::new("k1", "mock_test_key").unwrap();
    let keyring = MessagingKeyring::new(MessagingStorageKey::try_new("s1", [0x33_u8; 32]).unwrap());
    let outbox = WebhookOutbox::open(url, config, signing, keyring, SystemClock)
        .await
        .unwrap();

    let first = outbox
        .enqueue("evt-1", "invoice.failed", br#"{}"#.to_vec())
        .await
        .unwrap();
    let second = outbox
        .enqueue("evt-2", "invoice.failed", br#"{}"#.to_vec())
        .await
        .unwrap();
    mark_dead(&path, first.id().as_str()).await;
    mark_dead(&path, second.id().as_str()).await;

    // 1. Default BestEffort audit policy does not write an audit row on retry.
    let unaudited = Nexus::new()
        .with_auth(USER, PASS)
        .with_webhook_outbox("billing", outbox.clone())
        .try_build()
        .unwrap();
    let get_res = unaudited
        .clone()
        .oneshot(with_loopback(
            authed_request(Method::GET, "/webhooks")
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

    let retry_unaudited = unaudited
        .oneshot(with_loopback(
            authed_request(Method::POST, "/webhooks/billing/retry")
                .header(header::COOKIE, &csrf_cookie)
                .header("x-csrf-token", &csrf_value)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("delivery_id={}", first.id().as_str())))
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(retry_unaudited.status(), StatusCode::OK);
    let audits_before = recent_nexus_audits(10, None).await.unwrap();
    assert!(
        audits_before
            .iter()
            .all(|row| row.action != "webhook_retry"),
        "BestEffort policy must not write a required-audit row"
    );

    // 2. Required audit policy writes a webhook_retry row into rullst_nexus_audits.
    let audited = Nexus::new()
        .with_auth(USER, PASS)
        .with_required_audit()
        .with_webhook_outbox("billing", outbox.clone())
        .try_build()
        .unwrap();
    let retry_audited = audited
        .oneshot(with_loopback(
            authed_request(Method::POST, "/webhooks/billing/retry")
                .header(header::COOKIE, &csrf_cookie)
                .header("x-csrf-token", &csrf_value)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("delivery_id={}", second.id().as_str())))
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(retry_audited.status(), StatusCode::OK);

    let audits_after = recent_nexus_audits(10, None).await.unwrap();
    let recorded = audits_after
        .iter()
        .find(|row| row.action == "webhook_retry")
        .expect("Required audit policy must record webhook_retry row");
    assert_eq!(recorded.table_name, "rullst_webhooks");
    assert_eq!(recorded.record_count, 1);

    outbox.close().await;
    cleanup_sqlite(&path);
    cleanup_sqlite(&orm_path);
}
