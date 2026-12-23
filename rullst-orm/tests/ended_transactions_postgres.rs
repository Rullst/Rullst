//! The PostgreSQL part of the ended-transaction contract, built when every
//! feature is on: `strict-postgres` then selects the driver and the
//! `matrix_*` tests are left out. The mutation gate builds that way.
#![cfg(all(feature = "strict-postgres", feature = "strict-mysql"))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

#[path = "driver_contract/ended_transactions.rs"]
mod ended_transactions;

use rullst_orm::Orm;
use testcontainers::{ImageExt, runners::AsyncRunner};
use testcontainers_modules::postgres::Postgres;

#[tokio::test]
async fn ended_transactions_are_reported_on_postgres() {
    // The default image, version 11, has no COMMIT AND CHAIN.
    let container = match Postgres::default().with_tag("17-alpine").start().await {
        Ok(container) => container,
        Err(error) => {
            support::handle_container_start_error("PostgreSQL", error);
            return;
        }
    };
    let host = container.get_host().await.expect("PostgreSQL host");
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("PostgreSQL port");
    Orm::init(&format!(
        "postgres://postgres:postgres@{host}:{port}/postgres"
    ))
    .await
    .expect("initialize PostgreSQL");
    ended_transactions::exercise().await;
    audit_outside_a_transaction_is_stored().await;
    a_native_enum_is_dropped_outside_a_transaction().await;
}

/// The ORM's own statements reach the database also without a transaction.
async fn audit_outside_a_transaction_is_stored() {
    use rullst_orm::audit::{AuditContext, create_audit_table, log_audit, with_audit_context};

    create_audit_table().await.expect("audit table");
    let context = AuditContext::system("contract").expect("audit context");
    with_audit_context(context, log_audit("Note", 7, "checked", None, None))
        .await
        .expect("log an audit");
    let stored = Orm::raw("SELECT event FROM rullst_audits WHERE model_id = 7")
        .map_to::<(String,)>()
        .await
        .expect("read the audit");
    assert_eq!(stored, [("checked".to_string(),)]);
}

async fn a_native_enum_is_dropped_outside_a_transaction() {
    use rullst_orm::schema::{Blueprint, DatabaseEnum, Schema};

    struct Mood;
    impl DatabaseEnum for Mood {
        const TYPE_NAME: &'static str = "ended_mood";
        const VARIANTS: &'static [&'static str] = &["calm"];
    }
    let types = || async {
        Orm::raw("SELECT COUNT(*) FROM pg_type WHERE typname = 'ended_mood'")
            .map_to::<(i64,)>()
            .await
            .expect("read the enum types")
    };
    Schema::create("ended_moods", |table: &mut Blueprint| {
        table.native_enum::<Mood>("mood");
    })
    .await
    .expect("create the enum");
    assert_eq!(types().await, [(1,)]);
    Schema::drop_if_exists("ended_moods").await.expect("table");
    Schema::drop_native_enum::<Mood>().await.expect("enum");
    assert_eq!(types().await, [(0,)]);
}
