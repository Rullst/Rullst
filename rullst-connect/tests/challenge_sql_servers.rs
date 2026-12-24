//! The SQL login-challenge contract on owned PostgreSQL, MySQL and MariaDB
//! servers.
//!
//! `.github/check-connect-sql.py` starts the servers, sets the URLs and runs
//! these ignored tests. Each test first drops the challenge table, so a rerun
//! or a mutation run starts from an empty database.
#![cfg(any(feature = "postgres", feature = "mysql"))]

mod challenge_sql_support;

use challenge_sql_support::cancelled_begin::Server;

fn url(variable: &str) -> String {
    std::env::var(variable).unwrap_or_else(|_| panic!("{variable} must name a disposable database"))
}

#[cfg(feature = "postgres")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs RULLST_CONNECT_TEST_POSTGRES_URL; run .github/check-connect-sql.py"]
async fn postgres_challenge_contract() {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(8)
        .connect(&url("RULLST_CONNECT_TEST_POSTGRES_URL"))
        .await
        .unwrap();
    sqlx::query("DROP TABLE IF EXISTS rullst_connect_login_challenges")
        .execute(&pool)
        .await
        .unwrap();
    challenge_sql_support::exercise(pool.clone()).await;
    challenge_sql_support::exercise_dropped_operations(pool.clone(), Server::Postgres).await;
    postgres_saves_wait_for_a_stalled_one_for_a_bounded_time(pool.clone()).await;
    pool.close().await;
}

/// The key of the advisory lock that `SqlChallengeStore` takes.
#[cfg(feature = "postgres")]
async fn postgres_saves_wait_for_a_stalled_one_for_a_bounded_time(pool: sqlx::PgPool) {
    use rullst_connect::challenge::{ChallengeError, ChallengeStore, SqlChallengeStore};
    use std::time::Duration;

    let mut stalled = pool.begin().await.unwrap();
    sqlx::query("SELECT pg_advisory_xact_lock(7212650481207635562)")
        .execute(&mut *stalled)
        .await
        .unwrap();
    let refusing = SqlChallengeStore::open(pool.clone(), 1_000).await.unwrap();
    let live = challenge_sql_support::challenge(1_800_000_000, 1_800_000_100);
    refusing.save(&live).await.unwrap();
    let replacing = refusing.replace_oldest_when_full();
    let waiting = tokio::time::timeout(Duration::from_secs(30), replacing.save(&live)).await;
    assert!(
        matches!(waiting, Ok(Err(ChallengeError::StorageUnavailable(_)))),
        "{waiting:?}"
    );
    stalled.rollback().await.unwrap();
    replacing.save(&live).await.unwrap();
    // The timeout ends with its transaction.
    let timeout: String = sqlx::query_scalar("SHOW lock_timeout")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(timeout, "0");
}

#[cfg(feature = "mysql")]
async fn mysql_contract(url: &str) {
    let pool = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(8)
        .connect(url)
        .await
        .unwrap();
    sqlx::query("DROP TABLE IF EXISTS rullst_connect_login_challenges")
        .execute(&pool)
        .await
        .unwrap();
    challenge_sql_support::exercise(pool.clone()).await;
    challenge_sql_support::exercise_dropped_operations(pool.clone(), Server::MySql).await;
    pool.close().await;
}

#[cfg(feature = "mysql")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs RULLST_CONNECT_TEST_MYSQL_URL; run .github/check-connect-sql.py"]
async fn mysql_challenge_contract() {
    mysql_contract(&url("RULLST_CONNECT_TEST_MYSQL_URL")).await;
}

/// MariaDB 11.8 refuses a row changed since a transaction's snapshot where
/// MySQL waits or reports a deadlock.
#[cfg(feature = "mysql")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "needs RULLST_CONNECT_TEST_MARIADB_URL; run .github/check-connect-sql.py"]
async fn mariadb_challenge_contract() {
    mysql_contract(&url("RULLST_CONNECT_TEST_MARIADB_URL")).await;
}
