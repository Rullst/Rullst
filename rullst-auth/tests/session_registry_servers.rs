//! The registry contract on owned PostgreSQL and MySQL/MariaDB servers, run
//! by `.github/check-auth-session-registry.py`, which provides the URLs.
#![cfg(any(
    feature = "session-registry-postgres",
    feature = "session-registry-mysql"
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

#[path = "session_registry/cancelled_begin.rs"]
mod cancelled_begin;
#[path = "session_registry/contract.rs"]
#[allow(dead_code)]
mod contract;
#[path = "session_registry/eviction.rs"]
mod eviction;

/// A sign-in, a purge or a schema preparation dropped at any point returns
/// its connection outside a transaction.
async fn assert_dropping_leaves_no_transaction<DB>(
    pool: &sqlx::Pool<DB>,
    server: cancelled_begin::Server,
) where
    DB: rullst_auth::session_registry::SessionDatabase,
    for<'c> &'c mut DB::Connection: sqlx::Executor<'c, Database = DB>,
{
    use rullst_auth::session_registry::{NewSession, SessionRegistry};
    // Later than the expiry of every session below.
    const LATER: u64 = contract::NOW + 100 * 365 * 24 * 3600;
    let registry = SessionRegistry::<DB>::open(pool.clone()).await.unwrap();
    let registry = &registry;
    let user = |run: usize| 20_000 + i32::try_from(run).unwrap();

    cancelled_begin::assert_dropping_leaves_no_transaction(pool, server, "a sign-in", |run| {
        let session = NewSession::new(user(run), 0);
        async move {
            registry
                .create_session(&session, contract::KEY, contract::NOW)
                .await
        }
    })
    .await
    .expect("the first sign-in");

    // One expired session for each run to delete.
    for run in 0..cancelled_begin::RUNS {
        registry
            .create_session(
                &NewSession::new(user(cancelled_begin::RUNS + run), 0),
                contract::KEY,
                contract::NOW,
            )
            .await
            .unwrap();
    }
    let purged =
        cancelled_begin::assert_dropping_leaves_no_transaction(pool, server, "a purge", |_| {
            registry.purge_expired(LATER, 1)
        })
        .await;
    assert_eq!(purged, Ok(1));

    cancelled_begin::assert_dropping_leaves_no_transaction(
        pool,
        server,
        "a schema preparation",
        |_| SessionRegistry::<DB>::create_table(pool),
    )
    .await
    .expect("the first schema preparation");

    // The pool still serves the registry: nothing expired is left behind.
    while registry.purge_expired(LATER, 100).await.unwrap() > 0 {}
    let issued = registry
        .create_session(&NewSession::new(user(0), 0), contract::KEY, contract::NOW)
        .await
        .unwrap();
    registry
        .authenticate(issued.token(), contract::KEY, contract::NOW)
        .await
        .unwrap();
    assert_eq!(registry.purge_expired(LATER, 100).await, Ok(1));
}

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
    assert_dropping_leaves_no_transaction(&pool, cancelled_begin::Server::Postgres).await;
    eviction::postgres(&pool).await;

    assert_cascading_fk(
        &pool,
        "CREATE TABLE test_accounts (id INTEGER PRIMARY KEY NOT NULL)",
        "INSERT INTO test_accounts (id) VALUES (301)",
        "DELETE FROM test_accounts WHERE id = 301",
        301,
    )
    .await;
    postgres_least_privilege_role(&pool, &url).await;
}

/// A role with only `USAGE` on its schema and row privileges on the two
/// tables, as an application that migrates as the owner serves.
#[cfg(feature = "session-registry-postgres")]
async fn postgres_least_privilege_role(owner: &sqlx::PgPool, url: &str) {
    use rullst_auth::session_registry::{
        NewSession, PostgresSessionRegistry, SessionRegistry, SessionRegistryError,
    };
    // A schema of its own, so `public` keeps its grants.
    for sql in [
        "DROP SCHEMA IF EXISTS least_privilege CASCADE",
        "DROP ROLE IF EXISTS rullst_least_privilege",
        "CREATE SCHEMA least_privilege",
        "CREATE TABLE least_privilege.users (id INTEGER PRIMARY KEY NOT NULL)",
        "INSERT INTO least_privilege.users (id) VALUES (401)",
        "CREATE TABLE least_privilege.rullst_auth_sessions (token_hash TEXT PRIMARY KEY NOT NULL CHECK (length(token_hash) = 64), public_id TEXT NOT NULL CHECK (length(public_id) = 22), user_id INTEGER NOT NULL REFERENCES least_privilege.users (id) ON DELETE CASCADE, created_at BIGINT NOT NULL, last_seen_at BIGINT NOT NULL, expires_at BIGINT NOT NULL, browser TEXT NOT NULL, platform TEXT NOT NULL)",
        "CREATE INDEX rullst_auth_sessions_user ON least_privilege.rullst_auth_sessions (user_id, last_seen_at)",
        "CREATE INDEX rullst_auth_sessions_expiry ON least_privilege.rullst_auth_sessions (expires_at)",
        "CREATE ROLE rullst_least_privilege LOGIN",
        "GRANT USAGE ON SCHEMA least_privilege TO rullst_least_privilege",
        "GRANT SELECT, INSERT, UPDATE, DELETE ON least_privilege.rullst_auth_sessions, least_privilege.users TO rullst_least_privilege",
        "ALTER ROLE rullst_least_privilege SET search_path = least_privilege",
    ] {
        sqlx::query(sql).execute(owner).await.unwrap();
    }
    let role_url = url.replacen(
        "postgres://postgres@",
        "postgres://rullst_least_privilege@",
        1,
    );
    assert_ne!(role_url, url, "the server URL names the postgres role");
    let role = sqlx::postgres::PgPoolOptions::new()
        .max_connections(2)
        .connect(&role_url)
        .await
        .unwrap();
    let builder = || SessionRegistry::<sqlx::Postgres>::with_accounts_table("users", "id");

    // The DDL paths need privileges this role lacks, and now say so.
    assert_eq!(
        builder().open(role.clone()).await.err(),
        Some(SessionRegistryError::PermissionDenied)
    );
    assert_eq!(
        builder().create_table(&role).await,
        Err(SessionRegistryError::PermissionDenied)
    );
    // The 13.0 paths are unchanged: `open` fails as before, `connect` works.
    assert_eq!(
        PostgresSessionRegistry::open(role.clone()).await.err(),
        Some(SessionRegistryError::Unavailable)
    );
    PostgresSessionRegistry::connect(role.clone())
        .await
        .unwrap();

    // The read-only builder path checks the key and serves the role.
    assert_eq!(
        SessionRegistry::<sqlx::Postgres>::with_accounts_table("users", "other")
            .connect(role.clone())
            .await
            .err(),
        Some(SessionRegistryError::MissingForeignKey)
    );
    let registry = builder().connect(role.clone()).await.unwrap();
    let issued = registry
        .create_session(&NewSession::new(401, 0), contract::KEY, contract::NOW)
        .await
        .unwrap();
    assert!(
        registry
            .authenticate(issued.token(), contract::KEY, contract::NOW)
            .await
            .is_ok()
    );
    sqlx::query("DELETE FROM least_privilege.users WHERE id = 401")
        .execute(owner)
        .await
        .unwrap();
    assert_eq!(
        registry
            .authenticate(issued.token(), contract::KEY, contract::NOW)
            .await
            .err(),
        Some(SessionRegistryError::Revoked)
    );
    role.close().await;
    for sql in [
        "DROP SCHEMA least_privilege CASCADE",
        "DROP ROLE rullst_least_privilege",
    ] {
        sqlx::query(sql).execute(owner).await.unwrap();
    }
}

#[cfg(feature = "session-registry-mysql")]
#[tokio::test]
#[ignore = "needs RULLST_SESSION_REGISTRY_MYSQL_URL (.github/check-auth-session-registry.py)"]
async fn mysql_session_registry_contract() {
    mysql_contract(&std::env::var("RULLST_SESSION_REGISTRY_MYSQL_URL").unwrap()).await;
}

/// MariaDB 11.8 refuses a row changed since a transaction's snapshot where
/// MySQL waits or reports a deadlock.
#[cfg(feature = "session-registry-mysql")]
#[tokio::test]
#[ignore = "needs RULLST_SESSION_REGISTRY_MARIADB_URL (.github/check-auth-session-registry.py)"]
async fn mariadb_session_registry_contract() {
    mysql_contract(&std::env::var("RULLST_SESSION_REGISTRY_MARIADB_URL").unwrap()).await;
}

#[cfg(feature = "session-registry-mysql")]
async fn mysql_contract(url: &str) {
    use rullst_auth::session_registry::{MySqlSessionRegistry, NewSession, SessionRef};
    let pool = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(4)
        .connect(url)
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
    concurrent_first_sign_ins(url).await;
    sign_ins_of_a_full_account(url).await;
    refused_deletions(url).await;
    eviction::mysql(&pool, url).await;
    revocations_that_delete_nothing(&pool).await;
    revocations_that_delete_later(url).await;
    assert_dropping_leaves_no_transaction(&pool, cancelled_begin::Server::MySql).await;

    assert_cascading_fk(
        &pool,
        "CREATE TABLE test_accounts (id INT PRIMARY KEY NOT NULL)",
        "INSERT INTO test_accounts (id) VALUES (302)",
        "DELETE FROM test_accounts WHERE id = 302",
        302,
    )
    .await;
    mysql_least_privilege_user(&pool, url).await;
}

/// A revocation whose DELETE changes nothing although a session is stored is
/// an error, not "nothing to revoke". MariaDB answers a stopped DELETE that
/// way; here the table is a view that hides its rows from DELETE statements.
#[cfg(feature = "session-registry-mysql")]
async fn revocations_that_delete_nothing(pool: &sqlx::MySqlPool) {
    use rullst_auth::session_registry::{MySqlSessionRegistry, NewSession, SessionRegistryError};
    const USER: i32 = 203;
    let run = async |sql: &'static str| {
        sqlx::raw_sql(sql).execute(pool).await.unwrap();
    };
    let registry = MySqlSessionRegistry::connect(pool.clone()).await.unwrap();
    let mut sessions = Vec::new();
    for _ in 0..3 {
        let session = NewSession::new(USER, 0);
        let issued = registry.create_session(&session, contract::KEY, contract::NOW);
        sessions.push(issued.await.unwrap());
    }
    let authenticated = registry
        .authenticate(sessions[0].token(), contract::KEY, contract::NOW)
        .await
        .unwrap();
    let current = authenticated.current();

    run("RENAME TABLE rullst_auth_sessions TO stored_sessions").await;
    run("CREATE FUNCTION deleting() RETURNS INT NOT DETERMINISTIC READS SQL DATA RETURN (SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE ID = CONNECTION_ID() AND INFO LIKE 'DELETE%')").await;
    run("CREATE VIEW rullst_auth_sessions AS SELECT * FROM stored_sessions WHERE deleting() = 0")
        .await;

    let failed = SessionRegistryError::Unavailable;
    let token = sessions[0].token();
    let reference = sessions[1].reference();
    for (user_id, wrong) in [(USER, true), (USER + 1, false)] {
        let one = registry.revoke_session(user_id, reference).await;
        assert_eq!(one.err(), wrong.then_some(failed));
        let all = registry.revoke_all_sessions(user_id).await;
        assert_eq!(all.err(), wrong.then_some(failed));
        let mut transaction = pool.begin().await.unwrap();
        let all = MySqlSessionRegistry::revoke_all_sessions_on(&mut transaction, user_id).await;
        assert_eq!(all.err(), wrong.then_some(failed));
        transaction.rollback().await.unwrap();
    }
    assert_eq!(registry.revoke(current).await, Err(failed));
    let revoked = registry.revoke_token(token, contract::KEY).await;
    assert_eq!(revoked, Err(failed));
    let others = registry.revoke_other_sessions(current).await;
    assert_eq!(others, Err(failed));

    run("DROP VIEW rullst_auth_sessions").await;
    run("DROP FUNCTION deleting").await;
    run("RENAME TABLE stored_sessions TO rullst_auth_sessions").await;
    assert_eq!(registry.revoke_other_sessions(current).await, Ok(2));
    assert_eq!(registry.revoke_other_sessions(current).await, Ok(0));
    assert_eq!(registry.revoke(current).await, Ok(true));
    assert_eq!(registry.revoke(current).await, Ok(false));
}

/// A revocation deletes again when the first DELETE left sessions: the view
/// hides its rows until the look after that DELETE.
#[cfg(feature = "session-registry-mysql")]
async fn revocations_that_delete_later(url: &str) {
    use rullst_auth::session_registry::{MySqlSessionRegistry, NewSession};
    const USER: i32 = 208;
    let pool = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(1)
        .connect(url)
        .await
        .unwrap();
    let run = async |sql: &'static str| {
        sqlx::raw_sql(sql).execute(&pool).await.unwrap();
    };
    let registry = MySqlSessionRegistry::connect(pool.clone()).await.unwrap();
    let mut sessions = Vec::new();
    for _ in 0..3 {
        let session = NewSession::new(USER, 0);
        let issued = registry.create_session(&session, contract::KEY, contract::NOW);
        sessions.push(issued.await.unwrap());
    }
    run("RENAME TABLE rullst_auth_sessions TO stored_sessions").await;
    run("CREATE FUNCTION hidden() RETURNS INT NOT DETERMINISTIC READS SQL DATA BEGIN \
         IF (SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE ID = CONNECTION_ID() AND INFO LIKE 'DELETE%') = 1 \
         THEN RETURN @looked IS NULL; END IF; \
         SET @looked = 1; RETURN 0; END")
    .await;
    run("CREATE VIEW rullst_auth_sessions AS SELECT * FROM stored_sessions WHERE hidden() = 0")
        .await;

    let one = registry.revoke_session(USER, sessions[0].reference()).await;
    run("SET @looked = NULL").await;
    let all = registry.revoke_all_sessions(USER).await;

    run("DROP VIEW rullst_auth_sessions").await;
    run("DROP FUNCTION hidden").await;
    run("RENAME TABLE stored_sessions TO rullst_auth_sessions").await;
    assert_eq!(one, Ok(true));
    assert_eq!(all, Ok(2));
    pool.close().await;
}

/// A user with only row privileges on the two tables: `assert_cascading_fk`
/// left `rullst_auth_sessions` with the key to `test_accounts`.
#[cfg(feature = "session-registry-mysql")]
async fn mysql_least_privilege_user(owner: &sqlx::MySqlPool, url: &str) {
    use rullst_auth::session_registry::{
        MySqlSessionRegistry, NewSession, SessionRegistry, SessionRegistryError,
    };
    for sql in [
        "DROP USER IF EXISTS 'rullst_least_privilege'@'%'",
        "CREATE USER 'rullst_least_privilege'@'%'",
        "GRANT SELECT, INSERT, UPDATE, DELETE ON rullst_auth_sessions TO 'rullst_least_privilege'@'%'",
        "GRANT SELECT, INSERT, UPDATE, DELETE ON test_accounts TO 'rullst_least_privilege'@'%'",
        "INSERT INTO test_accounts (id) VALUES (402)",
    ] {
        sqlx::query(sql).execute(owner).await.unwrap();
    }
    let user_url = url.replacen("mysql://root@", "mysql://rullst_least_privilege@", 1);
    assert_ne!(user_url, url, "the server URL names the root user");
    let user = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(2)
        .connect(&user_url)
        .await
        .unwrap();
    let builder = || SessionRegistry::<sqlx::MySql>::with_accounts_table("test_accounts", "id");

    // `CREATE TABLE IF NOT EXISTS` needs the CREATE privilege (error 1142).
    assert_eq!(
        builder().open(user.clone()).await.err(),
        Some(SessionRegistryError::PermissionDenied)
    );
    // The 13.0 paths are unchanged.
    assert_eq!(
        MySqlSessionRegistry::open(user.clone()).await.err(),
        Some(SessionRegistryError::Unavailable)
    );
    MySqlSessionRegistry::connect(user.clone()).await.unwrap();

    let registry = builder().connect(user.clone()).await.unwrap();
    let issued = registry
        .create_session(&NewSession::new(402, 0), contract::KEY, contract::NOW)
        .await
        .unwrap();
    sqlx::query("DELETE FROM test_accounts WHERE id = 402")
        .execute(owner)
        .await
        .unwrap();
    assert_eq!(
        registry
            .authenticate(issued.token(), contract::KEY, contract::NOW)
            .await
            .err(),
        Some(SessionRegistryError::Revoked)
    );
    user.close().await;
    sqlx::query("DROP USER 'rullst_least_privilege'@'%'")
        .execute(owner)
        .await
        .unwrap();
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

/// Sign-ins that start together (a double click) on an account that already
/// has as many sessions as it may keep: each wants to evict the same one.
#[cfg(feature = "session-registry-mysql")]
async fn sign_ins_of_a_full_account(url: &str) {
    use rullst_auth::session_registry::{MAX_SESSIONS_PER_USER, MySqlSessionRegistry, NewSession};
    const USER: i32 = 205;
    let pool = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(16)
        .connect(url)
        .await
        .unwrap();
    let registry = MySqlSessionRegistry::connect(pool.clone()).await.unwrap();
    let sign_in = || {
        let registry = registry.clone();
        async move {
            registry
                .create_session(&NewSession::new(USER, 0), contract::KEY, contract::NOW)
                .await
                .err()
        }
    };
    for _ in 0..MAX_SESSIONS_PER_USER {
        assert_eq!(sign_in().await, None);
    }
    for at_once in [2, 5, 16] {
        let mut failures = Vec::new();
        for _ in 0..50 {
            let mut sign_ins = tokio::task::JoinSet::new();
            for _ in 0..at_once {
                sign_ins.spawn(sign_in());
            }
            while let Some(result) = sign_ins.join_next().await {
                failures.extend(result.unwrap());
            }
        }
        assert_eq!(failures, Vec::new(), "{at_once} sign-ins at once failed");
    }
    // Sign-ins at once can pass the limit; the next one alone restores it.
    assert_eq!(sign_in().await, None);
    let (stored,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM rullst_auth_sessions WHERE user_id = ?")
            .bind(USER)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, i64::from(MAX_SESSIONS_PER_USER));
    pool.close().await;
}

/// A trigger refuses the first DELETE of the connection as a deadlock does.
#[cfg(feature = "session-registry-mysql")]
async fn refused_deletions(url: &str) {
    use rullst_auth::session_registry::{MySqlSessionRegistry, NewSession};
    const USER: i32 = 206;
    let pool = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(1)
        .connect(url)
        .await
        .unwrap();
    let registry = MySqlSessionRegistry::connect(pool.clone()).await.unwrap();
    // Whether a DELETE was refused since the last call.
    let refused = async || {
        let (refused,): (i64,) = sqlx::query_as("SELECT CAST(@refused IS NOT NULL AS SIGNED)")
            .fetch_one(&pool)
            .await
            .unwrap();
        sqlx::raw_sql("SET @refused = NULL")
            .execute(&pool)
            .await
            .unwrap();
        refused == 1
    };
    let sign_in = async |now: u64| {
        let session = NewSession::new(USER, 0);
        registry.create_session(&session, contract::KEY, now).await
    };
    sign_in(contract::NOW).await.unwrap();
    sqlx::raw_sql(
        "CREATE TRIGGER refuse_first BEFORE DELETE ON rullst_auth_sessions FOR EACH ROW \
         IF @refused IS NULL THEN SET @refused = 1; \
         SIGNAL SQLSTATE '40001' SET MYSQL_ERRNO = 1213; END IF",
    )
    .execute(&pool)
    .await
    .unwrap();

    // The first session has expired by then: this sign-in deletes it.
    let later = contract::NOW + 400 * 86_400;
    let issued = sign_in(later).await.unwrap();
    assert!(refused().await);
    sign_in(later).await.unwrap();
    assert!(!refused().await, "the expired session was still stored");
    let one = registry.revoke_session(USER, issued.reference()).await;
    assert_eq!(one, Ok(true));
    assert!(refused().await);
    assert_eq!(registry.revoke_all_sessions(USER).await, Ok(1));
    assert!(refused().await);

    sqlx::raw_sql("DROP TRIGGER refuse_first")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
}
