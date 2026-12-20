//! Opening the memory's transactions so that cancelling the caller cannot
//! leave the server inside one.
//!
//! SQLx's MySQL driver counts a transaction only after the server has
//! answered `BEGIN`. A request dropped while that answer is pending (a client
//! that disconnected, a timeout) would return the connection to the pool
//! inside a transaction that SQLx does not know about, and later statements
//! on it would never be committed. On MySQL and MariaDB the `BEGIN` round
//! trip therefore runs in its own task, which finishes it; a transaction
//! nobody receives is dropped, which queues its rollback. Acquiring the
//! connection stays in the caller.
//!
//! PostgreSQL and SQLite begin in the caller, as `Pool::begin` does: SQLx's
//! PostgreSQL driver (since 0.9.1) counts the transaction before sending
//! `BEGIN`, and its SQLite driver rolls back a `BEGIN` nobody acknowledged.

use super::SqlChatBackend;
use sqlx::{Any, AnyPool, Transaction};

/// Whether the `BEGIN` of a pool for `backend` runs in its own task.
pub(super) fn begins_in_task(backend: SqlChatBackend) -> bool {
    matches!(backend, SqlChatBackend::Mysql)
}

/// Opens a transaction on `pool`. A `BEGIN` task that did not finish (a
/// panic, a runtime shutting down) is reported as [`sqlx::Error::Io`].
pub(super) async fn begin(
    pool: &AnyPool,
    backend: SqlChatBackend,
) -> Result<Transaction<'static, Any>, sqlx::Error> {
    let connection = pool.acquire().await?;
    let begin = Transaction::begin(connection, None);
    let runtime = tokio::runtime::Handle::try_current()
        .ok()
        .filter(|_| begins_in_task(backend));
    let Some(runtime) = runtime else {
        return begin.await;
    };
    match runtime.spawn(begin).await {
        Ok(result) => result,
        Err(error) => Err(sqlx::Error::Io(std::io::Error::other(error))),
    }
}

#[cfg(test)]
mod tests {
    use super::{SqlChatBackend, begins_in_task};

    #[test]
    fn only_mysql_begins_in_a_task() {
        assert!(begins_in_task(SqlChatBackend::Mysql));
        assert!(!begins_in_task(SqlChatBackend::Postgres));
        assert!(!begins_in_task(SqlChatBackend::Sqlite));
    }
}
