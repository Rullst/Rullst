//! The SQLite connection Studio opens for an approved statement, driven with
//! text the guard would never let through, so the engine is what is tested.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::executor::{Engine, ExecuteError, RowSink, at_deadline};
use super::sqlite::{IN_MEMORY, read_only_options, run};
use sqlx::any::AnyConnectOptions;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{ConnectOptions, Connection};
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::{Duration, Instant};

/// A database file with `rows` rows in `items`, removed when dropped.
struct Fixture {
    path: PathBuf,
}

impl Fixture {
    async fn new(name: &str, rows: i64) -> Self {
        let path = std::env::temp_dir().join(format!(
            "rullst-studio-sql-{name}-{}-{}.sqlite",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let fixture = Self { path };
        let mut connection = fixture.writer().await;
        sqlx::query("CREATE TABLE items (id INTEGER PRIMARY KEY, label TEXT NOT NULL)")
            .execute(&mut connection)
            .await
            .unwrap();
        sqlx::query(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?) \
             INSERT INTO items (id, label) SELECT i, 'item-' || i FROM n",
        )
        .bind(rows)
        .execute(&mut connection)
        .await
        .unwrap();
        connection.close().await.unwrap();
        fixture
    }

    /// The options of an application pool on this file: read-write, and
    /// creating it when missing.
    fn pool_options(&self) -> SqliteConnectOptions {
        SqliteConnectOptions::new()
            .filename(&self.path)
            .create_if_missing(true)
    }

    /// What Studio opens for a pool with those options.
    fn reader(&self) -> SqliteConnectOptions {
        read_only_options(&self.pool_options()).unwrap()
    }

    async fn writer(&self) -> SqliteConnection {
        self.pool_options().connect().await.unwrap()
    }

    async fn count(&self) -> i64 {
        let mut connection = self.writer().await;
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM items")
            .fetch_one(&mut connection)
            .await
            .unwrap();
        connection.close().await.unwrap();
        count
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        remove_database(&self.path);
    }
}

fn remove_database(path: &Path) {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
}

fn later() -> Instant {
    Instant::now() + Duration::from_secs(30)
}

/// Runs `sql` as Studio runs an approved statement.
async fn approved(fixture: &Fixture, sql: &str) -> Result<RowSink, ExecuteError> {
    run(
        &fixture.reader(),
        &Engine::Sqlite.statement(sql).unwrap(),
        later(),
    )
    .await
}

#[tokio::test]
async fn rows_are_decoded_and_capped_at_two_hundred() {
    let fixture = Fixture::new("cap", 205).await;

    let all = approved(&fixture, "SELECT id, label FROM items ORDER BY id")
        .await
        .unwrap();
    assert_eq!(all.columns, ["id", "label"]);
    assert_eq!(all.rows.len(), 200);
    assert_eq!(all.rows[0], ["1", "item-1"]);
    assert_eq!(all.rows[199], ["200", "item-200"]);
    assert!(all.truncated);

    let exact = approved(&fixture, "SELECT id FROM items ORDER BY id DESC LIMIT 200")
        .await
        .unwrap();
    assert_eq!(exact.rows.len(), 200);
    assert_eq!(exact.rows[0], ["205"]);
    assert!(!exact.truncated);

    let cells = approved(
        &fixture,
        "SELECT NULL AS missing, 'NULL' AS text, 7 AS whole, 1.5 AS real, x'ff00fe' AS blob",
    )
    .await
    .unwrap();
    assert_eq!(cells.columns, ["missing", "text", "whole", "real", "blob"]);
    assert_eq!(cells.rows, [["NULL", "NULL", "7", "1.5", "unreadable"]]);
    assert!(!cells.truncated);

    let none = approved(&fixture, "SELECT id FROM items WHERE id < 0")
        .await
        .unwrap();
    assert!(none.columns.is_empty());
    assert!(none.rows.is_empty());
}

#[tokio::test]
async fn the_connection_refuses_every_write_to_the_database_it_reads() {
    let fixture = Fixture::new("readonly", 5).await;

    // One statement, sent as it is: the guard and the wrapping are bypassed.
    let delete = run(&fixture.reader(), "DELETE FROM items", later()).await;
    assert!(matches!(delete, Err(ExecuteError::Database)), "{delete:?}");
    assert_eq!(fixture.count().await, 5);

    // The text of RSR-SN-01 as SQLite reads it: the hidden COMMIT ends
    // Studio's transaction, so the DELETE would commit on a writable
    // connection, and the rollback finds no transaction.
    let hidden = run(
        &fixture.reader(),
        "SELECT 1 AS [\"]; COMMIT; DELETE FROM items; SELECT 1 AS [\"]",
        later(),
    )
    .await;
    assert!(
        matches!(hidden, Err(ExecuteError::RollbackFailed)),
        "{hidden:?}"
    );
    assert_eq!(fixture.count().await, 5);

    // Switching the pragma off does not make the file writable: it was
    // opened read-only.
    let pragma = run(
        &fixture.reader(),
        "PRAGMA query_only = OFF; DELETE FROM items",
        later(),
    )
    .await;
    assert!(matches!(pragma, Err(ExecuteError::Database)), "{pragma:?}");
    assert_eq!(fixture.count().await, 5);

    for ddl in [
        "DROP TABLE items",
        "CREATE TABLE made (x)",
        "INSERT INTO items (id, label) VALUES (99, 'x')",
        "UPDATE items SET label = 'x'",
    ] {
        let outcome = run(&fixture.reader(), ddl, later()).await;
        assert!(matches!(outcome, Err(ExecuteError::Database)), "{ddl}");
    }
    assert_eq!(fixture.count().await, 5);
    let mut connection = fixture.writer().await;
    let labels: Vec<String> = sqlx::query_scalar("SELECT label FROM items ORDER BY id")
        .fetch_all(&mut connection)
        .await
        .unwrap();
    assert_eq!(labels, ["item-1", "item-2", "item-3", "item-4", "item-5"]);
    let tables: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master")
        .fetch_one(&mut connection)
        .await
        .unwrap();
    assert_eq!(tables, 1);
    connection.close().await.unwrap();
}

#[tokio::test]
async fn a_transaction_the_statement_ended_is_reported_not_ignored() {
    let fixture = Fixture::new("rollback", 1).await;
    let committed = run(&fixture.reader(), "COMMIT", later()).await;
    assert!(
        matches!(committed, Err(ExecuteError::RollbackFailed)),
        "{committed:?}"
    );
}

#[tokio::test]
async fn nothing_is_attached_writable_and_only_a_select_is_parsed() {
    let fixture = Fixture::new("attach", 1).await;
    let other = std::env::temp_dir().join(format!(
        "rullst-studio-sql-attached-{}.sqlite",
        std::process::id()
    ));
    remove_database(&other);

    // Sent raw, after ending Studio's transaction (SQLite attaches nothing
    // inside one). SQLite gives an attached database no more access than the
    // connection has, so neither a path nor a `mode=rwc` URI creates a file.
    for target in [
        other.display().to_string(),
        format!("file:{}?mode=rwc", other.display()),
    ] {
        let raw =
            format!("COMMIT; ATTACH DATABASE '{target}' AS other; CREATE TABLE other.made (x)");
        let outcome = run(&fixture.reader(), &raw, later()).await;
        assert!(outcome.is_err(), "{target}: {outcome:?}");
        assert!(!other.exists(), "ATTACH '{target}' created a file");
    }

    // `PRAGMA query_only` is a second switch, independent of how the file
    // was opened: it also refuses the connection's own temporary tables.
    let temporary = run(&fixture.reader(), "CREATE TEMP TABLE scratch (x)", later()).await;
    assert!(
        matches!(temporary, Err(ExecuteError::Database)),
        "{temporary:?}"
    );

    // As an approved statement, ATTACH is not even a statement: SQLite
    // parses `SELECT * FROM (ATTACH …)` and refuses it.
    let approved_attach = approved(
        &fixture,
        &format!("ATTACH DATABASE '{}' AS other", other.display()),
    )
    .await;
    assert!(
        matches!(approved_attach, Err(ExecuteError::Database)),
        "{approved_attach:?}"
    );
    assert!(!other.exists());

    for not_a_select in [
        "PRAGMA query_only = OFF",
        "DELETE FROM items",
        "VACUUM",
        "SELECT 1) UNION ALL SELECT 2 FROM (SELECT 3",
    ] {
        let outcome = approved(&fixture, not_a_select).await;
        if not_a_select.starts_with("SELECT") {
            // Balanced parentheses keep it one SELECT, which may read.
            assert_eq!(outcome.unwrap().rows, [["1"], ["2"]]);
        } else {
            assert!(
                matches!(outcome, Err(ExecuteError::Database)),
                "{not_a_select}"
            );
        }
    }
    assert_eq!(fixture.count().await, 1);
}

#[tokio::test]
async fn a_statement_is_stopped_at_the_deadline_and_not_before() {
    let fixture = Fixture::new("deadline", 1).await;

    // Far more virtual-machine steps than one progress interval, well
    // within the deadline: the handler lets it finish.
    let finished = approved(
        &fixture,
        "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r WHERE n < 50000) \
         SELECT COUNT(*) AS n FROM r",
    )
    .await
    .unwrap();
    assert_eq!(finished.rows, [["50000"]]);

    // A statement that never ends by itself.
    let endless = Engine::Sqlite
        .statement(
            "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r) \
             SELECT COUNT(*) FROM r",
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_millis(300);
    let reader = fixture.reader();
    let stopped = tokio::time::timeout(Duration::from_secs(20), run(&reader, &endless, deadline))
        .await
        .expect("SQLite kept running the statement past its deadline");
    let now = Instant::now();
    assert!(now >= deadline);
    let error = stopped.expect_err("an endless statement returned rows");
    assert!(matches!(error, ExecuteError::Database), "{error:?}");
    assert!(matches!(
        at_deadline(error, now, deadline),
        ExecuteError::Timeout
    ));
}

#[tokio::test]
async fn a_database_studio_cannot_open_is_refused_without_creating_it() {
    // A `sqlx::Any` pool: `sqlx-sqlite` gives `:memory:` a new private
    // database on every parse of the URL, so a second connection reads
    // nothing of the application's.
    for memory in ["sqlite::memory:", "sqlite::memory:?cache=shared"] {
        let pool = AnyConnectOptions::from_str(memory).unwrap();
        assert!(
            matches!(
                read_only_options(&pool),
                Err(ExecuteError::Unsupported(IN_MEMORY))
            ),
            "{memory}"
        );
    }
    assert_eq!(
        IN_MEMORY,
        "Studio runs SQL on its own read-only SQLite connection, which cannot see an \
         in-memory database. Use a database file."
    );
    // A SQLite pool shares the name `sqlx-sqlite` gave its in-memory database.
    let named = SqliteConnectOptions::from_str("sqlite::memory:").unwrap();
    assert_eq!(
        read_only_options(&named).unwrap().get_filename(),
        named.get_filename()
    );

    let missing = std::env::temp_dir().join(format!(
        "rullst-studio-sql-missing-{}.sqlite",
        std::process::id()
    ));
    remove_database(&missing);
    let pool = SqliteConnectOptions::new()
        .filename(&missing)
        .create_if_missing(true);
    let outcome = run(&read_only_options(&pool).unwrap(), "SELECT 1", later()).await;
    assert!(
        matches!(outcome, Err(ExecuteError::Database)),
        "{outcome:?}"
    );
    assert!(!missing.exists(), "Studio created {}", missing.display());
}

/// The default pool is `sqlx::Any`, which keeps the URL it was given.
#[cfg(unix)]
#[tokio::test]
async fn the_url_of_an_any_pool_opens_the_same_file_read_only() {
    let fixture = Fixture::new("any-url", 3).await;
    let pool =
        AnyConnectOptions::from_str(&format!("sqlite://{}?mode=rwc", fixture.path.display()))
            .unwrap();
    let options = read_only_options(&pool).unwrap();

    let rows = run(&options, "SELECT label FROM items ORDER BY id", later())
        .await
        .unwrap();
    assert_eq!(rows.rows, [["item-1"], ["item-2"], ["item-3"]]);
    let delete = run(&options, "DELETE FROM items", later()).await;
    assert!(matches!(delete, Err(ExecuteError::Database)), "{delete:?}");
    assert_eq!(fixture.count().await, 3);
}
