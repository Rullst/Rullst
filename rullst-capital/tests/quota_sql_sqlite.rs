//! The transactions applications open with a SQL store's `begin`, on SQLite.
//! The PostgreSQL, MySQL and MariaDB matrices run the same checks.
#![cfg(feature = "quota-sql")]

mod quota_sql_live_support;

use quota_sql_live_support::caller_transaction;
use rullst_capital::{BillingSubject, QuotaError, QuotaRequest, QuotaStore as _, SqlQuotaStore};

#[tokio::test]
async fn caller_transactions_leave_the_sqlite_pool_clean() {
    let path = std::env::temp_dir().join(format!(
        "rullst-caller-transaction-{}-{}.db",
        std::process::id(),
        jiff::Timestamp::now().as_nanosecond()
    ));
    let portable_path = path.to_string_lossy().replace('\\', "/");
    // `sqlite://C:/…` loses its colon when it is parsed as a URL.
    #[cfg(windows)]
    let url = format!("sqlite:///{portable_path}?mode=rwc");
    #[cfg(not(windows))]
    let url = format!("sqlite://{portable_path}?mode=rwc");

    let quotas = SqlQuotaStore::connect(url.as_str())
        .await
        .expect("SQLite quota store");
    quotas.prepare_schema().await.expect("quota schema");
    caller_transaction::exercise_quota(&quotas).await;
    quotas.pool().close().await;

    #[cfg(feature = "webhook-sql")]
    {
        let claims = rullst_capital::SqlWebhookReplayStore::connect(
            url.as_str(),
            32,
            std::time::Duration::from_secs(60),
        )
        .await
        .expect("SQLite replay store");
        claims.prepare_schema().await.expect("replay schema");
        caller_transaction::exercise_webhook_replay(&claims).await;
        claims.close().await;
    }

    std::fs::remove_file(path).expect("remove closed SQLite fixture");
}

/// MariaDB can answer a stopped DELETE with zero rows and no error; a trigger
/// does the same here. "Already released" would leave the unit used for good.
#[tokio::test]
async fn a_claim_that_the_release_did_not_delete_is_an_error() {
    let store = SqlQuotaStore::connect("sqlite::memory:")
        .await
        .expect("quota store");
    store.prepare_schema().await.expect("quota schema");
    let subject = BillingSubject::try_new("workspace", "team").expect("subject");
    let request = QuotaRequest::try_new(subject.clone(), "seats", "seat-1", 1, 3).expect("request");
    let grant = store.reserve(&request).await.expect("grant");
    let run = async |statement: &'static str| {
        rullst_orm::sqlx::query(statement)
            .execute(store.pool())
            .await
            .expect("trigger");
    };
    run("CREATE TRIGGER stopped BEFORE DELETE ON rullst_capital_quota_claims BEGIN SELECT RAISE(IGNORE); END").await;
    assert_eq!(
        store.release(&grant).await,
        Err(QuotaError::StorageUnavailable)
    );
    assert_eq!(store.usage(&subject, "seats").await, Ok(1));
    run("DROP TRIGGER stopped").await;
    assert_eq!(store.release(&grant).await, Ok(true));
    assert_eq!(store.release(&grant).await, Ok(false));
    assert_eq!(store.usage(&subject, "seats").await, Ok(0));
}
