//! The transactions applications open with a SQL store's `begin`, on SQLite.
//! The PostgreSQL, MySQL and MariaDB matrices run the same checks.
#![cfg(feature = "quota-sql")]

mod quota_sql_live_support;

use quota_sql_live_support::caller_transaction;
use rullst_capital::SqlQuotaStore;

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
