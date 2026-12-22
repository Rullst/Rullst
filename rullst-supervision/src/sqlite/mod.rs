//! Bounded shared-local SQLite. No replication or network-filesystem support.
//! Restore requires independently re-established authority and deployment epoch.

#[cfg(feature = "analysis")]
mod analysis;
mod authority;
mod establish;
mod events;
mod maintenance;
mod observations;
mod parental;
mod schema;
mod sessions;
mod transaction;
mod upgrade;

use crate::{Clock, StoreConfig, SupervisionError as Error, SystemClock};
use establish::Waits;
pub use maintenance::PurgeReceipt;
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use std::path::{Path, PathBuf};
use transaction::Operation;

/// One private initialized file and exact immutable configuration. Clones share
/// a pool; separate opens coordinate through SQLite. The host owns identity,
/// trusted directories, encryption, keys, retention and reliable local storage.
#[derive(Clone)]
pub struct SqliteSupervision<C = SystemClock> {
    pool: SqlitePool,
    config: StoreConfig,
    clock: C,
}

impl<C: Clock> SqliteSupervision<C> {
    /// Exclusive bootstrap; refuses existing files. Failed/cancelled bootstrap
    /// may leave partial state requiring operator inspection, never silent repair.
    pub async fn initialize(
        path: impl AsRef<Path>,
        config: StoreConfig,
        clock: C,
    ) -> Result<Self, Error> {
        let path = resolved_path(path.as_ref())?;
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let file = options.open(&path).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AlreadyExists {
                Error::Configuration
            } else {
                Error::Storage
            }
        })?;
        file.sync_all().map_err(|_| Error::Storage)?;
        drop(file);
        let store = Self::connect(&path, config, clock, Waits::STORE).await?;
        let prepared = async {
            let mut tx = establish::retry(|| store.pool.begin_with("BEGIN IMMEDIATE")).await.map_err(startup)?;
            for (_, statement) in schema::SCHEMA { sqlx::query(*statement).execute(&mut *tx).await.map_err(storage)?; }
            let now = crate::clock::checked_time(store.clock.now()?)?;
            sqlx::query("INSERT INTO rullst_supervision_meta (id,version,config,last_now,revision) VALUES (1,2,?,?,0)")
                .bind(store.config_key()).bind(now).execute(&mut *tx).await.map_err(storage)?;
            tx.commit().await.map_err(|_| Error::UncertainCommit)?;
            store.validate_schema().await
        }.await;
        if let Err(error) = prepared {
            store.pool.close().await;
            return Err(error);
        }
        Ok(store)
    }

    /// Opens existing, complete state only; never creates or repairs state.
    pub async fn open(
        path: impl AsRef<Path>,
        config: StoreConfig,
        clock: C,
    ) -> Result<Self, Error> {
        Self::open_with(path.as_ref(), config, clock, Waits::STORE).await
    }

    /// [`open`](Self::open) with the given waits, so that a test can hold a
    /// lock past them quickly.
    async fn open_with(
        path: &Path,
        config: StoreConfig,
        clock: C,
        waits: Waits,
    ) -> Result<Self, Error> {
        let path = resolved_path(path)?;
        if !std::fs::symlink_metadata(&path)
            .map_err(|_| Error::Storage)?
            .file_type()
            .is_file()
        {
            return Err(Error::Configuration);
        }
        let store = Self::connect(&path, config, clock, waits).await?;
        let checked = async {
            store.validate_schema().await?;
            Operation::bootstrap(&store).await?.finish().await
        }
        .await;
        if let Err(error) = checked {
            store.pool.close().await;
            return Err(error);
        }
        Ok(store)
    }

    /// Closes this pool and its clones. Independent openers remain usable.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    async fn connect(
        path: &Path,
        config: StoreConfig,
        clock: C,
        waits: Waits,
    ) -> Result<Self, Error> {
        let options = SqliteConnectOptions::new()
            .filename(path)
            .create_if_missing(false)
            .journal_mode(SqliteJournalMode::Wal)
            .synchronous(SqliteSynchronous::Full)
            .foreign_keys(true)
            .pragma("journal_size_limit", JOURNAL_SIZE_LIMIT)
            .busy_timeout(waits.lock);
        let pool = establish::retry(|| {
            SqlitePoolOptions::new()
                .max_connections(4)
                .acquire_timeout(waits.pool)
                .test_before_acquire(false)
                .connect_with(options.clone())
        })
        .await
        .map_err(startup)?;
        Ok(Self {
            pool,
            config,
            clock,
        })
    }

    fn config_key(&self) -> String {
        let c = &self.config;
        let mut key = format!(
            "v2|{}|{}|{}|{}|{}|{}|{}|{}|{}",
            c.epoch.as_str(),
            c.limits.grants,
            c.limits.sessions,
            c.limits.events,
            c.limits.managed,
            c.limits.events_per_session,
            c.limits.event_interval,
            c.event_retention,
            c.session_lifetime
        );
        // Only an explicit per-learner quota extends the key, so stores that
        // were initialized before these quotas existed keep opening unchanged.
        if !c.limits.default_subject_sessions() {
            key.push_str(&format!("|subject-sessions={}", c.limits.subject_sessions));
        }
        if !c.limits.default_subject_events() {
            key.push_str(&format!("|subject-events={}", c.limits.subject_events));
        }
        key
    }

    /// Runs only in `initialize` and `open`, so it retries a step whose wait
    /// runs out (see `establish`).
    async fn validate_schema(&self) -> Result<(), Error> {
        let mut tx = establish::retry(|| self.pool.begin_with("BEGIN IMMEDIATE"))
            .await
            .map_err(startup)?;
        // Only the literal `sqlite_` prefix is reserved; an unescaped `_` would
        // also skip user objects such as a trigger named `sqliteXhook`.
        let records: Vec<(String, String)> =
            sqlx::query_as("SELECT substr(name,1,129),substr(sql,1,2049) FROM sqlite_schema WHERE name NOT LIKE 'sqlite\\_%' ESCAPE '\\' LIMIT 10")
                .fetch_all(&mut *tx)
                .await
                .map_err(storage)?;
        // A store created before 13.0.0-alpha.5 keeps its narrower events
        // table until `upgrade_event_schema` rebuilds it.
        let accepted = |name: &str, sql: &str, definition: &str| {
            sql == definition
                || (name == schema::EVENTS_TABLE && definition == schema::LEGACY_EVENTS)
        };
        if records.len() != schema::SCHEMA.len()
            || schema::SCHEMA.iter().any(|(name, sql)| {
                !records
                    .iter()
                    .any(|(found, definition)| name == found && accepted(name, sql, definition))
            })
        {
            return Err(Error::Configuration);
        }
        if sqlx::query("PRAGMA foreign_key_check")
            .fetch_optional(&mut *tx)
            .await
            .map_err(storage)?
            .is_some()
        {
            return Err(Error::Configuration);
        }
        tx.commit().await.map_err(|_| Error::UncertainCommit)
    }

    async fn begin(&self) -> Result<Operation<'_, C>, Error> {
        Operation::begin(self).await
    }

    /// [`Operation::read`]: an operation that writes nothing but the clock's
    /// high-water mark. Its caller reads again, at most [`READ_ATTEMPTS`]
    /// times, while [`Operation::finish_read`] reports the snapshot stale,
    /// then returns [`Error::Conflict`], as a write that keeps racing a
    /// change would.
    async fn read(&self) -> Result<Operation<'_, C>, Error> {
        Operation::read(self).await
    }
}

/// The bytes SQLite leaves in the write-ahead log after a checkpoint resets
/// it (`PRAGMA journal_size_limit`). Without a limit the file keeps the
/// largest size it ever reached: with readers overlapping without pause, a
/// checkpoint seldom resets the log, and the file grows while they last.
const JOURNAL_SIZE_LIMIT: &str = "4194304";

/// How many snapshots one read may take. A read needs another only when a
/// write committed while it moved the clock's high-water mark to a new
/// second; the next snapshot then holds that second and normally ends
/// without the lock.
const READ_ATTEMPTS: usize = 3;

fn storage(_: sqlx::Error) -> Error {
    Error::Storage
}

/// The failure of a bootstrap step that [`establish::retry`] ran:
/// `StorageTimeout` when its wait ran out at every attempt.
fn startup(error: sqlx::Error) -> Error {
    if establish::outlived(&error) {
        Error::StorageTimeout
    } else {
        Error::Storage
    }
}

fn resolved_path(path: &Path) -> Result<PathBuf, Error> {
    let filename = path
        .file_name()
        .filter(|name| *name != ":memory:")
        .ok_or(Error::Configuration)?;
    let parent = path
        .parent()
        .filter(|value| !value.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let resolved = parent
        .canonicalize()
        .map_err(|_| Error::Storage)?
        .join(filename);
    match std::fs::symlink_metadata(&resolved) {
        Ok(metadata) if !metadata.file_type().is_file() => return Err(Error::Configuration),
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(Error::Storage),
        _ => {}
    }
    Ok(resolved)
}
