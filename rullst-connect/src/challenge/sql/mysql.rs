//! MySQL and MariaDB: transactional saves, and consumption by
//! `SELECT … FOR UPDATE` then `DELETE` in one transaction (MySQL has no
//! `DELETE … RETURNING`).
//!
//! Exercised against an owned server by `.github/check-connect-sql.py`.

use super::{
    ChallengeDatabase, ChallengeRow, EntryLimit, count_from, decode, finish, sealed, seconds,
    unavailable,
};
use crate::challenge::{ChallengeError, LoginChallenge};
use sqlx::{MySql, MySqlConnection, MySqlPool, SqlStr, Transaction, mysql::MySqlDatabaseError};
use tracing::Instrument;

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS rullst_connect_login_challenges (id_key CHAR(64) NOT NULL PRIMARY KEY, provider VARCHAR(32) NOT NULL, state VARCHAR(128) NOT NULL, nonce VARCHAR(128) NULL, code_verifier VARCHAR(128) NOT NULL, return_to VARCHAR(1024) NULL, created_at BIGINT NOT NULL, expires_at BIGINT NOT NULL, INDEX rullst_connect_login_challenges_expiry (expires_at)) ENGINE=InnoDB";
const COUNT: &str = "SELECT COUNT(*) FROM rullst_connect_login_challenges";
const DELETE_EXPIRED: &str = "DELETE FROM rullst_connect_login_challenges WHERE expires_at <= ?";
/// Whether they have expired or not: the ones that have are deleted before.
const DELETE_OLDEST: &str =
    "DELETE FROM rullst_connect_login_challenges ORDER BY expires_at LIMIT ?";
const INSERT: &str = "INSERT INTO rullst_connect_login_challenges (id_key, provider, state, nonce, code_verifier, return_to, created_at, expires_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?)";
const LOCK: &str = "SELECT provider, state, nonce, code_verifier, return_to, created_at, expires_at FROM rullst_connect_login_challenges WHERE id_key = ? FOR UPDATE";
const DELETE: &str = "DELETE FROM rullst_connect_login_challenges WHERE id_key = ?";
const PURGE: &str =
    "DELETE FROM rullst_connect_login_challenges WHERE expires_at <= ? ORDER BY expires_at LIMIT ?";

impl ChallengeDatabase for MySql {}

impl sealed::Sealed for MySql {
    async fn prepare_challenges(pool: &MySqlPool) -> Result<(), ChallengeError> {
        // MySQL commits DDL implicitly; IF NOT EXISTS keeps it idempotent.
        sqlx::query(SCHEMA)
            .execute(pool)
            .await
            .map_err(|_| unavailable("prepare challenge schema"))?;
        Ok(())
    }

    async fn insert_challenge(
        pool: &MySqlPool,
        key: &str,
        challenge: &LoginChallenge,
        limit: EntryLimit,
    ) -> Result<(), ChallengeError> {
        repeat_conflicts(|begin_statement| {
            insert_once(pool, begin_statement, key, challenge, limit)
        })
        .await
    }

    async fn remove_challenge(
        pool: &MySqlPool,
        key: &str,
    ) -> Result<Option<LoginChallenge>, ChallengeError> {
        // Like `DELETE … RETURNING`, the row stays consumed even if it is corrupt.
        repeat_conflicts(|begin_statement| remove_once(pool, begin_statement, key))
            .await?
            .map(decode)
            .transpose()
    }

    async fn purge_challenges(
        pool: &MySqlPool,
        now: u64,
        limit: u32,
    ) -> Result<u64, ChallengeError> {
        let deleted = sqlx::query(PURGE)
            .bind(seconds(now))
            .bind(i64::from(limit))
            .execute(pool)
            .await
            .map_err(|_| unavailable("purge expired challenges"))?;
        Ok(deleted.rows_affected())
    }

    async fn count_challenges(pool: &MySqlPool) -> Result<u64, ChallengeError> {
        let mut connection = pool
            .acquire()
            .await
            .map_err(|_| unavailable("count challenges"))?;
        count(&mut connection).await
    }
}

/// How often a transaction runs before a conflict is the caller's error.
const ATTEMPTS: u32 = 10;

/// What an attempt after a conflict sets before it begins. The first one uses
/// the server's default, normally `REPEATABLE READ`, where a delete also locks
/// the gaps between rows and MariaDB refuses rows newer than the transaction's first
/// read; without either, repeated saves mostly wait for each other instead.
const BEGIN_AGAIN: &str = "SET TRANSACTION ISOLATION LEVEL READ COMMITTED";

/// The errors that ask to repeat the transaction, which changed nothing:
/// `ER_LOCK_DEADLOCK`, where InnoDB already rolled it back, and MariaDB's
/// `ER_CHECKREAD` for a row changed since the transaction's snapshot.
/// Transactions that delete the same rows of a full store meet them.
const CONFLICTS: [u16; 2] = [1213, 1020];

/// `ER_BINLOG_STMT_MODE_AND_ROW_ENGINE`: with `binlog_format=STATEMENT` the
/// server refuses to change rows at `READ COMMITTED`.
const NEEDS_DEFAULT_ISOLATION: u16 = 1665;

/// Why one attempt failed.
enum Failure {
    Conflict(ChallengeError),
    /// The server does not log changes made at the attempt's isolation level.
    Isolation(ChallengeError),
    Other(ChallengeError),
}

impl Failure {
    /// Maps the failure of a statement inside the transaction.
    fn during(operation: &'static str) -> impl FnOnce(sqlx::Error) -> Self {
        move |error| {
            let number = error
                .as_database_error()
                .and_then(|error| error.try_downcast_ref::<MySqlDatabaseError>())
                .map(MySqlDatabaseError::number);
            Self::classify(number, unavailable(operation))
        }
    }

    fn classify(number: Option<u16>, error: ChallengeError) -> Self {
        match number {
            Some(number) if CONFLICTS.contains(&number) => Self::Conflict(error),
            Some(NEEDS_DEFAULT_ISOLATION) => Self::Isolation(error),
            _ => Self::Other(error),
        }
    }
}

impl From<ChallengeError> for Failure {
    fn from(error: ChallengeError) -> Self {
        Self::Other(error)
    }
}

/// Runs a transaction until it commits or fails for another reason than a
/// conflict, at most [`ATTEMPTS`] times. An attempt that met a conflict was
/// rolled back before the next one begins, so no work is done twice; one
/// whose commit or rollback failed is never repeated. A server that refuses
/// [`BEGIN_AGAIN`]'s isolation level gets the remaining attempts at its own.
async fn repeat_conflicts<T, F>(
    mut attempt: impl FnMut(Option<&'static str>) -> F,
) -> Result<T, ChallengeError>
where
    F: Future<Output = Result<T, Failure>>,
{
    let mut attempts = 1;
    let mut begin_statement = None;
    let mut begin_again = Some(BEGIN_AGAIN);
    loop {
        match attempt(begin_statement).await {
            Ok(value) => return Ok(value),
            Err(Failure::Conflict(_)) if attempts < ATTEMPTS => {
                begin_statement = begin_again;
            }
            Err(Failure::Isolation(_)) if attempts < ATTEMPTS && begin_statement.is_some() => {
                begin_again = None;
                begin_statement = None;
            }
            Err(Failure::Conflict(error) | Failure::Isolation(error) | Failure::Other(error)) => {
                return Err(error);
            }
        }
        attempts += 1;
    }
}

async fn insert_once(
    pool: &MySqlPool,
    begin_statement: Option<&'static str>,
    key: &str,
    challenge: &LoginChallenge,
    limit: EntryLimit,
) -> Result<(), Failure> {
    let mut transaction = begin(pool, begin_statement)
        .await
        .map_err(|_| unavailable("begin challenge insert"))?;
    let result = async {
        let connection = &mut *transaction;
        if limit.is_reached(count(connection).await?) {
            sqlx::query(DELETE_EXPIRED)
                .bind(seconds(challenge.created_at()))
                .execute(&mut *connection)
                .await
                .map_err(Failure::during("purge expired challenges"))?;
            if let Some(surplus) = limit.surplus(count(connection).await?)? {
                sqlx::query(DELETE_OLDEST)
                    .bind(surplus)
                    .execute(&mut *connection)
                    .await
                    .map_err(Failure::during("replace the oldest challenge"))?;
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
            .map_err(Failure::during("insert challenge"))?;
        Ok(())
    }
    .await;
    finish(transaction, result, "finish challenge insert").await
}

async fn remove_once(
    pool: &MySqlPool,
    begin_statement: Option<&'static str>,
    key: &str,
) -> Result<Option<ChallengeRow>, Failure> {
    let mut transaction = begin(pool, begin_statement)
        .await
        .map_err(|_| unavailable("begin challenge consumption"))?;
    let result = async {
        let connection = &mut *transaction;
        let row: Option<ChallengeRow> = sqlx::query_as(LOCK)
            .bind(key)
            .fetch_optional(&mut *connection)
            .await
            .map_err(Failure::during("lock challenge"))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let deleted = sqlx::query(DELETE)
            .bind(key)
            .execute(&mut *connection)
            .await
            .map_err(Failure::during("consume challenge"))?;
        if deleted.rows_affected() == 0 {
            // The row is locked: MariaDB can answer a DELETE that `KILL QUERY`
            // or `max_statement_time` stopped with zero rows and no error.
            return Err(Failure::Other(unavailable("consume challenge")));
        }
        Ok(Some(row))
    }
    .await;
    finish(transaction, result, "finish challenge consumption").await
}

/// `Pool::begin` whose `BEGIN` round trip runs in its own task.
///
/// SQLx's MySQL driver counts a transaction only after the server has
/// answered `BEGIN`. A caller dropped while that answer is pending (a client
/// that disconnected, a timeout) would return the connection to the pool
/// inside a transaction that SQLx does not know about, and later statements
/// on it would never be committed. The task finishes the round trip instead,
/// and a transaction nobody receives is dropped, which queues its rollback.
/// Acquiring the connection stays in the caller. A task that did not finish
/// (a panic, a runtime shutting down) is reported as [`sqlx::Error::Io`].
///
/// `statement`, when there is one, is sent before the `BEGIN` and not with
/// it: a `KILL QUERY` between two statements of one packet makes the server
/// announce a second answer and never send it, and SQLx waits for it without
/// a limit. A connection where it fails is closed. When the `BEGIN` fails
/// instead, SQLx returns the connection to the pool: an isolation level that
/// `statement` set then applies to the connection's next transaction, whoever
/// opens it, and to no later one.
async fn begin(
    pool: &MySqlPool,
    statement: Option<&'static str>,
) -> Result<Transaction<'static, MySql>, sqlx::Error> {
    let mut connection = pool.acquire().await?;
    let begin = async move {
        if let Some(statement) = statement {
            let first = sqlx::raw_sql(SqlStr::from_static(statement));
            if let Err(error) = first.execute(&mut *connection).await {
                connection.close_on_drop();
                return Err(error);
            }
        }
        Transaction::begin(connection, None).await
    };
    let Ok(runtime) = tokio::runtime::Handle::try_current() else {
        return begin.await;
    };
    match runtime
        .spawn(begin.instrument(tracing::Span::current()))
        .await
    {
        Ok(result) => result,
        Err(error) => Err(sqlx::Error::Io(std::io::Error::other(error))),
    }
}

async fn count(connection: &mut MySqlConnection) -> Result<u64, ChallengeError> {
    let (entries,): (i64,) = sqlx::query_as(COUNT)
        .fetch_one(connection)
        .await
        .map_err(|_| unavailable("count challenges"))?;
    count_from(entries)
}

#[cfg(test)]
#[path = "mysql_tests.rs"]
mod tests;
