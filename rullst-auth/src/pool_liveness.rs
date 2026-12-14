//! SQLx pool liveness helpers for `rullst-auth` stores outside `rullst-orm`.

use sqlx::{Connection, Database, pool::PoolOptions};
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

pub(crate) fn idle_ping_options<DB: Database>(
    options: PoolOptions<DB>,
    ping_idle: bool,
) -> PoolOptions<DB> {
    let options = options.test_before_acquire(false);
    if ping_idle {
        options.before_acquire(|connection, metadata| {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn non_orm_pools_skip_acquire_pings_and_ping_idle_connections() {
        assert!(keep_if_healthy(Duration::from_millis(499), async { false }).await);
        assert!(!keep_if_healthy(Duration::from_millis(500), async { false }).await);
        assert!(keep_if_healthy(Duration::from_millis(500), async { true }).await);

        #[cfg(any(feature = "recovery-sqlite", feature = "recovery-postgres"))]
        {
            let local = idle_ping_options(sqlx::any::AnyPoolOptions::new(), false);
            assert!(!local.get_test_before_acquire());

            let remote = idle_ping_options(sqlx::any::AnyPoolOptions::new(), true);
            assert!(!remote.get_test_before_acquire());
        }

        #[cfg(feature = "passkey-postgres")]
        {
            let pg = idle_ping_options(sqlx::postgres::PgPoolOptions::new(), true);
            assert!(!pg.get_test_before_acquire());
        }
    }
}
