//! Opening the pooled transaction of [`Orm::begin_transaction`](super::Orm::begin_transaction)
//! so that cancelling the caller cannot leave the server inside a transaction.
//!
//! SQLx's MySQL driver (and its PostgreSQL driver before 0.9.1) counts a
//! transaction only after the server has answered `BEGIN`. A future dropped
//! while that answer is pending (a client that disconnected, a timeout layer,
//! a `select!`) returns the connection to the pool with the server inside a
//! transaction that SQLx does not know about. The pool's `after_release` hook
//! cannot see it: SQLx keeps the server's transaction status private, so
//! detecting it there would cost a query on every release. Later checkouts
//! would then run inside that transaction, holding its locks, never committing
//! their writes and, after one failed statement, failing every statement.
//!
//! The `BEGIN` round trip therefore runs in its own task. Cancelling the
//! caller only stops waiting for it; the task finishes the round trip, and a
//! transaction nobody receives is dropped, which queues its rollback with the
//! depth SQLx now counts. Acquiring the connection stays in the caller, so a
//! cancelled caller never takes a connection from the pool.
//!
//! SQLite needs no task: its driver acknowledges `BEGIN` through a rendezvous
//! channel and rolls the transaction back on its worker thread when the
//! caller is gone.

use tracing::Instrument;

use crate::RullstPool;
use crate::db::Transaction;

/// Whether the `BEGIN` of a pool for `driver` (as [`super::Orm::try_driver`]
/// names it) runs in its own task.
pub(super) fn begins_in_task(driver: &str) -> bool {
    driver != "sqlite"
}

/// Acquires a connection from `pool` and opens a transaction on it; with
/// `in_task`, the `BEGIN` round trip runs in a spawned task that completes
/// even when this future is dropped.
pub(super) async fn begin(
    pool: &RullstPool,
    in_task: bool,
) -> Result<Transaction<'static>, crate::Error> {
    let connection = pool.acquire().await?;
    let begin = Transaction::begin(connection, None);
    let runtime = tokio::runtime::Handle::try_current()
        .ok()
        .filter(|_| in_task);
    let Some(runtime) = runtime else {
        return begin.await.map_err(Into::into);
    };
    match runtime
        .spawn(begin.instrument(tracing::Span::current()))
        .await
    {
        Ok(result) => result.map_err(Into::into),
        Err(error) => Err(crate::Error::Internal(format!(
            "the task opening the transaction did not finish: {error}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::begins_in_task;

    #[test]
    fn only_server_databases_begin_in_a_task() {
        assert!(begins_in_task("postgres"));
        assert!(begins_in_task("mysql"));
        assert!(!begins_in_task("sqlite"));
    }
}
