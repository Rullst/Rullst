//! Driver-neutral schema and mutation contracts.
//!
//! `driver_contract_sqlite` runs these checks locally; the live PostgreSQL,
//! MySQL and MariaDB matrices run the same functions against real servers.
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod aggregate_counts;
mod atomic_counters;
mod bulk_delete;
mod cancelled_begin;
mod column_modifiers;
mod column_types;
mod constraint_violations;
mod dirty_tracking;
mod ended_transactions;
mod id_only_rows;
mod jiff_temporal;
mod missing_rows;
mod nested_transaction;
mod offset_paging;
mod own_transaction_savepoints;
mod qualified_scopes;
mod save_commit_failures;
mod save_paths;
mod save_recorder;
mod schema_constraints;
mod search_relevance;
mod soft_delete_lifecycle;
mod temporal;
mod timestamps;
mod typed_transaction_errors;
mod wide_values;

/// Runs every driver-neutral contract against the initialized ORM.
pub async fn exercise() {
    timestamps::exercise().await;
    bulk_delete::exercise().await;
    soft_delete_lifecycle::exercise().await;
    nested_transaction::exercise().await;
    column_types::exercise().await;
    column_modifiers::exercise().await;
    aggregate_counts::exercise().await;
    offset_paging::exercise().await;
    missing_rows::exercise().await;
    id_only_rows::exercise().await;
    search_relevance::exercise().await;
    qualified_scopes::exercise().await;
    atomic_counters::exercise().await;
    dirty_tracking::exercise().await;
    constraint_violations::exercise().await;
    typed_transaction_errors::exercise().await;
    schema_constraints::exercise().await;
    temporal::exercise().await;
    jiff_temporal::exercise().await;
    wide_values::exercise().await;
    save_paths::exercise().await;
    save_commit_failures::exercise().await;
    own_transaction_savepoints::exercise().await;
    cancelled_begin::exercise().await;
    ended_transactions::exercise().await;
}
