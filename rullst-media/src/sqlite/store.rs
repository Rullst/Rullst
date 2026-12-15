use super::establish::Waits;
use crate::{Clock, MediaError as Error, ProviderBinding, ProviderMode, SystemClock};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use std::path::{Path, PathBuf};

pub(super) const SCHEMA: &[(&str, &str)] = &[
    (
        "media_meta",
        "CREATE TABLE media_meta (id INTEGER PRIMARY KEY CHECK(id=1), version INTEGER NOT NULL CHECK(version=1), configuration TEXT NOT NULL, last_now INTEGER NOT NULL CHECK(last_now>0))",
    ),
    (
        "media_assets",
        "CREATE TABLE media_assets (id TEXT NOT NULL, tenant TEXT NOT NULL, course TEXT NOT NULL, video TEXT UNIQUE, revision INTEGER NOT NULL CHECK(revision>0), body TEXT NOT NULL CHECK(length(body)<=32768), PRIMARY KEY(tenant,course,id))",
    ),
    (
        "media_scope",
        "CREATE INDEX media_scope ON media_assets(tenant,course,id)",
    ),
];

/// `max_assets` bounds every tenant and course in the store together and
/// counts deleted tombstones until purge. Stores shared by several tenants
/// should also set [`StoreConfig::tenant_assets`], or use one store per tenant.
#[derive(Debug, Clone)]
pub struct StoreConfig {
    pub(super) binding: ProviderBinding,
    pub(super) max_assets: u32,
    pub(super) testing: bool,
    pub(super) tenant_assets: Option<u32>,
}
impl StoreConfig {
    pub fn production(binding: ProviderBinding, max_assets: u32) -> Result<Self, Error> {
        if binding.mode != ProviderMode::RemoteUnvalidated {
            return Err(Error::Configuration);
        }
        Self::new(binding, max_assets, false)
    }
    /// Explicit offline/protocol acceptance only; never promotes fixtures to live.
    pub fn testing(binding: ProviderBinding, max_assets: u32) -> Result<Self, Error> {
        Self::new(binding, max_assets, true)
    }
    fn new(binding: ProviderBinding, max_assets: u32, testing: bool) -> Result<Self, Error> {
        if max_assets == 0 || max_assets > 10_000 {
            return Err(Error::Configuration);
        }
        Ok(Self {
            binding,
            max_assets,
            testing,
            tenant_assets: None,
        })
    }
    /// Assets, including tombstones, that one tenant may hold, from 1 to
    /// `max_assets` (v13). Without it, one tenant's managers can use the whole
    /// store-wide capacity. Every opener must supply the same value.
    pub fn tenant_assets(mut self, maximum: u32) -> Result<Self, Error> {
        if maximum == 0 || maximum > self.max_assets {
            return Err(Error::Configuration);
        }
        self.tenant_assets = Some(maximum);
        Ok(self)
    }
    pub(super) fn key(&self) -> Result<String, Error> {
        // A tenant quota extends the key only when set, so stores that were
        // initialized before it existed keep opening unchanged.
        match self.tenant_assets {
            None => serde_json::to_string(&(&self.binding, self.max_assets, self.testing)),
            Some(tenant) => {
                serde_json::to_string(&(&self.binding, self.max_assets, self.testing, tenant))
            }
        }
        .map_err(|_| Error::Configuration)
    }
}

/// Authoritative shared-local SQLite. The host owns a trusted private directory,
/// encryption/backup/restore and exclusive schema administration. No network FS.
#[derive(Clone)]
pub struct SqliteMedia<C = SystemClock> {
    pub(super) pool: SqlitePool,
    pub(super) config: StoreConfig,
    pub(super) clock: C,
}
impl<C: Clock> SqliteMedia<C> {
    pub async fn initialize(
        path: impl AsRef<Path>,
        config: StoreConfig,
        clock: C,
    ) -> Result<Self, Error> {
        let path = resolved(path.as_ref())?;
        create_new(&path)?;
        // Until the schema commits, the file holds nothing but what this call
        // wrote, so a failure removes it and `initialize` can run again (13.1).
        let store = match Self::connect(&path, config, clock, Waits::STORE).await {
            Ok(store) => store,
            Err(error) => return Err(discard_new(&path, error)),
        };
        let tx = match store.schema().await {
            Ok(tx) => tx,
            Err(error) => {
                store.pool.close().await;
                return Err(discard_new(&path, error));
            }
        };
        tx.commit().await.map_err(|_| Error::Uncertain)?;
        store.validate().await?;
        Ok(store)
    }
    /// The schema and the meta row, in a transaction left for the caller to commit.
    async fn schema(&self) -> Result<sqlx::Transaction<'_, sqlx::Sqlite>, Error> {
        let mut tx = super::establish::retry(|| self.pool.begin_with("BEGIN IMMEDIATE"))
            .await
            .map_err(startup)?;
        for (_, sql) in SCHEMA {
            sqlx::query(*sql).execute(&mut *tx).await.map_err(storage)?;
        }
        let now = crate::contracts::checked_time(self.clock.now()?)?;
        sqlx::query("INSERT INTO media_meta VALUES (1,1,?,?)")
            .bind(self.config.key()?)
            .bind(now)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        Ok(tx)
    }
    pub async fn open(
        path: impl AsRef<Path>,
        config: StoreConfig,
        clock: C,
    ) -> Result<Self, Error> {
        Self::open_with(path.as_ref(), config, clock, Waits::STORE).await
    }
    /// [`open`](Self::open) with the given waits, so that a test can hold a
    /// lock past them quickly.
    pub(super) async fn open_with(
        path: &Path,
        config: StoreConfig,
        clock: C,
        waits: Waits,
    ) -> Result<Self, Error> {
        let path = resolved(path)?;
        if !std::fs::symlink_metadata(&path)
            .map_err(|_| Error::Storage)?
            .file_type()
            .is_file()
        {
            return Err(Error::Configuration);
        }
        let store = Self::connect(&path, config, clock, waits).await?;
        store.validate().await?;
        super::transaction::Operation::bootstrap(&store)
            .await?
            .commit()
            .await?;
        Ok(store)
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
            .busy_timeout(waits.lock);
        let pool = super::establish::retry(|| {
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
    /// Runs only in `initialize` and `open`, so it retries a step whose wait
    /// runs out (see `establish`).
    async fn validate(&self) -> Result<(), Error> {
        // Only the literal `sqlite_` prefix is reserved; an unescaped `_` would
        // also skip user objects such as a trigger named `sqliteXhook`.
        let rows: Vec<(String,String)> = super::establish::retry(|| sqlx::query_as("SELECT substr(name,1,65),substr(sql,1,2049) FROM sqlite_schema WHERE name NOT LIKE 'sqlite\\_%' ESCAPE '\\' LIMIT 5")
            .fetch_all(&self.pool)).await.map_err(startup)?;
        if rows.len() != SCHEMA.len()
            || SCHEMA
                .iter()
                .any(|(name, sql)| !rows.iter().any(|(n, s)| name == n && sql == s))
        {
            return Err(Error::Configuration);
        }
        Ok(())
    }
    pub async fn close(&self) {
        self.pool.close().await;
    }
}
/// The failure of a bootstrap step that [`retry`](super::establish::retry)
/// ran: `StorageTimeout` when its wait ran out at every attempt.
pub(super) fn startup(error: sqlx::Error) -> Error {
    if super::establish::outlived(&error) {
        Error::StorageTimeout
    } else {
        storage(error)
    }
}
/// A lock or connection wait past its timeout is contention, not damage: the
/// statement committed nothing, so it maps to `Busy` for a bounded retry.
pub(super) fn storage(error: sqlx::Error) -> Error {
    let contended = match &error {
        sqlx::Error::PoolTimedOut => true,
        // SQLITE_BUSY (5) and SQLITE_LOCKED (6), with any extended code.
        sqlx::Error::Database(error) => error
            .code()
            .and_then(|code| code.parse::<i32>().ok())
            .is_some_and(|code| matches!(code & 0xff, 5 | 6)),
        _ => false,
    };
    if contended {
        Error::Busy
    } else {
        Error::Storage
    }
}
/// Creates the store file, owner-only on Unix. An existing file is
/// `Configuration`, so `discard_new` only ever removes a file made here.
fn create_new(path: &Path) -> Result<(), Error> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path).map_err(|_| Error::Configuration)?;
    let synced = file.sync_all();
    drop(file);
    synced.map_err(|_| discard_new(path, Error::Storage))
}
/// Removes the file `create_new` made and returns `error`. Best effort: a
/// file that cannot be removed stays, as it did before 13.1.
fn discard_new(path: &Path, error: Error) -> Error {
    let _ = std::fs::remove_file(path);
    error
}
fn resolved(path: &Path) -> Result<PathBuf, Error> {
    let name = path
        .file_name()
        .filter(|n| *n != ":memory:")
        .ok_or(Error::Configuration)?;
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    Ok(parent
        .canonicalize()
        .map_err(|_| Error::Storage)?
        .join(name))
}
#[cfg(test)]
#[path = "initialize_tests.rs"]
mod initialize_tests;
