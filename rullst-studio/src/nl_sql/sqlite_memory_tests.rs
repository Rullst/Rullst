//! Studio's SQLite connection to an in-memory database that the pool's
//! connections share. SQLite does not apply `SQLITE_OPEN_READONLY` to a
//! connection that joins a shared cache another connection opened
//! read-write, so these texts, which the guard and the executor's `;` check
//! never let through, show what the other switches refuse.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::executor::{Engine, ExecuteError, RowSink, at_deadline};
use super::sqlite::{PRIVATE_MEMORY, read_only_options, run};
use sqlx::ConnectOptions;
use sqlx::any::AnyConnectOptions;
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use std::str::FromStr;
use std::time::{Duration, Instant};

/// A named in-memory database with `rows` rows in `items`, kept alive by the
/// connection of an application.
struct Shared {
    url: String,
    application: SqliteConnection,
}

impl Shared {
    async fn new(name: &str, rows: i64) -> Self {
        let url = format!(
            "sqlite:file:rullst-studio-memory-{name}-{}?mode=memory&cache=shared",
            std::process::id()
        );
        let mut application = SqliteConnectOptions::from_str(&url)
            .unwrap()
            .connect()
            .await
            .unwrap();
        sqlx::query("CREATE TABLE items (id INTEGER PRIMARY KEY, label TEXT NOT NULL)")
            .execute(&mut application)
            .await
            .unwrap();
        sqlx::query(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?) \
             INSERT INTO items (id, label) SELECT i, 'item-' || i FROM n",
        )
        .bind(rows)
        .execute(&mut application)
        .await
        .unwrap();
        Self { url, application }
    }

    /// What Studio opens for a `sqlx::Any` pool on this URL.
    fn reader(&self) -> SqliteConnectOptions {
        read_only_options(&AnyConnectOptions::from_str(&self.url).unwrap()).unwrap()
    }

    async fn count(&mut self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM items")
            .fetch_one(&mut self.application)
            .await
            .unwrap()
    }

    async fn tables(&mut self) -> i64 {
        sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master")
            .fetch_one(&mut self.application)
            .await
            .unwrap()
    }
}

fn later() -> Instant {
    Instant::now() + Duration::from_secs(30)
}

async fn approved(shared: &Shared, sql: &str) -> Result<RowSink, ExecuteError> {
    run(
        &shared.reader(),
        &Engine::Sqlite.statement(sql).unwrap(),
        later(),
    )
    .await
}

#[test]
fn a_database_private_to_each_connection_is_refused_by_name() {
    for private in [
        "sqlite::memory:",
        "sqlite::memory:?cache=shared",
        "sqlite:?mode=memory",
        "sqlite:file:app?mode=memory&cache=private",
        "sqlite:file:app?cache=private&mode=memory",
        "sqlite:file:app?mode=memory&cache=shared&cache=private",
        "sqlite:file:app?mode=%6Demory&cache=%70rivate",
    ] {
        let pool = AnyConnectOptions::from_str(private).unwrap();
        assert!(
            matches!(
                read_only_options(&pool),
                Err(ExecuteError::Unsupported(PRIVATE_MEMORY))
            ),
            "{private}"
        );
    }
    assert_eq!(
        PRIVATE_MEMORY,
        "This in-memory SQLite database is private to each connection of the \
         application pool, so the read-only connection Studio opens cannot see it. Name it \
         so that the connections share it (sqlite:file:<name>?mode=memory&cache=shared), \
         use the strict-sqlite feature, or use a database file."
    );
    for shared in [
        "sqlite:file:app?mode=memory&cache=shared",
        "sqlite:file:app?mode=memory",
        "sqlite://app?mode=memory",
        "sqlite:file:app?mode=memory&cache=private&cache=shared",
        // Not in memory: `cache` does not matter for a file.
        "sqlite://data/app.db?cache=private",
        "sqlite://data/app.db?mode=rwc",
        "sqlite://data/app.db?mode=rwc&cache=private",
    ] {
        let pool = AnyConnectOptions::from_str(shared).unwrap();
        assert!(read_only_options(&pool).is_ok(), "{shared}");
    }
}

#[tokio::test]
async fn rows_of_the_shared_database_are_read_and_capped() {
    let shared = Shared::new("cap", 205).await;
    let all = approved(&shared, "SELECT id, label FROM items ORDER BY id")
        .await
        .unwrap();
    assert_eq!(all.rows.len(), 200);
    assert_eq!(all.rows[199], ["200", "item-200"]);
    assert!(all.truncated);

    // A SQLite pool hands its own options over: the same database.
    let pool = SqliteConnectOptions::from_str(&shared.url).unwrap();
    let rows = run(
        &read_only_options(&pool).unwrap(),
        &Engine::Sqlite
            .statement("SELECT COUNT(*) FROM items")
            .unwrap(),
        later(),
    )
    .await
    .unwrap();
    assert_eq!(rows.rows, [["205"]]);
}

#[tokio::test]
async fn no_text_writes_to_the_shared_database() {
    let mut shared = Shared::new("readonly", 5).await;

    // Inside Studio's transaction, which is rolled back.
    let undone = run(
        &shared.reader(),
        "PRAGMA query_only = OFF; DELETE FROM items",
        later(),
    )
    .await;
    assert!(undone.is_ok(), "{undone:?}");
    assert_eq!(shared.count().await, 5);

    // After ending Studio's transaction: `query_only` refuses the write, and
    // with it switched off the commit hook turns the commit into a rollback.
    for raw in [
        "COMMIT; DELETE FROM items",
        "COMMIT; PRAGMA query_only = OFF; DELETE FROM items",
        "COMMIT; PRAGMA query_only = OFF; INSERT INTO items (id, label) VALUES (99, 'x')",
        "COMMIT; PRAGMA query_only = OFF; UPDATE items SET label = 'x'",
        "COMMIT; PRAGMA query_only = OFF; CREATE TABLE made (x)",
        "COMMIT; PRAGMA query_only = OFF; DROP TABLE items",
        "COMMIT; PRAGMA query_only = OFF; BEGIN; DELETE FROM items; COMMIT",
    ] {
        let outcome = run(&shared.reader(), raw, later()).await;
        assert!(outcome.is_err(), "{raw}: {outcome:?}");
        assert_eq!(shared.count().await, 5, "{raw}");
        assert_eq!(shared.tables().await, 1, "{raw}");
    }
    let labels: Vec<String> = sqlx::query_scalar("SELECT label FROM items ORDER BY id")
        .fetch_all(&mut shared.application)
        .await
        .unwrap();
    assert_eq!(labels, ["item-1", "item-2", "item-3", "item-4", "item-5"]);

    // The pragma's table-valued function takes no argument.
    let switch = approved(&shared, "SELECT * FROM pragma_query_only(0)").await;
    assert!(matches!(switch, Err(ExecuteError::Database)), "{switch:?}");

    // The connection was opened read-only, which SQLite applies to an
    // attached file even though the shared cache ignores it.
    let other = std::env::temp_dir().join(format!(
        "rullst-studio-sql-memory-attached-{}.sqlite",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&other);
    let attach = format!(
        "COMMIT; PRAGMA query_only = OFF; ATTACH DATABASE '{}' AS other; \
         CREATE TABLE other.made (x)",
        other.display()
    );
    let outcome = run(&shared.reader(), &attach, later()).await;
    assert!(outcome.is_err(), "{outcome:?}");
    assert!(!other.exists(), "ATTACH created {}", other.display());

    // The application's own connection still writes.
    sqlx::query("DELETE FROM items WHERE id = 5")
        .execute(&mut shared.application)
        .await
        .unwrap();
    assert_eq!(shared.count().await, 4);
}

#[tokio::test]
async fn a_statement_on_the_shared_database_stops_at_the_deadline() {
    let shared = Shared::new("deadline", 1).await;
    let endless = Engine::Sqlite
        .statement(
            "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r) \
             SELECT COUNT(*) FROM r, items",
        )
        .unwrap();
    let deadline = Instant::now() + Duration::from_millis(300);
    let reader = shared.reader();
    let stopped = tokio::time::timeout(Duration::from_secs(20), run(&reader, &endless, deadline))
        .await
        .expect("SQLite kept running the statement past its deadline");
    let now = Instant::now();
    let error = stopped.expect_err("an endless statement returned rows");
    assert!(matches!(
        at_deadline(error, now, deadline),
        ExecuteError::Timeout
    ));
}
