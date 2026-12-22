//! The PostgreSQL part of the ended-transaction contract, built when every
//! feature is on: `strict-postgres` then selects the driver and the
//! `matrix_*` tests are left out. The mutation gate builds that way.
#![cfg(all(feature = "strict-postgres", feature = "strict-mysql"))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

#[path = "driver_contract/ended_transactions.rs"]
mod ended_transactions;

use rullst_orm::Orm;
use testcontainers::{ImageExt, runners::AsyncRunner};
use testcontainers_modules::postgres::Postgres;

#[tokio::test]
async fn ended_transactions_are_reported_on_postgres() {
    // The default image, version 11, has no COMMIT AND CHAIN.
    let container = match Postgres::default().with_tag("17-alpine").start().await {
        Ok(container) => container,
        Err(error) => {
            support::handle_container_start_error("PostgreSQL", error);
            return;
        }
    };
    let host = container.get_host().await.expect("PostgreSQL host");
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("PostgreSQL port");
    Orm::init(&format!(
        "postgres://postgres:postgres@{host}:{port}/postgres"
    ))
    .await
    .expect("initialize PostgreSQL");
    ended_transactions::exercise().await;
}
