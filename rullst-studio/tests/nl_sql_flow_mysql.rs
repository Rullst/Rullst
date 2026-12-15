// Runs under `strict-mysql` and under the default `sqlx::Any` build, the one
// a MySQL project gets without choosing a driver profile.
#![cfg(all(
    debug_assertions,
    feature = "local",
    not(feature = "strict-postgres"),
    not(feature = "strict-sqlite")
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod nl_sql_support;

use nl_sql_support::Backend;
use testcontainers::{ImageExt, runners::AsyncRunner};
use testcontainers_modules::mysql::Mysql;

#[tokio::test]
async fn approved_read_only_query_runs_in_a_read_only_mysql_transaction() {
    let container = match Mysql::default()
        .with_tag("8.0")
        .with_env_var("MYSQL_ROOT_PASSWORD", "root")
        .with_env_var("MYSQL_DATABASE", "testdb")
        .start()
        .await
    {
        Ok(container) => container,
        Err(error) => {
            nl_sql_support::handle_container_start_error("MySQL", error);
            return;
        }
    };
    let host = container.get_host().await.expect("MySQL host");
    let port = container
        .get_host_port_ipv4(3306)
        .await
        .expect("MySQL port");
    let url = format!("mysql://root:root@{host}:{port}/testdb");
    nl_sql_support::exercise_nl_sql_flow(&url, Backend::MySql).await;
}
