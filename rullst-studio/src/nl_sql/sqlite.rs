//! SQLite execution for Studio's SQL assistant: a connection of its own.
//!
//! SQLite has no read-only transaction, and `sqlx-sqlite` runs every
//! statement of a text. So Studio does not use the application's pool here:
//! it opens the same database with `SQLITE_OPEN_READONLY`, which no statement
//! can undo and which SQLite also applies to a database the statement
//! attaches. `PRAGMA query_only` is a second, independent switch (it also
//! refuses temporary tables), and a commit hook turns every commit of the
//! connection into a rollback. The statement runs in a transaction that is
//! rolled back, it is stopped at the deadline and the connection is closed,
//! so nothing of this reaches a pooled connection.
//!
//! An in-memory database is read when the pool's connections share it: a
//! SQLite pool's `sqlite::memory:`, which `sqlx-sqlite` names once, or a
//! named `file:<name>?mode=memory&cache=shared` under any pool. SQLite does
//! not apply `SQLITE_OPEN_READONLY` to a connection that joins a shared cache
//! a read-write connection opened, so there `PRAGMA query_only`, the commit
//! hook and the rollback keep the statement from writing. An in-memory
//! database private to each connection (the `:memory:` URL of a
//! `sqlx::Any` pool, which `sqlx-sqlite` names anew on every parse, a
//! private cache, or a name that is not a `file:` URI) cannot be reached and
//! is refused (`may_be_private`).

use futures_util::TryStreamExt;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection, SqliteRow};
use sqlx::{ConnectOptions, Connection, Row, ValueRef};
use std::str::FromStr;
use std::time::Instant;

use crate::data_browser::cells::UNREADABLE_MARKER;

use super::executor::{ExecuteError, RowSink, finish};

/// Shown for an in-memory database that each connection has to itself.
pub(super) const PRIVATE_MEMORY: &str = "This in-memory SQLite database is private to each \
     connection of the application pool, so the read-only connection Studio opens cannot see \
     it. Name it so that the connections share it \
     (sqlite:file:<name>?mode=memory&cache=shared), use the strict-sqlite feature, or use a \
     database file.";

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
    let options =
        SqliteConnectOptions::from_str(database_url).map_err(|_| ExecuteError::Database)?;
    if may_be_private(database_url) {
        return Err(ExecuteError::Unsupported(PRIVATE_MEMORY));
    }
    Ok(options)
}

/// Whether the database `database_url` names may be one that each connection
/// opened from the URL has to itself, so that Studio's connection would read
/// another, empty database. The URL is read as `sqlx-sqlite` 0.9 parses it
/// (`SqliteConnectOptions::from_str`, which accepted it) and the name as
/// SQLite opens it; where that is not certain, the answer is yes.
///
/// - `:memory:` gets a new name on every parse.
/// - `mode=memory` turns the shared cache on each time it appears; after it,
///   `cache=private` or `cache=shared` decides (the last one wins).
/// - SQLite shares an in-memory database only in shared-cache mode and by
///   the name of a `file:` URI (`file:<name>`, or `file::memory:`), which
///   `sqlx-sqlite` passes on unchanged without `vfs` or `immutable`.
/// - Without `mode=memory` and a name other than `:memory:`, the URL names
///   a file (an empty name is a temporary file of each connection's own).
fn may_be_private(database_url: &str) -> bool {
    let location = database_url
        .trim_start_matches("sqlite://")
        .trim_start_matches("sqlite:");
    let (database, query) = location.split_once('?').unwrap_or((location, ""));
    if database == ":memory:" {
        return true;
    }
    let mut in_memory = false;
    let mut shared = false;
    let mut vfs = false;
    let mut immutable = false;
    for pair in query.split('&').filter(|pair| !pair.is_empty()) {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        match (form_decode(key).as_str(), form_decode(value).as_str()) {
            ("mode", "memory") => {
                in_memory = true;
                shared = true;
            }
            ("cache", "private") => shared = false,
            ("cache", "shared") => shared = true,
            ("vfs", _) => vfs = true,
            ("immutable", flag) => immutable = matches!(flag, "true" | "1"),
            _ => {}
        }
    }
    let Ok(filename) = urlencoding::decode(database) else {
        return true;
    };
    let (is_uri, name) = match filename.strip_prefix("file:") {
        // A query, fragment or authority inside the name: SQLite reads more
        // into it than this function models.
        Some(path) if path.contains(['?', '#']) || path.starts_with("//") => return true,
        Some(path) => (true, path),
        None => (false, filename.as_ref()),
    };
    // SQLite opens `:memory:` in memory, a URI path or not.
    if !in_memory && name != ":memory:" {
        return name.is_empty();
    }
    !(shared && is_uri && !vfs && !immutable && !name.is_empty())
}

/// A query-string key or value decoded as `application/x-www-form-urlencoded`,
/// as `sqlx-sqlite` decodes them: `+` is a space.
fn form_decode(text: &str) -> String {
    let bytes = urlencoding::decode_binary(text.replace('+', " ").as_bytes()).into_owned();
    String::from_utf8_lossy(&bytes).into_owned()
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
    // The connection is not reused, so its pragma, commit hook and progress
    // handler end here. Closing rolls back what is still open, so a close
    // error leaves nothing to undo.
    let _ = connection.close().await;
    outcome
}

async fn run_on(
    connection: &mut SqliteConnection,
    statement: &str,
    deadline: Instant,
) -> Result<RowSink, ExecuteError> {
    {
        let mut handle = connection
            .lock_handle()
            .await
            .map_err(|_| ExecuteError::Database)?;
        handle.set_progress_handler(PROGRESS_INTERVAL, move || {
            // `false` interrupts the statement: no time is left.
            deadline.checked_duration_since(Instant::now()).is_some()
        });
        // SQLite calls it only for a transaction that wrote; `false` rolls
        // that transaction back. Where `SQLITE_OPEN_READONLY` does not hold
        // (a shared in-memory database), nothing this connection writes can
        // be committed, even with `query_only` switched off.
        handle.set_commit_hook(|| false);
    }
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
