#![cfg(feature = "quota-sql")]

mod quota_sql_live_support;

use rullst_capital::SqlQuotaBackend;
#[cfg(feature = "webhook-sql")]
use rullst_capital::SqlWebhookBackend;
use testcontainers::{ImageExt, runners::AsyncRunner};
use testcontainers_modules::mariadb::Mariadb;

#[tokio::test]
async fn shared_quota_is_atomic_on_mariadb() {
    let container = match Mariadb::default().start().await {
        Ok(container) => container,
        Err(error) => {
            quota_sql_live_support::handle_container_start_error("MariaDB", error);
            return;
        }
    };
    let host = container.get_host().await.expect("MariaDB host");
    let port = container
        .get_host_port_ipv4(3306)
        .await
        .expect("MariaDB port");
    quota_sql_live_support::exercise_sql_quota(
        &format!("mysql://root@{host}:{port}/test"),
        SqlQuotaBackend::Mysql,
    )
    .await;
    #[cfg(feature = "webhook-sql")]
    quota_sql_live_support::exercise_sql_webhook_replay(
        &format!("mysql://root@{host}:{port}/test"),
        SqlWebhookBackend::Mysql,
    )
    .await;
}

/// 11.4 waits or reports a deadlock where 11.8 refuses a row changed since
/// the transaction's snapshot.
async fn contention_on(tag: &str) {
    let container = match Mariadb::default().with_tag(tag).start().await {
        Ok(container) => container,
        Err(error) => {
            quota_sql_live_support::handle_container_start_error("MariaDB", error);
            return;
        }
    };
    let host = container.get_host().await.expect("MariaDB host");
    let port = container
        .get_host_port_ipv4(3306)
        .await
        .expect("MariaDB port");
    let url = format!("mysql://root@{host}:{port}/test");
    quota_sql_live_support::cancelled_calls::exercise(&url).await;
    quota_sql_live_support::contention::exercise_quota(&url, SqlQuotaBackend::Mysql).await;
    #[cfg(all(feature = "webhook-sql", feature = "axum"))]
    quota_sql_live_support::webhook_contention::exercise(&url).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn calls_at_once_are_exact_on_mariadb_11_4() {
    contention_on("11.4").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn calls_at_once_are_exact_on_mariadb_11_8() {
    contention_on("11.8").await;
}
