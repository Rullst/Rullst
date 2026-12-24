#![allow(dead_code)]

use rullst_capital::{
    BillingSubject, QuotaError, QuotaRequest, QuotaStore as _, SqlQuotaBackend, SqlQuotaStore,
};
#[cfg(feature = "webhook-sql")]
use rullst_capital::{CapitalError, SqlWebhookBackend, SqlWebhookReplayStore};
#[cfg(feature = "webhook-sql")]
use std::time::Duration;

#[cfg(feature = "webhook-sql")]
#[path = "../stripe_inbox_support/mod.rs"]
mod stripe_inbox_support;

pub mod caller_transaction;
mod cancelled_begin;
pub mod cancelled_calls;
mod case;
pub mod contention;
mod dropped;
#[cfg(all(feature = "webhook-sql", feature = "axum"))]
pub mod webhook_contention;

pub fn handle_container_start_error(provider: &str, error: impl std::fmt::Display) {
    if std::env::var_os("RULLST_REQUIRE_TESTCONTAINERS").is_some() {
        panic!("{provider} testcontainer is required but unavailable: {error}");
    }
    eprintln!("skipping {provider} quota contract because Docker is unavailable: {error}");
}

pub async fn exercise_sql_quota(database_url: &str, backend: SqlQuotaBackend) {
    if backend == SqlQuotaBackend::Mysql {
        case::exercise_legacy_mysql_tables(database_url).await;
    }
    let store = SqlQuotaStore::connect(database_url)
        .await
        .expect("live SQL quota store");
    assert_eq!(store.backend(), backend);
    store.prepare_schema().await.expect("live quota schema");
    let workspace = BillingSubject::try_new("workspace", "live-team").expect("subject");
    let request = QuotaRequest::try_new(workspace.clone(), "projects", "project-live-1", 2, 3)
        .expect("request");
    let grant = store.reserve(&request).await.expect("first reservation");
    assert!(!grant.is_replay());
    assert_eq!(grant.used_after(), 2);
    assert!(store.reserve(&request).await.expect("replay").is_replay());
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 2);

    let conflicting = QuotaRequest::try_new(workspace.clone(), "projects", "project-live-1", 1, 3)
        .expect("conflicting request");
    assert_eq!(
        store.reserve(&conflicting).await,
        Err(QuotaError::IdempotencyConflict)
    );
    let over_limit = QuotaRequest::try_new(workspace.clone(), "projects", "project-live-2", 2, 3)
        .expect("over-limit request");
    assert!(matches!(
        store.reserve(&over_limit).await,
        Err(QuotaError::LimitExceeded { .. })
    ));
    assert!(store.release(&grant).await.expect("exact release"));
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 0);

    case::exercise_case_sensitive_keys(&store).await;
    exercise_concurrency(&store).await;
    exercise_concurrent_release(&store).await;
    dropped::exercise_quota(&store).await;
    caller_transaction::exercise_quota(&store).await;
}

#[cfg(feature = "webhook-sql")]
pub async fn exercise_sql_webhook_replay(database_url: &str, backend: SqlWebhookBackend) {
    let first = SqlWebhookReplayStore::connect(database_url, 32, Duration::from_secs(60))
        .await
        .expect("live SQL webhook replay store");
    assert_eq!(first.backend(), backend);
    first
        .prepare_schema()
        .await
        .expect("live webhook replay schema");

    let second = SqlWebhookReplayStore::connect(database_url, 32, Duration::from_secs(60))
        .await
        .expect("second live SQL webhook replay store");
    second
        .prepare_schema()
        .await
        .expect("shared webhook replay schema");
    first
        .check_and_record_event_key("stripe", "evt_live_restart_1")
        .await
        .expect("first durable webhook claim");
    assert!(matches!(
        second
            .check_and_record_event_key("stripe", "evt_live_restart_1")
            .await,
        Err(CapitalError::WebhookReplay(_))
    ));

    let first = std::sync::Arc::new(first);
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..8 {
        let store = first.clone();
        tasks.spawn(async move {
            store
                .check_and_record_payload("stripe", b"live-concurrent-event")
                .await
        });
    }
    let mut accepted = 0;
    let mut replayed = 0;
    while let Some(result) = tasks.join_next().await {
        match result.expect("live webhook replay task") {
            Ok(()) => accepted += 1,
            Err(CapitalError::WebhookReplay(_)) => replayed += 1,
            Err(error) => panic!("unexpected live webhook replay error: {error}"),
        }
    }
    assert_eq!(accepted, 1);
    assert_eq!(replayed, 7);

    let (insert_effect_sql, count_effect_sql) = if backend == SqlWebhookBackend::Postgres {
        (
            "INSERT INTO rullst_webhook_replay_effects (event_name) VALUES ($1)",
            "SELECT COUNT(*) FROM rullst_webhook_replay_effects WHERE event_name = $1",
        )
    } else {
        (
            "INSERT INTO rullst_webhook_replay_effects (event_name) VALUES (?)",
            "SELECT COUNT(*) FROM rullst_webhook_replay_effects WHERE event_name = ?",
        )
    };
    rullst_orm::sqlx::query(
        "CREATE TABLE IF NOT EXISTS rullst_webhook_replay_effects (event_name VARCHAR(128) PRIMARY KEY NOT NULL)",
    )
    .execute(first.pool())
    .await
    .expect("live webhook domain fixture schema");

    let mut rolled_back = first
        .begin()
        .await
        .expect("live webhook rollback transaction");
    first
        .check_and_record_event_key_with_transaction(
            &mut rolled_back,
            "stripe",
            "evt_live_transaction_1",
        )
        .await
        .expect("live transactional webhook claim");
    rullst_orm::sqlx::query(insert_effect_sql)
        .bind("rolled-back")
        .execute(&mut *rolled_back)
        .await
        .expect("live transactional domain effect");
    rolled_back.rollback().await.expect("live webhook rollback");

    let mut committed = second
        .begin()
        .await
        .expect("live webhook commit transaction");
    second
        .check_and_record_event_key_with_transaction(
            &mut committed,
            "stripe",
            "evt_live_transaction_1",
        )
        .await
        .expect("rolled-back claim can be retried");
    rullst_orm::sqlx::query(insert_effect_sql)
        .bind("committed")
        .execute(&mut *committed)
        .await
        .expect("live committed domain effect");
    committed.commit().await.expect("live webhook commit");
    assert!(matches!(
        first
            .check_and_record_event_key("stripe", "evt_live_transaction_1")
            .await,
        Err(CapitalError::WebhookReplay(_))
    ));
    let committed_effects = rullst_orm::sqlx::query_scalar::<_, i64>(count_effect_sql)
        .bind("committed")
        .fetch_one(first.pool())
        .await
        .expect("live committed domain effect count");
    assert_eq!(committed_effects, 1);

    // A caller transaction that read a table before claiming keeps its
    // REPEATABLE READ snapshot on MySQL/MariaDB; a duplicate committed after
    // that read must still be rejected rather than silently re-claimed.
    let mut stale = second
        .begin()
        .await
        .expect("live webhook stale-snapshot transaction");
    rullst_orm::sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM rullst_webhook_replay_effects")
        .fetch_one(&mut *stale)
        .await
        .expect("live snapshot-establishing domain read");
    first
        .check_and_record_event_key("stripe", "evt_live_snapshot_1")
        .await
        .expect("concurrently committed webhook claim");
    assert!(matches!(
        second
            .check_and_record_event_key_with_transaction(
                &mut stale,
                "stripe",
                "evt_live_snapshot_1"
            )
            .await,
        Err(CapitalError::WebhookReplay(_))
    ));
    stale
        .rollback()
        .await
        .expect("live stale-snapshot rollback");

    caller_transaction::exercise_webhook_replay(&first).await;
    dropped::exercise_webhook_replay(&first).await;

    let drifted = SqlWebhookReplayStore::connect(database_url, 33, Duration::from_secs(60))
        .await
        .expect("alternate webhook replay profile");
    assert_eq!(
        drifted.prepare_schema().await,
        Err(CapitalError::WebhookReplayConfigurationDrift)
    );

    drifted.close().await;
    second.close().await;
    first.close().await;

    if stripe_inbox_support::supports_backend(backend) {
        let pool = stripe_inbox_support::pool(database_url).await;
        stripe_inbox_support::exercise(&pool, backend).await;
        dropped::exercise_stripe_inbox(&pool, backend).await;
        pool.close().await;
    } else {
        assert!(
            std::env::var_os("RULLST_REQUIRE_TESTCONTAINERS").is_none(),
            "provider inbox gate must select a matching ORM pool"
        );
        eprintln!(
            "native ORM pool differs from this provider; the dedicated Any-pool matrix covers its inbox"
        );
    }
}

// Two releases of one grant: the second reads the claim before the first
// commits, then waits on its row lock and deletes nothing. That is an
// already-released grant, not inconsistent storage.
async fn exercise_concurrent_release(store: &SqlQuotaStore) {
    let workspace = BillingSubject::try_new("workspace", "live-release").expect("subject");
    let request = QuotaRequest::try_new(workspace.clone(), "projects", "release-race-1", 1, 3)
        .expect("request");
    let grant = store.reserve(&request).await.expect("reservation");
    let mut first = store.begin().await.expect("first release transaction");
    assert!(
        store
            .release_with_transaction(&mut first, &grant)
            .await
            .expect("first release")
    );
    let second_store = store.clone();
    let second_grant = grant.clone();
    let second = tokio::spawn(async move {
        let mut transaction = second_store
            .begin()
            .await
            .map_err(|_| QuotaError::StorageUnavailable)?;
        let released = second_store
            .release_with_transaction(&mut transaction, &second_grant)
            .await;
        transaction
            .commit()
            .await
            .map_err(|_| QuotaError::StorageUnavailable)?;
        released
    });
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    first.commit().await.expect("first release commit");
    assert_eq!(second.await.expect("second release task"), Ok(false));
    assert_eq!(store.usage(&workspace, "projects").await.unwrap(), 0);
}

async fn exercise_concurrency(store: &SqlQuotaStore) {
    let workspace = BillingSubject::try_new("workspace", "live-concurrency").expect("subject");
    let mut tasks = tokio::task::JoinSet::new();
    for index in 0..12 {
        let task_store = store.clone();
        let task_subject = workspace.clone();
        tasks.spawn(async move {
            let request =
                QuotaRequest::try_new(task_subject, "seats", format!("member-{index}"), 1, 4)?;
            task_store.reserve(&request).await
        });
    }
    let mut granted = 0;
    let mut denied = 0;
    while let Some(result) = tasks.join_next().await {
        match result.expect("live quota task") {
            Ok(_) => granted += 1,
            Err(QuotaError::LimitExceeded { .. }) => denied += 1,
            Err(error) => panic!("unexpected live quota error: {error}"),
        }
    }
    assert_eq!(granted, 4);
    assert_eq!(denied, 8);
    assert_eq!(store.usage(&workspace, "seats").await.unwrap(), 4);
}
