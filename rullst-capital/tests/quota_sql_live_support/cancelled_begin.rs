//! An operation dropped at any point (a client that disconnected, a timeout)
//! must not return a pooled connection inside a transaction.
//!
//! SQLx's MySQL driver counts a transaction only after the server has
//! answered `BEGIN`, so a future dropped while that answer is pending would
//! return the connection with the server inside a transaction that SQLx does
//! not know about.
//!
//! The operation is polled only when it is woken, so each poll takes it to
//! its next wait: for the server's answer to one statement, for a task. It
//! is dropped after every number of polls a whole run takes, which includes
//! the wait for the answer to `BEGIN`, and after each drop the connection it
//! used is asked whether its server is inside a transaction. Every pooled
//! connection but one is held meanwhile, so each run and each probe use the
//! same connection.
//!
//! On MySQL that connection has always run the operation to its end once
//! before a run is dropped. SQLx's MySQL driver (0.9.1) never returns a
//! connection dropped inside a transaction while it prepares a statement for
//! the first time; a statement the connection has already prepared is not
//! prepared again. A connection the pool replaced (SQLx closes one dropped
//! while it is being checked out) is recognized by a missing temporary table
//! and runs the operation once more.

// Each test binary names only the servers it runs.
#![allow(dead_code)]

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use rullst_orm::sqlx::{self, Database, Executor, Pool};

/// The server behind a pool, which decides the probe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Server {
    Postgres,
    MySql,
    Sqlite,
}

/// The most runs of an operation one check makes; the operation receives
/// the number of each run.
pub const RUNS: usize = 256;

/// Runs to their end that may count an operation's polls before it is
/// dropped part-way.
const MEASURING_RUNS: usize = 16;

/// How many times every number of polls is tried: the waits of two runs can
/// differ by a poll (an answer read in two parts).
const ROUNDS: usize = 3;

/// How long a run to its end, or the wait for the connection after a run,
/// may take.
const PATIENCE: Duration = Duration::from_secs(20);

const MARK: &str = "CREATE TEMPORARY TABLE rullst_cancelled_begin_prepared (id INT)";
const MARKED: &str = "SELECT COUNT(*) FROM rullst_cancelled_begin_prepared";

/// Polls a future when it is woken, at most `limit` times, and resolves to
/// the number of polls it took to finish and its output, or to `None` as
/// soon as the last allowed poll leaves it waiting. Dropping this drops the
/// future.
struct Limited<F> {
    future: Pin<Box<F>>,
    polls: usize,
    limit: usize,
}

impl<F: Future> Future for Limited<F> {
    type Output = Option<(usize, F::Output)>;

    fn poll(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<Self::Output> {
        self.polls += 1;
        match self.future.as_mut().poll(context) {
            Poll::Ready(output) => Poll::Ready(Some((self.polls, output))),
            Poll::Pending if self.polls >= self.limit => Poll::Ready(None),
            Poll::Pending => Poll::Pending,
        }
    }
}

/// Polls `future` at most `limit` times, then drops it.
async fn poll_then_drop<F: Future>(future: F, limit: usize) -> Option<(usize, F::Output)> {
    let limited = Limited {
        future: Box::pin(future),
        polls: 0,
        limit,
    };
    limited.await
}

/// Runs `future` to its end and returns the number of polls it took and its
/// output.
async fn to_its_end<F: Future>(future: F, case: &str) -> (usize, F::Output) {
    tokio::time::timeout(PATIENCE, poll_then_drop(future, usize::MAX))
        .await
        .unwrap_or_else(|_| panic!("{case}: a whole run did not finish on one connection"))
        .expect("a future polled without a limit finishes")
}

/// Runs `operation` to its end to count its polls, then runs it again for
/// every smaller number of polls and drops it there. After every run, the
/// connection it used must be outside a transaction. `operation` receives
/// the number of the run (below [`RUNS`]), for the values that must differ
/// between runs.
///
/// Returns the output of the first run, for the caller to check that the
/// operation dropped afterwards is one that succeeds.
#[must_use]
pub async fn assert_dropping_leaves_no_transaction<DB, Run>(
    pool: &Pool<DB>,
    server: Server,
    what: &str,
    mut operation: impl FnMut(usize) -> Run,
) -> Run::Output
where
    DB: Database,
    for<'c> &'c mut DB::Connection: Executor<'c, Database = DB>,
    Run: Future,
{
    // Check out every connection the pool may open, then give one back: the
    // only one the runs below and their probes can take.
    let mut held = Vec::new();
    for _ in 0..pool.options().get_max_connections() {
        held.push(pool.acquire().await.expect("hold a pooled connection"));
    }
    drop(held.pop());

    // The free connection is new to the operation: the probe marks it before
    // the run that prepares its statements.
    assert_outside_transaction(pool, server, &format!("{what}, before its first run")).await;
    let (mut total, first) = to_its_end(operation(0), what).await;
    assert_outside_transaction(pool, server, &format!("{what}, run to its end")).await;
    let mut run = 1;
    // SQLite answers from a worker thread, which can finish a statement
    // before the poll that sent it checks for the answer, so a whole run can
    // take a single poll. Count the polls of a few more runs and keep the
    // most, so the drops below stop inside the waits a run can have.
    while total == 1 && run < MEASURING_RUNS {
        let (polls, _) = to_its_end(operation(run), what).await;
        run += 1;
        total = total.max(polls);
        assert_outside_transaction(pool, server, &format!("{what}, run {run} to its end")).await;
    }
    assert!(
        total > 1,
        "{what}: finished without waiting for the server in {run} runs"
    );

    for round in 0..ROUNDS {
        for polls in 1..total {
            let case = format!("{what}, dropped after {polls} of {total} polls (round {round})");
            // A run to its end may follow each dropped one.
            assert!(run + 2 <= RUNS, "{case}: more than {RUNS} runs");
            poll_then_drop(operation(run), polls).await;
            run += 1;
            if assert_outside_transaction(pool, server, &case).await == Connection::New {
                to_its_end(operation(run), &case).await;
                run += 1;
                assert_outside_transaction(pool, server, &format!("{case}, then run to its end"))
                    .await;
            }
        }
    }
    drop(held);
    first
}

/// Whether the probed connection has run the operation to its end before.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Connection {
    Known,
    New,
}

/// Checks out the pool's only free connection, once it is back, and asserts
/// that its server is not inside a transaction. On MySQL it also tells a
/// connection the pool has just opened from the one already used, and marks
/// the new one.
async fn assert_outside_transaction<DB>(pool: &Pool<DB>, server: Server, case: &str) -> Connection
where
    DB: Database,
    for<'c> &'c mut DB::Connection: Executor<'c, Database = DB>,
{
    let mut connection = match tokio::time::timeout(PATIENCE, pool.acquire()).await {
        Ok(Ok(connection)) => connection,
        outcome => panic!(
            "{case}: the connection did not return to the pool ({}); on MySQL, SQLx blocks a \
             connection dropped inside a transaction while it prepares a statement for the \
             first time",
            match outcome {
                Ok(Err(error)) => error.to_string(),
                _ => format!("waited {PATIENCE:?}"),
            }
        ),
    };
    match server {
        // `SAVEPOINT` fails outside a transaction block (SQLSTATE 25P01).
        Server::Postgres => {
            let probe = sqlx::raw_sql("SAVEPOINT rullst_cancelled_begin_probe")
                .execute(&mut *connection)
                .await;
            let Err(error) = probe else {
                panic!("{case}: the connection was returned inside a transaction");
            };
            assert_eq!(
                error
                    .as_database_error()
                    .and_then(|error| error.code())
                    .as_deref(),
                Some("25P01"),
                "{case}: unexpected probe error {error}"
            );
            Connection::Known
        }
        // `SET TRANSACTION` fails while a transaction is in progress (error
        // 1568).
        Server::MySql => {
            sqlx::raw_sql("SET TRANSACTION READ WRITE")
                .execute(&mut *connection)
                .await
                .unwrap_or_else(|error| {
                    panic!("{case}: the connection was returned inside a transaction: {error}")
                });
            if sqlx::raw_sql(MARKED)
                .execute(&mut *connection)
                .await
                .is_ok()
            {
                return Connection::Known;
            }
            sqlx::raw_sql(MARK)
                .execute(&mut *connection)
                .await
                .expect("mark the new connection");
            Connection::New
        }
        // SQLite refuses a `BEGIN` inside a transaction.
        Server::Sqlite => {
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
            Connection::Known
        }
    }
}
