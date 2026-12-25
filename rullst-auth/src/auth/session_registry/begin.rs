//! Opening the registry's transactions so that cancelling the caller cannot
//! leave the server inside one.
//!
//! SQLx's MySQL driver counts a transaction only after the server has
//! answered `BEGIN`. A sign-in dropped while that answer is pending (a client
//! that disconnected, a timeout) would return the connection to the pool
//! inside a transaction that SQLx does not know about, and later statements
//! on it would never be committed. On MySQL the `BEGIN` round trip therefore
//! runs in its own task, which finishes it; a transaction nobody receives is
//! dropped, which queues its rollback. Acquiring the connection stays in the
//! caller.
//!
//! PostgreSQL and SQLite begin in the caller, as `Pool::begin` does: SQLx's
//! PostgreSQL driver (since 0.9.1) counts the transaction before sending
//! `BEGIN`, and its SQLite driver rolls back a `BEGIN` nobody acknowledged.

use super::sql::Dialect;
use sqlx::{Executor, Pool, SqlSafeStr, Transaction};
use tracing::Instrument;

/// Opens a transaction on `pool` with `statement`, or with the database's
/// plain `BEGIN` for `None`. `before`, when there is one, runs on the
/// connection first; a connection where it fails is closed. When the `BEGIN`
/// fails instead, SQLx returns the connection to the pool: an isolation level
/// that `before` set then applies to the connection's next transaction. A
/// `BEGIN` task that did not finish (a panic, a runtime shutting down) is
/// reported as [`sqlx::Error::Io`].
pub(super) async fn begin<DB: Dialect>(
    pool: &Pool<DB>,
    before: Option<&'static str>,
    statement: Option<&'static str>,
) -> Result<Transaction<'static, DB>, sqlx::Error>
where
    for<'c> &'c mut DB::Connection: Executor<'c, Database = DB>,
{
    let mut connection = pool.acquire().await?;
    let begin = async move {
        if let Some(before) = before {
            let first = sqlx::raw_sql(before.into_sql_str());
            if let Err(error) = first.execute(&mut *connection).await {
                connection.close_on_drop();
                return Err(error);
            }
        }
        Transaction::begin(connection, statement.map(SqlSafeStr::into_sql_str)).await
    };
    let runtime = tokio::runtime::Handle::try_current()
        .ok()
        .filter(|_| DB::BEGIN_IN_TASK);
    let Some(runtime) = runtime else {
        return begin.await;
    };
    match runtime
        .spawn(begin.instrument(tracing::Span::current()))
        .await
    {
        Ok(result) => result,
        Err(error) => Err(sqlx::Error::Io(std::io::Error::other(error))),
    }
}
