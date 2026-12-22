//! Atomic replay claims across hosts using one authoritative PostgreSQL database.

use super::{
    AgeError, ReplayDurability, ReplayStore, SubjectBinding, SubjectLimit,
    replay::{nonce_digest, validate_claim},
};
#[cfg(test)]
use sqlx::postgres::PgSslMode;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{PgConnection, PgPool, Postgres, Transaction};
use std::time::Duration;

const SCHEMA_VERSION: i64 = 1;
/// [`SCHEMA_VERSION`] after [`ADD_SUBJECTS`], which the opt-in subject limit
/// needs; a store without the limit works with either.
const SUBJECT_SCHEMA_VERSION: i64 = 2;
const SCHEMA: &[&str] = &[
    "CREATE SCHEMA rullst_age_replay",
    "CREATE TABLE rullst_age_replay.metadata (id INTEGER PRIMARY KEY CHECK(id = 1), schema_version BIGINT NOT NULL, capacity BIGINT NOT NULL CHECK(capacity BETWEEN 1 AND 100000), last_now BIGINT NOT NULL CHECK(last_now >= 0))",
    "CREATE TABLE rullst_age_replay.claims (nonce_digest BYTEA PRIMARY KEY CHECK(octet_length(nonce_digest) = 32), expires_at BIGINT NOT NULL CHECK(expires_at > 0))",
    "CREATE INDEX claims_expiry ON rullst_age_replay.claims(expires_at)",
];
/// Version 2: whose claim it is, `NULL` for one made without a subject limit.
const ADD_SUBJECTS: &[&str] = &[
    "ALTER TABLE rullst_age_replay.claims ADD COLUMN subject_digest BYTEA CHECK(subject_digest IS NULL OR octet_length(subject_digest) = 32)",
    "CREATE INDEX claims_subject ON rullst_age_replay.claims(subject_digest)",
    "UPDATE rullst_age_replay.metadata SET schema_version = 2 WHERE id = 1",
];

/// Shared durable claims for application hosts using the same writable database.
///
/// Initialization is explicit deployment work; normal connection never recreates
/// missing state. Capacity (1..=100,000) is shared across this fixed schema, not
/// multiplied per pool, host or tenant. Nonces are hashed before storage.
///
/// Operators own database/schema permissions, synchronized host clocks, durable
/// storage and failover fencing. A stale restore or asynchronous replica promotion
/// can resurrect claims: quiesce verifiers and invalidate all outstanding proofs
/// before resuming. Database admission checks cannot prove hardware durability.
#[derive(Clone)]
pub struct PostgresReplayStore {
    pool: PgPool,
    capacity: i64,
    subject_limit: Option<SubjectLimit>,
}

impl PostgresReplayStore {
    /// Creates a previously absent schema atomically, or validates the existing
    /// one. Never resets an existing schema or changes its capacity. Run with a
    /// deployment role; application roles need only schema usage and table DML.
    pub async fn initialize(url: impl Into<String>, capacity: usize) -> Result<Self, AgeError> {
        Self::open(url.into(), capacity, true).await
    }

    /// Connects to an already initialized schema without DDL or state repair.
    /// Non-loopback TCP connections enforce TLS certificate and hostname checks.
    /// Connection strings and SQL errors are never included in returned errors.
    pub async fn connect(url: impl Into<String>, capacity: usize) -> Result<Self, AgeError> {
        Self::open(url.into(), capacity, false).await
    }

    /// Adds what [`with_subject_limit`](Self::with_subject_limit) needs to the
    /// schema (13.1.0): deployment work, for the role that ran
    /// [`initialize`](Self::initialize). It adds a column and marks the schema
    /// as version 2, keeping its claims, and does nothing when that was done.
    ///
    /// Rullst 13.0 and 13.1.0-rc.1 refuse a version 2 schema with
    /// [`AgeError::StoreConfiguration`], also while they are running, so
    /// upgrade every application host first. There is no way back.
    pub async fn prepare_subject_limit(&self) -> Result<(), AgeError> {
        let mut tx = self.begin().await?;
        // Locks the metadata row first, as every claim does.
        if self.metadata(&mut tx).await?.0 == SCHEMA_VERSION {
            for statement in ADD_SUBJECTS {
                sqlx::query(*statement)
                    .execute(&mut *tx)
                    .await
                    .map_err(|_| AgeError::StoreUnavailable)?;
            }
        }
        tx.commit().await.map_err(|_| AgeError::StoreUnavailable)
    }

    /// Bounds the unexpired claims of each subject in the assessments this
    /// handle and its clones serve (13.1.0); every host that shares the schema
    /// needs the same limit and key, or its claims are not counted. [`AgeError::StoreConfiguration`] if
    /// [`prepare_subject_limit`](Self::prepare_subject_limit) has not run.
    pub async fn with_subject_limit(mut self, limit: SubjectLimit) -> Result<Self, AgeError> {
        let mut tx = self.begin().await?;
        if self.metadata(&mut tx).await?.0 < SUBJECT_SCHEMA_VERSION {
            return Err(AgeError::StoreConfiguration);
        }
        tx.commit().await.map_err(|_| AgeError::StoreUnavailable)?;
        self.subject_limit = Some(limit);
        Ok(self)
    }

    /// Closes this pool and its clones. Independent application pools remain open.
    pub async fn close(&self) {
        self.pool.close().await;
    }

    async fn open(url: String, capacity: usize, initialize: bool) -> Result<Self, AgeError> {
        if !(1..=100_000).contains(&capacity) {
            return Err(AgeError::InvalidConfiguration);
        }
        let options = connection_options(&url)?;
        let pool = crate::postgres_connection::idle_ping_options(PgPoolOptions::new())
            .max_connections(4)
            .acquire_timeout(Duration::from_secs(5))
            .after_connect(|connection, _| {
                Box::pin(async move {
                    // The private pool keeps caller/server defaults from weakening
                    // claim durability, name resolution or bounded lock waits.
                    for statement in [
                        "SET search_path = pg_catalog",
                        "SET synchronous_commit = on",
                        "SET statement_timeout = '5s'",
                        "SET lock_timeout = '5s'",
                        "SET idle_in_transaction_session_timeout = '5s'",
                    ] {
                        sqlx::query(statement).execute(&mut *connection).await?;
                    }
                    Ok(())
                })
            })
            .connect_with(options)
            .await
            .map_err(|_| AgeError::StoreUnavailable)?;
        let store = Self {
            pool,
            capacity: capacity as i64,
            subject_limit: None,
        };
        if let Err(error) = store.prepare(initialize).await {
            store.pool.close().await;
            return Err(error);
        }
        Ok(store)
    }

    async fn begin(&self) -> Result<Transaction<'_, Postgres>, AgeError> {
        self.pool
            .begin_with("BEGIN ISOLATION LEVEL READ COMMITTED READ WRITE")
            .await
            .map_err(|_| AgeError::StoreUnavailable)
    }

    async fn prepare(&self, initialize: bool) -> Result<(), AgeError> {
        let mut tx = self.begin().await?;
        if initialize {
            // Transaction-scoped, database-local bootstrap lock. Claim traffic
            // uses the metadata row instead; no process-local mutex is involved.
            sqlx::query("SELECT pg_catalog.pg_advisory_xact_lock(7311456720483291)")
                .execute(&mut *tx)
                .await
                .map_err(|_| AgeError::StoreUnavailable)?;
            let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_namespace WHERE nspname = 'rullst_age_replay')")
                .fetch_one(&mut *tx).await.map_err(|_| AgeError::StoreUnavailable)?;
            if !exists {
                for statement in SCHEMA {
                    sqlx::query(*statement)
                        .execute(&mut *tx)
                        .await
                        .map_err(|_| AgeError::StoreUnavailable)?;
                }
                sqlx::query("INSERT INTO rullst_age_replay.metadata (id, schema_version, capacity, last_now) VALUES (1, $1, $2, 0)")
                    .bind(SCHEMA_VERSION).bind(self.capacity).execute(&mut *tx).await.map_err(|_| AgeError::StoreUnavailable)?;
            }
        }
        self.storage_configuration(&mut tx).await?;
        self.metadata(&mut tx).await?;
        self.count(&mut tx).await?;
        tx.commit().await.map_err(|_| AgeError::StoreUnavailable)
    }

    async fn storage_configuration(&self, connection: &mut PgConnection) -> Result<(), AgeError> {
        let durable: bool = sqlx::query_scalar("SELECT pg_catalog.current_setting('fsync') = 'on' AND pg_catalog.current_setting('full_page_writes') = 'on' AND pg_catalog.current_setting('synchronous_commit') IN ('on', 'remote_apply') AND NOT pg_catalog.pg_is_in_recovery()")
            .fetch_one(&mut *connection).await.map_err(|_| AgeError::StoreUnavailable)?;
        let tables: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pg_catalog.pg_class c JOIN pg_catalog.pg_namespace n ON n.oid = c.relnamespace WHERE n.nspname = 'rullst_age_replay' AND c.relname IN ('metadata', 'claims') AND c.relkind = 'r' AND c.relpersistence = 'p'")
            .fetch_one(connection).await.map_err(|_| AgeError::StoreUnavailable)?;
        if !durable || tables != 2 {
            return Err(AgeError::StoreConfiguration);
        }
        Ok(())
    }

    async fn metadata(&self, connection: &mut PgConnection) -> Result<(i64, i64), AgeError> {
        let row: Option<(i64, i64, i64)> = sqlx::query_as("SELECT schema_version, capacity, last_now FROM rullst_age_replay.metadata WHERE id = 1 FOR UPDATE")
            .fetch_optional(connection).await.map_err(|_| AgeError::StoreUnavailable)?;
        match row {
            Some((version @ (SCHEMA_VERSION | SUBJECT_SCHEMA_VERSION), capacity, last_now))
                if capacity == self.capacity && last_now >= 0 =>
            {
                Ok((version, last_now))
            }
            _ => Err(AgeError::StoreConfiguration),
        }
    }

    async fn count(&self, connection: &mut PgConnection) -> Result<i64, AgeError> {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM rullst_age_replay.claims")
            .fetch_one(connection)
            .await
            .map_err(|_| AgeError::StoreUnavailable)?;
        if !(0..=self.capacity).contains(&count) {
            return Err(AgeError::StoreConfiguration);
        }
        Ok(count)
    }

    async fn claim_in_transaction(
        &self,
        connection: &mut PgConnection,
        subject: Option<[u8; 32]>,
        nonce: [u8; 32],
        expires_at: i64,
        now: i64,
    ) -> Result<bool, AgeError> {
        self.storage_configuration(connection).await?;
        let (version, last_now) = self.metadata(connection).await?;
        if subject.is_some() && version < SUBJECT_SCHEMA_VERSION {
            return Err(AgeError::StoreConfiguration);
        }
        if now < last_now {
            return Err(AgeError::ClockRollback);
        }
        sqlx::query("UPDATE rullst_age_replay.metadata SET last_now = $1 WHERE id = 1")
            .bind(now)
            .execute(&mut *connection)
            .await
            .map_err(|_| AgeError::StoreUnavailable)?;
        sqlx::query("DELETE FROM rullst_age_replay.claims WHERE expires_at <= $1")
            .bind(now)
            .execute(&mut *connection)
            .await
            .map_err(|_| AgeError::StoreUnavailable)?;
        let digest = nonce_digest(&nonce);
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM rullst_age_replay.claims WHERE nonce_digest = $1)",
        )
        .bind(digest.as_ref())
        .fetch_one(&mut *connection)
        .await
        .map_err(|_| AgeError::StoreUnavailable)?;
        if exists {
            return Ok(false);
        }
        if let (Some(limit), Some(subject)) = (&self.subject_limit, &subject) {
            let live: i64 = sqlx::query_scalar(
                "SELECT COUNT(*) FROM rullst_age_replay.claims WHERE subject_digest = $1",
            )
            .bind(subject.as_slice())
            .fetch_one(&mut *connection)
            .await
            .map_err(|_| AgeError::StoreUnavailable)?;
            if !limit.admits(usize::try_from(live).unwrap_or(usize::MAX)) {
                return Err(AgeError::SubjectCapacity);
            }
        }
        if self.count(connection).await? >= self.capacity {
            return Err(AgeError::StoreCapacity);
        }
        let inserted = match &subject {
            Some(subject) => {
                sqlx::query("INSERT INTO rullst_age_replay.claims (nonce_digest, expires_at, subject_digest) VALUES ($1, $2, $3)")
                    .bind(digest.as_ref())
                    .bind(expires_at)
                    .bind(subject.as_slice())
                    .execute(connection)
                    .await
            }
            None => {
                sqlx::query("INSERT INTO rullst_age_replay.claims (nonce_digest, expires_at) VALUES ($1, $2)")
                    .bind(digest.as_ref())
                    .bind(expires_at)
                    .execute(connection)
                    .await
            }
        };
        inserted.map_err(|_| AgeError::StoreUnavailable)?;
        Ok(true)
    }

    async fn claim_as(
        &self,
        subject: Option<[u8; 32]>,
        nonce: [u8; 32],
        expires_at: i64,
        now: i64,
    ) -> Result<bool, AgeError> {
        validate_claim(expires_at, now)?;
        let mut tx = self.begin().await?;
        match self
            .claim_in_transaction(&mut tx, subject, nonce, expires_at, now)
            .await
        {
            Ok(claimed) => {
                tx.commit().await.map_err(|_| AgeError::StoreUnavailable)?;
                Ok(claimed)
            }
            Err(error) => {
                tx.rollback()
                    .await
                    .map_err(|_| AgeError::StoreUnavailable)?;
                Err(error)
            }
        }
    }
}

impl ReplayStore for PostgresReplayStore {
    fn durability(&self) -> ReplayDurability {
        ReplayDurability::SharedDurable
    }

    async fn claim(&self, nonce: [u8; 32], expires_at: i64, now: i64) -> Result<bool, AgeError> {
        self.claim_as(None, nonce, expires_at, now).await
    }

    async fn claim_for(
        &self,
        binding: &SubjectBinding,
        nonce: [u8; 32],
        expires_at: i64,
        now: i64,
    ) -> Result<bool, AgeError> {
        let subject = self
            .subject_limit
            .as_ref()
            .map(|limit| limit.digest(binding));
        self.claim_as(subject, nonce, expires_at, now).await
    }
}

fn connection_options(url: &str) -> Result<PgConnectOptions, AgeError> {
    crate::postgres_connection::connection_options(url)
        .map(|options| options.application_name("rullst-age-replay-v1"))
        .map_err(|_| AgeError::InvalidConfiguration)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn capacity_is_validated_before_connecting() {
        // Port 1 refuses connections, so a missing capacity check would
        // report an unavailable store instead.
        for capacity in [0, 100_001] {
            assert_eq!(
                PostgresReplayStore::connect("postgres://postgres@127.0.0.1:1/replay", capacity)
                    .await
                    .err(),
                Some(AgeError::InvalidConfiguration)
            );
        }
    }

    #[test]
    fn remote_connections_cannot_disable_certificate_or_hostname_verification() {
        for mode in ["disable", "prefer", "require", "verify-ca", "verify-full"] {
            let options = connection_options(&format!(
                "postgres://fixture:secret@db.example.test/replay?sslmode={mode}"
            ))
            .unwrap();
            assert!(matches!(options.get_ssl_mode(), PgSslMode::VerifyFull));
        }
        for host in ["127.0.0.1", "[::1]", "localhost"] {
            assert!(matches!(
                connection_options(&format!(
                    "postgres://postgres@{host}/replay?sslmode=disable"
                ))
                .unwrap()
                .get_ssl_mode(),
                PgSslMode::Disable
            ));
        }
        for url in [
            "",
            "mock_local",
            "sqlite:replay",
            "https://db.example.test/replay",
            "postgres://[malformed-secret",
            "postgres://localhost/replay?passwrod=must-not-be-logged",
            "postgres://localhost/replay?password%5Ftypo=must-not-be-logged",
            "postgres://localhost/replay?sslmode=disable&sslmode=prefer",
            "postgres://localhost/replay#ignored-credential",
        ] {
            assert!(matches!(
                connection_options(url),
                Err(AgeError::InvalidConfiguration)
            ));
        }
    }
}
