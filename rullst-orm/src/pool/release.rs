//! The check that an `Orm::init*` pool, and a pool a Rullst crate opens
//! itself for MySQL or MariaDB, runs on a connection that returns to it.

use std::future::Future;
use std::time::Duration;

use super::savepoint;

/// How long a returning MySQL/MariaDB connection may take to read the
/// answers still owed to it before the pool closes it instead.
const MYSQL_SETTLE_TIMEOUT: Duration = Duration::from_secs(5);

/// `<sqlx::MySql as sqlx::Database>::NAME`, which also names a MariaDB
/// connection and exists only in a build with SQLx's MySQL driver.
const MYSQL_NAME: &str = "MySQL";

/// Gives a pool the `after_release` hook of an `Orm::init*` pool: on
/// MySQL/MariaDB, first read the answers still owed to the connection, giving
/// up when they stop arriving for [`MYSQL_SETTLE_TIMEOUT`]; then
/// [`savepoint::release_outside_transaction`].
///
/// A statement dropped inside a transaction while the server answers its
/// first preparation on that connection leaves SQLx's MySQL driver (0.9.1)
/// out of step with the server: the rollback that dropping the transaction
/// queues then waits for packets the server never sends. SQLx's release
/// ping reads those answers first, with no time limit, so the connection and
/// its pool slot stay taken until the server or a proxy closes it. Reading
/// the answers here, with a limit, makes the pool close such a connection
/// instead (the server rolls back the transaction of a closed connection),
/// and the pool opens a new one when it is needed. A connection with nothing
/// owed reads nothing, so this costs no round trip.
///
/// The limit only fires while the read waits for the server: SQLx's socket
/// read does not yield while data is available, so the rows a dropped stream
/// left unread are still read to the end while they keep arriving, and the
/// connection is reused as before. A connection whose server stays quiet for
/// the limit (the out-of-step driver above, a statement still running, a long
/// rollback) is closed; a statement the application cancelled that is still
/// running then may be aborted by the server.
// Used by `rullst-capital` and `rullst-ai`.
pub fn settle_on_release<DB: sqlx::Database>(
    options: sqlx::pool::PoolOptions<DB>,
) -> sqlx::pool::PoolOptions<DB> {
    options.after_release(|connection, _metadata| {
        Box::pin(async move {
            if settles_on_release(backend_name::<DB>(connection)) {
                settle(sqlx::Connection::flush(connection), MYSQL_SETTLE_TIMEOUT).await?;
            }
            savepoint::release_outside_transaction::<DB>(connection).await
        })
    })
}

/// Whether a returning connection of the SQLx backend `name` reads the
/// answers still owed to it first: only MySQL/MariaDB does.
fn settles_on_release(name: &str) -> bool {
    name == MYSQL_NAME
}

/// Waits for `flush` (SQLx's `Connection::flush`, which reads the answers
/// still owed to the connection and which its release ping runs first),
/// failing with a timed-out I/O error once `limit` has passed while `flush`
/// waits for data. The limit is checked only when `flush` yields, and SQLx's
/// MySQL read does not yield while data is available, so answers that keep
/// arriving are read to the end (measured: 12.3 s for a 9-million-row
/// result, then the same connection reused). An error makes the pool close
/// the connection without a graceful shutdown.
async fn settle(
    flush: impl Future<Output = Result<(), sqlx::Error>>,
    limit: Duration,
) -> Result<(), sqlx::Error> {
    match tokio::time::timeout(limit, flush).await {
        Ok(result) => result,
        Err(_) => {
            tracing::warn!(
                timeout = ?limit,
                "closing a returned MySQL connection that did not settle in time"
            );
            Err(sqlx::Error::Io(std::io::Error::new(
                std::io::ErrorKind::TimedOut,
                "the returned connection did not read its pending answers in time",
            )))
        }
    }
}

/// The SQLx backend name of `connection`; for a `sqlx::Any` pool, that of the
/// driver behind it.
// Needs a live connection; the MySQL, MariaDB, PostgreSQL and SQLite driver
// contracts (`tests/driver_contract/cancelled_begin.rs`) cover it.
#[cfg_attr(test, mutants::skip)]
fn backend_name<DB: sqlx::Database>(connection: &DB::Connection) -> &str {
    let connection: &dyn std::any::Any = connection;
    match connection.downcast_ref::<sqlx::AnyConnection>() {
        Some(connection) => connection.backend_name(),
        None => DB::NAME,
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{MYSQL_NAME, settle, settles_on_release};

    #[test]
    fn only_mysql_connections_settle_on_release() {
        assert!(settles_on_release(MYSQL_NAME));
        assert!(!settles_on_release("PostgreSQL"));
        assert!(!settles_on_release("SQLite"));
    }

    #[tokio::test]
    async fn a_settled_connection_is_released() {
        settle(async { Ok(()) }, Duration::from_secs(5))
            .await
            .expect("nothing owed");
    }

    #[tokio::test]
    async fn a_failed_read_is_returned() {
        let error = settle(
            async { Err(sqlx::Error::Protocol("out of step".into())) },
            Duration::from_secs(5),
        )
        .await
        .expect_err("the read failed");
        assert!(matches!(error, sqlx::Error::Protocol(_)), "{error}");
    }

    #[tokio::test]
    async fn a_connection_that_never_settles_fails_after_the_limit() {
        let limit = Duration::from_millis(50);
        let started = Instant::now();
        let error = settle(std::future::pending(), limit)
            .await
            .expect_err("the answers never arrive");
        assert!(started.elapsed() >= limit);
        match error {
            sqlx::Error::Io(error) => assert_eq!(error.kind(), std::io::ErrorKind::TimedOut),
            other => panic!("unexpected error {other}"),
        }
    }

    /// Whether a pool of one gives the same connection out again.
    #[cfg(any(feature = "drivers-all", feature = "strict-sqlite", feature = "turso"))]
    async fn keeps_the_connection(leaves_a_transaction_open: bool) -> bool {
        use sqlx_core::transaction::TransactionManager as _;

        let pool = super::settle_on_release(sqlx::sqlite::SqlitePoolOptions::new())
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("pool");
        let mut connection = pool.acquire().await.expect("connection");
        sqlx::query("CREATE TEMP TABLE same (id INTEGER)")
            .execute(&mut *connection)
            .await
            .expect("mark");
        if leaves_a_transaction_open {
            <sqlx::Sqlite as sqlx::Database>::TransactionManager::begin(&mut connection, None)
                .await
                .expect("begin");
        }
        drop(connection);
        let mut connection = pool.acquire().await.expect("next connection");
        sqlx::query("SELECT id FROM same")
            .execute(&mut *connection)
            .await
            .is_ok()
    }

    #[cfg(any(feature = "drivers-all", feature = "strict-sqlite", feature = "turso"))]
    #[tokio::test]
    async fn only_a_connection_with_an_open_transaction_is_closed() {
        assert!(keeps_the_connection(false).await);
        assert!(!keeps_the_connection(true).await);
    }
}
