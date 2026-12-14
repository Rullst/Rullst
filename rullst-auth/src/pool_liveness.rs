//! SQLx pool liveness helpers for `rullst-auth` stores outside `rullst-orm`.

use sqlx::{Connection, Database, pool::PoolOptions};
use std::time::Duration;

const IDLE_PING_AFTER: Duration = Duration::from_millis(500);

pub(crate) fn needs_idle_ping(idle_for: Duration) -> bool {
    idle_for >= IDLE_PING_AFTER
}

pub(crate) fn idle_ping_options<DB: Database>(
    options: PoolOptions<DB>,
    ping_idle: bool,
) -> PoolOptions<DB> {
    let options = options.test_before_acquire(false);
    if ping_idle {
        options.before_acquire(|connection, metadata| {
            Box::pin(async move {
                Ok(!needs_idle_ping(metadata.idle_for)
                    || Connection::ping(connection).await.is_ok())
            })
        })
    } else {
        options
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_orm_pools_skip_acquire_pings_and_ping_idle_connections() {
        assert!(!needs_idle_ping(Duration::from_millis(499)));
        assert!(needs_idle_ping(Duration::from_millis(500)));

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
