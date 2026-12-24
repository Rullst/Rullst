//! SQLx pool settings shared by `quota-sql` and `webhook-sql`.

use rullst_orm::sqlx::{Connection, any::AnyPoolOptions};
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

pub(crate) fn apply_liveness(options: AnyPoolOptions, ping_idle: bool) -> AnyPoolOptions {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn non_orm_pools_skip_acquire_pings_and_ping_idle_remote_connections() {
        assert!(keep_if_healthy(Duration::from_millis(499), async { false }).await);
        assert!(!keep_if_healthy(Duration::from_millis(500), async { false }).await);
        assert!(keep_if_healthy(Duration::from_millis(500), async { true }).await);

        let local = apply_liveness(AnyPoolOptions::new(), false);
        assert!(!local.get_test_before_acquire());

        let remote = apply_liveness(AnyPoolOptions::new(), true);
        assert!(!remote.get_test_before_acquire());
    }
}
