//! `with_required_record_audit`: the audit names every record a batch matched,
//! and only those, in the batch's own transaction.
#![cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]

mod support;

use axum::{Extension, Router, body::Body, http::StatusCode};
use rullst_core::security::TenantContext;
use rullst_nexus::{
    FieldKind, FieldMeta, Nexus, NexusModel, create_nexus_audit_table, recent_nexus_audits,
};
use rullst_orm::{_sqlx as sqlx, Orm};
use support::{authenticated_test_router, local_request};
use tower::ServiceExt;

const CSRF: &str = "batch_record_audit_csrf_fixture";

struct Member;

impl NexusModel for Member {
    fn nexus_table() -> &'static str {
        "members"
    }
    fn nexus_label() -> &'static str {
        "Members"
    }
    fn nexus_tenant_column() -> Option<&'static str> {
        Some("tenant_id")
    }
    fn nexus_fields() -> Vec<FieldMeta> {
        vec![
            FieldMeta::new("id", "ID", FieldKind::Number).readonly(),
            FieldMeta::new("tenant_id", "Tenant", FieldKind::Text)
                .hidden()
                .readonly(),
            FieldMeta::new("active", "Active", FieldKind::Boolean),
        ]
    }
}

fn router(nexus: Nexus) -> Router {
    authenticated_test_router(nexus.register::<Member>()).layer(Extension(
        TenantContext::try_new("acme").expect("valid tenant"),
    ))
}

async fn batch(app: &Router, action: &str, ids: &[u32]) -> StatusCode {
    let ids = ids.iter().map(|id| format!("&selected_ids={id}"));
    let body = format!("action={action}{}", ids.collect::<String>());
    app.clone()
        .oneshot(
            local_request()
                .method("POST")
                .uri("/table/members/batch")
                .header("content-type", "application/x-www-form-urlencoded")
                .header("cookie", format!("rullst_csrf={CSRF}"))
                .header("x-csrf-token", CSRF)
                .header("x-request-id", "batch-1")
                .body(Body::from(body))
                .expect("request"),
        )
        .await
        .expect("response")
        .status()
}

async fn members() -> Vec<(i64, i64)> {
    sqlx::query_as("SELECT id, active FROM members ORDER BY id")
        .fetch_all(Orm::try_pool().expect("pool"))
        .await
        .expect("members")
}

/// Action, key and count of each audit row, sorted; empties the table.
async fn take_audits() -> Vec<(String, Option<String>, i64)> {
    let mut rows = recent_nexus_audits(100, Some("acme"))
        .await
        .expect("audits")
        .into_iter()
        .map(|audit| {
            assert_eq!(audit.correlation_id.as_deref(), Some("batch-1"));
            (audit.action, audit.record_key, audit.record_count)
        })
        .collect::<Vec<_>>();
    rows.sort();
    execute("DELETE FROM rullst_nexus_audits").await;
    rows
}

async fn execute(sql: &'static str) {
    sqlx::query(sql)
        .execute(Orm::try_pool().expect("pool"))
        .await
        .expect(sql);
}

#[tokio::test]
async fn a_batch_names_each_record_it_matched() {
    Orm::init_with_options("sqlite::memory:", 1, 10)
        .await
        .expect("isolated single-connection database");
    execute("CREATE TABLE members (id INTEGER PRIMARY KEY, tenant_id TEXT NOT NULL, active INTEGER NOT NULL)").await;
    execute("INSERT INTO members VALUES (1,'acme',1),(2,'acme',1),(3,'globex',1),(4,'acme',1),(5,'acme',1)").await;
    create_nexus_audit_table().await.expect("audit table");
    let counted = router(Nexus::new().with_required_audit());
    let named = router(Nexus::new().with_required_record_audit());
    let row = |action: &str, key: Option<&str>, count| {
        (action.to_string(), key.map(str::to_string), count)
    };

    // The default keeps one row with the count.
    assert!(batch(&counted, "delete", &[4, 5]).await.is_redirection());
    assert_eq!(take_audits().await, [row("batch_delete", None, 2)]);

    // Another tenant's record, a missing one and a repeated key leave no row.
    let ids = [1, 2, 3, 99, 1];
    assert!(batch(&named, "deactivate", &ids).await.is_redirection());
    assert_eq!(members().await, [(1, 0), (2, 0), (3, 1)]);
    assert_eq!(
        take_audits().await,
        [
            row("batch_deactivate", Some("1"), 1),
            row("batch_deactivate", Some("2"), 1)
        ]
    );
    assert_eq!(
        batch(&named, "delete", &[3, 99]).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        batch(&named, "archive", &[1]).await,
        StatusCode::BAD_REQUEST
    );
    assert!(take_audits().await.is_empty());

    // A record that already is inactive matched, so it is named too.
    assert!(batch(&named, "deactivate", &[2]).await.is_redirection());
    assert_eq!(take_audits().await, [row("batch_deactivate", Some("2"), 1)]);

    // An audit that fails on the second record undoes the first one too.
    execute("CREATE TRIGGER refuse_two BEFORE INSERT ON rullst_nexus_audits WHEN NEW.record_key = '2' BEGIN SELECT RAISE(ABORT, 'refused'); END").await;
    assert_eq!(
        batch(&named, "delete", &[1, 2]).await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(members().await, [(1, 0), (2, 0), (3, 1)]);
    assert!(take_audits().await.is_empty());
    execute("DROP TRIGGER refuse_two").await;

    assert!(batch(&named, "delete", &[1, 2]).await.is_redirection());
    assert_eq!(members().await, [(3, 1)]);
    assert_eq!(
        take_audits().await,
        [
            row("batch_delete", Some("1"), 1),
            row("batch_delete", Some("2"), 1)
        ]
    );
}
