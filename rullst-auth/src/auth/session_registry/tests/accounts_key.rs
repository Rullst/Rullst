//! `with_accounts_table` refuses a table that lacks the cascading key it
//! promises, instead of reporting success.

use super::*;

const USERS: &str = "CREATE TABLE users (id INTEGER PRIMARY KEY NOT NULL)";
const OTHERS: &str = "CREATE TABLE others (id INTEGER PRIMARY KEY NOT NULL)";

async fn builder_open(pool: &SqlitePool) -> Result<SqliteSessionRegistry, SessionRegistryError> {
    SessionRegistry::<sqlx::Sqlite>::with_accounts_table("users", "id")
        .open(pool.clone())
        .await
}

async fn builder_create(pool: &SqlitePool) -> Result<(), SessionRegistryError> {
    SessionRegistry::<sqlx::Sqlite>::with_accounts_table("users", "id")
        .create_table(pool)
        .await
}

/// A table created by 13.0's `open` has no key: the builder says so instead
/// of returning a registry whose rows outlive their account.
#[tokio::test]
async fn a_table_created_without_the_key_is_refused() {
    let pool = pool().await;
    execute(&pool, USERS).await;
    execute(&pool, "INSERT INTO users (id) VALUES (7)").await;
    let plain = SqliteSessionRegistry::open(pool.clone()).await.unwrap();
    let issued = login(&plain, 7, NOW).await;

    assert_eq!(
        builder_open(&pool).await.err(),
        Some(SessionRegistryError::MissingForeignKey)
    );
    assert_eq!(
        builder_create(&pool).await,
        Err(SessionRegistryError::MissingForeignKey)
    );
    // The refusal changes nothing: the table and its rows are kept.
    assert_eq!(rows(&pool).await.len(), 1);
    assert!(plain.authenticate(issued.token(), KEY, NOW).await.is_ok());
}

#[tokio::test]
async fn a_key_to_another_table_or_column_is_refused() {
    let pool = pool().await;
    execute(&pool, USERS).await;
    execute(&pool, OTHERS).await;
    execute(&pool, "CREATE TABLE rullst_auth_sessions (token_hash TEXT PRIMARY KEY NOT NULL, public_id TEXT NOT NULL, user_id INTEGER NOT NULL REFERENCES others (id) ON DELETE CASCADE, created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, browser TEXT NOT NULL, platform TEXT NOT NULL)").await;
    assert_eq!(
        builder_create(&pool).await,
        Err(SessionRegistryError::MissingForeignKey)
    );

    let pool = super::pool().await;
    execute(
        &pool,
        "CREATE TABLE users (id INTEGER PRIMARY KEY NOT NULL, code INTEGER UNIQUE NOT NULL)",
    )
    .await;
    execute(&pool, "CREATE TABLE rullst_auth_sessions (token_hash TEXT PRIMARY KEY NOT NULL, public_id TEXT NOT NULL, user_id INTEGER NOT NULL REFERENCES users (code) ON DELETE CASCADE, created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, browser TEXT NOT NULL, platform TEXT NOT NULL)").await;
    assert_eq!(
        builder_create(&pool).await,
        Err(SessionRegistryError::MissingForeignKey)
    );
}

#[tokio::test]
async fn a_key_without_cascade_is_refused() {
    let pool = pool().await;
    execute(&pool, USERS).await;
    execute(&pool, "CREATE TABLE rullst_auth_sessions (token_hash TEXT PRIMARY KEY NOT NULL, public_id TEXT NOT NULL, user_id INTEGER NOT NULL REFERENCES users (id), created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, browser TEXT NOT NULL, platform TEXT NOT NULL)").await;
    assert_eq!(
        builder_create(&pool).await,
        Err(SessionRegistryError::MissingForeignKey)
    );
}

/// The documented route for an existing table: a migration recreates it
/// with the key, and the builder then accepts it and adds the indexes.
#[tokio::test]
async fn a_table_a_migration_created_with_the_key_is_accepted() {
    let pool = pool().await;
    execute(&pool, USERS).await;
    execute(&pool, "INSERT INTO users (id) VALUES (7)").await;
    execute(&pool, "CREATE TABLE rullst_auth_sessions (token_hash TEXT PRIMARY KEY NOT NULL CHECK (length(token_hash) = 64), public_id TEXT NOT NULL CHECK (length(public_id) = 22), user_id INTEGER NOT NULL REFERENCES Users (ID) ON DELETE CASCADE, created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, browser TEXT NOT NULL, platform TEXT NOT NULL)").await;
    let registry = builder_open(&pool).await.unwrap();
    let issued = login(&registry, 7, NOW).await;
    execute(&pool, "DELETE FROM users WHERE id = 7").await;
    assert_eq!(
        registry.authenticate(issued.token(), KEY, NOW).await.err(),
        Some(SessionRegistryError::Revoked)
    );
}

const SESSIONS_REFERENCING_USERS: &str = "CREATE TABLE rullst_auth_sessions (token_hash TEXT PRIMARY KEY NOT NULL, public_id TEXT NOT NULL, user_id INTEGER NOT NULL REFERENCES users ON DELETE CASCADE, created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, browser TEXT NOT NULL, platform TEXT NOT NULL)";

/// `REFERENCES users` without a column names the parent's primary key.
#[tokio::test]
async fn a_key_to_the_parents_primary_key_without_a_column_name_is_accepted() {
    let pool = pool().await;
    execute(&pool, USERS).await;
    execute(&pool, SESSIONS_REFERENCING_USERS).await;
    assert_eq!(builder_create(&pool).await, Ok(()));

    // It names the primary key, not another column.
    let pool = super::pool().await;
    execute(
        &pool,
        "CREATE TABLE users (id INTEGER PRIMARY KEY NOT NULL, code INTEGER UNIQUE NOT NULL)",
    )
    .await;
    execute(&pool, SESSIONS_REFERENCING_USERS).await;
    assert_eq!(
        SessionRegistry::<sqlx::Sqlite>::with_accounts_table("users", "code")
            .create_table(&pool)
            .await,
        Err(SessionRegistryError::MissingForeignKey)
    );
}

/// A refused table is left as it was: the indexes are not added either.
#[tokio::test]
async fn a_refused_table_gets_no_index() {
    let pool = pool().await;
    execute(&pool, USERS).await;
    execute(&pool, "CREATE TABLE rullst_auth_sessions (token_hash TEXT PRIMARY KEY NOT NULL, public_id TEXT NOT NULL, user_id INTEGER NOT NULL, created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, browser TEXT NOT NULL, platform TEXT NOT NULL)").await;
    assert_eq!(
        builder_create(&pool).await,
        Err(SessionRegistryError::MissingForeignKey)
    );
    let (indexes,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'index' AND name LIKE 'rullst_auth_sessions_%'",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(indexes, 0);
}

#[test]
fn the_error_names_the_missing_key() {
    let error = SessionRegistryError::MissingForeignKey;
    assert_eq!(
        error.to_string(),
        "rullst_auth_sessions exists without the requested ON DELETE CASCADE foreign key"
    );
    assert!(!error.is_signed_out());
}
