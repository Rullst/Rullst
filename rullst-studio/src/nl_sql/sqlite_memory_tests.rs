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

/// Whether two connections opened from `url` as `sqlx-sqlite` opens them
/// see the same database.
async fn connections_share(url: &str) -> bool {
    let options = SqliteConnectOptions::from_str(url).unwrap();
    let mut first = options.connect().await.unwrap();
    let mut second = SqliteConnectOptions::from_str(url)
        .unwrap()
        .connect()
        .await
        .unwrap();
    sqlx::query("CREATE TABLE IF NOT EXISTS rullst_share_probe (x)")
        .execute(&mut first)
        .await
        .unwrap();
    let seen = sqlx::query("SELECT * FROM rullst_share_probe")
        .execute(&mut second)
        .await
        .is_ok();
    sqlx::query("DROP TABLE IF EXISTS rullst_share_probe")
        .execute(&mut first)
        .await
        .unwrap();
    seen
}

fn studio_reads(url: &str) -> bool {
    match read_only_options(&AnyConnectOptions::from_str(url).unwrap()) {
        Ok(_) => true,
        Err(ExecuteError::Unsupported(PRIVATE_MEMORY)) => false,
        Err(other) => panic!("{url}: {other:?}"),
    }
}

#[tokio::test]
async fn studio_reads_an_in_memory_database_exactly_when_connections_share_it() {
    let id = std::process::id();
    // Studio's verdict must be what two real connections show.
    for url in [
        // Private: a new name on every parse, no `file:` URI name, no name,
        // or a private cache.
        "sqlite::memory:".to_string(),
        "sqlite::memory:?cache=shared".to_string(),
        "sqlite::memory:?mode=memory".to_string(),
        "sqlite:?mode=memory&cache=shared".to_string(),
        format!("sqlite://rullst-plain-{id}?mode=memory"),
        format!("sqlite:rullst-plain-{id}?mode=memory&cache=shared"),
        "sqlite:file::memory:".to_string(),
        format!("sqlite:file:rullst-private-{id}?mode=memory&cache=private"),
        format!("sqlite:file:rullst-private-{id}?mode=memory&cache=shared&cache=private"),
        format!("sqlite:file:rullst-private-{id}?mode=memory&cache=%70rivate"),
        // Shared: a `file:` URI name in shared-cache mode. `mode=memory`
        // turns the shared cache back on each time it appears.
        format!("sqlite:file:rullst-shared-{id}?mode=memory&cache=shared"),
        format!("sqlite:file:rullst-shared-{id}?mode=memory"),
        format!("sqlite:file:rullst-shared-{id}?cache=private&mode=memory"),
        format!("sqlite:file:rullst-shared-{id}?mode=memory&cache=private&mode=memory"),
        format!("sqlite:file:rullst-shared-{id}?mode=memory&cache=private&cache=shared"),
        format!("sqlite:file:rullst-shared-{id}?mode=%6Demory&cache=%73hared"),
        format!("sqlite:file:rullst-shared-{id}?mode=memory&&cache=shared"),
        format!("sqlite:file:rullst-shared-{id}?mode=memory&immutable=false"),
        "sqlite:file::memory:?cache=shared".to_string(),
        // Not `mode=memory`, but SQLite's in-memory VFS shares a name that
        // starts with `/`: read like a file, as before.
        format!("sqlite:/rullst-memdb-{id}?vfs=memdb"),
    ] {
        assert_eq!(studio_reads(&url), connections_share(&url).await, "{url}");
    }
    // Refused without asking SQLite: what SQLite reads into these names is
    // more than Studio models, or `sqlx-sqlite` rewrites the name.
    for unsure in [
        format!("sqlite:file:rullst-rewritten-{id}?mode=memory&vfs=memdb"),
        format!("sqlite:file:rullst-rewritten-{id}?mode=memory&immutable=1"),
        format!("sqlite:file:rullst-query-{id}%3Fmode%3Dmemory&cache=shared"),
        format!("sqlite:file:%2F%2Flocalhost/rullst-authority-{id}?mode=memory"),
        "sqlite:%3Amemory%3A?cache=shared".to_string(),
        "sqlite:file:?mode=memory&cache=shared".to_string(),
    ] {
        assert!(!studio_reads(&unsure), "{unsure}");
    }
    assert_eq!(
        PRIVATE_MEMORY,
        "This in-memory SQLite database is private to each connection of the \
         application pool, so the read-only connection Studio opens cannot see it. Name it \
         so that the connections share it (sqlite:file:<name>?mode=memory&cache=shared), \
         use the strict-sqlite feature, or use a database file."
    );
}

#[test]
fn a_database_file_is_read_whatever_its_cache() {
    for file in [
        "sqlite://data/app.db?cache=private",
        "sqlite://data/app.db?mode=rwc",
        "sqlite://data/app.db?mode=rwc&cache=private",
        "sqlite://data/app.db?mode=ro&immutable=true",
        "sqlite:file:data/app.db?mode=rwc",
    ] {
        assert!(studio_reads(file), "{file}");
    }
    // An empty name is a temporary file of each connection's own.
    assert!(!studio_reads("sqlite:"));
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
