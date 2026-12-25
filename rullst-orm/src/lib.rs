//! Active Record models, a typed query builder, schema migrations and managed
//! transactions on SQLx for SQLite, PostgreSQL and MySQL/MariaDB, with opt-in
//! Redis, search, pgvector and document stores.
//!
//! **Maturity: Core**
//! ([tiers](https://rullst.github.io/Rullst/book/maturity.html)). The optional
//! store adapters document their own validation boundaries.
//!
//! The crate enables no database driver by default (since 13.0.0-alpha.3).
//! Choose `strict-sqlite`, `strict-postgres` or `strict-mysql`, or
//! `drivers-all` for all three on SQLx's `Any` pool; without one,
//! [`Orm::init`] returns an error that names the feature to enable. Other
//! features add integrations: `redis`, `scout-http`, `pgvector`, `ai`,
//! `turso` and `surrealdb`. docs.rs builds this page with
//! `drivers-all` and every integration, and labels each item with the features
//! it needs; a `strict-*` profile changes the pool and database type aliases to
//! that backend's SQLx types.
//!
//! Start with the [`Orm`](struct@Orm) pool, `#[derive(Orm)]`,
//! [`schema::Schema`] and [`Orm::transaction`]. `#[derive(Orm)]` also
//! implements [`FromRow`](trait@FromRow) (since 13.0.0-alpha.4, so do not
//! derive it as well), and the code it generates reaches SQLx, `tokio` and
//! `tracing` through this crate: a model needs no other dependency, and the
//! build compiles no SQLx macro crate. The
//! [README](https://github.com/Rullst/Rullst/blob/main/rullst-orm/README.md)
//! and the [ORM guide](https://rullst.github.io/Rullst/book/crates/orm.html)
//! have a quick start and the query, transaction and security boundaries.
//!
//! # Reporting problems
//!
//! If this crate does not behave as documented, open an issue at
//! <https://github.com/Rullst/Rullst/issues/new/choose> with the Rullst version,
//! enabled features, platform and a minimal reproduction, without secrets or
//! private data. Report security vulnerabilities privately as described in
//! [`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md),
//! never in a public issue.
#![cfg_attr(docsrs, feature(doc_cfg))]
// `println!` and `eprintln!` panic when the stream fails, as when the program
// that read it has exited.
#![cfg_attr(not(test), deny(clippy::print_stdout, clippy::print_stderr))]

pub use sqlx;

/// The `jiff` crate that the date/time types ([`Timestamp`], [`DateTime`],
/// [`Date`], [`Time`]) wrap, so an application uses the same version.
pub use jiff;

/// Auto-Healing Database Migrations & SQL Interceptor (Milestone 21).
pub mod auto_healing;

#[cfg(not(any(
    feature = "strict-postgres",
    feature = "strict-mysql",
    feature = "strict-sqlite"
)))]
pub use sqlx::AnyPool as RullstPool;

#[cfg(not(any(
    feature = "strict-postgres",
    feature = "strict-mysql",
    feature = "strict-sqlite"
)))]
pub use sqlx::any::AnyPoolOptions as RullstPoolOptions;

#[cfg(feature = "strict-postgres")]
pub use sqlx::PgPool as RullstPool;

#[cfg(feature = "strict-postgres")]
pub use sqlx::postgres::PgPoolOptions as RullstPoolOptions;

#[cfg(all(feature = "strict-mysql", not(feature = "strict-postgres")))]
pub use sqlx::MySqlPool as RullstPool;

#[cfg(all(feature = "strict-mysql", not(feature = "strict-postgres")))]
pub use sqlx::mysql::MySqlPoolOptions as RullstPoolOptions;

#[cfg(all(
    feature = "strict-sqlite",
    not(feature = "strict-postgres"),
    not(feature = "strict-mysql")
))]
pub use sqlx::SqlitePool as RullstPool;

#[cfg(all(
    feature = "strict-sqlite",
    not(feature = "strict-postgres"),
    not(feature = "strict-mysql")
))]
pub use sqlx::sqlite::SqlitePoolOptions as RullstPoolOptions;

// Used by the code that `#[derive(Orm)]` and `#[derive(Enum)]` generate;
// `_sqlx` also by `rullst-nexus` and `rullst-studio`.
#[doc(hidden)]
pub use async_stream as _async_stream;
#[doc(hidden)]
pub use futures as _futures;
#[doc(hidden)]
pub use serde as _serde;
#[doc(hidden)]
pub use serde_json as _serde_json;
#[doc(hidden)]
pub use sqlx as _sqlx;
#[doc(hidden)]
pub use tokio as _tokio;
#[doc(hidden)]
pub use tracing as _tracing;

#[cfg(feature = "pgvector")]
#[doc(hidden)]
pub use pgvector as _pgvector;

#[cfg(feature = "redis")]
#[doc(hidden)]
pub use redis as _redis;

pub mod admin;
pub mod audit;
pub mod collection;
mod console;
pub mod database;
pub mod db;
mod enum_codecs;
pub mod error;
pub mod intent;
#[cfg(any(
    feature = "redis",
    feature = "turso",
    feature = "scout-http",
    feature = "surrealdb"
))]
mod loopback;
// Found by the compiler when a derived method is missing.
#[cfg(not(all(feature = "redis", feature = "ai")))]
#[doc(hidden)]
pub mod missing_feature;
pub mod outbox;
pub mod policy;
pub mod polyglot;
pub mod pool;
pub mod post_commit;
pub mod privacy;
#[cfg(feature = "redis")]
pub mod query_cache;
pub mod raw;
#[cfg(feature = "redis")]
pub mod redis_data;
#[cfg(feature = "redis")]
mod redis_tls;
pub mod replica;
pub mod repository;
pub mod resource;
pub mod schema;
pub mod scout;
pub mod snapshot;
// Used by `#[derive(Orm)]`.
#[doc(hidden)]
pub mod telemetry;
pub mod temporal;
pub mod tenant;
pub mod types;
pub mod value;

#[cfg(test)]
mod tests;

// Re-exports
/// SQLx's database error type exposed for `#[derive(Orm)]` and raw queries.
pub use _sqlx::Error as SqlxError;
/// SQLx's row-decoding trait, which `#[derive(Orm)]` implements for each
/// model. This crate does not enable SQLx's derive macros; a struct that is
/// not a model can implement it by hand, or derive it with `sqlx::FromRow`
/// after enabling SQLx's `derive` feature in the application's manifest.
pub use _sqlx::FromRow;
/// SQLx's row trait for reading columns from raw database queries.
pub use _sqlx::Row;
pub use admin::dashboard_html;
pub use async_trait::async_trait;
pub use collection::RullstCollection;
pub use database::RullstDatabase;
/// Active SQLx transaction bound to [`RullstDatabase`].
pub use db::Transaction;
pub use error::RullstError as Error;
pub use intent::IntentAnalyzer;
pub use outbox::{ClaimedOutboxEvent, EnqueuedOutboxEvent, Outbox, OutboxMigration};
#[cfg(feature = "pgvector")]
pub use pgvector::Vector;
pub use policy::Policy;
pub use polyglot::{
    Backend, BackendCapabilities, Capability, CollectionName, DocumentEntry, DocumentId,
    DocumentInventory, DocumentPage, DocumentRecoveryBinding, DocumentRecoveryError,
    DocumentRecoveryKey, DocumentRecoveryPolicy, DocumentRecoveryReport, DocumentRepository,
    EncryptedDocumentSnapshot, MockDocumentStore, PolyglotError, export_document_snapshot,
    restore_document_snapshot,
};
// `Pool::begin` whose `BEGIN` survives a cancelled caller, as in
// `Orm::begin_transaction`. Used by `rullst-nexus`, `rullst-studio` and
// `rullst-capital`.
#[doc(hidden)]
pub use pool::begin_on as __begin_on;
// The same after a `SET TRANSACTION`. Used by `rullst-capital`.
#[doc(hidden)]
pub use pool::begin_on_with as __begin_on_with;
// The `after_release` hook of an `Orm::init*` pool, for a pool that a Rullst
// crate opens itself for MySQL or MariaDB. Used by `rullst-capital` and
// `rullst-ai`.
#[doc(hidden)]
pub use pool::settle_on_release as __settle_on_release;
// Used by `#[derive(Orm)]`.
#[doc(hidden)]
pub use console::__stdout_line;
// Used by `#[derive(Orm)]`.
#[doc(hidden)]
pub use pool::portable_subquery;
// Used by `#[derive(Orm)]`.
#[doc(hidden)]
pub use pool::raw_fragment;
pub use pool::{
    Orm, OrmConfig, PaginationResult, RagContext, RullstModel, Seeder, SqliteJournalMode,
    is_lazy_loading_prevented, prevent_lazy_loading, replace_placeholders,
};
pub use post_commit::{ModelCommittedEvent, ModelOperation, after_commit};
pub use privacy::{ComplianceModel, PrivacyReport, SecretString};
#[cfg(feature = "redis")]
pub use redis_data::{
    RedisDataConfig, RedisDataKey, RedisDataStore, RedisField, RedisMember, RedisScanLimit,
    RedisStructure, RedisStructuresRepository, RedisValue, ScoredRedisMember,
};
pub use replica::ReplicaPool;
pub use repository::{GenericRepository, Repository};
pub use resource::{ApiResource, JsonResource, ResourceCollection};
pub use rullst_orm_macros::{Enum, Nexus, Orm, PersonalData, TursoModel, test};
pub use schema::{DatabaseEnum, JoinClause, SubqueryBuilder};
#[cfg(feature = "scout-http")]
pub use scout::{AlgoliaEngine, ElasticsearchEngine, MeilisearchEngine};
pub use scout::{MockSearchEngine, SearchEngine, get_search_engine, set_search_engine};
pub use snapshot::RowSnapshot;
pub use temporal::{Date, DateTime, Time, Timestamp};
pub use tenant::{get_tenant_id, with_tenant};
pub use types::Json;
pub use value::RullstValue;

// Used by `#[derive(Orm)]`.
#[doc(hidden)]
#[path = "transaction_access.rs"]
pub mod __transaction_access;
mod transaction_health;

// Used by `#[derive(Orm)]`.
#[doc(hidden)]
#[path = "eager_limit.rs"]
pub mod __eager_limit;

// Used by `#[derive(Orm)]`.
#[doc(hidden)]
#[path = "relation_key.rs"]
pub mod __relation_key;

// Used by `#[derive(Orm)]`.
#[doc(hidden)]
#[path = "bind_field.rs"]
pub mod __bind_field;

// Used by `#[derive(Nexus)]`, through `rullst-nexus`.
#[doc(hidden)]
#[path = "field_kind.rs"]
pub mod __field_kind;

tokio::task_local! {
    // The transaction that `Orm::transaction` scopes; generated model code and
    // `execute_query!`/`dispatch_executor!` join it.
    // Used by `#[derive(Orm)]` and `#[rullst_orm::test]`.
    #[doc(hidden)]
    pub static CURRENT_TX: std::sync::Arc<tokio::sync::Mutex<Option<crate::db::Transaction<'static>>>>;
}

/// Serializes SQLite tests generated by `#[rullst_orm::test]` within one test
/// process. SQLite schema changes can otherwise race with another sandbox
/// transaction and fail nondeterministically with `SQLITE_LOCKED`.
// Used by `#[rullst_orm::test]`.
#[doc(hidden)]
pub static TEST_SANDBOX_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[macro_export]
macro_rules! execute_query {
    ($query:expr, $method:ident, $pool_fn:ident) => {
        $crate::execute_query!(@ensure ensure_open_for_application, $query, $method, $pool_fn)
    };
    // The ORM's own statements, which never end a transaction.
    (@orm $query:expr, $method:ident, $pool_fn:ident) => {
        $crate::execute_query!(@ensure ensure_open_for_statement, $query, $method, $pool_fn)
    };
    (@ensure $ensure:ident, $query:expr, $method:ident, $pool_fn:ident) => {{
        $crate::__transaction_access::ensure_allowed()?;
        if let Ok(tx_arc) = $crate::CURRENT_TX.try_with(|tx| tx.clone()) {
            let mut tx_guard = tx_arc.lock().await;
            if let Some(tx) = tx_guard.as_mut() {
                $crate::__transaction_access::$ensure(tx).await?;
                let result = $query.$method(&mut **tx).await;
                $crate::__transaction_access::note_managed_result(&result);
                result
            } else {
                let pool = $crate::Orm::$pool_fn()?;
                $query.$method(pool).await
            }
        } else {
            let pool = $crate::Orm::$pool_fn()?;
            $query.$method(pool).await
        }
    }};
}

#[macro_export]
macro_rules! dispatch_executor {
    ($pool_fn:ident, |$executor:ident| $e:expr) => {
        $crate::dispatch_executor!(@ensure ensure_open_for_application, $pool_fn, |$executor| $e)
    };
    // The ORM's own statements, which never end a transaction.
    (@orm $pool_fn:ident, |$executor:ident| $e:expr) => {
        $crate::dispatch_executor!(@ensure ensure_open_for_statement, $pool_fn, |$executor| $e)
    };
    (@ensure $ensure:ident, $pool_fn:ident, |$executor:ident| $e:expr) => {{
        $crate::__transaction_access::ensure_allowed()?;
        if let Ok(tx_arc) = $crate::CURRENT_TX.try_with(|tx| tx.clone()) {
            let mut tx_guard = tx_arc.lock().await;
            if let Some(tx) = tx_guard.as_mut() {
                $crate::__transaction_access::$ensure(tx).await?;
                let $executor = &mut **tx;
                $e
            } else {
                let $executor = $crate::Orm::$pool_fn()?;
                $e
            }
        } else {
            let $executor = $crate::Orm::$pool_fn()?;
            $e
        }
    }};
}
