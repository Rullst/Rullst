//! Login challenges in the application's own SQL database.

use super::{ChallengeError, ChallengeId, ChallengeStore, LoginChallenge, ReturnPath};
use sqlx::{Database, Pool, Transaction};
use std::fmt;
#[cfg(any(feature = "postgres", feature = "mysql"))]
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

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
            limit: &super::EntryLimit,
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
#[derive(Clone)]
pub struct EntryLimit {
    max_entries: u32,
    replaces_oldest: bool,
    /// Whether the last save through this handle or a clone found the store
    /// near its limit, so that the next one takes its [`Turn`] alone at once.
    /// Only a hint: every save decides again from the count it reads.
    #[cfg(any(feature = "postgres", feature = "mysql"))]
    near: Arc<AtomicBool>,
}

/// Which other saves a save that may replace challenges runs beside, on the
/// servers that run transactions side by side.
///
/// Each save counts the entries once it has its turn, so an `Alone` save is
/// exact. `Shared` saves do not see each other's, so they insert only while
/// the limit leaves room for as many as can run at once.
#[cfg(any(feature = "postgres", feature = "mysql"))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Turn {
    /// The store refuses when it is full; its saves wait for nobody.
    Free,
    /// Beside other `Shared` saves.
    Shared,
    Alone,
}

impl EntryLimit {
    /// Whether a save of this `turn` may use the `entries` it counted, while
    /// at most `at_once` saves run side by side, itself included.
    #[cfg(any(feature = "postgres", feature = "mysql"))]
    fn admits(&self, turn: Turn, entries: u64, at_once: u64) -> bool {
        if turn == Turn::Free {
            return true;
        }
        let near = entries.saturating_add(at_once) > u64::from(self.max_entries);
        self.near.store(near, Ordering::Relaxed);
        turn == Turn::Alone || !near
    }

    /// Runs `save` with the turns it needs until it reports that it saved.
    #[cfg(any(feature = "postgres", feature = "mysql"))]
    async fn take_turns<F>(&self, save: impl Fn(Turn) -> F) -> Result<(), ChallengeError>
    where
        F: Future<Output = Result<bool, ChallengeError>>,
    {
        if !self.replaces_oldest {
            return save(Turn::Free).await.map(drop);
        }
        if !self.near.load(Ordering::Relaxed) && save(Turn::Shared).await? {
            return Ok(());
        }
        save(Turn::Alone).await.map(drop)
    }

    fn is_reached(&self, entries: u64) -> bool {
        entries >= u64::from(self.max_entries)
    }

    /// How many of `entries` live challenges, the first ones to expire, make
    /// room for one more; an error when the store refuses instead.
    fn surplus(&self, entries: u64) -> Result<Option<i64>, ChallengeError> {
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
/// entry limit, it first deletes expired rows. The limit is exact on SQLite and
/// with [`Self::replace_oldest_when_full`]; without that option, concurrent
/// saves on PostgreSQL and MySQL can pass it by at most their number. If no row has expired, the save is refused, or with
/// [`Self::replace_oldest_when_full`] replaces the oldest challenge.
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
                #[cfg(any(feature = "postgres", feature = "mysql"))]
                near: Arc::default(),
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
    /// The entry limit then holds on every backend, also while saves run at
    /// once, as long as every handle on the table sets this option. For that, saves
    /// that come close to the limit run one at a time on PostgreSQL and MySQL,
    /// as every save does on SQLite: on PostgreSQL within `max_connections`
    /// entries of it, on MySQL within 16. A save waits at most five seconds
    /// for the others on PostgreSQL, and `innodb_lock_wait_timeout` (50 seconds
    /// by default) on MySQL; it then fails with
    /// [`ChallengeError::StorageUnavailable`].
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
        DB::insert_challenge(&self.pool, &id.storage_key(), challenge, &self.limit).await?;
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
            limit: self.limit.clone(),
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
#[cfg(all(test, any(feature = "postgres", feature = "mysql")))]
#[path = "turn_tests.rs"]
mod turn_tests;
