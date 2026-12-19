//! `with_accounts_table(..).connect`: the cascading-key check for a role that
//! may not run DDL. It reads the catalog and changes nothing.

use super::*;
use sqlx::sqlite::SqliteConnectOptions;

const USERS: &str = "CREATE TABLE users (id INTEGER PRIMARY KEY NOT NULL)";
/// The table a migration creates with the key, without the registry's
/// indexes, so any `CREATE INDEX IF NOT EXISTS` would have to write.
const SESSIONS_WITH_KEY: &str = "CREATE TABLE rullst_auth_sessions (token_hash TEXT PRIMARY KEY NOT NULL CHECK (length(token_hash) = 64), public_id TEXT NOT NULL CHECK (length(public_id) = 22), user_id INTEGER NOT NULL REFERENCES users (id) ON DELETE CASCADE, created_at INTEGER NOT NULL, last_seen_at INTEGER NOT NULL, expires_at INTEGER NOT NULL, browser TEXT NOT NULL, platform TEXT NOT NULL)";

async fn builder_connect(
    pool: &SqlitePool,
    column: &str,
) -> Result<SqliteSessionRegistry, SessionRegistryError> {
    SessionRegistry::<sqlx::Sqlite>::with_accounts_table("users", column)
        .connect(pool.clone())
        .await
}

async fn schema_objects(pool: &SqlitePool) -> i64 {
    let (objects,): (i64,) = sqlx::query_as(
        "SELECT COUNT(*) FROM sqlite_master WHERE name LIKE 'rullst_auth_sessions%'",
    )
    .fetch_one(pool)
    .await
    .unwrap();
    objects
}

/// A missing table is reported, not created.
#[tokio::test]
async fn connect_creates_nothing() {
    let pool = pool().await;
    execute(&pool, USERS).await;
    assert_eq!(
        builder_connect(&pool, "id").await.err(),
        Some(SessionRegistryError::Unavailable)
    );
    assert_eq!(schema_objects(&pool).await, 0);
}

#[tokio::test]
async fn connect_checks_the_same_key_as_open() {
    let pool = pool().await;
    execute(&pool, USERS).await;
    execute(&pool, "INSERT INTO users (id) VALUES (7)").await;
    execute(&pool, SESSIONS_WITH_KEY).await;
    assert_eq!(
        builder_connect(&pool, "other").await.err(),
        Some(SessionRegistryError::MissingForeignKey)
    );
    assert_eq!(
        builder_connect(&pool, "bad name").await.err(),
        Some(SessionRegistryError::InvalidInput("accounts column"))
    );
    let registry = builder_connect(&pool, "id").await.unwrap();
    // Only the table: `connect` added no index.
    assert_eq!(schema_objects(&pool).await, 1);
    let issued = login(&registry, 7, NOW).await;
    execute(&pool, "DELETE FROM users WHERE id = 7").await;
    assert_eq!(
        registry.authenticate(issued.token(), KEY, NOW).await.err(),
        Some(SessionRegistryError::Revoked)
    );

    // A plain table, as 13.0's `open` creates it, has no key.
    let pool = super::pool().await;
    execute(&pool, USERS).await;
    SqliteSessionRegistry::open(pool.clone()).await.unwrap();
    assert_eq!(
        builder_connect(&pool, "id").await.err(),
        Some(SessionRegistryError::MissingForeignKey)
    );
}

/// On a database the connection may only read, `open` fails at its first
/// `CREATE INDEX`, and `connect` returns a registry that reads sessions.
#[tokio::test]
async fn connect_works_where_ddl_is_refused() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("sessions.db");
    let owner = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(
            SqliteConnectOptions::new()
                .filename(&path)
                .create_if_missing(true),
        )
        .await
        .unwrap();
    execute(&owner, USERS).await;
    execute(&owner, "INSERT INTO users (id) VALUES (7)").await;
    execute(&owner, SESSIONS_WITH_KEY).await;
    let issued = login(&SessionRegistry::from_checked_pool(owner.clone()), 7, NOW).await;
    owner.close().await;

    let reader = SqlitePoolOptions::new()
        .max_connections(1)
        .connect_with(SqliteConnectOptions::new().filename(&path).read_only(true))
        .await
        .unwrap();
    assert_eq!(
        SessionRegistry::<sqlx::Sqlite>::with_accounts_table("users", "id")
            .open(reader.clone())
            .await
            .err(),
        Some(SessionRegistryError::Unavailable)
    );
    let registry = builder_connect(&reader, "id").await.unwrap();
    let session = registry
        .authenticate(issued.token(), KEY, NOW)
        .await
        .unwrap();
    assert_eq!(session.user_id(), 7);
}

#[test]
fn a_permission_error_says_so() {
    let error = SessionRegistryError::PermissionDenied;
    assert_eq!(
        error.to_string(),
        "the database role lacks a privilege that this session registry operation needs"
    );
    assert!(!error.is_signed_out());
}
