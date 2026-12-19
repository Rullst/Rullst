//! SQLite execution for Studio's SQL assistant: a connection of its own.
//!
//! SQLite has no read-only transaction, and `sqlx-sqlite` runs every
//! statement of a text. So Studio does not use the application's pool here:
//! it opens the same database file with `SQLITE_OPEN_READONLY`, which no
//! statement can undo and which SQLite also applies to a database the
//! statement attaches. `PRAGMA query_only` is a second, independent switch
//! (it also refuses temporary tables). The statement is stopped at the
//! deadline and the connection is closed, so nothing of this reaches a pooled
//! connection.
//!
//! The `:memory:` URL of a `sqlx::Any` pool names a new private database on
//! every parse, so that database cannot be read this way and is refused. The
//! options of a SQLite pool carry the name its connections share.

use futures_util::TryStreamExt;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteRow};
use sqlx::{ConnectOptions, Connection, Row, ValueRef};
use std::str::FromStr;
use std::time::Instant;

use crate::data_browser::cells::UNREADABLE_MARKER;

use super::executor::{ExecuteError, RowSink, finish};

/// Shown for a database only the connection that created it can read.
pub(super) const IN_MEMORY: &str = "Studio runs SQL on its own read-only SQLite connection, \
     which cannot see an in-memory database. Use a database file.";

/// Virtual-machine steps between two looks at the clock.
const PROGRESS_INTERVAL: i32 = 1_000;

/// Options that open the database behind a pool read-only, without creating
/// it, from the options the pool connects with.
pub(super) fn read_only_options<O>(pool_options: &O) -> Result<SqliteConnectOptions, ExecuteError>
where
    O: ConnectOptions + 'static,
{
    let any: &dyn std::any::Any = pool_options;
    let options = match any.downcast_ref::<SqliteConnectOptions>() {
        // A SQLite pool: its own options, which name the same database, an
        // in-memory one included. They are not asked for a URL:
        // `sqlx-sqlite` panics on a file name it cannot write as one.
        Some(options) => options.clone(),
        // A `sqlx::Any` pool keeps the URL it was opened with.
        None => from_url(pool_options.to_url_lossy().as_str())?,
    };
    Ok(options.read_only(true).create_if_missing(false))
}

fn from_url(database_url: &str) -> Result<SqliteConnectOptions, ExecuteError> {
    if is_anonymous_memory(database_url) {
        return Err(ExecuteError::Unsupported(IN_MEMORY));
    }
    SqliteConnectOptions::from_str(database_url).map_err(|_| ExecuteError::Database)
}

/// Whether the URL names `:memory:`, for which `sqlx-sqlite` makes a new
/// private database on every parse.
fn is_anonymous_memory(database_url: &str) -> bool {
    let location = database_url
        .trim_start_matches("sqlite://")
        .trim_start_matches("sqlite:");
    location.split('?').next() == Some(":memory:")
}

/// Runs `statement` on a new connection opened with `options` and closes it.
pub(super) async fn run(
    options: &SqliteConnectOptions,
    statement: &str,
    deadline: Instant,
) -> Result<RowSink, ExecuteError> {
    let mut connection = options
        .connect()
        .await
        .map_err(|_| ExecuteError::Database)?;
    let outcome = run_on(&mut connection, statement, deadline).await;
    // The connection is not reused, so its pragma and progress handler end
    // here. A close error leaves nothing to undo on a read-only connection.
    let _ = connection.close().await;
    outcome
}

async fn run_on(
    connection: &mut SqliteConnection,
    statement: &str,
    deadline: Instant,
) -> Result<RowSink, ExecuteError> {
    connection
        .lock_handle()
        .await
        .map_err(|_| ExecuteError::Database)?
        .set_progress_handler(PROGRESS_INTERVAL, move || {
            // `false` interrupts the statement: no time is left.
            deadline.checked_duration_since(Instant::now()).is_some()
        });
    sqlx::query("PRAGMA query_only = ON")
        .execute(&mut *connection)
        .await
        .map_err(|_| ExecuteError::Database)?;

    let mut transaction = connection
        .begin()
        .await
        .map_err(|_| ExecuteError::Database)?;
    let rows = collect(&mut transaction, statement).await;
    // A statement that ended Studio's transaction (a `COMMIT` SQLite ran) is
    // reported, not ignored. Since 0.9.1 `sqlx-sqlite` answers a rollback
    // outside a transaction with success, so SQLite is asked instead: `BEGIN`
    // fails inside a transaction and opens one, which the rollback ends,
    // outside it.
    let ended = sqlx::raw_sql("BEGIN")
        .execute(&mut *transaction)
        .await
        .is_ok();
    let rollback = transaction.rollback().await;
    finish(
        rows,
        if ended {
            Err(TRANSACTION_ENDED)
        } else {
            rollback
        },
    )
}

/// The rollback outcome of a run whose statement ended the transaction.
const TRANSACTION_ENDED: sqlx::Error = sqlx::Error::BeginFailed;

async fn collect(
    connection: &mut SqliteConnection,
    statement: &str,
) -> Result<RowSink, sqlx::Error> {
    let mut sink = RowSink::default();
    let mut builder = sqlx::QueryBuilder::<sqlx::Sqlite>::new(statement);
    let mut stream = builder.build().fetch(connection);
    while let Some(row) = stream.try_next().await? {
        if !sink.accept(&row, cell_text) {
            break;
        }
    }
    Ok(sink)
}

/// One cell as text: `NULL`, a text, integer or real value, or the marker of
/// a present value that is none of them (a BLOB).
fn cell_text(row: &SqliteRow, index: usize) -> String {
    match row.try_get_raw(index) {
        Ok(raw) if raw.is_null() => return "NULL".to_string(),
        Ok(_) => {}
        Err(_) => return UNREADABLE_MARKER.to_string(),
    }
    row.try_get::<String, _>(index)
        .or_else(|_| row.try_get::<i64, _>(index).map(|value| value.to_string()))
        .or_else(|_| row.try_get::<f64, _>(index).map(|value| value.to_string()))
        .unwrap_or_else(|_| UNREADABLE_MARKER.to_string())
}
