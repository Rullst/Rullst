// An in-memory SQLite database belongs to the connections that share its
// name. `sqlx-sqlite` gives `sqlite::memory:` a new name on every parse of
// the URL, so every connection of a `sqlx::Any` pool has a database of its
// own and Studio has none to read: it refuses and says how to name one
// (`nl_sql_flow_memory_shared` reads a named one). A SQLite pool
// (`strict-sqlite`) parses the URL once and hands its options over, name
// included.
#![cfg(all(
    debug_assertions,
    feature = "local",
    not(any(feature = "strict-postgres", feature = "strict-mysql"))
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod nl_sql_support;

use axum::http::StatusCode;
use nl_sql_support::Backend;
use rullst_studio::{LocalStudioAccess, Studio};

#[tokio::test]
async fn an_anonymous_in_memory_database_is_read_only_where_studio_can_reach_it() {
    if cfg!(feature = "strict-sqlite") {
        // One database for the whole pool: read like a database file.
        nl_sql_support::exercise_nl_sql_flow("sqlite::memory:", Backend::Sqlite).await;
        nl_sql_support::memory::exercise_in_memory_bounds().await;
        return;
    }
    rullst_orm::Orm::init("sqlite::memory:").await.unwrap();
    let pool = rullst_orm::Orm::try_pool().unwrap();
    // One connection, so both statements reach the same database.
    let mut connection = pool.acquire().await.unwrap();
    sqlx::query("CREATE TABLE items (id INTEGER PRIMARY KEY, label TEXT NOT NULL)")
        .execute(&mut *connection)
        .await
        .unwrap();
    sqlx::query("INSERT INTO items (id, label) VALUES (1, 'item-1')")
        .execute(&mut *connection)
        .await
        .unwrap();
    // Another connection of the same pool has a database of its own.
    let mut other = pool.acquire().await.unwrap();
    let other_tables: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM sqlite_master")
        .fetch_one(&mut *other)
        .await
        .unwrap();
    assert_eq!(other_tables, 0);
    drop(other);
    let app = Studio::new()
        .into_router(LocalStudioAccess::loopback_only())
        .unwrap();

    let (status, html) = nl_sql_support::draft_and_execute(&app, "SELECT label FROM items").await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
    assert_eq!(
        nl_sql_support::refusal(&html),
        "<p class=\"mt-1 font-mono text-xs\">This in-memory SQLite database is private to \
         each connection of the application pool, so the read-only connection Studio opens \
         cannot see it. Name it so that the connections share it \
         (sqlite:file:&lt;name&gt;?mode=memory&amp;cache=shared), use the strict-sqlite \
         feature, or use a database file."
    );
    // The application's connection, and with it its database, is untouched.
    let kept: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM items")
        .fetch_one(&mut *connection)
        .await
        .unwrap();
    assert_eq!(kept, 1);
}
