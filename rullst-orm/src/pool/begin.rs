//! Opening a pooled transaction so that cancelling the caller cannot leave
//! the server inside a transaction: [`Orm::begin_transaction`](super::Orm::begin_transaction)
//! and, for the Rullst crates that open a transaction on a pool themselves,
//! [`begin_on`].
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

use super::dsn;
use crate::RullstPool;
use crate::db::Transaction;

/// Whether the `BEGIN` of a pool for `driver` (as [`super::Orm::try_driver`]
/// names it) runs in its own task.
pub(super) fn begins_in_task(driver: &str) -> bool {
    driver != "sqlite"
}

/// Whether the `BEGIN` of `pool` runs in its own task: the rule of
/// [`begins_in_task`] for the database the pool connects to. A `sqlx::Any`
/// pool is classified by its URL, as `Orm::init` classifies the global one,
/// and a typed pool by its driver.
fn pool_begins_in_task<DB: sqlx::Database>(pool: &sqlx::Pool<DB>) -> bool {
    let options = pool.connect_options();
    let options: &dyn std::any::Any = &*options;
    match options.downcast_ref::<sqlx::any::AnyConnectOptions>() {
        Some(options) => begins_in_task(dsn::driver_for_url(options.database_url.as_str())),
        None => DB::NAME != SQLITE_NAME,
    }
}

/// `<sqlx::Sqlite as sqlx::Database>::NAME`, which exists only in a build
/// with SQLx's SQLite driver.
const SQLITE_NAME: &str = "SQLite";

/// Why [`open`] has no transaction to return.
enum Failure {
    /// Acquiring the connection or the `BEGIN` itself failed.
    Database(sqlx::Error),
    /// The task running the `BEGIN` panicked or its runtime is shutting down.
    Task(tokio::task::JoinError),
}

/// Acquires a connection from `pool` and opens a transaction on it; with
/// `in_task`, the `BEGIN` round trip runs in a spawned task that completes
/// even when this future is dropped. `statement`, when there is one, runs on
/// the connection before the `BEGIN`; a connection where it fails is closed.
/// When the `BEGIN` fails instead, SQLx returns the connection to the pool:
/// an isolation level that `statement` set then applies to the connection's
/// next transaction, whoever opens it, and to no later one.
async fn open<DB: sqlx::Database>(
    pool: &sqlx::Pool<DB>,
    in_task: bool,
    statement: Option<&'static str>,
) -> Result<sqlx::Transaction<'static, DB>, Failure>
where
    for<'c> &'c mut DB::Connection: sqlx::Executor<'c, Database = DB>,
{
    let mut connection = pool.acquire().await.map_err(Failure::Database)?;
    // Two round trips. Sent as one packet, a `KILL QUERY` that arrives
    // between the two statements makes MySQL and MariaDB announce a second
    // answer and never send it, and SQLx waits for it without a limit.
    let begin = async move {
        if let Some(statement) = statement {
            let first = sqlx::raw_sql(sqlx::SqlStr::from_static(statement));
            if let Err(error) = first.execute(&mut *connection).await {
                connection.close_on_drop();
                return Err(error);
            }
        }
        sqlx::Transaction::begin(connection, None).await
    };
    let runtime = tokio::runtime::Handle::try_current()
        .ok()
        .filter(|_| in_task);
    let Some(runtime) = runtime else {
        return begin.await.map_err(Failure::Database);
    };
    match runtime
        .spawn(begin.instrument(tracing::Span::current()))
        .await
    {
        Ok(result) => result.map_err(Failure::Database),
        Err(error) => Err(Failure::Task(error)),
    }
}

/// [`open`] for [`Orm::begin_transaction`](super::Orm::begin_transaction).
pub(super) async fn begin(
    pool: &RullstPool,
    in_task: bool,
) -> Result<Transaction<'static>, crate::Error> {
    match open(pool, in_task, None).await {
        Ok(transaction) => Ok(transaction),
        Err(Failure::Database(error)) => Err(error.into()),
        Err(Failure::Task(error)) => Err(crate::Error::Internal(format!(
            "the task opening the transaction did not finish: {error}"
        ))),
    }
}

/// `Pool::begin` for the Rullst crates that open a transaction on a pool
/// themselves (the application's pool or a store's own): on a PostgreSQL or
/// MySQL pool the `BEGIN` round trip runs in its own task, exactly as in
/// [`Orm::begin_transaction`](super::Orm::begin_transaction), so dropping the
/// returned future never returns the connection to the pool inside a
/// transaction. It opens no tracing span of its own and returns SQLx's error;
/// a `BEGIN` task that did not finish is reported as [`sqlx::Error::Io`].
// Used by `rullst-nexus`, `rullst-studio` and `rullst-capital`.
pub async fn begin_on<DB: sqlx::Database>(
    pool: &sqlx::Pool<DB>,
) -> Result<sqlx::Transaction<'static, DB>, sqlx::Error>
where
    for<'c> &'c mut DB::Connection: sqlx::Executor<'c, Database = DB>,
{
    begin_on_with(pool, None).await
}

/// [`begin_on`] after `statement`, when there is one: a single statement for
/// the next transaction of the connection, such as `SET TRANSACTION`.
// Used by `rullst-capital`.
pub async fn begin_on_with<DB: sqlx::Database>(
    pool: &sqlx::Pool<DB>,
    statement: Option<&'static str>,
) -> Result<sqlx::Transaction<'static, DB>, sqlx::Error>
where
    for<'c> &'c mut DB::Connection: sqlx::Executor<'c, Database = DB>,
{
    match open(pool, pool_begins_in_task(pool), statement).await {
        Ok(transaction) => Ok(transaction),
        Err(Failure::Database(error)) => Err(error),
        Err(Failure::Task(error)) => Err(sqlx::Error::Io(std::io::Error::other(error))),
    }
}

#[cfg(test)]
#[allow(clippy::expect_used, clippy::unwrap_used)]
mod tests {
    use super::begins_in_task;

    #[test]
    fn only_server_databases_begin_in_a_task() {
        assert!(begins_in_task("postgres"));
        assert!(begins_in_task("mysql"));
        assert!(!begins_in_task("sqlite"));
    }

    /// Lazy pools: classifying a pool opens no connection.
    #[cfg(feature = "drivers-all")]
    #[tokio::test]
    async fn an_any_pool_is_classified_by_its_url() {
        sqlx::any::install_default_drivers();
        for (url, in_task) in [
            ("postgres://localhost/app", true),
            ("postgresql://localhost/app", true),
            ("mysql://localhost/app", true),
            ("mariadb://localhost/app", true),
            ("sqlite::memory:", false),
        ] {
            let pool = sqlx::any::AnyPoolOptions::new()
                .connect_lazy(url)
                .expect("lazy pool");
            assert_eq!(super::pool_begins_in_task(&pool), in_task, "{url}");
        }
    }

    #[cfg(any(feature = "drivers-all", feature = "strict-postgres"))]
    #[tokio::test]
    async fn a_typed_postgres_pool_begins_in_a_task() {
        let pool = sqlx::postgres::PgPoolOptions::new()
            .connect_lazy("postgres://localhost/app")
            .expect("lazy pool");
        assert!(super::pool_begins_in_task(&pool));
    }

    #[cfg(any(feature = "drivers-all", feature = "strict-mysql"))]
    #[tokio::test]
    async fn a_typed_mysql_pool_begins_in_a_task() {
        let pool = sqlx::mysql::MySqlPoolOptions::new()
            .connect_lazy("mysql://localhost/app")
            .expect("lazy pool");
        assert!(super::pool_begins_in_task(&pool));
    }

    #[cfg(any(feature = "drivers-all", feature = "strict-sqlite"))]
    #[tokio::test]
    async fn a_typed_sqlite_pool_begins_inline() {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .connect_lazy("sqlite::memory:")
            .expect("lazy pool");
        assert!(!super::pool_begins_in_task(&pool));
        assert_eq!(
            <sqlx::Sqlite as sqlx::Database>::NAME,
            super::SQLITE_NAME,
            "the name a typed SQLite pool is recognized by"
        );
    }
}
