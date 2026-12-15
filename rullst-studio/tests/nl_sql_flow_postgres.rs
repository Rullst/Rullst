// Runs under `strict-postgres` (which the all-feature build of the mutation
// gate selects) and under the default `sqlx::Any` build.
#![cfg(all(
    debug_assertions,
    feature = "local",
    any(
        feature = "strict-postgres",
        not(any(feature = "strict-mysql", feature = "strict-sqlite"))
    )
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod nl_sql_support;

use nl_sql_support::Backend;
use testcontainers::{ImageExt, runners::AsyncRunner};
use testcontainers_modules::postgres::Postgres;

#[tokio::test]
async fn approved_read_only_query_runs_in_a_read_only_postgres_transaction() {
    let container = match Postgres::default().with_tag("15").start().await {
        Ok(container) => container,
        Err(error) => {
            nl_sql_support::handle_container_start_error("PostgreSQL", error);
            return;
        }
    };
    let host = container.get_host().await.expect("PostgreSQL host");
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("PostgreSQL port");
    let url = format!("postgres://postgres:postgres@{host}:{port}/postgres");
    nl_sql_support::exercise_nl_sql_flow(&url, Backend::Postgres).await;
}
