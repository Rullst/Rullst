//! SQLx pool liveness settings shared by `quota-sql` and `webhook-sql`.

use rullst_orm::sqlx::{Connection, any::AnyPoolOptions};
use std::time::Duration;

const IDLE_PING_AFTER: Duration = Duration::from_millis(500);

pub(crate) fn needs_idle_ping(idle_for: Duration) -> bool {
    idle_for >= IDLE_PING_AFTER
}

pub(crate) fn apply_liveness(options: AnyPoolOptions, ping_idle: bool) -> AnyPoolOptions {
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
    fn non_orm_pools_skip_acquire_pings_and_ping_idle_remote_connections() {
        assert!(!needs_idle_ping(Duration::from_millis(499)));
        assert!(needs_idle_ping(Duration::from_millis(500)));

        let local = apply_liveness(AnyPoolOptions::new(), false);
        assert!(!local.get_test_before_acquire());

        let remote = apply_liveness(AnyPoolOptions::new(), true);
        assert!(!remote.get_test_before_acquire());
    }
}
