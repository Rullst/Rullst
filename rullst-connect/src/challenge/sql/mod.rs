//! Login challenges in the application's own SQL database.

use super::{ChallengeError, ChallengeId, ChallengeStore, LoginChallenge, ReturnPath};
use sqlx::{Database, Pool, Transaction};
use std::fmt;

#[cfg(feature = "mysql")]
mod mysql;
#[cfg(feature = "postgres")]
mod postgres;
#[cfg(feature = "sqlite")]
mod sqlite;

/// Largest entry limit a [`SqlChallengeStore`] accepts.
const MAX_SQL_ENTRIES: u32 = 1_000_000;

/// A [`SqlChallengeStore`] over a `SqlitePool`.
#[cfg(feature = "sqlite")]
pub type SqliteChallengeStore = SqlChallengeStore<sqlx::Sqlite>;
/// A [`SqlChallengeStore`] over a `PgPool`.
#[cfg(feature = "postgres")]
pub type PostgresChallengeStore = SqlChallengeStore<sqlx::Postgres>;
/// A [`SqlChallengeStore`] over a `MySqlPool`.
#[cfg(feature = "mysql")]
pub type MySqlChallengeStore = SqlChallengeStore<sqlx::MySql>;

mod sealed {
    use super::{ChallengeError, LoginChallenge};
    use sqlx::{Database, Pool};
    use std::future::Future;

    /// The per-database SQL behind [`super::SqlChallengeStore`].
    pub trait Sealed: Database {
        fn prepare_challenges(
            pool: &Pool<Self>,
        ) -> impl Future<Output = Result<(), ChallengeError>> + Send;

        fn insert_challenge(
            pool: &Pool<Self>,
            key: &str,
            challenge: &LoginChallenge,
            limit: super::EntryLimit,
        ) -> impl Future<Output = Result<(), ChallengeError>> + Send;

        fn remove_challenge(
            pool: &Pool<Self>,
            key: &str,
        ) -> impl Future<Output = Result<Option<LoginChallenge>, ChallengeError>> + Send;

        fn purge_challenges(
            pool: &Pool<Self>,
            now: u64,
            limit: u32,
        ) -> impl Future<Output = Result<u64, ChallengeError>> + Send;

        fn count_challenges(
            pool: &Pool<Self>,
        ) -> impl Future<Output = Result<u64, ChallengeError>> + Send;
    }
}

/// How many challenges a store holds, and what a save into a full one does.
#[derive(Clone, Copy)]
pub struct EntryLimit {
    max_entries: u32,
    replaces_oldest: bool,
}

impl EntryLimit {
    fn is_reached(self, entries: u64) -> bool {
        entries >= u64::from(self.max_entries)
    }

    /// How many of `entries` live challenges, the first ones to expire, make
    /// room for one more; an error when the store refuses instead.
    fn surplus(self, entries: u64) -> Result<Option<i64>, ChallengeError> {
        if !self.is_reached(entries) {
            return Ok(None);
        }
        if !self.replaces_oldest {
            return Err(ChallengeError::CapacityExceeded);
        }
        let surplus = entries - u64::from(self.max_entries) + 1;
        Ok(Some(i64::try_from(surplus).unwrap_or(i64::MAX)))
    }
}

/// An SQLx database this crate stores challenges in: SQLite (`sqlite`
/// feature), PostgreSQL (`postgres`) or MySQL/MariaDB (`mysql`).
///
/// Sealed: the per-database SQL behind [`SqlChallengeStore`] is crate-private.
pub trait ChallengeDatabase: Database + sealed::Sealed {}

/// Challenges in the table `rullst_connect_login_challenges` of the
/// application's database, reached through the application's own pool (for
/// a Rullst application, `Orm::pool()`).
///
/// [`Self::open`] creates the table and its expiry index when they are
/// missing, the way the SQLite token store prepares its schema. Rows are
/// keyed by [`ChallengeId::storage_key`]; the state, nonce and verifier are
/// stored as issued and deleted when the callback consumes them.
/// Consumption is one atomic statement or transaction on every backend:
/// `DELETE … RETURNING` on SQLite and PostgreSQL, `SELECT … FOR UPDATE` then
/// `DELETE` in one transaction on MySQL. When a save finds the store at its
/// entry limit, it first deletes expired rows. If none has expired, the save
/// is refused, or with [`Self::replace_oldest_when_full`] replaces the oldest
/// challenge.
///
/// On SQLite the limit is exact. On PostgreSQL and MySQL, saves that run at
/// the same time can pass it by at most one less than the number of database
/// connections they use, counted over every process that shares the table.
/// With a limit below the square of that number, PostgreSQL can hold more
/// while they run, and is back within that bound when they have committed. A
/// store that replaces the oldest returns to the limit with the next save that
/// runs on its own; one that refuses does so as challenges are consumed or expire. Saves that find
/// a replacing store above its limit at the same time each delete the surplus
/// they counted, so they can leave it below the limit.
///
/// MySQL and MariaDB can refuse one of several concurrent transactions; a
/// save or a consumption is then repeated at most nine times, and after that
/// fails with [`ChallengeError::StorageUnavailable`]. This is rare except with
/// `binlog_format=STATEMENT`, where the server does not allow the isolation
/// level that avoids most of these conflicts: in a test with 400 saves at once
/// into a full store of 20 over 16 connections, between 23 and 112 of 4,000
/// failed on MySQL 8.4 and 2,022 on MariaDB 11.8, against none with the
/// default settings.
pub struct SqlChallengeStore<DB: ChallengeDatabase> {
    pool: Pool<DB>,
    limit: EntryLimit,
}

impl<DB: ChallengeDatabase> SqlChallengeStore<DB> {
    /// Prepares the table on `pool` and returns a store holding at most
    /// `max_entries` (1 to 1,000,000) live challenges.
    ///
    /// A MySQL or MariaDB pool needs an `after_release` hook that runs
    /// `sqlx::Connection::flush` under a time limit and returns its error, as a
    /// pool of `Orm::init*` has. Without it, a call cancelled at the wrong moment
    /// can leave its connection waiting for ever, and the pool runs out.
    pub async fn open(pool: Pool<DB>, max_entries: u32) -> Result<Self, ChallengeError> {
        if !(1..=MAX_SQL_ENTRIES).contains(&max_entries) {
            return Err(ChallengeError::Invalid("entry limit"));
        }
        DB::prepare_challenges(&pool).await?;
        Ok(Self {
            pool,
            limit: EntryLimit {
                max_entries,
                replaces_oldest: false,
            },
        })
    }

    /// Makes a full store replace the challenge that expires first instead of
    /// refusing a new one with [`ChallengeError::CapacityExceeded`] (13.1.0).
    ///
    /// The trade-off: a refusing store ends every new sign-in while it is
    /// full, and a replacing one ends the oldest sign-in still in progress,
    /// whose callback then fails with [`ChallengeError::NotFound`]. A client
    /// that can start sign-ins without a limit can do either, so keep a budget
    /// on the start route. Replacing helps when several processes with a
    /// budget each share one table: choose a limit that such a budget cannot
    /// reach within the time a person needs to sign in.
    ///
    /// It applies to saves through this handle and its clones, so every
    /// process that shares the table should set it, with the same
    /// `max_entries`: a save brings the table down to the limit of its own
    /// handle, and through a handle with a smaller one that deletes live
    /// challenges of the others.
    pub fn replace_oldest_when_full(mut self) -> Self {
        self.limit.replaces_oldest = true;
        self
    }

    /// The number of stored challenges, expired ones included.
    pub async fn count(&self) -> Result<u64, ChallengeError> {
        DB::count_challenges(&self.pool).await
    }
}

impl<DB: ChallengeDatabase> ChallengeStore for SqlChallengeStore<DB> {
    async fn save(&self, challenge: &LoginChallenge) -> Result<ChallengeId, ChallengeError> {
        let id = ChallengeId::generate();
        DB::insert_challenge(&self.pool, &id.storage_key(), challenge, self.limit).await?;
        Ok(id)
    }

    async fn remove(&self, id: &ChallengeId) -> Result<Option<LoginChallenge>, ChallengeError> {
        DB::remove_challenge(&self.pool, &id.storage_key()).await
    }

    async fn purge_expired(&self, now: u64, limit: u32) -> Result<u64, ChallengeError> {
        DB::purge_challenges(&self.pool, now, limit).await
    }
}

impl<DB: ChallengeDatabase> Clone for SqlChallengeStore<DB> {
    fn clone(&self) -> Self {
        Self {
            pool: self.pool.clone(),
            limit: self.limit,
        }
    }
}

impl<DB: ChallengeDatabase> fmt::Debug for SqlChallengeStore<DB> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SqlChallengeStore")
            .field("database", &"[REDACTED]")
            .field("max_entries", &self.limit.max_entries)
            .field("replaces_oldest", &self.limit.replaces_oldest)
            .finish()
    }
}

/// One stored row: provider, state, nonce, verifier, return path, created
/// and expiry seconds.
type ChallengeRow = (
    String,
    String,
    Option<String>,
    String,
    Option<String>,
    i64,
    i64,
);

fn corrupt<E>(_: E) -> ChallengeError {
    ChallengeError::CorruptStorage("stored challenge")
}

fn decode(row: ChallengeRow) -> Result<LoginChallenge, ChallengeError> {
    let (provider, state, nonce, verifier, return_to, created_at, expires_at) = row;
    let created_at = u64::try_from(created_at).map_err(corrupt)?;
    let expires_at = u64::try_from(expires_at).map_err(corrupt)?;
    let return_to = return_to
        .map(ReturnPath::parse)
        .transpose()
        .map_err(corrupt)?;
    LoginChallenge::new(
        provider, state, nonce, verifier, return_to, created_at, expires_at,
    )
    .map_err(corrupt)
}

/// A Unix second as the signed column value; [`LoginChallenge`] keeps its
/// own times in range, and a later `now` purges everything.
fn seconds(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

fn count_from(value: i64) -> Result<u64, ChallengeError> {
    u64::try_from(value).map_err(|_| ChallengeError::CorruptStorage("entry count"))
}

async fn finish<DB: Database, T, E: From<ChallengeError>>(
    transaction: Transaction<'static, DB>,
    result: Result<T, E>,
    operation: &'static str,
) -> Result<T, E> {
    match result {
        Ok(value) => {
            transaction
                .commit()
                .await
                .map_err(|_| unavailable(operation))?;
            Ok(value)
        }
        Err(error) => {
            transaction
                .rollback()
                .await
                .map_err(|_| unavailable(operation))?;
            Err(error)
        }
    }
}

const fn unavailable(operation: &'static str) -> ChallengeError {
    ChallengeError::StorageUnavailable(operation)
}

#[cfg(all(test, feature = "sqlite"))]
#[path = "sqlite_commit_tests.rs"]
mod sqlite_commit_tests;
#[cfg(all(test, feature = "sqlite"))]
#[path = "tests.rs"]
mod tests;
