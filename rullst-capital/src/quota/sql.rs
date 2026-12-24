//! Durable SQLx quota accounting for SQLite, PostgreSQL, MySQL, and MariaDB.

use super::{
    BillingSubject, QuotaError, QuotaGrant, QuotaRequest, QuotaStore, random_claim_token,
    tokens_match, validate_replay,
};
use crate::sql_conflict::{Failure, finish, repeat_conflicts};
use async_trait::async_trait;
use rullst_orm::sqlx::{self, Any, AnyPool, Executor, Row, Transaction, any::AnyPoolOptions};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

mod mysql;
mod statements;

use statements::{
    decrement_counter_sql, delete_claim_sql, insert_claim_sql, insert_counter_sql, schema_sql,
    select_claim_sql, select_claim_to_release_sql, select_locked_usage_sql, select_usage_sql,
    update_claim_usage_sql, update_counter_sql,
};

/// SQL dialect used by [`SqlQuotaStore`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SqlQuotaBackend {
    /// PostgreSQL wire protocol.
    Postgres,
    /// MySQL wire protocol, including MariaDB.
    Mysql,
    /// Local or file-backed SQLite.
    Sqlite,
}

/// Durable shared quota store backed by a dedicated SQLx `AnyPool`.
///
/// MySQL and MariaDB can refuse one of several concurrent transactions on a
/// subject (a deadlock, or on MariaDB since 11.6.2 a row changed since the
/// transaction's snapshot). [`QuotaStore::reserve`] and
/// [`QuotaStore::release`] repeat the refused transaction, which changed
/// nothing, at most nine times, and then fail with
/// [`QuotaError::StorageUnavailable`]. A commit that fails is never repeated.
#[derive(Clone)]
#[non_exhaustive]
pub struct SqlQuotaStore {
    pool: AnyPool,
    backend: SqlQuotaBackend,
    // Set once the MySQL/MariaDB key columns were seen to compare case-sensitively.
    keys_verified: Arc<AtomicBool>,
}

impl std::fmt::Debug for SqlQuotaStore {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SqlQuotaStore")
            .field("backend", &self.backend)
            .finish_non_exhaustive()
    }
}

impl SqlQuotaStore {
    /// Connects to SQLite, PostgreSQL, MySQL, or MariaDB.
    ///
    /// Call [`Self::prepare_schema`] explicitly before serving traffic.
    pub async fn connect(database_url: impl Into<String>) -> Result<Self, QuotaError> {
        let database_url = database_url.into();
        let backend = backend_from_url(&database_url)?;
        rullst_orm::sqlx::any::install_default_drivers();
        let options = AnyPoolOptions::new().acquire_timeout(Duration::from_secs(10));
        let options = crate::sql_pool::apply_liveness(options, pings_idle_connections(backend));
        let options = if database_url.contains(":memory:") || database_url.contains("mode=memory") {
            // A replacement connection would open a fresh empty database, so
            // keep the single connection instead of retiring it when idle or old.
            options
                .max_connections(1)
                .min_connections(1)
                .idle_timeout(None)
                .max_lifetime(None)
        } else {
            options.max_connections(5)
        };
        let pool = options
            .connect(&database_url)
            .await
            .map_err(|_| QuotaError::StorageUnavailable)?;
        Ok(Self::from_pool(pool, backend))
    }

    /// Wraps an application-created pool with an explicit matching dialect.
    ///
    /// Give a MySQL or MariaDB pool the release hook that [`Self::connect`] and `Orm::init*`
    /// install, or use the pool of `Orm::pool()`: an `after_release` that runs
    /// `sqlx::Connection::flush` under a time limit and returns its error. Without
    /// it, a call cancelled at the wrong moment (a request that timed out, for
    /// example) can leave its connection waiting for ever, and the pool runs out.
    pub fn from_pool(pool: AnyPool, backend: SqlQuotaBackend) -> Self {
        Self {
            pool,
            backend,
            keys_verified: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Returns the selected SQL dialect.
    pub fn backend(&self) -> SqlQuotaBackend {
        self.backend
    }

    /// Returns the dedicated pool, for health checks and the application's own
    /// statements. Open a transaction with [`Self::begin`].
    pub fn pool(&self) -> &AnyPool {
        &self.pool
    }

    /// Begins a transaction on the store's pool, for
    /// [`Self::reserve_with_transaction`], [`Self::release_with_transaction`]
    /// and the application's own statements.
    ///
    /// Use it instead of `store.pool().begin()`: with SQLx 0.9.1 on MySQL and
    /// MariaDB, dropping that future while the server answers `BEGIN` (a
    /// client that disconnected, a timeout) returns the connection to the pool
    /// inside a transaction. Dropping this one does not, on any backend. A
    /// transaction dropped before its commit is rolled back.
    ///
    /// Fails with [`QuotaError::StorageUnavailable`] when no connection is
    /// available or the database refuses to begin.
    pub async fn begin(&self) -> Result<Transaction<'static, Any>, QuotaError> {
        self.begin_with(None).await
    }

    async fn begin_with(
        &self,
        statement: Option<&'static str>,
    ) -> Result<Transaction<'static, Any>, QuotaError> {
        rullst_orm::__begin_on_with(&self.pool, statement)
            .await
            .map_err(|_| QuotaError::StorageUnavailable)
    }

    /// Creates the fixed-name quota counter and idempotency-claim tables.
    ///
    /// Release migrations should normally own this DDL. It is never run
    /// implicitly by a request path.
    ///
    /// On MySQL/MariaDB the subject, feature and event-key columns use the
    /// binary `ascii_bin` collation, so keys that differ only by letter case
    /// stay distinct as on PostgreSQL and SQLite. An existing table is never
    /// altered. If one of its key columns folds case (a table created by an
    /// earlier release), this method and every store operation return
    /// [`QuotaError::StorageUnavailable`] until the documented migration
    /// converts those columns.
    pub async fn prepare_schema(&self) -> Result<(), QuotaError> {
        let (counters, claims) = schema_sql(self.backend);
        rullst_orm::sqlx::query(counters)
            .execute(&self.pool)
            .await
            .map_err(|_| QuotaError::StorageUnavailable)?;
        rullst_orm::sqlx::query(claims)
            .execute(&self.pool)
            .await
            .map_err(|_| QuotaError::StorageUnavailable)?;
        self.ensure_case_sensitive_keys(&self.pool).await
    }

    /// Reserves quota inside a caller-owned transaction, opened with
    /// [`Self::begin`].
    ///
    /// Insert the application resource through this same transaction and only
    /// then commit it. On any error, the caller must roll the transaction back.
    ///
    /// The store never repeats a caller's transaction. When MySQL or MariaDB
    /// refuses it because of a concurrent one (see [`SqlQuotaStore`]), this
    /// returns [`QuotaError::StorageUnavailable`]: roll back, then run the
    /// whole transaction again.
    pub async fn reserve_with_transaction(
        &self,
        transaction: &mut Transaction<'_, Any>,
        request: &QuotaRequest,
    ) -> Result<QuotaGrant, QuotaError> {
        self.reserve_in(transaction, request)
            .await
            .map_err(Failure::into_error)
    }

    /// Releases a grant inside a caller-owned transaction, opened with
    /// [`Self::begin`].
    ///
    /// Returns `Ok(false)` when the grant is already released, including by a
    /// concurrent release that committed while this one waited. MariaDB since
    /// 11.6.2 refuses the transaction in that last case, and this returns
    /// [`QuotaError::StorageUnavailable`]; like
    /// [`Self::reserve_with_transaction`], it is never repeated here.
    pub async fn release_with_transaction(
        &self,
        transaction: &mut Transaction<'_, Any>,
        grant: &QuotaGrant,
    ) -> Result<bool, QuotaError> {
        self.release_in(transaction, grant)
            .await
            .map_err(Failure::into_error)
    }

    /// Reports a failed statement, and whether the transaction may be repeated.
    fn during(&self) -> impl FnOnce(sqlx::Error) -> Failure<QuotaError> + use<> {
        Failure::during(QuotaError::StorageUnavailable)
    }

    async fn reserve_once(
        &self,
        begin_statement: Option<&'static str>,
        request: &QuotaRequest,
    ) -> Result<QuotaGrant, Failure<QuotaError>> {
        let mut transaction = self.begin_with(begin_statement).await?;
        let result = self.reserve_in(&mut transaction, request).await;
        finish(transaction, result, QuotaError::StorageUnavailable).await
    }

    async fn release_once(
        &self,
        begin_statement: Option<&'static str>,
        grant: &QuotaGrant,
    ) -> Result<bool, Failure<QuotaError>> {
        let mut transaction = self.begin_with(begin_statement).await?;
        let result = self.release_in(&mut transaction, grant).await;
        finish(transaction, result, QuotaError::StorageUnavailable).await
    }

    async fn reserve_in(
        &self,
        transaction: &mut Transaction<'_, Any>,
        request: &QuotaRequest,
    ) -> Result<QuotaGrant, Failure<QuotaError>> {
        self.ensure_case_sensitive_keys(&mut **transaction).await?;
        let claim_token = random_claim_token()?;
        rullst_orm::sqlx::query(insert_claim_sql(self.backend))
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(request.event_key())
            .bind(to_i64(request.units())?)
            .bind(to_i64(request.limit())?)
            .bind(0_i64)
            .bind(&claim_token)
            .execute(&mut **transaction)
            .await
            .map_err(self.during())?;

        let row = rullst_orm::sqlx::query(select_claim_sql(self.backend))
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(request.event_key())
            .fetch_one(&mut **transaction)
            .await
            .map_err(self.during())?;
        let stored_units = read_u64(&row, "units")?;
        let stored_limit = read_u64(&row, "limit_at_claim")?;
        let used_after = read_u64(&row, "used_after")?;
        let stored_token = row
            .try_get::<String, _>("claim_token")
            .map_err(|_| QuotaError::CorruptState)?;
        if !tokens_match(&stored_token, &claim_token) {
            validate_replay(stored_units, stored_limit, request)?;
            if used_after == 0 {
                return Err(QuotaError::CorruptState.into());
            }
            return Ok(QuotaGrant::replay(
                request.clone(),
                used_after,
                stored_token,
            ));
        }

        rullst_orm::sqlx::query(insert_counter_sql(self.backend))
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(0_i64)
            .execute(&mut **transaction)
            .await
            .map_err(self.during())?;
        let Some(remaining_before) = request.limit().checked_sub(request.units()) else {
            return Err(QuotaError::LimitExceeded {
                used: self
                    .usage_in(transaction, request.subject(), request.feature())
                    .await?,
                requested: request.units(),
                limit: request.limit(),
            }
            .into());
        };
        let updated = rullst_orm::sqlx::query(update_counter_sql(self.backend))
            .bind(to_i64(request.units())?)
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(to_i64(remaining_before)?)
            .execute(&mut **transaction)
            .await
            .map_err(self.during())?;
        if updated.rows_affected() != 1 {
            let used = self
                .usage_in(transaction, request.subject(), request.feature())
                .await?;
            self.delete_claim_in(transaction, request, &claim_token)
                .await?;
            return Err(QuotaError::LimitExceeded {
                used,
                requested: request.units(),
                limit: request.limit(),
            }
            .into());
        }
        let used_after = self
            .usage_in(transaction, request.subject(), request.feature())
            .await?;
        let written = rullst_orm::sqlx::query(update_claim_usage_sql(self.backend))
            .bind(to_i64(used_after)?)
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(request.event_key())
            .bind(&claim_token)
            .execute(&mut **transaction)
            .await
            .map_err(self.during())?;
        if written.rows_affected() != 1 {
            return Err(QuotaError::CorruptState.into());
        }
        Ok(QuotaGrant::fresh(request.clone(), used_after, claim_token))
    }

    async fn release_in(
        &self,
        transaction: &mut Transaction<'_, Any>,
        grant: &QuotaGrant,
    ) -> Result<bool, Failure<QuotaError>> {
        self.ensure_case_sensitive_keys(&mut **transaction).await?;
        let request = grant.request();
        let row = rullst_orm::sqlx::query(select_claim_to_release_sql(self.backend))
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(request.event_key())
            .fetch_optional(&mut **transaction)
            .await
            .map_err(self.during())?;
        let Some(row) = row else {
            return Ok(false);
        };
        let token = row
            .try_get::<String, _>("claim_token")
            .map_err(|_| QuotaError::CorruptState)?;
        if !tokens_match(&token, &grant.claim_token) {
            return Err(QuotaError::GrantMismatch.into());
        }
        let units = read_u64(&row, "units")?;
        let deleted = self.delete_claim_in(transaction, request, &token).await?;
        if !deleted {
            // On PostgreSQL a concurrent release deleted the claim after the
            // read above (this one waited on its row lock), so it is already
            // released. Elsewhere no other release can have done that: the
            // read locked the claim on MySQL and MariaDB, and SQLite has one
            // writer at a time. MariaDB can answer a DELETE that `KILL QUERY`
            // or `max_statement_time` stopped with zero rows and no error.
            return match self.backend {
                SqlQuotaBackend::Postgres => Ok(false),
                _ => Err(QuotaError::StorageUnavailable.into()),
            };
        }
        let decremented = rullst_orm::sqlx::query(decrement_counter_sql(self.backend))
            .bind(to_i64(units)?)
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(to_i64(units)?)
            .execute(&mut **transaction)
            .await
            .map_err(self.during())?;
        if decremented.rows_affected() != 1 {
            return Err(QuotaError::CorruptState.into());
        }
        Ok(true)
    }

    /// Fails closed while a MySQL/MariaDB quota key column folds letter case.
    ///
    /// Only a successful check is remembered, so a store recovers once the
    /// operator has migrated a legacy table.
    async fn ensure_case_sensitive_keys<'e, E>(&self, executor: E) -> Result<(), QuotaError>
    where
        E: Executor<'e, Database = Any>,
    {
        if self.backend != SqlQuotaBackend::Mysql || self.keys_verified.load(Ordering::Acquire) {
            return Ok(());
        }
        let case_sensitive =
            rullst_orm::sqlx::query_scalar::<_, i64>(mysql::CASE_SENSITIVE_KEY_COLUMNS)
                .fetch_one(executor)
                .await
                .map_err(|_| QuotaError::StorageUnavailable)?;
        if case_sensitive != mysql::KEY_COLUMNS {
            return Err(QuotaError::StorageUnavailable);
        }
        self.keys_verified.store(true, Ordering::Release);
        Ok(())
    }

    /// The count inside a transaction. On MySQL and MariaDB the read locks the
    /// counter, or finds it locked by this transaction, and is current. On
    /// PostgreSQL a refused update locks nothing, so the count is the one at
    /// this read, which can be lower than the count that refused the update.
    async fn usage_in(
        &self,
        transaction: &mut Transaction<'_, Any>,
        subject: &BillingSubject,
        feature: &str,
    ) -> Result<u64, Failure<QuotaError>> {
        let value = rullst_orm::sqlx::query_scalar::<_, i64>(select_locked_usage_sql(self.backend))
            .bind(subject.kind())
            .bind(subject.id())
            .bind(feature)
            .fetch_optional(&mut **transaction)
            .await
            .map_err(self.during())?
            .unwrap_or(0);
        u64::try_from(value).map_err(|_| QuotaError::CorruptState.into())
    }

    async fn delete_claim_in(
        &self,
        transaction: &mut Transaction<'_, Any>,
        request: &QuotaRequest,
        claim_token: &str,
    ) -> Result<bool, Failure<QuotaError>> {
        let deleted = rullst_orm::sqlx::query(delete_claim_sql(self.backend))
            .bind(request.subject.kind())
            .bind(request.subject.id())
            .bind(request.feature())
            .bind(request.event_key())
            .bind(claim_token)
            .execute(&mut **transaction)
            .await
            .map_err(self.during())?;
        Ok(deleted.rows_affected() == 1)
    }
}

#[async_trait]
impl QuotaStore for SqlQuotaStore {
    async fn reserve(&self, request: &QuotaRequest) -> Result<QuotaGrant, QuotaError> {
        // Checked before the transaction starts, so the first read does not
        // open the MySQL/MariaDB snapshot ahead of the claim insert.
        self.ensure_case_sensitive_keys(&self.pool).await?;
        repeat_conflicts(|begin_statement| self.reserve_once(begin_statement, request)).await
    }

    async fn release(&self, grant: &QuotaGrant) -> Result<bool, QuotaError> {
        self.ensure_case_sensitive_keys(&self.pool).await?;
        repeat_conflicts(|begin_statement| self.release_once(begin_statement, grant)).await
    }

    async fn usage(&self, subject: &BillingSubject, feature: &str) -> Result<u64, QuotaError> {
        super::validate_identifier("quota feature", feature, super::MAX_FEATURE_BYTES)?;
        self.ensure_case_sensitive_keys(&self.pool).await?;
        let value = rullst_orm::sqlx::query_scalar::<_, i64>(select_usage_sql(self.backend))
            .bind(subject.kind())
            .bind(subject.id())
            .bind(feature)
            .fetch_optional(&self.pool)
            .await
            .map_err(|_| QuotaError::StorageUnavailable)?
            .unwrap_or(0);
        u64::try_from(value).map_err(|_| QuotaError::CorruptState)
    }
}

fn backend_from_url(database_url: &str) -> Result<SqlQuotaBackend, QuotaError> {
    if database_url.starts_with("postgres://") || database_url.starts_with("postgresql://") {
        Ok(SqlQuotaBackend::Postgres)
    } else if database_url.starts_with("mysql://") {
        Ok(SqlQuotaBackend::Mysql)
    } else if database_url.starts_with("sqlite:") {
        Ok(SqlQuotaBackend::Sqlite)
    } else {
        Err(QuotaError::InvalidRequest(
            "SQL quota requires a PostgreSQL, MySQL/MariaDB, or SQLite URL".to_string(),
        ))
    }
}

fn read_u64(row: &rullst_orm::sqlx::any::AnyRow, column: &str) -> Result<u64, QuotaError> {
    let value = row
        .try_get::<i64, _>(column)
        .map_err(|_| QuotaError::CorruptState)?;
    u64::try_from(value).map_err(|_| QuotaError::CorruptState)
}

fn pings_idle_connections(backend: SqlQuotaBackend) -> bool {
    !matches!(backend, SqlQuotaBackend::Sqlite)
}

fn to_i64(value: u64) -> Result<i64, QuotaError> {
    i64::try_from(value).map_err(|_| QuotaError::InvalidRequest("quota quantity overflow".into()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn idle_pings_apply_only_to_remote_quota_backends() {
        assert!(pings_idle_connections(SqlQuotaBackend::Postgres));
        assert!(pings_idle_connections(SqlQuotaBackend::Mysql));
        assert!(!pings_idle_connections(SqlQuotaBackend::Sqlite));
    }
}
