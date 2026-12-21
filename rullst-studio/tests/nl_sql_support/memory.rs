//! Checks for an in-memory SQLite database that Studio can read, after
//! `exercise_nl_sql_flow` seeded it: the bounds of a database file apply, and
//! the application's pool stays writable.

use super::{
    SEEDED_ROWS, attempt, count_items, draft, draft_and_execute, extract_hidden_input, first_cell,
    post_form, refusal,
};
use axum::http::StatusCode;
use rullst_studio::{LocalStudioAccess, Studio};
use std::time::{Duration, Instant};

/// Never ends by itself, and reads `items` on every step, so it holds
/// SQLite's shared-cache read lock on that table while it runs.
const ENDLESS_OVER_ITEMS: &str = "WITH RECURSIVE r(n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM r) \
     SELECT COUNT(*) AS n FROM r, items";

pub async fn exercise_in_memory_bounds() {
    let app = Studio::new()
        .into_router(LocalStudioAccess::loopback_only())
        .unwrap();

    // Studio's connection is switched to `query_only`, which an approved
    // statement cannot switch off: the pragma's table-valued function takes
    // no argument.
    let (status, html) = draft_and_execute(&app, "SELECT query_only FROM pragma_query_only").await;
    assert_eq!(status, StatusCode::OK, "{}", refusal(&html));
    assert_eq!(first_cell(&html), "1");
    let (_, executed) = attempt(&app, "SELECT * FROM pragma_query_only(0)").await;
    assert_eq!(executed, Some(StatusCode::BAD_REQUEST));

    // A write never reaches the database.
    for write in [
        "DELETE FROM items",
        "INSERT INTO items (id, label) VALUES (900001, 'written')",
        "CREATE TABLE made (x INTEGER)",
    ] {
        let (draft_status, executed) = attempt(&app, write).await;
        assert_eq!(draft_status, StatusCode::BAD_REQUEST, "{write}");
        assert_eq!(executed, None, "{write}");
    }
    assert_eq!(count_items().await, SEEDED_ROWS);

    // The time limit of a database file applies.
    let started = Instant::now();
    let (status, html) = draft_and_execute(&app, ENDLESS_OVER_ITEMS).await;
    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT, "{}", refusal(&html));
    assert!(started.elapsed() < Duration::from_secs(15));

    a_cancelled_request_leaves_the_pool_writable(&app).await;
}

/// The request is dropped while its statement runs. Studio's connection is
/// its own, so the application's connections are never left read-only; the
/// statement still stops at Studio's deadline, which releases its lock.
async fn a_cancelled_request_leaves_the_pool_writable(app: &axum::Router) {
    let (draft_status, draft_html) = draft(app, ENDLESS_OVER_ITEMS).await;
    assert_eq!(draft_status, StatusCode::OK, "{}", refusal(&draft_html));
    let token = extract_hidden_input(&draft_html, "approval_token").unwrap();
    let request = {
        let app = app.clone();
        tokio::spawn(async move {
            post_form(
                &app,
                "/studio/sql/execute",
                format!(
                    "sql={}&approval_token={}",
                    urlencoding::encode(ENDLESS_OVER_ITEMS),
                    urlencoding::encode(&token)
                ),
            )
            .await
        })
    };
    tokio::time::sleep(Duration::from_millis(500)).await;
    request.abort();
    assert!(request.await.unwrap_err().is_cancelled());

    let pool = rullst_orm::Orm::try_pool().unwrap();
    let write =
        sqlx::query("INSERT INTO items (id, label) VALUES (900002, 'after-cancel')").execute(pool);
    tokio::time::timeout(Duration::from_secs(20), write)
        .await
        .expect("the cancelled statement kept its lock past Studio's deadline")
        .unwrap();
    assert_eq!(count_items().await, SEEDED_ROWS + 1);

    // Every connection of the pool, a new one included, writes.
    let mut held = Vec::new();
    for _ in 0..3 {
        held.push(pool.acquire().await.unwrap());
    }
    for (index, connection) in held.iter_mut().enumerate() {
        let query_only: i64 = sqlx::query_scalar("SELECT query_only FROM pragma_query_only")
            .fetch_one(&mut **connection)
            .await
            .unwrap();
        assert_eq!(query_only, 0, "connection {index}");
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE items SET label = 'connection-{index}' WHERE id = 900002"
        )))
        .execute(&mut **connection)
        .await
        .unwrap();
    }
    drop(held);
    let label: String = sqlx::query_scalar("SELECT label FROM items WHERE id = 900002")
        .fetch_one(pool)
        .await
        .unwrap();
    assert_eq!(label, "connection-2");
}
