// Runs under `strict-mysql` and under the default `sqlx::Any` build, the one
// a MariaDB project gets without choosing a driver profile.
#![cfg(all(
    debug_assertions,
    feature = "local",
    not(feature = "strict-postgres"),
    not(feature = "strict-sqlite")
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod nl_sql_support;

use nl_sql_support::Backend;
use testcontainers::runners::AsyncRunner;
use testcontainers_modules::mariadb::Mariadb;

#[tokio::test]
async fn approved_read_only_query_runs_in_a_read_only_mariadb_transaction() {
    let container = match Mariadb::default().start().await {
        Ok(container) => container,
        Err(error) => {
            nl_sql_support::handle_container_start_error("MariaDB", error);
            return;
        }
    };
    let host = container.get_host().await.expect("MariaDB host");
    let port = container
        .get_host_port_ipv4(3306)
        .await
        .expect("MariaDB port");
    let url = format!("mysql://root@{host}:{port}/test");
    nl_sql_support::exercise_nl_sql_flow(&url, Backend::MySql).await;
}
