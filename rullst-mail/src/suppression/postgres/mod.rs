//! Shared PostgreSQL state for final pre-dispatch suppression checks.
mod connection;
mod operations;
mod storage;
mod types;

use super::*;
use sqlx::{PgPool, Postgres, Transaction};
pub use types::{PostgresSuppressionConfig, SuppressionKey};

/// Authoritative per-namespace suppression, without stored recipient addresses.
/// The host verifies tenant authority and provider signatures before ingestion.
#[derive(Clone)]
pub struct PostgresSuppressionStore {
    pool: PgPool,
    config: PostgresSuppressionConfig,
    key: SuppressionKey,
}

async fn bounded<T>(
    operation: impl std::future::Future<Output = Result<T, SuppressionError>>,
) -> Result<T, SuppressionError> {
    tokio::time::timeout(std::time::Duration::from_secs(10), operation)
        .await
        .map_err(|_| unavailable("operation deadline"))?
}

fn now() -> Result<i64, SuppressionError> {
    clock_seconds(super::unix_time()?)
}

pub(super) async fn keep_if_healthy(
    idle_for: std::time::Duration,
    ping: impl std::future::Future<Output = bool>,
) -> bool {
    if idle_for < std::time::Duration::from_millis(500) {
        true
    } else {
        ping.await
    }
}

pub(super) fn ping_when_idle(
    conn: &mut sqlx::PgConnection,
    meta: sqlx::pool::PoolConnectionMetadata,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<bool, sqlx::Error>> + Send + '_>> {
    Box::pin(async move {
        Ok(keep_if_healthy(meta.idle_for, async {
            sqlx::Connection::ping(conn).await.is_ok()
        })
        .await)
    })
}

/// Accepts a Unix time in `1..=i64::MAX - 300`, so the future-skew allowance
/// cannot overflow.
fn clock_seconds(value: u64) -> Result<i64, SuppressionError> {
    i64::try_from(value)
        .ok()
        .filter(|value| *value > 0 && *value <= i64::MAX - 300)
        .ok_or(SuppressionError::InvalidConfiguration("server clock"))
}

#[cfg(test)]
mod tests;
