//! The transactions applications open with a store's `begin`: a commit keeps
//! the claim and the application's write, a rollback or a drop keeps neither,
//! and a caller dropped at any wait, the one for `BEGIN` included, returns
//! the connection outside a transaction (see `cancelled_begin`).

use super::cancelled_begin::{self, RUNS};
use super::dropped;
use rullst_capital::{
    BillingSubject, QuotaError, QuotaRequest, QuotaStore as _, SqlQuotaBackend, SqlQuotaStore,
};
use rullst_orm::sqlx::{self, Any, Transaction};

/// How the caller ends its transaction.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum End {
    Commit,
    Rollback,
    Drop,
}

async fn end(transaction: Transaction<'static, Any>, how: End) {
    match how {
        End::Commit => transaction.commit().await.expect("commit"),
        End::Rollback => transaction.rollback().await.expect("rollback"),
        End::Drop => drop(transaction),
    }
}

pub async fn exercise_quota(store: &SqlQuotaStore) {
    let subject = BillingSubject::try_new("workspace", "caller-transaction").expect("subject");
    let request = |key: String| {
        QuotaRequest::try_new(subject.clone(), "projects", key, 1, 1_000_000).expect("request")
    };
    sqlx::query("CREATE TABLE rullst_quota_caller_projects (id VARCHAR(64) PRIMARY KEY NOT NULL)")
        .execute(store.pool())
        .await
        .expect("application table");
    let insert = if store.backend() == SqlQuotaBackend::Postgres {
        "INSERT INTO rullst_quota_caller_projects (id) VALUES ($1)"
    } else {
        "INSERT INTO rullst_quota_caller_projects (id) VALUES (?)"
    };

    // One key and one row throughout: each attempt fails or replays if the
    // one before it kept anything.
    let project = request("caller-project".to_owned());
    for how in [End::Rollback, End::Drop, End::Commit] {
        let mut transaction = store.begin().await.expect("begin");
        let grant = store
            .reserve_with_transaction(&mut transaction, &project)
            .await
            .expect("reservation in the caller's transaction");
        assert!(!grant.is_replay(), "{how:?}");
        sqlx::query(insert)
            .bind("caller-project")
            .execute(&mut *transaction)
            .await
            .expect("application row");
        end(transaction, how).await;

        let kept = u64::from(how == End::Commit);
        let used = store.usage(&subject, "projects").await.expect("usage");
        assert_eq!(used, kept, "{how:?}");
        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rullst_quota_caller_projects")
            .fetch_one(store.pool())
            .await
            .expect("application rows");
        assert_eq!(rows.unsigned_abs(), kept, "{how:?}");
    }

    refused_then_committed(store).await;

    let requests: Vec<_> = (0..RUNS)
        .map(|run| request(format!("caller-cancelled-{run}")))
        .collect();
    let first = cancelled_begin::assert_dropping_leaves_no_transaction(
        store.pool(),
        dropped::quota_server(store),
        "a caller's quota transaction",
        |run| {
            let request = &requests[run];
            async move {
                let mut transaction = store.begin().await?;
                let grant = store
                    .reserve_with_transaction(&mut transaction, request)
                    .await?;
                end(transaction, End::Commit).await;
                Ok::<_, rullst_capital::QuotaError>(grant)
            }
        },
    )
    .await
    .expect("the first caller transaction");
    assert!(store.release(&first).await.expect("the committed grant"));
}

/// A caller that commits although the limit refused its reservation keeps no
/// claim: the same event is refused again, and accepted once it fits.
async fn refused_then_committed(store: &SqlQuotaStore) {
    let subject = BillingSubject::try_new("workspace", "caller-refused").expect("subject");
    let request = |key: &str, units, limit| {
        QuotaRequest::try_new(subject.clone(), "projects", key, units, limit).expect("request")
    };
    let first = store.reserve(&request("first", 3, 5)).await.expect("first");
    // Refused by the count in use, then by the limit alone.
    for (key, units, limit) in [("too-many", 3, 5), ("above-limit", 6, 5)] {
        for attempt in 0..2 {
            let mut transaction = store.begin().await.expect("begin");
            let refused = store
                .reserve_with_transaction(&mut transaction, &request(key, units, limit))
                .await;
            assert!(
                matches!(refused, Err(QuotaError::LimitExceeded { used: 3, .. })),
                "{key} {attempt}: {refused:?}"
            );
            end(transaction, End::Commit).await;
        }
    }
    assert!(store.release(&first).await.expect("release"));
    for (key, units, limit) in [("too-many", 3, 5), ("above-limit", 6, 10)] {
        let grant = store.reserve(&request(key, units, limit)).await.expect(key);
        assert!(!grant.is_replay(), "{key}");
        assert!(store.release(&grant).await.expect(key), "{key}");
    }
}

#[cfg(feature = "webhook-sql")]
pub async fn exercise_webhook_replay(store: &rullst_capital::SqlWebhookReplayStore) {
    // Every transaction here is dropped, so none uses the store's capacity.
    let keys: Vec<_> = (0..RUNS).map(|run| format!("evt_caller_{run}")).collect();
    cancelled_begin::assert_dropping_leaves_no_transaction(
        store.pool(),
        dropped::webhook_server(store.backend()),
        "a caller's webhook transaction",
        |run| {
            let key = &keys[run];
            async move {
                let mut transaction = store.begin().await?;
                store
                    .check_and_record_event_key_with_transaction(&mut transaction, "stripe", key)
                    .await?;
                store
                    .check_and_record_payload_with_transaction(
                        &mut transaction,
                        "stripe",
                        key.as_bytes(),
                    )
                    .await?;
                end(transaction, End::Drop).await;
                Ok::<_, rullst_capital::CapitalError>(())
            }
        },
    )
    .await
    .expect("the first caller transaction");
    store
        .check_and_record_event_key("stripe", &keys[0])
        .await
        .expect("a dropped transaction keeps no claim");
}
