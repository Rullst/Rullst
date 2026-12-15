// SQLite, through the default `sqlx::Any` pool or `strict-sqlite`. The
// PostgreSQL, MySQL and MariaDB flows have their own binaries, because each
// needs its own process-wide ORM pool.
#![cfg(all(
    debug_assertions,
    feature = "local",
    not(any(feature = "strict-postgres", feature = "strict-mysql"))
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod nl_sql_support;

use nl_sql_support::Backend;

#[tokio::test]
async fn approved_read_only_query_executes_against_database_and_enforces_row_cap() {
    let path = std::env::temp_dir().join(format!(
        "rullst-studio-nl-sql-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let url = format!("sqlite://{}?mode=rwc", path.display());
    nl_sql_support::exercise_nl_sql_flow(&url, Backend::Sqlite).await;
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
}
