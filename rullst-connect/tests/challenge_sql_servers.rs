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
    pool.close().await;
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
    a_challenge_that_was_not_deleted_is_an_error(&pool).await;
    pool.close().await;
}

/// MariaDB can answer a stopped DELETE with zero rows and no error. Here the
/// table is a view that hides its rows from DELETE statements.
#[cfg(feature = "mysql")]
async fn a_challenge_that_was_not_deleted_is_an_error(pool: &sqlx::MySqlPool) {
    use rullst_connect::challenge::{ChallengeError, ChallengeStore as _, SqlChallengeStore};
    let run = async |sql: &'static str| {
        sqlx::raw_sql(sql).execute(pool).await.unwrap();
    };
    let store = SqlChallengeStore::open(pool.clone(), 1_000).await.unwrap();
    let stored = challenge_sql_support::live_challenge();
    let id = store.save(&stored).await.unwrap();
    run("RENAME TABLE rullst_connect_login_challenges TO stored_challenges").await;
    run("CREATE FUNCTION deleting() RETURNS INT NOT DETERMINISTIC READS SQL DATA RETURN (SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE ID = CONNECTION_ID() AND INFO LIKE 'DELETE%')").await;
    run("CREATE VIEW rullst_connect_login_challenges AS SELECT * FROM stored_challenges WHERE deleting() = 0").await;
    let refused = store.remove(&id).await;
    assert!(
        matches!(refused, Err(ChallengeError::StorageUnavailable(_))),
        "{refused:?}"
    );
    run("DROP VIEW rullst_connect_login_challenges").await;
    run("DROP FUNCTION deleting").await;
    run("RENAME TABLE stored_challenges TO rullst_connect_login_challenges").await;
    assert_eq!(store.remove(&id).await, Ok(Some(stored)));
    assert_eq!(store.remove(&id).await, Ok(None));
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
