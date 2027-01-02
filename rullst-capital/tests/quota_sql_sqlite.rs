//! The transactions applications open with a SQL store's `begin`, on SQLite.
//! The PostgreSQL, MySQL and MariaDB matrices run the same checks.
#![cfg(feature = "quota-sql")]

mod quota_sql_live_support;

use quota_sql_live_support::{caller_transaction, contention};
use rullst_capital::{
    BillingSubject, QuotaError, QuotaRequest, QuotaStore as _, SqlQuotaBackend, SqlQuotaStore,
};
use std::path::PathBuf;

/// A database file of its own for `test`, and its URL.
fn database(test: &str) -> (PathBuf, String) {
    let path = std::env::temp_dir().join(format!(
        "rullst-{test}-{}-{}.db",
        std::process::id(),
        jiff::Timestamp::now().as_nanosecond()
    ));
    let portable_path = path.to_string_lossy().replace('\\', "/");
    // `sqlite://C:/…` loses its colon when it is parsed as a URL.
    #[cfg(windows)]
    let url = format!("sqlite:///{portable_path}?mode=rwc");
    #[cfg(not(windows))]
    let url = format!("sqlite://{portable_path}?mode=rwc");
    (path, url)
}

/// A release that read before it wrote was refused while another connection
/// wrote, and its units stayed used.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn simultaneous_releases_all_give_their_units_back_on_sqlite() {
    let (path, url) = database("quota-releases");
    let store =
        SqlQuotaStore::from_pool(contention::wide_pool(&url).await, SqlQuotaBackend::Sqlite);
    store.prepare_schema().await.expect("quota schema");
    for round in 0..10 {
        let subject =
            BillingSubject::try_new("workspace", format!("team-{round}")).expect("subject");
        let mut grants = Vec::new();
        for call in 0..4 {
            let request =
                QuotaRequest::try_new(subject.clone(), "seats", format!("seat-{call}"), 1, 4)
                    .expect("request");
            grants.push(store.reserve(&request).await.expect("grant"));
        }
        let releases = grants.into_iter().map(|grant| {
            let store = store.clone();
            async move { store.release(&grant).await }
        });
        assert_eq!(contention::at_once(releases).await, vec![Ok(true); 4]);
        assert_eq!(store.usage(&subject, "seats").await, Ok(0));
    }
    store.pool().close().await;
    std::fs::remove_file(path).expect("remove closed SQLite fixture");
}

#[tokio::test]
async fn caller_transactions_leave_the_sqlite_pool_clean() {
    let (path, url) = database("caller-transaction");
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

/// The same for the statements of a reservation: a stopped UPDATE of the
/// counter is not a reached limit.
#[tokio::test]
async fn a_counter_that_the_reservation_did_not_change_is_not_a_limit() {
    let store = SqlQuotaStore::connect("sqlite::memory:")
        .await
        .expect("quota store");
    store.prepare_schema().await.expect("quota schema");
    let subject = BillingSubject::try_new("workspace", "team").expect("subject");
    let request = |key: &str, units| {
        QuotaRequest::try_new(subject.clone(), "seats", key, units, 3).expect("request")
    };
    let run = async |statement: &'static str| {
        rullst_orm::sqlx::query(statement)
            .execute(store.pool())
            .await
            .expect("trigger");
    };
    let grant = store.reserve(&request("seat-1", 2)).await.expect("grant");

    run("CREATE TRIGGER stopped BEFORE UPDATE ON rullst_capital_quota_counters BEGIN SELECT RAISE(IGNORE); END").await;
    assert_eq!(
        store.reserve(&request("seat-2", 1)).await,
        Err(QuotaError::StorageUnavailable)
    );
    assert_eq!(
        store.release(&grant).await,
        Err(QuotaError::StorageUnavailable)
    );
    let reached = store.reserve(&request("seat-3", 2)).await;
    assert_eq!(
        reached,
        Err(QuotaError::LimitExceeded {
            used: 2,
            requested: 2,
            limit: 3
        })
    );
    run("DROP TRIGGER stopped").await;

    // A refused reservation whose claim stays must not end as "limit reached":
    // the caller could commit the claim without its units.
    run("CREATE TRIGGER stopped BEFORE DELETE ON rullst_capital_quota_claims BEGIN SELECT RAISE(IGNORE); END").await;
    assert_eq!(
        store.reserve(&request("seat-3", 2)).await,
        Err(QuotaError::StorageUnavailable)
    );
    run("DROP TRIGGER stopped").await;

    run("CREATE TRIGGER stopped BEFORE UPDATE ON rullst_capital_quota_claims BEGIN SELECT RAISE(IGNORE); END").await;
    assert_eq!(
        store.reserve(&request("seat-4", 1)).await,
        Err(QuotaError::StorageUnavailable)
    );
    run("DROP TRIGGER stopped").await;

    assert_eq!(store.usage(&subject, "seats").await, Ok(2));
    run("UPDATE rullst_capital_quota_counters SET used_units = 1").await;
    assert_eq!(store.release(&grant).await, Err(QuotaError::CorruptState));
}
