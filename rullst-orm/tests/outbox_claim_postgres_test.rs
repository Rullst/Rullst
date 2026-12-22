//! The outbox claim contract on PostgreSQL, in a disposable container.
//!
//! It runs wherever `strict-postgres` is enabled, the all-feature build
//! included, and skips without Docker unless `RULLST_REQUIRE_TESTCONTAINERS`
//! is set.
#![cfg(feature = "strict-postgres")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

#[path = "outbox_claims/scenario.rs"]
mod scenario;

use rullst_orm::{Error, Orm, Outbox};
use serde_json::json;
use std::time::Duration;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::postgres::Postgres;

#[tokio::test]
async fn claims_keep_their_order_and_skip_locked_rows_on_postgres() {
    let container = match Postgres::default().start().await {
        Ok(container) => container,
        Err(error) => {
            let required = std::env::var("RULLST_REQUIRE_TESTCONTAINERS")
                .is_ok_and(|value| matches!(value.trim(), "1" | "true" | "yes"));
            assert!(!required, "PostgreSQL testcontainer failed: {error}");
            eprintln!("Skipping the PostgreSQL outbox claim test without Docker: {error}");
            return;
        }
    };
    let host = container.get_host().await.unwrap();
    let port = container.get_host_port_ipv4(5432).await.unwrap();
    Orm::init(&format!(
        "postgres://postgres:postgres@{host}:{port}/postgres"
    ))
    .await
    .expect("initialize the PostgreSQL ORM");

    scenario::claim_contract(
        "SELECT COUNT(*) FROM pg_indexes WHERE tablename = 'rullst_outbox' AND indexname IN ('rullst_outbox_claim_idx', 'rullst_outbox_attempts_idx')",
    )
    .await;

    // A row another transaction holds is skipped, not waited for.
    for key in ["locked-1", "locked-2"] {
        Orm::transaction(move |_| {
            Box::pin(async move {
                Outbox::enqueue("locked-stream", key, "test.created", &json!({})).await?;
                Ok::<(), Error>(())
            })
        })
        .await
        .unwrap();
    }
    let mut holder = Orm::pool().unwrap().begin().await.unwrap();
    let (locked,): (i64,) = sqlx::query_as(
        "SELECT id FROM rullst_outbox WHERE stream = 'locked-stream' ORDER BY id LIMIT 1 FOR UPDATE",
    )
    .fetch_one(&mut *holder)
    .await
    .unwrap();
    let claimed = tokio::time::timeout(
        Duration::from_secs(10),
        Outbox::claim_next("locked-stream", "worker", 30, 5),
    )
    .await
    .expect("a claim does not wait for a locked row")
    .unwrap()
    .expect("the unlocked row is claimed");
    assert_ne!(claimed.id, locked);
    assert_eq!(claimed.event_key, "locked-2");
    holder.rollback().await.unwrap();
}
