//! SQLx `AnyPool` conversational memory for SQLite, PostgreSQL, MySQL, and MariaDB.

use super::{
    ChatHistory, ChatMemory, ChatMemoryConfig, ChatMemoryEntry, ChatMemoryError, ConversationId,
    support::{unix_timestamp, validate_content},
};
use async_trait::async_trait;
use rullst_core::security::TenantContext;
use sqlx::{
    Any, AnyPool, Connection, Row,
    any::{AnyArguments, AnyPoolOptions},
    query::Query,
};
use std::time::Duration;

async fn keep_if_healthy(
    idle_for: Duration,
    ping: impl std::future::Future<Output = bool>,
) -> bool {
    if idle_for < Duration::from_millis(500) {
        true
    } else {
        ping.await
    }
}

fn pings_idle_connections(backend: SqlChatBackend) -> bool {
    !matches!(backend, SqlChatBackend::Sqlite)
}

fn apply_liveness(options: AnyPoolOptions, ping_idle: bool) -> AnyPoolOptions {
    let options = options.test_before_acquire(false);
    if ping_idle {
        // A call cancelled on MySQL or MariaDB can leave its connection out of
        // step with the server; the hook closes it instead of waiting for ever.
        rullst_orm::__settle_on_release(options).before_acquire(|connection, metadata| {
            Box::pin(async move {
                Ok(keep_if_healthy(metadata.idle_for, async {
                    Connection::ping(connection).await.is_ok()
                })
                .await)
            })
        })
    } else {
        options
    }
}

mod begin;
mod mysql;

/// SQL dialect used by a [`SqlChatMemory`] pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SqlChatBackend {
    /// PostgreSQL wire protocol and placeholders.
    Postgres,
    /// MySQL wire protocol, including MariaDB.
    Mysql,
    /// Local or file-backed SQLite.
    Sqlite,
}

/// Reusable durable chat memory over a dedicated SQLx `AnyPool`.
#[derive(Clone)]
pub struct SqlChatMemory {
    pool: AnyPool,
    backend: SqlChatBackend,
    config: ChatMemoryConfig,
}

impl std::fmt::Debug for SqlChatMemory {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SqlChatMemory")
            .field("backend", &self.backend)
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

impl SqlChatMemory {
    /// Connects to SQLite, PostgreSQL, MySQL, or MariaDB and retains a bounded
    /// recent history. Call [`Self::prepare_schema`] before serving traffic.
    pub async fn connect(
        database_url: impl Into<String>,
        config: ChatMemoryConfig,
    ) -> Result<Self, ChatMemoryError> {
        let database_url = database_url.into();
        let backend = backend_from_url(&database_url)?;
        sqlx::any::install_default_drivers();
        let options = AnyPoolOptions::new().acquire_timeout(Duration::from_secs(10));
        let options = apply_liveness(options, pings_idle_connections(backend));
        let options = if database_url.contains(":memory:") || database_url.contains("mode=memory") {
            // Each new connection would open a fresh empty database, so keep
            // the single connection instead of retiring it when idle or old.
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
            .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        Ok(Self {
            pool,
            backend,
            config,
        })
    }

    /// Wraps an application-created Any pool with an explicit matching dialect.
    ///
    /// Give a MySQL or MariaDB pool the release hook that [`Self::connect`] and `Orm::init*`
    /// install, or use the pool of `Orm::pool()`: an `after_release` that runs
    /// `sqlx::Connection::flush` under a time limit and returns its error. Without
    /// it, a call cancelled at the wrong moment (a request that timed out, for
    /// example) can leave its connection waiting for ever, and the pool runs out.
    pub fn from_pool(pool: AnyPool, backend: SqlChatBackend, config: ChatMemoryConfig) -> Self {
        Self {
            pool,
            backend,
            config,
        }
    }

    /// Returns the selected SQL dialect.
    pub fn backend(&self) -> SqlChatBackend {
        self.backend
    }

    /// Creates the two fixed-name tables and their tenant-bound constraints.
    pub async fn prepare_schema(&self) -> Result<(), ChatMemoryError> {
        let (sessions, messages) = schema_sql(self.backend);
        sqlx::query(sessions)
            .execute(&self.pool)
            .await
            .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        sqlx::query(messages)
            .execute(&self.pool)
            .await
            .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        Ok(())
    }

    /// Returns a reference to the dedicated pool for health checks and shutdown.
    pub fn pool(&self) -> &AnyPool {
        &self.pool
    }

    /// The stored revision of a conversation, `None` without one.
    async fn stored_revision<'e>(
        &self,
        executor: impl sqlx::Executor<'e, Database = Any>,
        tenant: &TenantContext,
        conversation: &ConversationId,
    ) -> Result<Option<i64>, ChatMemoryError> {
        let revision_sql = match self.backend {
            SqlChatBackend::Postgres => {
                "SELECT conversation_revision FROM rullst_ai_chat_sessions WHERE tenant_id = $1 AND conversation_id = $2"
            }
            SqlChatBackend::Mysql => mysql::REVISION,
            SqlChatBackend::Sqlite => {
                "SELECT conversation_revision FROM rullst_ai_chat_sessions WHERE tenant_id = ? AND conversation_id = ?"
            }
        };
        bind_key(
            sqlx::query(revision_sql),
            self.backend,
            tenant,
            conversation,
        )
        .fetch_optional(executor)
        .await
        .and_then(|row| row.map(|row| row.try_get(0)).transpose())
        .map_err(|_| ChatMemoryError::StorageUnavailable)
    }
}

#[async_trait]
impl ChatMemory for SqlChatMemory {
    async fn ensure_conversation(
        &self,
        tenant: &TenantContext,
        conversation: &ConversationId,
    ) -> Result<(), ChatMemoryError> {
        let sql = match self.backend {
            SqlChatBackend::Postgres => {
                "INSERT INTO rullst_ai_chat_sessions (tenant_id, conversation_id, conversation_revision, created_at_epoch) VALUES ($1, $2, 0, $3) ON CONFLICT (tenant_id, conversation_id) DO NOTHING"
            }
            SqlChatBackend::Mysql => mysql::ENSURE,
            SqlChatBackend::Sqlite => {
                "INSERT INTO rullst_ai_chat_sessions (tenant_id, conversation_id, conversation_revision, created_at_epoch) VALUES (?, ?, 0, ?) ON CONFLICT (tenant_id, conversation_id) DO NOTHING"
            }
        };
        sqlx::query(sql)
            .bind(&tenant.tenant_id)
            .bind(conversation.as_str())
            .bind(unix_timestamp())
            .execute(&self.pool)
            .await
            .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        if self.backend == SqlChatBackend::Mysql {
            let exact = sqlx::query_scalar::<_, i64>(mysql::EXACT_SESSION)
                .bind(&tenant.tenant_id)
                .bind(conversation.as_str())
                .bind(&tenant.tenant_id)
                .bind(conversation.as_str())
                .fetch_one(&self.pool)
                .await
                .map_err(|_| ChatMemoryError::StorageUnavailable)?;
            if exact != 1 {
                return Err(ChatMemoryError::InvalidConfiguration(
                    mysql::LEGACY_COLLATION.to_string(),
                ));
            }
        }
        Ok(())
    }

    async fn history(
        &self,
        tenant: &TenantContext,
        conversation: &ConversationId,
    ) -> Result<ChatHistory, ChatMemoryError> {
        let revision = self
            .stored_revision(&self.pool, tenant, conversation)
            .await?
            .ok_or(ChatMemoryError::ConversationNotFound)?;

        let history_sql = match self.backend {
            SqlChatBackend::Postgres => {
                "SELECT turn_sequence, role, content, created_at_epoch FROM rullst_ai_chat_messages WHERE tenant_id = $1 AND conversation_id = $2 AND turn_sequence <= $3 ORDER BY turn_sequence DESC LIMIT $4"
            }
            SqlChatBackend::Mysql => mysql::HISTORY,
            SqlChatBackend::Sqlite => {
                "SELECT turn_sequence, role, content, created_at_epoch FROM rullst_ai_chat_messages WHERE tenant_id = ? AND conversation_id = ? AND turn_sequence <= ? ORDER BY turn_sequence DESC LIMIT ?"
            }
        };
        let limit = i64::try_from(self.config.history_messages()).map_err(|_| {
            ChatMemoryError::InvalidConfiguration("history limit overflow".to_string())
        })?;
        let rows = bind_key(sqlx::query(history_sql), self.backend, tenant, conversation)
            .bind(revision)
            .bind(limit)
            .fetch_all(&self.pool)
            .await
            .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        let mut entries = Vec::with_capacity(rows.len());
        for row in rows.into_iter().rev() {
            entries.push(ChatMemoryEntry::try_new(
                row.try_get::<i64, _>("turn_sequence")
                    .map_err(|_| ChatMemoryError::CorruptHistory)?,
                row.try_get::<String, _>("role")
                    .map_err(|_| ChatMemoryError::CorruptHistory)?,
                row.try_get::<String, _>("content")
                    .map_err(|_| ChatMemoryError::CorruptHistory)?,
                row.try_get::<i64, _>("created_at_epoch")
                    .map_err(|_| ChatMemoryError::CorruptHistory)?,
            )?);
        }
        ChatHistory::try_new(revision, entries)
    }

    async fn append_exchange(
        &self,
        tenant: &TenantContext,
        conversation: &ConversationId,
        expected_revision: i64,
        user: &str,
        assistant: &str,
    ) -> Result<i64, ChatMemoryError> {
        validate_content(user)?;
        validate_content(assistant)?;
        if expected_revision < 0 || expected_revision & 1 != 0 {
            return Err(ChatMemoryError::RevisionConflict);
        }
        let revision = expected_revision
            .checked_add(2)
            .ok_or(ChatMemoryError::RevisionConflict)?;
        let mut tx = begin::begin(&self.pool, self.backend)
            .await
            .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        let update_sql = match self.backend {
            SqlChatBackend::Postgres => {
                "UPDATE rullst_ai_chat_sessions SET conversation_revision = $1 WHERE tenant_id = $2 AND conversation_id = $3 AND conversation_revision = $4"
            }
            SqlChatBackend::Mysql => mysql::ADVANCE,
            SqlChatBackend::Sqlite => {
                "UPDATE rullst_ai_chat_sessions SET conversation_revision = ? WHERE tenant_id = ? AND conversation_id = ? AND conversation_revision = ?"
            }
        };
        let updated = bind_key(
            sqlx::query(update_sql).bind(revision),
            self.backend,
            tenant,
            conversation,
        )
        .bind(expected_revision)
        .execute(&mut *tx)
        .await
        .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        if updated.rows_affected() != 1 {
            let stored = self.stored_revision(&mut *tx, tenant, conversation).await?;
            tx.rollback()
                .await
                .map_err(|_| ChatMemoryError::StorageUnavailable)?;
            // MariaDB can answer a statement that `KILL QUERY` or
            // `max_statement_time` stopped with zero rows and no error.
            return Err(if stored == Some(expected_revision) {
                ChatMemoryError::StorageUnavailable
            } else {
                ChatMemoryError::RevisionConflict
            });
        }

        let insert_sql = match self.backend {
            SqlChatBackend::Postgres => {
                "INSERT INTO rullst_ai_chat_messages (tenant_id, conversation_id, turn_sequence, role, content, created_at_epoch) VALUES ($1, $2, $3, $4, $5, $6)"
            }
            _ => {
                "INSERT INTO rullst_ai_chat_messages (tenant_id, conversation_id, turn_sequence, role, content, created_at_epoch) VALUES (?, ?, ?, ?, ?, ?)"
            }
        };
        let created_at = unix_timestamp();
        for (sequence, role, content) in [
            (revision - 1, "user", user),
            (revision, "assistant", assistant),
        ] {
            sqlx::query(insert_sql)
                .bind(&tenant.tenant_id)
                .bind(conversation.as_str())
                .bind(sequence)
                .bind(role)
                .bind(content)
                .bind(created_at)
                .execute(&mut *tx)
                .await
                .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        }
        tx.commit()
            .await
            .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        Ok(revision)
    }

    async fn delete_conversation(
        &self,
        tenant: &TenantContext,
        conversation: &ConversationId,
    ) -> Result<bool, ChatMemoryError> {
        let (messages_sql, session_sql) = match self.backend {
            SqlChatBackend::Postgres => (
                "DELETE FROM rullst_ai_chat_messages WHERE tenant_id = $1 AND conversation_id = $2",
                "DELETE FROM rullst_ai_chat_sessions WHERE tenant_id = $1 AND conversation_id = $2",
            ),
            SqlChatBackend::Mysql => (mysql::DELETE_MESSAGES, mysql::DELETE_SESSION),
            SqlChatBackend::Sqlite => (
                "DELETE FROM rullst_ai_chat_messages WHERE tenant_id = ? AND conversation_id = ?",
                "DELETE FROM rullst_ai_chat_sessions WHERE tenant_id = ? AND conversation_id = ?",
            ),
        };
        let mut tx = begin::begin(&self.pool, self.backend)
            .await
            .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        bind_key(
            sqlx::query(messages_sql),
            self.backend,
            tenant,
            conversation,
        )
        .execute(&mut *tx)
        .await
        .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        let deleted = bind_key(sqlx::query(session_sql), self.backend, tenant, conversation)
            .execute(&mut *tx)
            .await
            .map_err(|_| ChatMemoryError::StorageUnavailable)?
            .rows_affected()
            == 1;
        let kept = !deleted
            && self
                .stored_revision(&mut *tx, tenant, conversation)
                .await?
                .is_some();
        if kept {
            // The DELETE was stopped, as in `append_exchange`.
            return Err(ChatMemoryError::StorageUnavailable);
        }
        tx.commit()
            .await
            .map_err(|_| ChatMemoryError::StorageUnavailable)?;
        Ok(deleted)
    }
}

/// Binds the tenant and conversation key, twice for MySQL/MariaDB statements
/// built with `mysql_exact_key!`.
fn bind_key<'q>(
    query: Query<'q, Any, AnyArguments>,
    backend: SqlChatBackend,
    tenant: &TenantContext,
    conversation: &ConversationId,
) -> Query<'q, Any, AnyArguments> {
    let query = query
        .bind(tenant.tenant_id.as_str())
        .bind(conversation.as_str());
    if backend == SqlChatBackend::Mysql {
        query
            .bind(tenant.tenant_id.as_str())
            .bind(conversation.as_str())
    } else {
        query
    }
}

fn backend_from_url(database_url: &str) -> Result<SqlChatBackend, ChatMemoryError> {
    if database_url.starts_with("postgres://") || database_url.starts_with("postgresql://") {
        Ok(SqlChatBackend::Postgres)
    } else if database_url.starts_with("mysql://") {
        Ok(SqlChatBackend::Mysql)
    } else if database_url.starts_with("sqlite:") {
        Ok(SqlChatBackend::Sqlite)
    } else {
        Err(ChatMemoryError::InvalidConfiguration(
            "SQL chat memory requires a PostgreSQL, MySQL/MariaDB, or SQLite URL".to_string(),
        ))
    }
}

fn schema_sql(backend: SqlChatBackend) -> (&'static str, &'static str) {
    match backend {
        SqlChatBackend::Postgres => (
            "CREATE TABLE IF NOT EXISTS rullst_ai_chat_sessions (tenant_id VARCHAR(128) NOT NULL, conversation_id VARCHAR(128) NOT NULL, conversation_revision BIGINT NOT NULL DEFAULT 0, created_at_epoch BIGINT NOT NULL, PRIMARY KEY (tenant_id, conversation_id), CHECK (conversation_revision >= 0 AND MOD(conversation_revision, 2) = 0))",
            "CREATE TABLE IF NOT EXISTS rullst_ai_chat_messages (tenant_id VARCHAR(128) NOT NULL, conversation_id VARCHAR(128) NOT NULL, turn_sequence BIGINT NOT NULL, role VARCHAR(16) NOT NULL CHECK (role IN ('user', 'assistant')), content TEXT NOT NULL, created_at_epoch BIGINT NOT NULL, PRIMARY KEY (tenant_id, conversation_id, turn_sequence), FOREIGN KEY (tenant_id, conversation_id) REFERENCES rullst_ai_chat_sessions (tenant_id, conversation_id) ON DELETE CASCADE)",
        ),
        SqlChatBackend::Mysql => (mysql::SESSIONS_TABLE, mysql::MESSAGES_TABLE),
        SqlChatBackend::Sqlite => (
            "CREATE TABLE IF NOT EXISTS rullst_ai_chat_sessions (tenant_id TEXT NOT NULL, conversation_id TEXT NOT NULL, conversation_revision INTEGER NOT NULL DEFAULT 0 CHECK (conversation_revision >= 0 AND conversation_revision % 2 = 0), created_at_epoch INTEGER NOT NULL, PRIMARY KEY (tenant_id, conversation_id))",
            "CREATE TABLE IF NOT EXISTS rullst_ai_chat_messages (tenant_id TEXT NOT NULL, conversation_id TEXT NOT NULL, turn_sequence INTEGER NOT NULL, role TEXT NOT NULL CHECK (role IN ('user', 'assistant')), content TEXT NOT NULL, created_at_epoch INTEGER NOT NULL, PRIMARY KEY (tenant_id, conversation_id, turn_sequence), FOREIGN KEY (tenant_id, conversation_id) REFERENCES rullst_ai_chat_sessions (tenant_id, conversation_id) ON DELETE CASCADE)",
        ),
    }
}

#[cfg(test)]
mod tests;
