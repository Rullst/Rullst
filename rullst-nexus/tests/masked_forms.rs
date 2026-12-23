//! Edit forms under Core's response masking (`[security] enable_pii_masking`):
//! the page shows asterisks instead of the stored e-mail or long number, and
//! saving it must not write them over the stored value. Every test goes
//! through `pii_masking_middleware` and the panel's own routes.
#![cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]

mod support;

use axum::{Extension, Router, body::Body, http::StatusCode, middleware::from_fn};
use rullst_core::security::{TenantContext, pii_masking_middleware};
use rullst_nexus::{FieldKind, FieldMeta, Nexus, NexusModel, create_nexus_audit_table};
use rullst_orm::{_sqlx as sqlx, Orm, RullstPool};
use std::sync::LazyLock;
use support::{authenticated_test_router, local_request};
use tokio::{runtime::Runtime, sync::OnceCell};
use tower::ServiceExt;

const CSRF: &str = "masked_forms_csrf_fixture";
const EMAIL: &str = "o'maria.souza@example.com";
const CARD: &str = "4111 1111 1111 1111";
const ACCOUNT: i64 = 9_876_543_210_123;
const NOTES: &str = "Ask <joana.lima@example.com>\nabout card 5500000000000004 & call back.";
const DETAILS: &str = r#"{"owner":"rita@example.org","account":1234567890123}"#;

struct Customer;

impl NexusModel for Customer {
    fn nexus_table() -> &'static str {
        "customers"
    }
    fn nexus_label() -> &'static str {
        "Customers"
    }
    fn nexus_tenant_column() -> Option<&'static str> {
        Some("tenant")
    }
    fn nexus_fields() -> Vec<FieldMeta> {
        vec![
            FieldMeta::new("id", "ID", FieldKind::Number).readonly(),
            FieldMeta::new("tenant", "Tenant", FieldKind::Text)
                .hidden()
                .readonly(),
            FieldMeta::new("name", "Name", FieldKind::Text),
            FieldMeta::new("email", "E-mail", FieldKind::Email),
            FieldMeta::new("card", "Card", FieldKind::Text),
            FieldMeta::new("account", "Account", FieldKind::Number),
            FieldMeta::new("notes", "Notes", FieldKind::Textarea),
            FieldMeta::new("details", "Details", FieldKind::Json),
            FieldMeta::new("secret", "Secret", FieldKind::Password),
            FieldMeta::new("origin", "Origin", FieldKind::Text).readonly(),
        ]
    }
}

/// A model whose key is text that the masker can rewrite.
struct Contract;

impl NexusModel for Contract {
    fn nexus_table() -> &'static str {
        "contracts"
    }
    fn nexus_label() -> &'static str {
        "Contracts"
    }
    fn nexus_pk() -> &'static str {
        "code"
    }
    fn nexus_fields() -> Vec<FieldMeta> {
        vec![
            FieldMeta::new("code", "Code", FieldKind::Text),
            FieldMeta::new("title", "Title", FieldKind::Text),
            FieldMeta::new("active", "Active", FieldKind::Boolean),
        ]
    }
}

/// One runtime for the whole file: the ORM pool is process-wide.
static RUNTIME: LazyLock<Runtime> = LazyLock::new(|| Runtime::new().expect("runtime"));

async fn pool() -> &'static RullstPool {
    static READY: OnceCell<()> = OnceCell::const_new();
    READY
        .get_or_init(|| async {
            Orm::init_with_options("sqlite::memory:", 1, 10)
                .await
                .expect("isolated single-connection database");
            for table in [
                "CREATE TABLE customers (id INTEGER PRIMARY KEY AUTOINCREMENT, tenant TEXT, \
                 name TEXT, email TEXT, card TEXT, account INTEGER, notes TEXT, details TEXT, \
                 secret TEXT, origin TEXT)",
                "CREATE TABLE contracts (code TEXT PRIMARY KEY, title TEXT, active INTEGER)",
            ] {
                sqlx::query(table)
                    .execute(Orm::try_pool().expect("pool"))
                    .await
                    .expect("create fixture table");
            }
            create_nexus_audit_table().await.expect("audit table");
        })
        .await;
    Orm::try_pool().expect("initialized test pool")
}

fn panel(tenant: &str) -> Router {
    authenticated_test_router(
        Nexus::new()
            .register::<Customer>()
            .register::<Contract>()
            .with_required_audit(),
    )
    .layer(Extension(TenantContext::try_new(tenant).expect("tenant")))
}

/// The panel as the application serves it with `enable_pii_masking`.
fn masked_panel() -> Router {
    panel("acme").layer(from_fn(pii_masking_middleware))
}

async fn send(app: &Router, method: &str, uri: &str, body: &str) -> (StatusCode, String) {
    let request = local_request()
        .method(method)
        .uri(uri)
        .header("content-type", "application/x-www-form-urlencoded")
        .header("cookie", format!("rullst_csrf={CSRF}"))
        .header("x-csrf-token", CSRF)
        .body(Body::from(body.to_owned()))
        .expect("valid request");
    let response = app.clone().oneshot(request).await.expect("Nexus response");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 512 * 1024)
        .await
        .expect("bounded body");
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

async fn customer(pool: &RullstPool) -> i64 {
    sqlx::query_scalar(
        "INSERT INTO customers (tenant, name, email, card, account, notes, details, secret, \
         origin) VALUES ('acme', 'Maria', ?, ?, ?, ?, ?, 'kept', 'import') RETURNING id",
    )
    .bind(EMAIL)
    .bind(CARD)
    .bind(ACCOUNT)
    .bind(NOTES)
    .bind(DETAILS)
    .fetch_one(pool)
    .await
    .expect("insert customer")
}

type Stored = (String, String, String, Option<i64>, String, String, String);

async fn stored(pool: &RullstPool, id: i64) -> Stored {
    sqlx::query_as(
        "SELECT name, email, card, account, notes, details, secret FROM customers WHERE id = ?",
    )
    .bind(id)
    .fetch_one(pool)
    .await
    .expect("read customer")
}

fn original(name: &str) -> Stored {
    (
        name.into(),
        EMAIL.into(),
        CARD.into(),
        Some(ACCOUNT),
        NOTES.into(),
        DETAILS.into(),
        "kept".into(),
    )
}

async fn audits(pool: &RullstPool, table: &str, key: &str) -> i64 {
    sqlx::query_scalar(
        "SELECT COUNT(*) FROM rullst_nexus_audits WHERE table_name = ? AND record_key = ?",
    )
    .bind(table)
    .bind(key)
    .fetch_one(pool)
    .await
    .expect("count audits")
}

fn unescape(html: &str) -> String {
    html.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#x27;", "'")
        .replace("&amp;", "&")
}

/// The named text controls of a rendered form and the values a browser holds
/// for them: a number input drops a value that is not a number.
fn controls(form: &str) -> Vec<(String, String)> {
    let mut found = Vec::new();
    for tag in form.split('<').filter(|tag| tag.contains(" name=\"")) {
        let attribute = |name: &str| {
            tag.split_once(&format!(" {name}=\""))
                .and_then(|(_, rest)| rest.split_once('"'))
                .map(|(value, _)| unescape(value))
        };
        let name = attribute("name").expect("control name");
        let value = if tag.starts_with("textarea") {
            let text = tag.split_once(">\n").expect("textarea text").1;
            unescape(text)
        } else {
            let value = attribute("value").unwrap_or_default();
            let number = attribute("type").as_deref() == Some("number");
            if number && value.parse::<f64>().is_err() {
                String::new()
            } else {
                value
            }
        };
        found.push((name, value));
    }
    found
}

/// The body of a native form submission: line breaks are sent as CRLF.
fn body(controls: &[(String, String)]) -> String {
    controls
        .iter()
        .map(|(name, value)| {
            let value = value.replace('\n', "\r\n");
            format!("{name}={}", urlencoding::encode(&value))
        })
        .collect::<Vec<_>>()
        .join("&")
}

fn record(id: i64) -> String {
    format!("/table/customers/record/{id}")
}

async fn edit_form(app: &Router, id: i64) -> Vec<(String, String)> {
    let (status, form) = send(app, "GET", &format!("{}/edit", record(id)), "").await;
    assert_eq!(status, StatusCode::OK, "{form}");
    controls(&form)
}

fn value<'a>(controls: &'a [(String, String)], name: &str) -> &'a str {
    let control = controls.iter().find(|control| control.0 == name);
    &control.expect("rendered control").1
}

#[test]
fn a_form_saved_as_rendered_keeps_every_stored_value() {
    RUNTIME.block_on(async {
        let (pool, app) = (pool().await, masked_panel());
        let id = customer(pool).await;
        let rendered = edit_form(&app, id).await;
        assert_eq!(value(&rendered, "email"), "o'm**********@example.com");
        assert_eq!(value(&rendered, "card"), "**** **** **** 1111");

        let unchanged: Vec<_> = rendered
            .iter()
            .filter(|(name, _)| name != "name" && name != "secret")
            .cloned()
            .collect();
        let (status, text) = send(&app, "POST", &record(id), &body(&unchanged)).await;
        assert_eq!(stored(pool, id).await, original("Maria"), "{text}");
        assert_eq!(status, StatusCode::OK, "{text}");
        assert!(text.contains("No changes to save."), "{text}");
        // Nothing changed, so nothing is audited.
        assert_eq!(audits(pool, "customers", &id.to_string()).await, 0);

        // The number is shown, not blanked by a number input.
        assert_eq!(value(&rendered, "account"), "*********0123");

        // Another field changed in the same submission is saved.
        let mut renamed = rendered;
        renamed[0].1 = "Maria Souza".into();
        let (status, text) = send(&app, "POST", &record(id), &body(&renamed)).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        assert_eq!(stored(pool, id).await, original("Maria Souza"));
        assert_eq!(audits(pool, "customers", &id.to_string()).await, 1);
    });
}

/// Without the JSON field, whose masked number is not valid JSON, nothing
/// else in the submission stops the asterisks.
#[test]
fn a_masked_number_becomes_neither_null_nor_zero() {
    RUNTIME.block_on(async {
        let (pool, app) = (pool().await, masked_panel());
        let id = customer(pool).await;
        let mut rendered = edit_form(&app, id).await;
        rendered.retain(|(name, _)| name != "details");
        let (status, text) = send(&app, "POST", &record(id), &body(&rendered)).await;
        assert_eq!(stored(pool, id).await, original("Maria"), "{text}");
        assert_eq!(status, StatusCode::OK, "{text}");
    });
}

/// The panel's script sends only the fields the administrator changed, and
/// each of them whole: the masked parts the administrator did not touch too.
#[test]
fn a_changed_value_that_still_holds_masked_text_is_refused() {
    RUNTIME.block_on(async {
        let (pool, app) = (pool().await, masked_panel());
        let id = customer(pool).await;
        let rendered = edit_form(&app, id).await;
        for (name, from, to) in [
            ("notes", "call back", "write back"),
            ("email", "example.com", "example.org"),
            ("card", "1111", "1112"),
            ("account", "0123", "0124"),
            ("details", "1234", "1234"),
        ] {
            let mut changed = value(&rendered, name).replace(from, to);
            if name == "details" {
                changed.push(' ');
            }
            let submitted = body(&[(name.to_string(), changed)]);
            let (status, text) = send(&app, "POST", &record(id), &submitted).await;
            assert_eq!(stored(pool, id).await, original("Maria"), "{name}: {text}");
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{name}: {text}");
            assert!(text.contains(&format!("field `{name}`")), "{text}");
            assert!(text.contains("masked"), "{text}");
        }
        assert_eq!(audits(pool, "customers", &id.to_string()).await, 0);
    });
}

#[test]
fn full_new_values_and_cleared_fields_are_saved_while_masking() {
    RUNTIME.block_on(async {
        let (pool, app) = (pool().await, masked_panel());
        let id = customer(pool).await;
        let submitted =
            "email=new.person%40example.net&card=&account=&notes=5+*+3&secret=a**%40b.com";
        let (status, text) = send(&app, "POST", &record(id), submitted).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let expected = (
            "Maria".into(),
            "new.person@example.net".into(),
            String::new(),
            None,
            "5 * 3".into(),
            DETAILS.into(),
            "a**@b.com".into(),
        );
        assert_eq!(stored(pool, id).await, expected);
    });
}

#[test]
fn protected_and_repeated_fields_are_still_refused() {
    RUNTIME.block_on(async {
        let (pool, app) = (pool().await, masked_panel());
        let id = customer(pool).await;
        sqlx::query("UPDATE customers SET origin = 'ana.lima@example.com' WHERE id = ?")
            .bind(id)
            .execute(pool)
            .await
            .expect("set origin");
        let masked = "**** **** **** 1111".replace(' ', "+");
        for (submitted, reason) in [
            (
                "origin=a*******%40example.com".to_string(),
                "unknown or protected field",
            ),
            (
                "tenant=a**%40b.com".to_string(),
                "unknown or protected field",
            ),
            (
                format!("card={masked}&card={masked}"),
                "submitted more than once",
            ),
        ] {
            let (status, text) = send(&app, "POST", &record(id), &submitted).await;
            assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{text}");
            assert!(text.contains(reason), "{text}");
        }
        // Nothing was kept and nothing was provided.
        let (status, text) = send(&app, "POST", &record(id), "_token=*&secret=").await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{text}");
        assert_eq!(stored(pool, id).await, original("Maria"));
    });
}

#[test]
fn another_tenants_record_is_not_found() {
    RUNTIME.block_on(async {
        let pool = pool().await;
        let id = customer(pool).await;
        let app = panel("globex").layer(from_fn(pii_masking_middleware));
        let submitted = "card=****+****+****+1111";
        let (status, text) = send(&app, "POST", &record(id), submitted).await;
        assert_eq!(status, StatusCode::NOT_FOUND, "{text}");
        assert_eq!(stored(pool, id).await, original("Maria"));
    });
}

/// Without masking the asterisks can only have been typed: they are stored.
#[test]
fn asterisks_are_ordinary_text_without_masking() {
    RUNTIME.block_on(async {
        let (pool, app) = (pool().await, panel("acme"));
        let id = customer(pool).await;
        let submitted = "card=****+****+****+1111&email=o'm**********%40example.com";
        let (status, text) = send(&app, "POST", &record(id), submitted).await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let row = stored(pool, id).await;
        assert_eq!(row.1, "o'm**********@example.com");
        assert_eq!(row.2, "**** **** **** 1111");
        let rendered = send(&app, "GET", &format!("{}/edit", record(id)), "")
            .await
            .1;
        assert!(
            rendered.contains("type=\"number\" name=\"account\""),
            "{rendered}"
        );
    });
}

/// A masked key in a link or a checkbox names no record, even when a row
/// has exactly that text as its key.
#[test]
fn a_masked_record_key_never_reaches_another_record() {
    RUNTIME.block_on(async {
        let (pool, app) = (pool().await, masked_panel());
        const REAL: &str = "1234567890123";
        const LITERAL: &str = "*********0123";
        for code in [REAL, LITERAL] {
            sqlx::query("INSERT INTO contracts (code, title, active) VALUES (?, ?, 1)")
                .bind(code)
                .bind(format!("title of {code}"))
                .execute(pool)
                .await
                .expect("insert contract");
        }
        let (_, list) = send(&app, "GET", "/table/contracts", "").await;
        let checkbox = format!("name=\"selected_ids\" value=\"{LITERAL}\"");
        assert_eq!(list.matches(&checkbox).count(), 2, "{list}");
        assert!(!list.contains(REAL), "{list}");

        let record = format!("/table/contracts/record/{LITERAL}");
        for (method, uri, submitted) in [
            ("GET", format!("{record}/edit"), ""),
            ("POST", record.clone(), "title=overwritten"),
            ("DELETE", record.clone(), ""),
            (
                "POST",
                "/table/contracts/batch".to_string(),
                "action=delete&selected_ids=*********0123",
            ),
            (
                "POST",
                "/table/contracts/batch".to_string(),
                "action=deactivate&selected_ids=*********0123",
            ),
        ] {
            let (status, text) = send(&app, method, &uri, submitted).await;
            assert_eq!(
                status,
                StatusCode::UNPROCESSABLE_ENTITY,
                "{method} {uri}: {text}"
            );
            assert!(text.contains("masked"), "{text}");
        }
        let rows: Vec<(String, i64)> =
            sqlx::query_as("SELECT title, active FROM contracts ORDER BY code")
                .fetch_all(pool)
                .await
                .expect("read contracts");
        assert_eq!(
            rows,
            [LITERAL, REAL].map(|code| (format!("title of {code}"), 1))
        );
        // A URL-encoded address is not masked, so its record can be edited.
        sqlx::query("INSERT INTO contracts (code, title) VALUES ('ana@example.com', 'mail')")
            .execute(pool)
            .await
            .expect("insert contract");
        let (_, list) = send(&app, "GET", "/table/contracts", "").await;
        assert!(list.contains("/record/ana%40example.com/edit"), "{list}");
        assert!(list.contains("value=\"a**@example.com\""), "{list}");
        let uri = "/table/contracts/record/ana%40example.com";
        let (status, text) = send(&app, "POST", uri, "title=changed").await;
        assert_eq!(status, StatusCode::OK, "{text}");
        // The key itself, unmasked, still works, and stays read-only.
        let record = format!("/table/contracts/record/{REAL}");
        let (status, text) = send(&app, "POST", &record, "title=renamed").await;
        assert_eq!(status, StatusCode::OK, "{text}");
        let (status, text) = send(&app, "POST", &record, "code=*********0123").await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{text}");
    });
}
