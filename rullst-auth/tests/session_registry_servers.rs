//! The registry contract on owned PostgreSQL and MySQL/MariaDB servers, run
//! by `.github/check-auth-session-registry.py`, which provides the URLs.
#![cfg(any(
    feature = "session-registry-postgres",
    feature = "session-registry-mysql"
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "session_registry/contract.rs"]
#[allow(dead_code)]
mod contract;

async fn assert_cascading_fk<DB>(
    pool: &sqlx::Pool<DB>,
    create_accounts: &'static str,
    insert_account: &'static str,
    delete_account: &'static str,
    user_id: i32,
) where
    DB: rullst_auth::session_registry::SessionDatabase,
    for<'c> &'c mut DB::Connection: sqlx::Executor<'c, Database = DB>,
    <DB as sqlx::Database>::Arguments: sqlx::IntoArguments<DB>,
{
    // The table `open` created has no key: the builder refuses it.
    assert_eq!(
        rullst_auth::session_registry::SessionRegistry::<DB>::with_accounts_table(
            "test_accounts",
            "id"
        )
        .open(pool.clone())
        .await
        .err(),
        Some(rullst_auth::session_registry::SessionRegistryError::MissingForeignKey)
    );
    for sql in [
        "DROP TABLE rullst_auth_sessions",
        "DROP TABLE IF EXISTS test_accounts",
        create_accounts,
        insert_account,
    ] {
        sqlx::query::<DB>(sql).execute(pool).await.unwrap();
    }
    let fk_registry =
        rullst_auth::session_registry::SessionRegistry::with_accounts_table("test_accounts", "id")
            .open(pool.clone())
            .await
            .unwrap();
    // A key to another column is not the one asked for.
    assert_eq!(
        rullst_auth::session_registry::SessionRegistry::<DB>::with_accounts_table(
            "test_accounts",
            "other_id"
        )
        .create_table(pool)
        .await,
        Err(rullst_auth::session_registry::SessionRegistryError::MissingForeignKey)
    );
    let cascaded = fk_registry
        .create_session(
            &rullst_auth::session_registry::NewSession::new(user_id, 0),
            contract::KEY,
            contract::NOW,
        )
        .await
        .unwrap();
    sqlx::query::<DB>(delete_account)
        .execute(pool)
        .await
        .unwrap();
    assert_eq!(
        fk_registry
            .authenticate(cascaded.token(), contract::KEY, contract::NOW)
            .await
            .err(),
        Some(rullst_auth::session_registry::SessionRegistryError::Revoked)
    );
}

#[cfg(feature = "session-registry-postgres")]
#[tokio::test]
#[ignore = "needs RULLST_SESSION_REGISTRY_POSTGRES_URL (.github/check-auth-session-registry.py)"]
async fn postgres_session_registry_contract() {
    use rullst_auth::session_registry::PostgresSessionRegistry;
    let url = std::env::var("RULLST_SESSION_REGISTRY_POSTGRES_URL").unwrap();
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .unwrap();
    sqlx::query("DROP TABLE IF EXISTS rullst_auth_sessions")
        .execute(&pool)
        .await
        .unwrap();
    // Two processes preparing the schema at once serialize.
    let (first, second) = tokio::join!(
        PostgresSessionRegistry::open(pool.clone()),
        PostgresSessionRegistry::open(pool.clone())
    );
    let registry = first.unwrap();
    second.unwrap();
    contract::run(&registry).await;
    let issued = registry
        .create_session(
            &rullst_auth::session_registry::NewSession::new(201, 0),
            contract::KEY,
            contract::NOW,
        )
        .await
        .unwrap();
    let (hash, public_id): (String, String) = sqlx::query_as(
        "SELECT token_hash, public_id FROM rullst_auth_sessions WHERE user_id = 201",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(hash.len(), 64);
    assert_eq!(public_id, issued.reference().as_str());
    assert!(!issued.token().contains(&hash));

    assert_cascading_fk(
        &pool,
        "CREATE TABLE test_accounts (id INTEGER PRIMARY KEY NOT NULL)",
        "INSERT INTO test_accounts (id) VALUES (301)",
        "DELETE FROM test_accounts WHERE id = 301",
        301,
    )
    .await;
}

#[cfg(feature = "session-registry-mysql")]
#[tokio::test]
#[ignore = "needs RULLST_SESSION_REGISTRY_MYSQL_URL (.github/check-auth-session-registry.py)"]
async fn mysql_session_registry_contract() {
    use rullst_auth::session_registry::{MySqlSessionRegistry, NewSession, SessionRef};
    let url = std::env::var("RULLST_SESSION_REGISTRY_MYSQL_URL").unwrap();
    let pool = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(4)
        .connect(&url)
        .await
        .unwrap();
    sqlx::query("DROP TABLE IF EXISTS rullst_auth_sessions")
        .execute(&pool)
        .await
        .unwrap();
    let registry = MySqlSessionRegistry::open(pool.clone()).await.unwrap();
    MySqlSessionRegistry::open(pool.clone()).await.unwrap();
    contract::run(&registry).await;
    // References compare exactly, although MySQL's default collations
    // ignore case.
    let issued = registry
        .create_session(&NewSession::new(202, 0), contract::KEY, contract::NOW)
        .await
        .unwrap();
    let flipped: String = issued
        .reference()
        .as_str()
        .chars()
        .map(|character| {
            if character.is_ascii_lowercase() {
                character.to_ascii_uppercase()
            } else {
                character.to_ascii_lowercase()
            }
        })
        .collect();
    if flipped != issued.reference().as_str() {
        let other = SessionRef::parse(&flipped).unwrap();
        assert_eq!(registry.revoke_session(202, &other).await, Ok(false));
    }
    assert_eq!(
        registry.revoke_session(202, issued.reference()).await,
        Ok(true)
    );
    concurrent_first_sign_ins(&url).await;

    assert_cascading_fk(
        &pool,
        "CREATE TABLE test_accounts (id INT PRIMARY KEY NOT NULL)",
        "INSERT INTO test_accounts (id) VALUES (302)",
        "DELETE FROM test_accounts WHERE id = 302",
        302,
    )
    .await;
}

/// First sign-ins of accounts with no session row, all above every stored
/// `user_id`, run at once: every one must be registered. Under REPEATABLE
/// READ the per-account prune takes a gap lock, so these transactions can
/// deadlock (SQLSTATE 40001) unless the registry retries.
#[cfg(feature = "session-registry-mysql")]
async fn concurrent_first_sign_ins(url: &str) {
    use rullst_auth::session_registry::{MySqlSessionRegistry, NewSession};
    const ROUNDS: i32 = 50;
    const AT_ONCE: i32 = 8;
    let pool = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(AT_ONCE.unsigned_abs())
        .connect(url)
        .await
        .unwrap();
    let registry = MySqlSessionRegistry::connect(pool).await.unwrap();
    let mut failures = Vec::new();
    for round in 0..ROUNDS {
        let mut sign_ins = tokio::task::JoinSet::new();
        for offset in 0..AT_ONCE {
            let registry = registry.clone();
            let user_id = 10_000 + round * AT_ONCE + offset;
            sign_ins.spawn(async move {
                registry
                    .create_session(&NewSession::new(user_id, 0), contract::KEY, contract::NOW)
                    .await
                    .err()
            });
        }
        while let Some(result) = sign_ins.join_next().await {
            failures.extend(result.unwrap());
        }
    }
    assert_eq!(failures, Vec::new(), "concurrent first sign-ins failed");
}
