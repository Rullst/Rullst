//! The check an `Orm::init*` pool runs on a connection that returns to it.

use std::future::Future;
use std::time::Duration;

use futures::future::BoxFuture;
use sqlx::pool::PoolConnectionMetadata;

use super::savepoint;
use crate::database::RullstDatabase;

type Connection = <RullstDatabase as sqlx::Database>::Connection;

/// How long a returning MySQL/MariaDB connection may take to read the
/// answers still owed to it before the pool closes it instead.
const MYSQL_SETTLE_TIMEOUT: Duration = Duration::from_secs(5);

/// `<sqlx::MySql as sqlx::Database>::NAME`, which also names a MariaDB
/// connection and exists only in a build with SQLx's MySQL driver.
const MYSQL_NAME: &str = "MySQL";

/// Pool `after_release` hook: on MySQL/MariaDB, first reads the answers
/// still owed to the connection, giving up when they stop arriving for
/// [`MYSQL_SETTLE_TIMEOUT`]; then [`savepoint::release_outside_transaction`].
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
pub(super) fn settle_then_release(
    connection: &mut Connection,
    metadata: PoolConnectionMetadata,
) -> BoxFuture<'_, Result<bool, sqlx::Error>> {
    Box::pin(async move {
        if settles_on_release(backend_name(connection)) {
            settle(sqlx::Connection::flush(connection), MYSQL_SETTLE_TIMEOUT).await?;
        }
        savepoint::release_outside_transaction(connection, metadata).await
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

/// The SQLx backend name of `connection`.
// Needs a live connection; the MySQL, MariaDB, PostgreSQL and SQLite driver
// contracts (`tests/driver_contract/cancelled_begin.rs`) cover it.
#[cfg(not(any(
    feature = "strict-postgres",
    feature = "strict-mysql",
    feature = "strict-sqlite"
)))]
#[cfg_attr(test, mutants::skip)]
fn backend_name(connection: &Connection) -> &str {
    connection.backend_name()
}

/// The SQLx backend name of `connection`.
// The `strict-mysql` driver contract covers it. The all-feature build that
// mutation runs measure is a PostgreSQL build, where any name but "MySQL"
// behaves the same.
#[cfg(any(
    feature = "strict-postgres",
    feature = "strict-mysql",
    feature = "strict-sqlite"
))]
#[cfg_attr(test, mutants::skip)]
fn backend_name(_connection: &Connection) -> &'static str {
    <RullstDatabase as sqlx::Database>::NAME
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
}
