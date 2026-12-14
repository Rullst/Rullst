//! Shared private PostgreSQL transport policy for privacy stores.

use sqlx::{
    ConnectOptions, Connection,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::{net::IpAddr, str::FromStr, time::Duration};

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

pub(crate) fn idle_ping_options(options: PgPoolOptions) -> PgPoolOptions {
    options
        .test_before_acquire(false)
        .before_acquire(|connection, metadata| {
            Box::pin(async move {
                Ok(keep_if_healthy(metadata.idle_for, async {
                    Connection::ping(connection).await.is_ok()
                })
                .await)
            })
        })
}

#[derive(Debug)]
pub(crate) enum PgOptionsError {
    InvalidConfiguration,
}

pub(crate) fn connection_options(url: &str) -> Result<PgConnectOptions, PgOptionsError> {
    if url.len() > 8192 || !(url.starts_with("postgres://") || url.starts_with("postgresql://")) {
        return Err(PgOptionsError::InvalidConfiguration);
    }
    // SQLx logs unknown query parameter values. Reject them before invoking its
    // parser so a misspelled password/token option cannot enter ordinary logs.
    let parsed = url::Url::parse(url).map_err(|_| PgOptionsError::InvalidConfiguration)?;
    let mut keys = std::collections::BTreeSet::new();
    if parsed.fragment().is_some()
        || parsed.query_pairs().any(|(key, _)| {
            !matches!(
                key.as_ref(),
                "sslmode"
                    | "ssl-mode"
                    | "sslrootcert"
                    | "ssl-root-cert"
                    | "ssl-ca"
                    | "sslcert"
                    | "ssl-cert"
                    | "sslkey"
                    | "ssl-key"
                    | "host"
                    | "hostaddr"
                    | "port"
                    | "dbname"
                    | "user"
                    | "password"
                    | "application_name"
                    | "statement-cache-capacity"
            ) || !keys.insert(key.into_owned())
        })
    {
        return Err(PgOptionsError::InvalidConfiguration);
    }
    let mut options =
        PgConnectOptions::from_str(url).map_err(|_| PgOptionsError::InvalidConfiguration)?;
    let host = options.get_host();
    let host = host
        .strip_prefix('[')
        .and_then(|host| host.strip_suffix(']'))
        .unwrap_or(host);
    let local = options.get_socket().is_some()
        || host.starts_with('/')
        || host == "localhost"
        || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback());
    if !local {
        options = options.ssl_mode(PgSslMode::VerifyFull);
    }
    Ok(options
        .statement_cache_capacity(16)
        .disable_statement_logging())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn urls_are_bounded_at_8192_bytes() {
        let prefix = "postgres://localhost/";
        let url = format!("{prefix}{}", "d".repeat(8192 - prefix.len()));
        assert!(connection_options(&url).is_ok());
        assert!(matches!(
            connection_options(&format!("{url}d")),
            Err(PgOptionsError::InvalidConfiguration)
        ));
    }

    #[test]
    fn a_unix_socket_keeps_the_requested_tls_mode() {
        let options = connection_options(
            "postgres://db.example.test/replay?host=/run/postgresql&sslmode=disable",
        )
        .unwrap();
        assert!(matches!(options.get_ssl_mode(), PgSslMode::Disable));
        let remote =
            connection_options("postgres://db.example.test/replay?sslmode=disable").unwrap();
        assert!(matches!(remote.get_ssl_mode(), PgSslMode::VerifyFull));
    }

    #[tokio::test]
    async fn non_orm_postgres_pool_pings_only_after_500ms_idle() {
        assert!(keep_if_healthy(Duration::from_millis(499), async { false }).await);
        assert!(!keep_if_healthy(Duration::from_millis(500), async { false }).await);
        assert!(keep_if_healthy(Duration::from_millis(500), async { true }).await);
        let pool = idle_ping_options(PgPoolOptions::new());
        assert!(!pool.get_test_before_acquire());
    }
}
