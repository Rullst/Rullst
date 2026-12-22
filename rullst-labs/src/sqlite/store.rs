use super::{crypto::ContentKey, establish::Waits};
use crate::{
    Clock, ExecutionProfile, LabError as Error, Reference, SystemClock, authorization::checked_time,
};
use sqlx::{
    SqlitePool,
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
};
use std::path::{Path, PathBuf};

pub(super) const SCHEMA: &[(&str, &str)] = &[
    (
        "labs_meta",
        "CREATE TABLE labs_meta (id INTEGER PRIMARY KEY CHECK(id=1), version INTEGER NOT NULL CHECK(version=1), configuration TEXT NOT NULL, last_now INTEGER NOT NULL CHECK(last_now>0))",
    ),
    (
        "labs_exercises",
        "CREATE TABLE labs_exercises (tenant TEXT NOT NULL, course TEXT NOT NULL, id TEXT NOT NULL, revision TEXT NOT NULL, digest TEXT NOT NULL, enabled INTEGER NOT NULL CHECK(enabled IN (0,1)), content BLOB NOT NULL CHECK(length(content)<=262172), PRIMARY KEY(tenant,course,id,revision))",
    ),
    (
        "labs_jobs",
        "CREATE TABLE labs_jobs (tenant TEXT NOT NULL, course TEXT NOT NULL, id TEXT NOT NULL, learner TEXT NOT NULL, state TEXT NOT NULL, revision INTEGER NOT NULL CHECK(revision>0), expires_at INTEGER NOT NULL, lease_until INTEGER NOT NULL, body BLOB NOT NULL CHECK(length(body)<=32796), content BLOB CHECK(length(content)<=262172), PRIMARY KEY(tenant,course,id))",
    ),
    (
        "labs_ready",
        "CREATE INDEX labs_ready ON labs_jobs(state,expires_at,tenant,course,id)",
    ),
];

/// Jobs one learner may retain in one course by default.
const LEARNER_JOBS: u32 = 100;

/// Lifetime beyond the wall limit that a job needs to be claimed by default.
const DEFAULT_CLAIM_MARGIN_SECONDS: i64 = 5;

/// `max_jobs` is store-wide across tenants and counts terminal jobs until
/// `purge_terminal` (at least 24 hours later), so it bounds submissions per
/// rolling day. One learner may retain at most 100 jobs per course, or
/// `max_jobs` when lower, so a single learner cannot fill it. `max_exercises`
/// is also store-wide and counts every registered revision until
/// `remove_exercise`; stores shared by several tenants should also set
/// [`StoreConfig::tenant_exercises`], or use one store per tenant.
#[derive(Debug, Clone)]
pub struct StoreConfig {
    pub(super) namespace: Reference,
    pub(super) max_jobs: u32,
    pub(super) max_exercises: u32,
    pub(super) profile: ExecutionProfile,
    pub(super) learner_jobs: u32,
    pub(super) tenant_exercises: Option<u32>,
    pub(super) strict_lease_margin: bool,
}
impl StoreConfig {
    pub fn new(
        namespace: Reference,
        max_jobs: u32,
        max_exercises: u32,
        profile: ExecutionProfile,
    ) -> Result<Self, Error> {
        if !(1..=1000).contains(&max_jobs) || !(1..=1000).contains(&max_exercises) {
            return Err(Error::Configuration);
        }
        Ok(Self {
            namespace,
            max_jobs,
            max_exercises,
            profile,
            learner_jobs: LEARNER_JOBS.min(max_jobs),
            tenant_exercises: None,
            strict_lease_margin: false,
        })
    }
    /// Jobs one learner may retain in one course, from 1 to `max_jobs`
    /// (v13). The default is 100, or `max_jobs` when lower. Every opener
    /// must supply the same value.
    pub fn learner_jobs(mut self, maximum: u32) -> Result<Self, Error> {
        if maximum == 0 || maximum > self.max_jobs {
            return Err(Error::Configuration);
        }
        self.learner_jobs = maximum;
        Ok(self)
    }
    /// Exercise revisions, enabled or withdrawn, that one tenant may hold,
    /// from 1 to `max_exercises` (v13). Without it, one tenant's instructors
    /// can register the whole store-wide capacity. Every opener must supply
    /// the same value.
    pub fn tenant_exercises(mut self, maximum: u32) -> Result<Self, Error> {
        if maximum == 0 || maximum > self.max_exercises {
            return Err(Error::Configuration);
        }
        self.tenant_exercises = Some(maximum);
        Ok(self)
    }
    /// Claims a job only while it can hold the whole lease (13.1, opt-in).
    ///
    /// A lease ends 15 seconds after the wall limit, counted from the claim,
    /// but by default a job is claimed while more than its wall limit plus 5
    /// seconds of lifetime remain, and its lease is capped at the job's
    /// expiry: as little as 6 seconds after the wall limit
    /// ([`LeasedJob::report_margin`](super::LeasedJob::report_margin)). With
    /// this setting `claim_next`, and a retry after `reconcile_cleanup`,
    /// expire a job with no more than wall limit plus 15 seconds left, so every
    /// lease has the full 15 seconds, and `submit` refuses a lifetime that
    /// short (`InvalidInput` for `ttl_seconds`, `Expired` for the Submit
    /// permission). A job with 6 to 15 seconds of slack then ends `Expired`
    /// without running instead of running with a shorter margin. It is not
    /// persisted: give it to every process that submits or claims.
    #[must_use]
    pub fn strict_lease_margin(mut self) -> Self {
        self.strict_lease_margin = true;
        self
    }
    /// Lifetime beyond the wall limit that a job needs to be queued or claimed.
    pub(super) fn claim_margin(&self) -> i64 {
        if self.strict_lease_margin {
            super::leasing::LEASE_MARGIN_SECONDS
        } else {
            DEFAULT_CLAIM_MARGIN_SECONDS
        }
    }
    pub(super) fn binding(&self, key: &ContentKey) -> Result<String, Error> {
        let key = key.binding();
        let base = (
            crate::PROTOCOL_VERSION,
            &self.namespace,
            self.max_jobs,
            self.max_exercises,
            &self.profile,
            &key,
        );
        let (protocol, namespace, jobs, exercises, profile, key) = base;
        // Only an explicit quota extends the binding, so stores that were
        // initialized before these quotas existed keep opening unchanged. A
        // tenant quota always adds both values, so the lengths never collide.
        match self.tenant_exercises {
            Some(tenant) => serde_json::to_string(&(
                protocol,
                namespace,
                jobs,
                exercises,
                profile,
                key,
                self.learner_jobs,
                tenant,
            )),
            None if self.learner_jobs == LEARNER_JOBS.min(self.max_jobs) => {
                serde_json::to_string(&base)
            }
            None => serde_json::to_string(&(
                protocol,
                namespace,
                jobs,
                exercises,
                profile,
                key,
                self.learner_jobs,
            )),
        }
        .map_err(|_| Error::Configuration)
    }
}

/// Shared-local trusted SQLite. The encrypted job plane and its key must be
/// separate from identity/session databases and absent from untrusted workers.
#[derive(Clone)]
pub struct SqliteLabs<C = SystemClock> {
    pub(super) pool: SqlitePool,
    pub(super) config: StoreConfig,
    pub(super) key: ContentKey,
    pub(super) clock: C,
}
impl<C: Clock> SqliteLabs<C> {
    pub async fn initialize(
        path: impl AsRef<Path>,
        config: StoreConfig,
        key: ContentKey,
        clock: C,
    ) -> Result<Self, Error> {
        let path = resolved(path.as_ref())?;
        new_file(&path)?;
        // A failure before the schema commits leaves a file with nothing of
        // anyone else's in it: remove it so `initialize` can run again (13.1).
        let store = Self::connect(&path, config, key, clock, Waits::STORE)
            .await
            .map_err(|error| abandon(&path, error))?;
        let tx = match store.write_schema().await {
            Err(error) => {
                store.pool.close().await;
                return Err(abandon(&path, error));
            }
            Ok(tx) => tx,
        };
        tx.commit().await.map_err(|_| Error::Uncertain)?;
        store.validate().await?;
        super::transaction::Operation::bootstrap(&store)
            .await?
            .commit()
            .await?;
        Ok(store)
    }
    /// Creates the tables and writes the meta row; the caller commits.
    async fn write_schema(&self) -> Result<sqlx::Transaction<'_, sqlx::Sqlite>, Error> {
        let mut tx = super::establish::retry(|| self.pool.begin_with("BEGIN IMMEDIATE"))
            .await
            .map_err(startup)?;
        for (_, sql) in SCHEMA {
            sqlx::query(*sql).execute(&mut *tx).await.map_err(storage)?;
        }
        sqlx::query("INSERT INTO labs_meta VALUES (1,1,?,?)")
            .bind(self.config.binding(&self.key)?)
            .bind(checked_time(self.clock.now()?)?)
            .execute(&mut *tx)
            .await
            .map_err(storage)?;
        Ok(tx)
    }
    pub async fn open(
        path: impl AsRef<Path>,
        config: StoreConfig,
        key: ContentKey,
        clock: C,
    ) -> Result<Self, Error> {
        Self::open_with(path.as_ref(), config, key, clock, Waits::STORE).await
    }
    /// [`open`](Self::open) with the given waits, so that a test can hold a
    /// lock past them quickly.
    pub(super) async fn open_with(
        path: &Path,
        config: StoreConfig,
        key: ContentKey,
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
        let store = Self::connect(&path, config, key, clock, waits).await?;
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
        key: ContentKey,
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
            key,
            clock,
        })
    }
    /// Runs only in `initialize` and `open`, so it retries a step whose wait
    /// runs out (see `establish`).
    async fn validate(&self) -> Result<(), Error> {
        // Only the literal `sqlite_` prefix is reserved; an unescaped `_` would
        // also skip user objects such as a trigger named `sqliteXhook`.
        let rows: Vec<(String, String)> = super::establish::retry(|| {
            sqlx::query_as("SELECT substr(name,1,65),substr(sql,1,4097) FROM sqlite_schema WHERE name NOT LIKE 'sqlite\\_%' ESCAPE '\\' LIMIT 6").fetch_all(&self.pool)
        })
        .await
        .map_err(startup)?;
        if rows.len() != SCHEMA.len()
            || SCHEMA
                .iter()
                .any(|(name, sql)| !rows.iter().any(|(n, s)| name == n && sql == s))
        {
            return Err(Error::Configuration);
        }
        let config: Vec<(i64, i64, String, i64)> = super::establish::retry(|| {
            sqlx::query_as(
                "SELECT id,version,substr(configuration,1,4097),last_now FROM labs_meta LIMIT 2",
            )
            .fetch_all(&self.pool)
        })
        .await
        .map_err(startup)?;
        match config.as_slice() {
            [(1, 1, binding, last)] if binding == &self.config.binding(&self.key)? && *last > 0 => {
                Ok(())
            }
            _ => Err(Error::Configuration),
        }
    }
    pub fn profile(&self) -> &ExecutionProfile {
        &self.config.profile
    }
    pub async fn close(&self) {
        self.pool.close().await;
    }
}
pub(super) fn storage(error: sqlx::Error) -> Error {
    super::cause::record(&error);
    Error::Storage
}
/// The failure of a bootstrap step that [`retry`](super::establish::retry)
/// ran: `StorageTimeout` when its wait ran out at every attempt.
pub(super) fn startup(error: sqlx::Error) -> Error {
    super::cause::record(&error);
    if super::establish::outlived(&error) {
        Error::StorageTimeout
    } else {
        Error::Storage
    }
}
/// Makes the database file (mode 0600 on Unix), failing with
/// `Configuration` when it exists: `abandon` never removes another file.
fn new_file(path: &Path) -> Result<(), Error> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    match options.open(path).map(|file| file.sync_all()) {
        Err(_) => Err(Error::Configuration),
        Ok(Err(_)) => Err(abandon(path, Error::Storage)),
        Ok(Ok(())) => Ok(()),
    }
}

/// Removes the file `new_file` made and passes `error` on. A file that
/// cannot be removed stays, as before 13.1, and `initialize` refuses it.
fn abandon(path: &Path, error: Error) -> Error {
    std::fs::remove_file(path).ok();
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
    Ok(without_verbatim_prefix(parent.canonicalize().map_err(|_| Error::Storage)?).join(name))
}

/// On Windows `canonicalize` returns `\\?\C:\…` verbatim paths, and the `?`
/// breaks the SQLite open. Use the equivalent plain drive path instead.
fn without_verbatim_prefix(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(plain) = path.to_str().and_then(verbatim_drive_path) {
            return PathBuf::from(plain);
        }
    }
    path
}

/// The plain drive path of a verbatim `\\?\C:\…` path; other verbatim forms
/// (UNC shares, device paths) are kept as they are.
#[cfg(any(windows, test))]
fn verbatim_drive_path(text: &str) -> Option<&str> {
    text.strip_prefix(r"\\?\")
        .filter(|rest| rest.as_bytes().get(1) == Some(&b':'))
}

#[cfg(test)]
#[path = "initialize_tests.rs"]
mod initialize_tests;
#[cfg(test)]
#[path = "store_tests.rs"]
mod tests;
