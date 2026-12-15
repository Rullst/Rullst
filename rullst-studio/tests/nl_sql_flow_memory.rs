// An in-memory SQLite database belongs to the connections that share its
// name. `sqlx-sqlite` gives `sqlite::memory:` a new name on every parse of
// the URL, so the connection Studio opens for a `sqlx::Any` pool would read
// another, empty database: Studio refuses instead. A SQLite pool
// (`strict-sqlite`) hands its own options over, name included.
#![cfg(all(
    debug_assertions,
    feature = "local",
    not(any(feature = "strict-postgres", feature = "strict-mysql"))
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod nl_sql_support;

use axum::http::StatusCode;
use rullst_studio::{LocalStudioAccess, Studio};

#[tokio::test]
async fn an_in_memory_database_is_read_only_when_studio_can_reach_it() {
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
    let app = Studio::new()
        .into_router(LocalStudioAccess::loopback_only())
        .unwrap();

    let (status, html) = nl_sql_support::draft_and_execute(&app, "SELECT label FROM items").await;
    if cfg!(feature = "strict-sqlite") {
        assert_eq!(status, StatusCode::OK, "{}", nl_sql_support::refusal(&html));
        assert!(html.contains(">item-1<"));
    } else {
        assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
        assert_eq!(
            nl_sql_support::refusal(&html),
            "<p class=\"mt-1 font-mono text-xs\">Studio runs SQL on its own read-only SQLite \
             connection, which cannot see an in-memory database. Use a database file."
        );
    }
    // The application's connection, and with it the database, is untouched.
    let kept: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM items")
        .fetch_one(&mut *connection)
        .await
        .unwrap();
    assert_eq!(kept, 1);
}
