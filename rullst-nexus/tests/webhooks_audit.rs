#![cfg(all(
    feature = "webhooks",
    not(all(feature = "strict-mysql", not(feature = "strict-postgres")))
))]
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

async fn webhook_retry_audits() -> usize {
    recent_nexus_audits(100, None)
        .await
        .unwrap()
        .iter()
        .filter(|row| row.action == "webhook_retry")
        .count()
}

/// Makes every insert into `rullst_nexus_audits` fail while the table stays
/// readable, as a full disk or a lost connection would after the check.
async fn refuse_audit_inserts(refuse: bool) {
    let pool = rullst_orm::Orm::try_pool().unwrap();
    let postgres = rullst_orm::Orm::try_driver().unwrap() == "postgres";
    let statements: &[&str] = match (refuse, postgres) {
        (true, false) => &[
            "CREATE TRIGGER refuse_audit BEFORE INSERT ON rullst_nexus_audits \
             BEGIN SELECT RAISE(ABORT, 'audit refused'); END",
        ],
        (false, false) => &["DROP TRIGGER refuse_audit"],
        (true, true) => &[
            "CREATE FUNCTION refuse_audit() RETURNS trigger LANGUAGE plpgsql \
             AS $$ BEGIN RAISE EXCEPTION 'audit refused'; END $$",
            "CREATE TRIGGER refuse_audit BEFORE INSERT ON rullst_nexus_audits \
             FOR EACH ROW EXECUTE FUNCTION refuse_audit()",
        ],
        (false, true) => &[
            "DROP TRIGGER refuse_audit ON rullst_nexus_audits",
            "DROP FUNCTION refuse_audit()",
        ],
    };
    for statement in statements {
        rullst_orm::_sqlx::query(*statement)
            .execute(pool)
            .await
            .unwrap();
    }
}

async fn exercise_webhook_audit(orm_url: &str) {
    rullst_orm::Orm::init(orm_url).await.unwrap();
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
        .clone()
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

    // 3. An audit row that cannot be written leaves the delivery dead: the
    // row is written before the retry, which then never runs (RSR-SN-06).
    let third = outbox
        .enqueue("evt-3", "invoice.failed", br#"{}"#.to_vec())
        .await
        .unwrap();
    mark_dead(&path, third.id().as_str()).await;
    let dead = outbox.delivery_summary().await.unwrap().dead_lettered();
    refuse_audit_inserts(true).await;
    let retry = |id: String| {
        let app = audited.clone();
        let (cookie, token) = (csrf_cookie.clone(), csrf_value.clone());
        async move {
            app.oneshot(with_loopback(
                authed_request(Method::POST, "/webhooks/billing/retry")
                    .header(header::COOKIE, cookie)
                    .header("x-csrf-token", token)
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from(format!("delivery_id={id}")))
                    .unwrap(),
            ))
            .await
            .unwrap()
            .status()
        }
    };
    assert_eq!(
        retry(third.id().as_str().to_string()).await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        outbox.delivery_summary().await.unwrap().dead_lettered(),
        dead
    );
    assert_eq!(webhook_retry_audits().await, 1);
    refuse_audit_inserts(false).await;

    // 4. A retry the outbox refuses (the delivery is no longer dead) rolls
    // its audit row back.
    assert_eq!(
        retry(second.id().as_str().to_string()).await,
        StatusCode::CONFLICT
    );
    assert_eq!(webhook_retry_audits().await, 1);

    // 5. With the audit store writable again, the same retry is queued and
    // audited.
    assert_eq!(retry(third.id().as_str().to_string()).await, StatusCode::OK);
    assert_eq!(
        outbox.delivery_summary().await.unwrap().dead_lettered(),
        dead - 1
    );
    assert_eq!(webhook_retry_audits().await, 2);

    // 6. The audit row of a retry in a tenant's outbox records that tenant.
    let fourth = outbox
        .enqueue("evt-4", "invoice.failed", br#"{}"#.to_vec())
        .await
        .unwrap();
    mark_dead(&path, fourth.id().as_str()).await;
    let tenant_app = Nexus::new()
        .with_auth(USER, PASS)
        .with_required_audit()
        .with_tenant_webhook_outbox("billing", "acme", outbox.clone())
        .try_build()
        .unwrap();
    let mut request = with_loopback(
        authed_request(Method::POST, "/webhooks/billing/retry")
            .header(header::COOKIE, &csrf_cookie)
            .header("x-csrf-token", &csrf_value)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(format!("delivery_id={}", fourth.id().as_str())))
            .unwrap(),
    );
    request
        .extensions_mut()
        .insert(rullst_core::security::TenantContext::try_new("acme").unwrap());
    assert_eq!(
        tenant_app.oneshot(request).await.unwrap().status(),
        StatusCode::OK
    );
    let tenant_rows = recent_nexus_audits(100, Some("acme")).await.unwrap();
    assert_eq!(tenant_rows.len(), 1);
    assert_eq!(tenant_rows[0].action, "webhook_retry");
    assert_eq!(tenant_rows[0].tenant_id.as_deref(), Some("acme"));

    outbox.close().await;
    cleanup_sqlite(&path);
}

#[cfg(feature = "strict-postgres")]
#[tokio::test]
async fn webhook_retry_records_audit_row_only_when_required_audit_is_enabled() {
    use testcontainers::{ImageExt, runners::AsyncRunner};
    use testcontainers_modules::postgres::Postgres;

    let container = match Postgres::default().with_tag("15").start().await {
        Ok(container) => container,
        Err(error) => {
            if std::env::var("RULLST_REQUIRE_TESTCONTAINERS").as_deref() == Ok("true") {
                panic!("PostgreSQL testcontainer is required but failed to start: {error}");
            }
            eprintln!("skipping PostgreSQL Nexus webhook audit test: {error}");
            return;
        }
    };
    let host = container.get_host().await.expect("PostgreSQL host");
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("PostgreSQL port");
    let orm_url = format!("postgres://postgres:postgres@{host}:{port}/postgres");
    exercise_webhook_audit(&orm_url).await;
}

#[cfg(not(feature = "strict-postgres"))]
#[tokio::test]
async fn webhook_retry_records_audit_row_only_when_required_audit_is_enabled() {
    let orm_path = temp_sqlite_path("orm");
    let orm_url = format!("sqlite://{}?mode=rwc", orm_path.display());
    exercise_webhook_audit(&orm_url).await;
    cleanup_sqlite(&orm_path);
}
