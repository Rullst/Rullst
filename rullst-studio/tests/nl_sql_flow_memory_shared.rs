// An in-memory SQLite database named so that the connections of the pool
// share it (`sqlite:file:<name>?mode=memory&cache=shared`). Studio opens its
// own connection to it, under the default `sqlx::Any` pool and
// `strict-sqlite` alike, with the bounds of a database file.
#![cfg(all(
    debug_assertions,
    feature = "local",
    not(any(feature = "strict-postgres", feature = "strict-mysql"))
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod nl_sql_support;

use nl_sql_support::Backend;

#[tokio::test]
async fn a_shared_in_memory_database_is_read_like_a_database_file() {
    let url = format!(
        "sqlite:file:rullst-studio-nl-sql-shared-{}?mode=memory&cache=shared",
        std::process::id()
    );
    nl_sql_support::exercise_nl_sql_flow(&url, Backend::Sqlite).await;
    nl_sql_support::memory::exercise_in_memory_bounds().await;
}
