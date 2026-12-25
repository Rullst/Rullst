//! A sign-in evicts sessions while another connection removes the account's
//! oldest ones: it must not evict the ones that are no longer beyond the
//! limit. The table is a view here, so that a function runs during the reads
//! of the sign-in.

use super::contract;
use rullst_auth::session_registry::{MAX_SESSIONS_PER_USER, NewSession};

const USER: i32 = 207;
/// How many of the account's oldest sessions disappear.
const REMOVED: u32 = 3;

/// The rows of a full account that is `REMOVED` above its limit; those
/// have `last_seen_at = 1`.
fn rows() -> impl Iterator<Item = String> {
    (0..MAX_SESSIONS_PER_USER + REMOVED).map(|number| {
        let last_seen_at = if number < REMOVED { 1 } else { contract::NOW };
        let expires_at = contract::NOW + 1_000;
        format!(
            "INSERT INTO rullst_auth_sessions (token_hash, public_id, user_id, created_at, last_seen_at, expires_at, browser, platform) VALUES ('{number:064}', '{number:022}', {USER}, 1, {last_seen_at}, {expires_at}, 'Firefox', 'Linux')"
        )
    })
}

/// The first SELECT of the sign-in removes the oldest sessions itself: its
/// own snapshot still shows them, the next statement's does not.
#[cfg(feature = "session-registry-postgres")]
pub async fn postgres(pool: &sqlx::PgPool) {
    use rullst_auth::session_registry::PostgresSessionRegistry;
    let run = async |sql: String| {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(pool)
            .await
            .unwrap();
    };
    let registry = PostgresSessionRegistry::connect(pool.clone())
        .await
        .unwrap();
    for row in rows() {
        run(row).await;
    }
    run("ALTER TABLE rullst_auth_sessions RENAME TO stored_sessions".into()).await;
    run(format!(
        "CREATE FUNCTION remove_oldest() RETURNS boolean LANGUAGE plpgsql VOLATILE AS $$ BEGIN \
         IF current_query() LIKE 'SELECT%' THEN \
         DELETE FROM stored_sessions WHERE user_id = {USER} AND last_seen_at = 1; END IF; \
         RETURN true; END $$"
    ))
    .await;
    run(
        "CREATE VIEW rullst_auth_sessions AS SELECT * FROM stored_sessions WHERE remove_oldest()"
            .into(),
    )
    .await;

    let session = NewSession::new(USER, 0);
    let signed_in = registry
        .create_session(&session, contract::KEY, contract::NOW)
        .await;

    run("DROP VIEW rullst_auth_sessions".into()).await;
    run("DROP FUNCTION remove_oldest()".into()).await;
    run("ALTER TABLE stored_sessions RENAME TO rullst_auth_sessions".into()).await;
    signed_in.unwrap();
    let (stored,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM rullst_auth_sessions WHERE user_id = $1")
            .bind(USER)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(stored, i64::from(MAX_SESSIONS_PER_USER));
}

/// The first SELECT of the sign-in waits for a named lock after it has its
/// snapshot, and the oldest sessions are removed meanwhile. The connection
/// uses READ COMMITTED, as a repeated sign-in does.
#[cfg(feature = "session-registry-mysql")]
pub async fn mysql(pool: &sqlx::MySqlPool, url: &str) {
    use rullst_auth::session_registry::MySqlSessionRegistry;
    use std::time::Duration;
    let mut other = pool.acquire().await.unwrap();
    let read_committed = sqlx::mysql::MySqlPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                let set = "SET SESSION TRANSACTION ISOLATION LEVEL READ COMMITTED";
                sqlx::raw_sql(set).execute(connection).await.map(|_| ())
            })
        })
        .connect(url)
        .await
        .unwrap();
    let registry = MySqlSessionRegistry::connect(read_committed.clone())
        .await
        .unwrap();
    let mut run = async |sql: String| {
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&mut *other)
            .await
            .unwrap();
    };
    for row in rows() {
        run(row).await;
    }
    run("RENAME TABLE rullst_auth_sessions TO stored_sessions".into()).await;
    run("CREATE FUNCTION waited() RETURNS INT NOT DETERMINISTIC READS SQL DATA BEGIN \
         IF (SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE ID = CONNECTION_ID() AND INFO LIKE 'SELECT%') = 1 \
         THEN DO GET_LOCK('rullst_eviction', 4); DO RELEASE_LOCK('rullst_eviction'); END IF; \
         RETURN 1; END"
        .into())
    .await;
    run(
        "CREATE VIEW rullst_auth_sessions AS SELECT * FROM stored_sessions WHERE waited() = 1"
            .into(),
    )
    .await;
    run("DO GET_LOCK('rullst_eviction', 4)".into()).await;

    let sign_in = tokio::spawn(async move {
        let session = NewSession::new(USER, 0);
        registry
            .create_session(&session, contract::KEY, contract::NOW)
            .await
    });
    let waiting = "SELECT COUNT(*) FROM information_schema.PROCESSLIST WHERE STATE = 'User lock'";
    let mut seen = 0;
    for _ in 0..200 {
        (seen,) = sqlx::query_as::<_, (i64,)>(waiting)
            .fetch_one(pool)
            .await
            .unwrap();
        if seen > 0 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    run(format!(
        "DELETE FROM stored_sessions WHERE user_id = {USER} AND last_seen_at = 1"
    ))
    .await;
    run("DO RELEASE_LOCK('rullst_eviction')".into()).await;
    let signed_in = sign_in.await.unwrap();

    run("DROP VIEW rullst_auth_sessions".into()).await;
    run("DROP FUNCTION waited".into()).await;
    run("RENAME TABLE stored_sessions TO rullst_auth_sessions".into()).await;
    assert_eq!(seen, 1, "the sign-in did not wait while it read");
    signed_in.unwrap();
    let (stored,): (i64,) =
        sqlx::query_as("SELECT COUNT(*) FROM rullst_auth_sessions WHERE user_id = ?")
            .bind(USER)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(stored, i64::from(MAX_SESSIONS_PER_USER));
    read_committed.close().await;
}
