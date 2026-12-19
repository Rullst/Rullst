//! Tenant scoping of the webhooks panel and the delivery window of its Retry.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::{TenantScope, WebhookRegistry};
use crate::nexus::{Nexus, NexusBuildError, NexusVerifiedTls};
use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use base64::Engine as _;
use rullst_core::security::{TenantContext, TenantMembership};
use rullst_messaging::{
    MessagingKeyring, MessagingStorageKey, SystemClock,
    webhooks::{WebhookConfig, WebhookDestination, WebhookOutbox, WebhookSigningKey},
};
use std::path::{Path, PathBuf};
use tower::ServiceExt;

const USER: &str = "nexus-tenant-webhook-admin";
const PASS: &str = "unique-tenant-webhook-pass-2026!";

struct Fixture {
    outbox: WebhookOutbox,
    path: PathBuf,
    dead_id: String,
}

/// An outbox holding one dead-lettered delivery, published `age_ms` ago.
async fn outbox_with_dead_letter(label: &str, age_ms: i64) -> Fixture {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!(
        "rullst-nexus-tenant-webhooks-{label}-{}-{nonce}.sqlite",
        std::process::id()
    ));
    let url = format!("sqlite://{}?mode=rwc", path.display());
    let dest = WebhookDestination::loopback_test("http://127.0.0.1:9/hook").unwrap();
    let config = WebhookConfig::new(label, dest, 100).unwrap();
    let signing = WebhookSigningKey::new("k1", "mock_test_key").unwrap();
    let keyring = MessagingKeyring::new(MessagingStorageKey::try_new("s1", [0x33; 32]).unwrap());
    let outbox = WebhookOutbox::open(url, config, signing, keyring, SystemClock)
        .await
        .unwrap();
    let receipt = outbox
        .enqueue(
            format!("evt-{label}"),
            format!("{label}.failed"),
            b"{}".to_vec(),
        )
        .await
        .unwrap();
    let dead_id = receipt.id().as_str().to_owned();
    let pool = rullst_orm::_sqlx::SqlitePool::connect(&format!("sqlite://{}", path.display()))
        .await
        .unwrap();
    rullst_orm::_sqlx::query(
        "UPDATE rullst_messaging_deliveries
         SET state = 'dead', available_at_ms = NULL, ack_token = NULL, consumer_name = NULL,
             lease_expires_at_ms = NULL, attempt = 10, failure_code = 'webhook.receiver_500',
             dead_lettered_at_ms = 1700000000000
         WHERE sequence IN (SELECT sequence FROM rullst_messaging_messages WHERE message_id = ?)",
    )
    .bind(&dead_id)
    .execute(&pool)
    .await
    .unwrap();
    rullst_orm::_sqlx::query(
        "UPDATE rullst_messaging_messages SET published_at_ms = published_at_ms - ?
         WHERE message_id = ?",
    )
    .bind(age_ms)
    .bind(&dead_id)
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;
    Fixture {
        outbox,
        path,
        dead_id,
    }
}

async fn close(fixture: Fixture) {
    fixture.outbox.close().await;
    remove_sqlite(&fixture.path);
}

fn remove_sqlite(path: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
}

/// The trusted tenant extensions a request carries.
#[derive(Clone, Copy)]
enum Who<'a> {
    /// No tenant machinery at all.
    Nobody,
    /// A selected `TenantContext`.
    Tenant(&'a str),
    /// A `TenantMembership` of these tenants without a selected context.
    MemberOf(&'a [&'a str]),
    /// A membership with this tenant selected as its `TenantContext`.
    Selected(&'a str, &'a [&'a str]),
}

impl<'a> From<Option<&'a str>> for Who<'a> {
    fn from(tenant: Option<&'a str>) -> Self {
        tenant.map_or(Self::Nobody, Self::Tenant)
    }
}

fn request(method: Method, uri: &str, who: Who<'_>, body: Body) -> Request<Body> {
    let credentials = base64::engine::general_purpose::STANDARD.encode(format!("{USER}:{PASS}"));
    let mut request = Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, "localhost:3000")
        .header(header::ORIGIN, "http://localhost:3000")
        .header(header::AUTHORIZATION, format!("Basic {credentials}"))
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(body)
        .unwrap();
    request
        .extensions_mut()
        .insert(NexusVerifiedTls::from_trusted_tls_termination());
    request
        .extensions_mut()
        .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
            [127, 0, 0, 1],
            45002,
        ))));
    match who {
        Who::Nobody => {}
        Who::Tenant(tenant) => {
            request
                .extensions_mut()
                .insert(TenantContext::try_new(tenant).unwrap());
        }
        Who::MemberOf(tenants) => {
            request
                .extensions_mut()
                .insert(TenantMembership::try_new(tenants.iter().copied()).unwrap());
        }
        Who::Selected(tenant, tenants) => {
            let extensions = request.extensions_mut();
            extensions.insert(TenantMembership::try_new(tenants.iter().copied()).unwrap());
            extensions.insert(TenantContext::try_new(tenant).unwrap());
        }
    }
    request
}

/// The panel HTML and the CSRF cookie of a GET as `tenant`.
async fn page<'a>(app: &Router, who: impl Into<Who<'a>>) -> (String, String) {
    let response = app
        .clone()
        .oneshot(request(Method::GET, "/webhooks", who.into(), Body::empty()))
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let cookie = response
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .find_map(|value| value.to_str().ok())
        .and_then(|raw| raw.split(';').next())
        .unwrap()
        .to_string();
    let body = to_bytes(response.into_body(), 256 * 1024).await.unwrap();
    (String::from_utf8(body.to_vec()).unwrap(), cookie)
}

async fn retry<'a>(
    app: &Router,
    who: impl Into<Who<'a>>,
    cookie: &str,
    outbox: &str,
    delivery_id: &str,
) -> StatusCode {
    let mut request = request(
        Method::POST,
        &format!("/webhooks/{outbox}/retry"),
        who.into(),
        Body::from(format!("delivery_id={delivery_id}")),
    );
    let headers = request.headers_mut();
    headers.insert(header::COOKIE, cookie.parse().unwrap());
    headers.insert(
        "x-csrf-token",
        cookie
            .strip_prefix("rullst_csrf=")
            .unwrap()
            .parse()
            .unwrap(),
    );
    app.clone().oneshot(request).await.unwrap().status()
}

async fn dead_letters(outbox: &WebhookOutbox) -> u64 {
    outbox.delivery_summary().await.unwrap().dead_lettered()
}

#[tokio::test]
async fn a_tenant_sees_and_retries_only_its_own_outbox() {
    let acme = outbox_with_dead_letter("acme", 0).await;
    let globex = outbox_with_dead_letter("globex", 0).await;
    let platform = outbox_with_dead_letter("platform", 0).await;
    let app = Nexus::new()
        .with_auth(USER, PASS)
        .with_tenant_webhook_outbox("acme-hooks", "acme", acme.outbox.clone())
        .with_tenant_webhook_outbox("globex-hooks", "globex", globex.outbox.clone())
        .with_webhook_outbox("platform-hooks", platform.outbox.clone())
        .try_build()
        .unwrap();

    let (html, cookie) = page(&app, Some("acme")).await;
    assert!(html.contains(&acme.dead_id));
    assert!(html.contains("/nexus/webhooks/acme-hooks/retry"));
    for hidden in [&globex.dead_id, &platform.dead_id] {
        assert!(!html.contains(hidden.as_str()));
    }
    assert!(!html.contains("globex"));
    assert!(!html.contains("platform"));
    assert!(html.contains("1 Outbox"));

    let (html, _) = page(&app, None).await;
    assert!(html.contains(&platform.dead_id));
    assert!(!html.contains(&acme.dead_id));
    assert!(!html.contains(&globex.dead_id));

    // Another tenant's outbox is unknown, by name or through its own outbox.
    assert_eq!(
        retry(&app, Some("acme"), &cookie, "globex-hooks", &globex.dead_id).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        retry(
            &app,
            Some("acme"),
            &cookie,
            "platform-hooks",
            &platform.dead_id
        )
        .await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        retry(&app, Some("acme"), &cookie, "acme-hooks", &globex.dead_id).await,
        StatusCode::CONFLICT
    );
    assert_eq!(
        retry(&app, None, &cookie, "acme-hooks", &acme.dead_id).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        retry(
            &app,
            Some("globe"),
            &cookie,
            "globex-hooks",
            &globex.dead_id
        )
        .await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(dead_letters(&globex.outbox).await, 1);
    assert_eq!(dead_letters(&platform.outbox).await, 1);
    assert_eq!(dead_letters(&acme.outbox).await, 1);

    // Each tenant retries its own dead letter.
    assert_eq!(
        retry(&app, Some("acme"), &cookie, "acme-hooks", &acme.dead_id).await,
        StatusCode::OK
    );
    assert_eq!(dead_letters(&acme.outbox).await, 0);
    assert_eq!(dead_letters(&globex.outbox).await, 1);
    assert_eq!(
        retry(
            &app,
            Some("globex"),
            &cookie,
            "globex-hooks",
            &globex.dead_id
        )
        .await,
        StatusCode::OK
    );
    assert_eq!(dead_letters(&globex.outbox).await, 0);
    assert_eq!(
        retry(&app, None, &cookie, "platform-hooks", &platform.dead_id).await,
        StatusCode::OK
    );

    for fixture in [acme, globex, platform] {
        close(fixture).await;
    }
}

#[tokio::test]
async fn a_membership_without_a_selected_tenant_sees_and_retries_nothing() {
    let acme = outbox_with_dead_letter("member-acme", 0).await;
    let platform = outbox_with_dead_letter("member-platform", 0).await;
    let app = Nexus::new()
        .with_auth(USER, PASS)
        .with_tenant_webhook_outbox("acme-hooks", "acme", acme.outbox.clone())
        .with_webhook_outbox("platform-hooks", platform.outbox.clone())
        .try_build()
        .unwrap();
    // A member of two tenants without a default has no `TenantContext`.
    let member = Who::MemberOf(&["acme", "globex"]);

    let (html, cookie) = page(&app, member).await;
    assert!(html.contains("0 Outboxes"));
    for hidden in [&acme.dead_id, &platform.dead_id] {
        assert!(!html.contains(hidden.as_str()));
    }
    assert!(!html.contains("/retry"));
    for (outbox, id) in [
        ("acme-hooks", &acme.dead_id),
        ("platform-hooks", &platform.dead_id),
    ] {
        assert_eq!(
            retry(&app, member, &cookie, outbox, id).await,
            StatusCode::NOT_FOUND
        );
    }
    assert_eq!(dead_letters(&acme.outbox).await, 1);
    assert_eq!(dead_letters(&platform.outbox).await, 1);

    // Without any tenant machinery the untenanted outbox stays reachable,
    // and with the selected tenant its own outbox.
    let (html, _) = page(&app, None).await;
    assert!(html.contains(&platform.dead_id));
    assert!(!html.contains(&acme.dead_id));
    let (html, _) = page(&app, Some("acme")).await;
    assert!(html.contains(&acme.dead_id));
    assert!(!html.contains(&platform.dead_id));
    let selected = Who::Selected("acme", &["acme", "globex"]);
    let (html, _) = page(&app, selected).await;
    assert!(html.contains(&acme.dead_id));
    assert!(!html.contains(&platform.dead_id));
    assert_eq!(
        retry(&app, selected, &cookie, "acme-hooks", &acme.dead_id).await,
        StatusCode::OK
    );
    assert_eq!(dead_letters(&acme.outbox).await, 0);

    close(acme).await;
    close(platform).await;
}

#[tokio::test]
async fn a_dead_letter_past_its_delivery_window_has_no_retry() {
    // The default window is 24 hours from publication.
    let expired = outbox_with_dead_letter("expired", 86_400_000).await;
    let fresh = outbox_with_dead_letter("fresh", 86_400_000 - 600_000).await;
    let app = Nexus::new()
        .with_auth(USER, PASS)
        .with_webhook_outbox("expired", expired.outbox.clone())
        .with_webhook_outbox("fresh", fresh.outbox.clone())
        .try_build()
        .unwrap();

    let (html, cookie) = page(&app, None).await;
    assert!(html.contains(&expired.dead_id));
    assert!(html.contains(&fresh.dead_id));
    assert!(!html.contains("/nexus/webhooks/expired/retry"));
    assert_eq!(html.matches("/nexus/webhooks/fresh/retry").count(), 2);

    assert_eq!(
        retry(&app, None, &cookie, "expired", &expired.dead_id).await,
        StatusCode::CONFLICT
    );
    assert_eq!(dead_letters(&expired.outbox).await, 1);
    assert_eq!(
        retry(&app, None, &cookie, "fresh", &fresh.dead_id).await,
        StatusCode::OK
    );
    assert_eq!(dead_letters(&fresh.outbox).await, 0);

    close(expired).await;
    close(fresh).await;
}

#[tokio::test]
async fn an_invalid_tenant_identifier_is_refused_at_build() {
    let fixture = outbox_with_dead_letter("invalid", 0).await;
    for tenant in ["", "two words", "..", &"t".repeat(129)] {
        assert!(matches!(
            WebhookRegistry::try_new(vec![(
                "hooks".into(),
                Some(tenant.to_string()),
                fixture.outbox.clone()
            )]),
            Err(NexusBuildError::InvalidWebhookOutbox)
        ));
    }
    let registry = WebhookRegistry::try_new(vec![(
        "hooks".into(),
        Some("tenant:a.b_c-1".into()),
        fixture.outbox.clone(),
    )])
    .unwrap();
    assert!(
        registry
            .get("hooks", TenantScope::Tenant("tenant:a.b_c-1"))
            .is_some()
    );
    assert!(
        registry
            .get("hooks", TenantScope::Tenant("tenant:a.b_c-2"))
            .is_none()
    );
    assert!(registry.get("hooks", TenantScope::Untenanted).is_none());
    assert!(registry.get("hooks", TenantScope::Denied).is_none());
    close(fixture).await;
}
