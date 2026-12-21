//! A transaction whose future is dropped while its `BEGIN` is on the way
//! (a disconnected client, a timeout, a `select!`) must not leave the pooled
//! connection inside a transaction: the next checkout of that connection runs
//! its statements outside any transaction.
//!
//! A statement dropped inside a transaction while the server answers its first
//! preparation on the connection must not keep that connection out of the
//! pool either: SQLx's MySQL driver (0.9.1) cannot read the answers owed to
//! such a connection, and the ORM pool closes it when it does not settle.
//!
//! Every pooled connection but one is held, so the cancelled operation and the
//! probe that follows it use the same connection. The pool is first filled to
//! its maximum, so that connection exists whatever ran before this contract.

use std::future::Future;
use std::time::Duration;

use futures::FutureExt;
use rullst_orm::schema::{Blueprint, Schema};
use rullst_orm::{Error, Orm};

#[derive(Debug, Clone, Orm)]
#[orm(table = "contract_cancelled_begin_rows", full_row_save)]
struct CancelledBeginRow {
    id: i32,
    name: String,
}

/// How many times each operation is polled before it is dropped: the first
/// poll usually sends `BEGIN` and stops waiting for its answer, later ones
/// land at other points of the round trip.
const POLLS: std::ops::RangeInclusive<usize> = 1..=6;
const ROUNDS: usize = 4;

/// Waits until the free connection is back in the pool, so the first poll
/// of the next operation takes it at once and sends `BEGIN`, then polls
/// `future` up to `polls` times, yielding to the runtime in between, and
/// drops it if it has not finished.
async fn cancel_after<F: Future>(future: F, polls: usize) {
    wait_for_free_connection().await;
    let mut future = std::pin::pin!(future);
    for _ in 0..polls {
        if future.as_mut().now_or_never().is_some() {
            return;
        }
        tokio::task::yield_now().await;
    }
}

/// How long the free connection (or the one the pool opens in its place) may
/// take to be available again after a cancelled operation.
const RETURN_WITHIN: Duration = Duration::from_secs(30);

/// Waits until the free connection is back in the pool.
async fn wait_for_free_connection() {
    let pool = Orm::pool().expect("initialized pool");
    tokio::time::timeout(RETURN_WITHIN, async {
        while pool.num_idle() == 0 {
            tokio::task::yield_now().await;
        }
    })
    .await
    .expect("the free connection returns to the pool");
}

/// Checks out the pool's only free connection and asserts that the server
/// does not consider it inside a transaction.
async fn assert_outside_transaction(driver: &str, case: &str) {
    let pool = Orm::pool().expect("initialized pool");
    // The pool's own acquire timeout is shorter than `RETURN_WITHIN`, so an
    // acquire that timed out is retried until that budget is spent.
    let deadline = tokio::time::Instant::now() + RETURN_WITHIN;
    let mut connection = loop {
        match tokio::time::timeout_at(deadline, pool.acquire()).await {
            Ok(Ok(connection)) => break connection,
            Ok(Err(sqlx::Error::PoolTimedOut)) if tokio::time::Instant::now() < deadline => {}
            Ok(Err(error)) => panic!("{case}: acquire the free connection: {error}"),
            Err(_) => {
                panic!("{case}: the cancelled operation kept the connection for {RETURN_WITHIN:?}")
            }
        }
    };
    match driver {
        // `SAVEPOINT` fails outside a transaction block (SQLSTATE 25P01).
        "postgres" => {
            let error = sqlx::raw_sql("SAVEPOINT rullst_cancelled_begin_probe")
                .execute(&mut *connection)
                .await
                .expect_err(&format!(
                    "{case}: the connection was returned inside a transaction"
                ));
            assert_eq!(
                error
                    .as_database_error()
                    .and_then(|error| error.code())
                    .as_deref(),
                Some("25P01"),
                "{case}: unexpected probe error {error}"
            );
        }
        // `SET TRANSACTION` fails while a transaction is in progress (1568).
        "mysql" => {
            sqlx::raw_sql("SET TRANSACTION READ WRITE")
                .execute(&mut *connection)
                .await
                .unwrap_or_else(|error| {
                    panic!("{case}: the connection was returned inside a transaction: {error}")
                });
        }
        // SQLite refuses a `BEGIN` inside a transaction.
        _ => {
            sqlx::raw_sql("BEGIN")
                .execute(&mut *connection)
                .await
                .unwrap_or_else(|error| {
                    panic!("{case}: the connection was returned inside a transaction: {error}")
                });
            sqlx::raw_sql("ROLLBACK")
                .execute(&mut *connection)
                .await
                .expect("roll back the probe transaction");
        }
    }
}

/// Opens a transaction, polls a statement this connection has never prepared
/// once (on a server database, its first packet is sent and the answer is
/// pending), then drops the statement and the transaction.
async fn cancel_first_prepare(driver: &str, round: usize) {
    let mut transaction = Orm::begin_transaction()
        .await
        .expect("begin the transaction");
    // A statement text unique to this round, so no connection has it cached.
    let placeholder = if driver == "postgres" { "$1" } else { "?" };
    let sql =
        format!("SELECT id FROM contract_cancelled_begin_rows WHERE id = {placeholder} + {round}");
    // Whether the single poll finished does not matter: the connection must
    // come back either way. The text is built from this test's constants.
    let _ = sqlx::query(sqlx::AssertSqlSafe(sql))
        .bind(1_i32)
        .fetch_optional(&mut *transaction)
        .now_or_never();
    drop(transaction);
}

pub(super) async fn exercise() {
    let driver = Orm::driver().expect("initialized driver");
    Schema::create("contract_cancelled_begin_rows", |table: &mut Blueprint| {
        table.id();
        table.string("name").not_null();
    })
    .await
    .expect("create cancelled begin contract table");

    let pool = Orm::pool().expect("initialized pool");
    // Check out every connection the pool may open, then give one back: it
    // is the only one the operations below and their probes can take.
    let mut held = Vec::new();
    for _ in 0..pool.options().get_max_connections() {
        held.push(pool.acquire().await.expect("hold a pooled connection"));
    }
    drop(held.pop());

    // On MySQL/MariaDB each round costs the pool's settle timeout (5 s).
    for round in 0..2 {
        wait_for_free_connection().await;
        cancel_first_prepare(driver, round).await;
        assert_outside_transaction(
            driver,
            &format!("statement cancelled in its first preparation (round {round})"),
        )
        .await;
    }

    for polls in POLLS {
        for round in 0..ROUNDS {
            cancel_after(Orm::begin_transaction(), polls).await;
            assert_outside_transaction(
                driver,
                &format!("Orm::begin_transaction after {polls} polls (round {round})"),
            )
            .await;

            cancel_after(
                Orm::transaction(|_| Box::pin(async { Ok::<(), Error>(()) })),
                polls,
            )
            .await;
            assert_outside_transaction(
                driver,
                &format!("Orm::transaction after {polls} polls (round {round})"),
            )
            .await;

            let mut row = CancelledBeginRow {
                id: 0,
                name: format!("cancelled after {polls} polls"),
            };
            cancel_after(row.save(), polls).await;
            assert_outside_transaction(
                driver,
                &format!("save() after {polls} polls (round {round})"),
            )
            .await;

            // What Nexus, Studio and Capital open their transactions with.
            cancel_after(rullst_orm::__begin_on(pool), polls).await;
            assert_outside_transaction(
                driver,
                &format!("__begin_on after {polls} polls (round {round})"),
            )
            .await;

            // SQLx 0.9.1 counts a PostgreSQL transaction before sending
            // `BEGIN`, so even a direct `Pool::begin` is rolled back; 0.9.0
            // did not (the reason for the `sqlx` minimum).
            if driver == "postgres" {
                cancel_after(pool.begin(), polls).await;
                assert_outside_transaction(
                    driver,
                    &format!("Pool::begin after {polls} polls (round {round})"),
                )
                .await;
            }
        }
    }
    drop(held);
}
