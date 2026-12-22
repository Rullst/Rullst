//! Durable SQLite broker with transactional at-least-once delivery state.

mod admin;
#[cfg(test)]
mod broker_tests;
mod codec;
mod consume;
#[cfg(test)]
mod establish_tests;
mod publish;
mod schema;
mod storage;
mod transaction;
#[cfg(feature = "webhooks")]
mod webhooks;

use crate::{
    AckToken, BrokerConfig, Clock, DeadLetter, DeadLetterQuery, Delivery, FailureCode,
    MessageAdmin, MessageBroker, MessagingError, PublishReceipt, PublishRequest, PurgeReceipt,
    PurgeRequest, ReceiveRequest, Result, RetireGroupReceipt, RetireGroupRequest, RetryDisposition,
    SubscriptionReceipt, SubscriptionRequest, SystemClock,
};
use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions};
use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use crate::MessagingKeyring;
use storage::StorageProfile;

/// Durable local broker backed by a fixed, versioned SQLite schema.
///
/// Every mutation uses `BEGIN IMMEDIATE`, so multiple processes sharing the
/// same file serialize claims, acknowledgements and idempotent publication.
/// Constructors reject in-memory databases in any spelling and URLs that select
/// a SQLite `vfs` or `immutable` mode.
/// Delivery remains at least once and destination-side effects must still be
/// idempotent.
#[derive(Clone)]
pub struct SqliteBroker<C = SystemClock> {
    pub(super) config: BrokerConfig,
    pub(super) clock: C,
    pub(super) pool: SqlitePool,
    storage: StorageProfile,
}

impl SqliteBroker<SystemClock> {
    /// Opens or creates a durable broker using the system clock.
    pub async fn connect(database_url: impl Into<String>, config: BrokerConfig) -> Result<Self> {
        Self::connect_with_clock(database_url, config, SystemClock).await
    }

    /// Opens encrypted local storage using the system clock and supplied keyring.
    pub async fn connect_encrypted(
        database_url: impl Into<String>,
        config: BrokerConfig,
        keyring: MessagingKeyring,
    ) -> Result<Self> {
        Self::connect_encrypted_with_clock(database_url, config, keyring, SystemClock).await
    }
}

impl<C: Clock> SqliteBroker<C> {
    /// Opens or creates a durable broker with an injectable trusted clock.
    pub async fn connect_with_clock(
        database_url: impl Into<String>,
        config: BrokerConfig,
        clock: C,
    ) -> Result<Self> {
        Self::connect_with_profile(database_url, config, clock, StorageProfile::plaintext()).await
    }

    /// Opens encrypted local storage with an injectable trusted clock.
    pub async fn connect_encrypted_with_clock(
        database_url: impl Into<String>,
        config: BrokerConfig,
        keyring: MessagingKeyring,
        clock: C,
    ) -> Result<Self> {
        Self::connect_with_profile(
            database_url,
            config,
            clock,
            StorageProfile::encrypted(keyring),
        )
        .await
    }

    async fn connect_with_profile(
        database_url: impl Into<String>,
        config: BrokerConfig,
        clock: C,
        storage: StorageProfile,
    ) -> Result<Self> {
        storage.check_retained_limit(&config)?;
        Self::connect_waiting(database_url.into(), config, clock, storage, Waits::BROKER).await
    }

    /// Opens the broker with `waits`: each attempt ends at its deadline and
    /// is tried again, three attempts in total (see `crate::establish`).
    async fn connect_waiting(
        database_url: String,
        config: BrokerConfig,
        clock: C,
        storage: StorageProfile,
        waits: Waits,
    ) -> Result<Self> {
        let options = file_options(&database_url, waits.lock)?;
        crate::establish::retry(
            || async {
                let attempt = Self::establish(
                    options.clone(),
                    config.clone(),
                    clock.clone(),
                    storage.clone(),
                );
                tokio::time::timeout(waits.attempt, attempt)
                    .await
                    .unwrap_or(Err(MessagingError::StorageTimeout {
                        operation: "connect",
                    }))
            },
            |error| matches!(error, MessagingError::StorageTimeout { .. }),
        )
        .await
    }

    /// One attempt at opening: a new pool, which no other task uses yet, and
    /// the idempotent schema preparation.
    async fn establish(
        options: SqliteConnectOptions,
        config: BrokerConfig,
        clock: C,
        storage: StorageProfile,
    ) -> Result<Self> {
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .test_before_acquire(false)
            .connect_with(options)
            .await
            .map_err(|_| transaction::storage_error("connect"))?;
        schema::prepare(&pool, &config, &storage).await?;
        Ok(Self {
            config,
            clock,
            pool,
            storage,
        })
    }

    /// Returns the persisted broker configuration.
    pub fn config(&self) -> &BrokerConfig {
        &self.config
    }

    /// Closes the shared SQLite pool and waits for every connection to stop.
    ///
    /// This is useful before replacing, moving, or removing the database file,
    /// especially on platforms that deny those operations while a connection
    /// still owns a file handle.
    pub async fn close(&self) {
        self.pool.close().await;
    }
}

/// How long opening a broker waits: for each attempt, and in SQLite's busy
/// handler for another connection's lock.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Waits {
    pub(crate) attempt: Duration,
    pub(crate) lock: Duration,
}

impl Waits {
    /// Ten seconds per attempt, shorter than SQLite's 30-second wait for a
    /// lock (and the pool's for a connection), which every operation keeps.
    pub(crate) const BROKER: Self = Self {
        attempt: Duration::from_secs(10),
        lock: Duration::from_secs(30),
    };
}

/// Checks a broker's database URL and returns the options of its file.
fn file_options(database_url: &str, lock: Duration) -> Result<SqliteConnectOptions> {
    if !database_url.starts_with("sqlite:") {
        return Err(invalid_database_url(
            "must use the sqlite: URL scheme and identify a file",
        ));
    }
    let options = SqliteConnectOptions::from_str(database_url)
        .map_err(|_| invalid_database_url("must be a supported SQLite file URL"))?
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        .busy_timeout(lock);
    if is_volatile_database_url(database_url, options.get_filename()) {
        return Err(invalid_database_url("must identify a file-backed database"));
    }
    if overrides_file_semantics(database_url) {
        return Err(invalid_database_url(
            "must not select a SQLite VFS or immutable mode",
        ));
    }
    reject_existing_unsafe_target(options.get_filename())?;
    Ok(options)
}

fn reject_existing_unsafe_target(path: &Path) -> Result<()> {
    #[cfg(windows)]
    let portable_path = path.as_os_str().to_string_lossy();
    #[cfg(windows)]
    let path = windows_file_url_target(&portable_path)
        .map(Path::new)
        .unwrap_or(path);

    match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => Err(
            invalid_database_url("existing target must be a regular file"),
        ),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(_) => Err(transaction::storage_error("inspect database target")),
    }
}

#[cfg(any(windows, test))]
fn windows_file_url_target(path: &str) -> Option<&str> {
    let bytes = path.as_bytes();
    (bytes.len() >= 3
        && matches!(bytes[0], b'/' | b'\\')
        && bytes[1].is_ascii_alphabetic()
        && bytes[2] == b':')
        .then(|| &path[1..])
}

/// Splits a URL the way sqlx does: the scheme prefix is removed and the database part
/// ends at the first `?`, whatever query string follows it.
fn database_and_query(database_url: &str) -> (&str, &str) {
    let without_scheme = database_url
        .trim_start_matches("sqlite://")
        .trim_start_matches("sqlite:");
    without_scheme
        .split_once('?')
        .unwrap_or((without_scheme, ""))
}

fn is_volatile_database_url(database_url: &str, filename: &Path) -> bool {
    let (database, query) = database_and_query(database_url);
    let memory_mode = url::form_urlencoded::parse(query.as_bytes()).any(|(key, value)| {
        key.eq_ignore_ascii_case("mode") && value.eq_ignore_ascii_case("memory")
    });
    let filename = filename.as_os_str().to_string_lossy();
    // SQLite interprets a `file:` filename as a URI with its own parameters.
    let uri_target = filename
        .get(..5)
        .filter(|scheme| scheme.eq_ignore_ascii_case("file:"))
        .and_then(|_| filename.get(5..));
    database.eq_ignore_ascii_case(":memory:")
        || memory_mode
        || filename.is_empty()
        || filename.eq_ignore_ascii_case(":memory:")
        || uri_target.is_some_and(|target| target.contains('?') || target.starts_with(":memory:"))
}

/// A `vfs` override can keep the database in RAM (`memdb`) or disable locking
/// (`unix-none`), and `immutable` disables change detection between processes.
fn overrides_file_semantics(database_url: &str) -> bool {
    let (_, query) = database_and_query(database_url);
    url::form_urlencoded::parse(query.as_bytes()).any(|(key, value)| {
        key.eq_ignore_ascii_case("vfs")
            || (key.eq_ignore_ascii_case("immutable")
                && !value.eq_ignore_ascii_case("false")
                && value != "0")
    })
}

fn invalid_database_url(reason: &'static str) -> crate::MessagingError {
    crate::MessagingError::Invalid {
        field: "durable SQLite database URL",
        reason,
    }
}

impl<C: Clock> MessageBroker for SqliteBroker<C> {
    async fn publish(&self, request: PublishRequest) -> Result<PublishReceipt> {
        self.publish_inner(request).await
    }

    async fn subscribe(&self, request: SubscriptionRequest) -> Result<SubscriptionReceipt> {
        self.subscribe_inner(request).await
    }

    async fn receive(&self, request: ReceiveRequest) -> Result<Vec<Delivery>> {
        self.receive_inner(request).await
    }

    async fn ack(&self, token: &AckToken) -> Result<()> {
        self.ack_inner(token).await
    }

    async fn retry(
        &self,
        token: &AckToken,
        delay: Duration,
        failure_code: FailureCode,
    ) -> Result<RetryDisposition> {
        self.retry_inner(token, delay, failure_code).await
    }

    async fn dead_letter(&self, token: &AckToken, failure_code: FailureCode) -> Result<()> {
        self.dead_letter_inner(token, failure_code).await
    }
}

impl<C: Clock> MessageAdmin for SqliteBroker<C> {
    async fn dead_letters(&self, query: DeadLetterQuery) -> Result<Vec<DeadLetter>> {
        self.dead_letters_inner(query).await
    }

    async fn purge_terminal(&self, request: PurgeRequest) -> Result<PurgeReceipt> {
        self.purge_terminal_inner(request).await
    }

    async fn retire_group(&self, request: RetireGroupRequest) -> Result<RetireGroupReceipt> {
        self.retire_group_inner(request).await
    }
}

#[cfg(test)]
mod path_tests {
    use super::windows_file_url_target;

    #[test]
    fn windows_file_url_target_removes_only_a_leading_drive_separator() {
        assert_eq!(
            windows_file_url_target("/C:/temp/messaging.sqlite"),
            Some("C:/temp/messaging.sqlite")
        );
        assert_eq!(
            windows_file_url_target("\\D:/temp/messaging.sqlite"),
            Some("D:/temp/messaging.sqlite")
        );
        assert_eq!(windows_file_url_target("C:/temp/messaging.sqlite"), None);
        assert_eq!(windows_file_url_target("/tmp/messaging.sqlite"), None);
        assert_eq!(
            windows_file_url_target("//server/share/messaging.sqlite"),
            None
        );
    }
}
