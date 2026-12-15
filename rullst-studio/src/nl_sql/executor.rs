//! Runs an approved statement so that it cannot write, whatever the guard
//! believed about its text.
//!
//! The guard (`super::guard`) is a word scan. This module does not rely on
//! it:
//!
//! - text with a `;` is refused before it reaches a database. The three
//!   engines separate statements only there, so the rest is one statement at
//!   most, however a quote was read;
//! - SQLite runs the statement on a connection of its own, opened read-only
//!   (`super::sqlite`);
//! - PostgreSQL, MySQL and MariaDB run it in a transaction that starts
//!   read-only, on a pooled connection that is closed afterwards instead of
//!   going back to the application's pool;
//! - a rollback that fails is an error, not a detail.

use axum::http::StatusCode;
use futures_util::TryStreamExt;
use sqlx::{Column, Connection, Row};
use std::time::{Duration, Instant};

use crate::data_browser::db::{ensure_pool_initialized, get_any_value_as_string};

use super::guard::MAX_NL_SQL_ROWS;
use super::handlers::truncate_cell;
use super::views::QueryResults;

/// How long Studio waits for an approved statement.
pub(super) const QUERY_TIMEOUT: Duration = Duration::from_secs(5);

type PooledConnection = <rullst_orm::RullstDatabase as sqlx::Database>::Connection;

/// Why an approved statement produced no result.
#[derive(Debug)]
pub(super) enum ExecuteError {
    /// No database pool exists and none could be initialized.
    Unavailable,
    /// The text holds a `;`, so a database could read two statements in it.
    MultipleStatements,
    /// Studio cannot run SQL against this database; the text says why.
    Unsupported(&'static str),
    /// The database refused the statement or the connection failed. The
    /// database's own text is not kept: it may quote connection details and
    /// is never shown.
    Database,
    /// The statement did not finish within [`QUERY_TIMEOUT`].
    Timeout,
    /// The transaction could not be rolled back.
    RollbackFailed,
}

impl ExecuteError {
    /// The HTTP status and the text shown to the developer. Database error
    /// text is never echoed: it may quote connection details.
    pub(super) fn response(&self) -> (StatusCode, &'static str) {
        match self {
            Self::Unavailable => (
                StatusCode::SERVICE_UNAVAILABLE,
                "Database pool is not initialized.",
            ),
            Self::MultipleStatements => (
                StatusCode::BAD_REQUEST,
                "Only a single read-only SELECT statement is permitted.",
            ),
            Self::Unsupported(reason) => (StatusCode::NOT_IMPLEMENTED, reason),
            Self::Database => (
                StatusCode::BAD_REQUEST,
                "Database rejected the read-only query; verify table and column names.",
            ),
            Self::Timeout => (
                StatusCode::GATEWAY_TIMEOUT,
                "Read-only query exceeded the 5-second execution limit.",
            ),
            Self::RollbackFailed => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "Studio could not roll back the read-only transaction and closed its \
                 connection. Check the database before relying on its state.",
            ),
        }
    }
}

/// How the database behind the pool is made to run a statement read-only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Engine {
    /// A dedicated read-only connection; the statement is sent inside a
    /// row-limited `SELECT`.
    Sqlite,
    /// A pooled connection that is closed afterwards.
    Server {
        /// Opens the transaction read-only in one statement. MySQL and
        /// MariaDB refuse `SET TRANSACTION READ ONLY` once a transaction is
        /// open (error 1568).
        begin: &'static str,
        /// Sent inside the transaction, before the approved statement.
        settings: &'static [&'static str],
        /// Whether the statement is sent inside a row-limited `SELECT`.
        bounded: bool,
    },
}

impl Engine {
    /// The engine for an ORM driver name (`postgres`, `mysql`, which also
    /// names MariaDB, or `sqlite`).
    pub(super) fn for_driver(driver: &str) -> Self {
        match driver {
            "postgres" => Self::Server {
                begin: "BEGIN READ ONLY",
                // PostgreSQL cancels the statement by itself, also when
                // Studio has stopped waiting for it.
                settings: &["SET LOCAL statement_timeout = 5000"],
                bounded: true,
            },
            "mysql" => Self::Server {
                begin: "START TRANSACTION READ ONLY",
                // A derived table refuses duplicate column names (error
                // 1060) and MariaDB drops its ORDER BY, so the statement is
                // sent as written and the server caps a top-level SELECT that
                // has no LIMIT of its own.
                settings: &["SET SESSION sql_select_limit = 201"],
                bounded: false,
            },
            _ => Self::Sqlite,
        }
    }

    fn bounded(self) -> bool {
        match self {
            Self::Sqlite => true,
            Self::Server { bounded, .. } => bounded,
        }
    }

    /// The text sent to the database for the approved `sql`.
    ///
    /// The `;` check stands on its own: it does not depend on how the guard
    /// read the quotes of `sql`. Where the statement is wrapped, the database
    /// parses a text that starts with `SELECT` and holds no `;`, which it can
    /// only read as one `SELECT`, and it stops after one row more than
    /// Studio shows.
    pub(super) fn statement(self, sql: &str) -> Result<String, ExecuteError> {
        if sql.contains(';') {
            return Err(ExecuteError::MultipleStatements);
        }
        Ok(if self.bounded() {
            format!("SELECT * FROM ({sql}) AS rullst_studio_rows LIMIT 201")
        } else {
            sql.to_string()
        })
    }
}

/// The rows of one statement, capped at [`MAX_NL_SQL_ROWS`].
#[derive(Debug, Default)]
pub(super) struct RowSink {
    pub(super) columns: Vec<String>,
    pub(super) rows: Vec<Vec<String>>,
    pub(super) truncated: bool,
}

impl RowSink {
    /// Stores `row` and reports whether the caller should read another one.
    /// A row beyond the cap is not stored and marks the result truncated.
    pub(super) fn accept<R: Row>(&mut self, row: &R, cell: impl Fn(&R, usize) -> String) -> bool {
        if self.rows.len() == MAX_NL_SQL_ROWS {
            self.truncated = true;
            return false;
        }
        if self.columns.is_empty() {
            self.columns = row
                .columns()
                .iter()
                .map(|column| column.name().to_string())
                .collect();
        }
        self.rows.push(
            (0..self.columns.len())
                .map(|index| truncate_cell(cell(row, index)))
                .collect(),
        );
        true
    }
}

/// Ends a run: a rollback that failed outranks whatever the statement did,
/// because the state of the transaction is then unknown.
pub(super) fn finish(
    rows: Result<RowSink, sqlx::Error>,
    rollback: Result<(), sqlx::Error>,
) -> Result<RowSink, ExecuteError> {
    rollback.map_err(|_| ExecuteError::RollbackFailed)?;
    rows.map_err(|_| ExecuteError::Database)
}

/// A database failure at or after the deadline is the deadline's doing
/// (SQLite's progress handler, PostgreSQL's `statement_timeout`), whatever
/// the engine called it.
pub(super) fn at_deadline(error: ExecuteError, now: Instant, deadline: Instant) -> ExecuteError {
    match error {
        ExecuteError::Database if now >= deadline => ExecuteError::Timeout,
        other => other,
    }
}

/// Runs the approved `sql` against the application's database.
pub(super) async fn execute_read_only_query(sql: &str) -> Result<QueryResults, ExecuteError> {
    let pool = ensure_pool_initialized()
        .await
        .map_err(|_| ExecuteError::Unavailable)?;
    let driver = rullst_core::db::safe_driver().unwrap_or("sqlite");
    let engine = Engine::for_driver(driver);
    let statement = engine.statement(sql)?;
    let deadline = Instant::now() + QUERY_TIMEOUT;

    let run = async {
        match engine {
            Engine::Sqlite => {
                // The application brought the SQLite driver itself, so this
                // crate has none to open its read-only connection with.
                #[cfg(not(any(feature = "drivers-all", feature = "strict-sqlite")))]
                {
                    Err(ExecuteError::Unsupported(
                        "Studio runs SQL on its own read-only SQLite connection, which needs \
                         the `drivers-all` or `strict-sqlite` feature of rullst-studio.",
                    ))
                }
                #[cfg(any(feature = "drivers-all", feature = "strict-sqlite"))]
                {
                    let options = super::sqlite::read_only_options(&*pool.connect_options())?;
                    super::sqlite::run(&options, &statement, deadline).await
                }
            }
            Engine::Server {
                begin, settings, ..
            } => run_on_server(pool, begin, settings, &statement).await,
        }
    };
    let sink = match tokio::time::timeout_at(deadline.into(), run).await {
        Ok(Ok(sink)) => sink,
        Ok(Err(error)) => return Err(at_deadline(error, Instant::now(), deadline)),
        Err(_) => return Err(ExecuteError::Timeout),
    };
    Ok(QueryResults {
        sql: sql.to_string(),
        columns: sink.columns,
        rows: sink.rows,
        truncated: sink.truncated,
    })
}

async fn run_on_server(
    pool: &rullst_core::db::RullstPool,
    begin: &'static str,
    settings: &'static [&'static str],
    statement: &str,
) -> Result<RowSink, ExecuteError> {
    let mut connection = pool.acquire().await.map_err(|_| ExecuteError::Database)?;
    // Set before anything is sent: on success, error, timeout or a dropped
    // request alike, this connection is closed and never returns to the
    // application's pool with Studio's transaction or session state.
    connection.close_on_drop();

    let mut transaction = connection
        .begin_with(begin)
        .await
        .map_err(|_| ExecuteError::Database)?;
    let rows = collect(&mut transaction, settings, statement).await;
    finish(rows, transaction.rollback().await)
}

async fn collect(
    connection: &mut PooledConnection,
    settings: &'static [&'static str],
    statement: &str,
) -> Result<RowSink, sqlx::Error> {
    for &setting in settings {
        sqlx::query(setting).execute(&mut *connection).await?;
    }
    let mut sink = RowSink::default();
    let mut builder = sqlx::QueryBuilder::<rullst_orm::RullstDatabase>::new(statement);
    let mut stream = builder.build().fetch(connection);
    while let Some(row) = stream.try_next().await? {
        if !sink.accept(&row, get_any_value_as_string) {
            break;
        }
    }
    Ok(sink)
}
