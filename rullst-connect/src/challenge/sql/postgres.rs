//! PostgreSQL: transactional saves and `DELETE … RETURNING` consumption.
//!
//! Exercised against an owned server by `.github/check-connect-sql.py`.

use super::{
    ChallengeDatabase, ChallengeRow, EntryLimit, Turn, count_from, decode, finish, sealed, seconds,
    unavailable,
};
use crate::challenge::{ChallengeError, LoginChallenge};
use sqlx::{PgConnection, PgPool, Postgres};

/// Serializes concurrent schema preparation by several application processes.
const SCHEMA_LOCK: &str = "SELECT pg_advisory_xact_lock(7212650481207635561)";
const SCHEMA: [&str; 2] = [
    "CREATE TABLE IF NOT EXISTS rullst_connect_login_challenges (id_key TEXT PRIMARY KEY NOT NULL, provider TEXT NOT NULL, state TEXT NOT NULL, nonce TEXT, code_verifier TEXT NOT NULL, return_to TEXT, created_at BIGINT NOT NULL, expires_at BIGINT NOT NULL)",
    "CREATE INDEX IF NOT EXISTS rullst_connect_login_challenges_expiry ON rullst_connect_login_challenges (expires_at)",
];
/// How a save that may replace challenges begins. Each statement must see what
/// was committed before it, whatever isolation level the database defaults to,
/// and a save whose process stalled must not hold the others up without end.
const BEGIN_TURN: &str = "BEGIN ISOLATION LEVEL READ COMMITTED; SET LOCAL lock_timeout = '5s'";
/// Advisory locks of the database, held until the transaction ends.
const SHARED_TURN: &str = "SELECT pg_advisory_xact_lock_shared(7212650481207635562)";
const LONE_TURN: &str = "SELECT pg_advisory_xact_lock(7212650481207635562)";
/// The entries, and how many transactions the server can run at once.
const COUNT_IN_TURN: &str = "SELECT COUNT(*), current_setting('max_connections')::BIGINT FROM rullst_connect_login_challenges";
const COUNT: &str = "SELECT COUNT(*) FROM rullst_connect_login_challenges";
const DELETE_EXPIRED: &str = "DELETE FROM rullst_connect_login_challenges WHERE expires_at <= $1";
/// Whether they have expired or not: the ones that have are deleted before.
const DELETE_OLDEST: &str = "DELETE FROM rullst_connect_login_challenges WHERE id_key IN (SELECT id_key FROM rullst_connect_login_challenges ORDER BY expires_at LIMIT $1 FOR UPDATE SKIP LOCKED)";
const INSERT: &str = "INSERT INTO rullst_connect_login_challenges (id_key, provider, state, nonce, code_verifier, return_to, created_at, expires_at) VALUES ($1, $2, $3, $4, $5, $6, $7, $8)";
const TAKE: &str = "DELETE FROM rullst_connect_login_challenges WHERE id_key = $1 RETURNING provider, state, nonce, code_verifier, return_to, created_at, expires_at";
const PURGE: &str = "DELETE FROM rullst_connect_login_challenges WHERE id_key IN (SELECT id_key FROM rullst_connect_login_challenges WHERE expires_at <= $1 ORDER BY expires_at LIMIT $2)";

impl ChallengeDatabase for Postgres {}

impl sealed::Sealed for Postgres {
    async fn prepare_challenges(pool: &PgPool) -> Result<(), ChallengeError> {
        let mut transaction = pool
            .begin()
            .await
            .map_err(|_| unavailable("begin challenge schema"))?;
        let result = async {
            for statement in std::iter::once(SCHEMA_LOCK).chain(SCHEMA) {
                sqlx::query(statement)
                    .execute(&mut *transaction)
                    .await
                    .map_err(|_| unavailable("prepare challenge schema"))?;
            }
            Ok(())
        }
        .await;
        finish(transaction, result, "finish challenge schema").await
    }

    async fn insert_challenge(
        pool: &PgPool,
        key: &str,
        challenge: &LoginChallenge,
        limit: &EntryLimit,
    ) -> Result<(), ChallengeError> {
        limit
            .take_turns(|turn| insert_in_turn(pool, turn, key, challenge, limit))
            .await
    }

    async fn remove_challenge(
        pool: &PgPool,
        key: &str,
    ) -> Result<Option<LoginChallenge>, ChallengeError> {
        let row: Option<ChallengeRow> = sqlx::query_as(TAKE)
            .bind(key)
            .fetch_optional(pool)
            .await
            .map_err(|_| unavailable("consume challenge"))?;
        row.map(decode).transpose()
    }

    async fn purge_challenges(pool: &PgPool, now: u64, limit: u32) -> Result<u64, ChallengeError> {
        let deleted = sqlx::query(PURGE)
            .bind(seconds(now))
            .bind(i64::from(limit))
            .execute(pool)
            .await
            .map_err(|_| unavailable("purge expired challenges"))?;
        Ok(deleted.rows_affected())
    }

    async fn count_challenges(pool: &PgPool) -> Result<u64, ChallengeError> {
        let mut connection = pool
            .acquire()
            .await
            .map_err(|_| unavailable("count challenges"))?;
        count(&mut connection).await
    }
}

/// `false` when the store is too close to its limit for this `turn`; nothing
/// was saved then.
async fn insert_in_turn(
    pool: &PgPool,
    turn: Turn,
    key: &str,
    challenge: &LoginChallenge,
    limit: &EntryLimit,
) -> Result<bool, ChallengeError> {
    let begun = match turn {
        Turn::Free => pool.begin().await,
        Turn::Shared | Turn::Alone => pool.begin_with(BEGIN_TURN).await,
    };
    let mut transaction = begun.map_err(|_| unavailable("begin challenge insert"))?;
    let result = async {
        let connection = &mut *transaction;
        let entries = match turn {
            Turn::Free => Some(count(connection).await?),
            Turn::Shared => count_in_turn(connection, SHARED_TURN, turn, limit).await?,
            Turn::Alone => count_in_turn(connection, LONE_TURN, turn, limit).await?,
        };
        let Some(entries) = entries else {
            return Ok(false);
        };
        if limit.is_reached(entries) {
            sqlx::query(DELETE_EXPIRED)
                .bind(seconds(challenge.created_at()))
                .execute(&mut *connection)
                .await
                .map_err(|_| unavailable("purge expired challenges"))?;
            if let Some(surplus) = limit.surplus(count(connection).await?)? {
                sqlx::query(DELETE_OLDEST)
                    .bind(surplus)
                    .execute(&mut *connection)
                    .await
                    .map_err(|_| unavailable("replace the oldest challenge"))?;
            }
        }
        sqlx::query(INSERT)
            .bind(key)
            .bind(challenge.provider())
            .bind(challenge.state())
            .bind(challenge.nonce())
            .bind(challenge.code_verifier())
            .bind(challenge.return_to().map(|path| path.as_str()))
            .bind(seconds(challenge.created_at()))
            .bind(seconds(challenge.expires_at()))
            .execute(&mut *connection)
            .await
            .map_err(|_| unavailable("insert challenge"))?;
        Ok(true)
    }
    .await;
    finish(transaction, result, "finish challenge insert").await
}

/// Waits for the `lock` of a turn, then counts the entries; `None` when they
/// are too close to the limit for it.
async fn count_in_turn(
    connection: &mut PgConnection,
    lock: &'static str,
    turn: Turn,
    limit: &EntryLimit,
) -> Result<Option<u64>, ChallengeError> {
    sqlx::query(lock)
        .execute(&mut *connection)
        .await
        .map_err(|_| unavailable("wait for concurrent saves"))?;
    let (entries, at_once): (i64, i64) = sqlx::query_as(COUNT_IN_TURN)
        .fetch_one(connection)
        .await
        .map_err(|_| unavailable("count challenges"))?;
    let entries = count_from(entries)?;
    let at_once = u64::try_from(at_once).unwrap_or(u64::MAX);
    Ok(limit.admits(turn, entries, at_once).then_some(entries))
}

async fn count(connection: &mut PgConnection) -> Result<u64, ChallengeError> {
    let (entries,): (i64,) = sqlx::query_as(COUNT)
        .fetch_one(connection)
        .await
        .map_err(|_| unavailable("count challenges"))?;
    count_from(entries)
}
