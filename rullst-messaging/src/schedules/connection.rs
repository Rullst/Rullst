use super::*;
use sqlx::{
    ConnectOptions,
    postgres::{PgConnectOptions, PgPoolOptions, PgSslMode},
};
use std::{str::FromStr, time::Duration};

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

fn ping_idle_connection(
    conn: &mut sqlx::PgConnection,
    meta: sqlx::pool::PoolConnectionMetadata,
) -> std::pin::Pin<
    Box<dyn std::future::Future<Output = std::result::Result<bool, sqlx::Error>> + Send + '_>,
> {
    Box::pin(async move {
        Ok(keep_if_healthy(meta.idle_for, async {
            sqlx::Connection::ping(conn).await.is_ok()
        })
        .await)
    })
}

fn options(value: &str) -> Result<PgConnectOptions> {
    let invalid = || RecurringError::InvalidInput("database URL");
    if value.len() > 8192
        || !(value.starts_with("postgres://") || value.starts_with("postgresql://"))
    {
        return Err(invalid());
    }
    let parsed = url::Url::parse(value).map_err(|_| invalid())?;
    let mut seen = std::collections::BTreeSet::new();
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
            ) || !seen.insert(key.into_owned())
        })
    {
        return Err(invalid());
    }
    let mut options = PgConnectOptions::from_str(value).map_err(|_| invalid())?;
    let host = options.get_host().trim_matches(['[', ']']);
    let local = options.get_socket().is_some()
        || host.starts_with('/')
        || match host_address(&parsed) {
            // SQLx connects to `hostaddr`; the host name only names the server.
            Some(address) => address.is_loopback(),
            None => {
                host == "localhost"
                    || host
                        .parse::<std::net::IpAddr>()
                        .is_ok_and(|ip| ip.is_loopback())
            }
        };
    if !local {
        options = options.ssl_mode(PgSslMode::VerifyFull);
    }
    Ok(options
        .statement_cache_capacity(16)
        .disable_statement_logging())
}

/// The address SQLx (since 0.9.1) opens its TCP connection to in place of the
/// host name: the URL's `hostaddr`, else `PGHOSTADDR`, as SQLx reads them. The
/// host name then only names the server for TLS, so this address decides
/// whether the server is local.
fn host_address(url: &url::Url) -> Option<std::net::IpAddr> {
    match url.query_pairs().find(|(key, _)| key == "hostaddr") {
        Some((_, value)) => value.parse().ok(),
        None => std::env::var("PGHOSTADDR")
            .ok()
            .and_then(|value| value.parse().ok()),
    }
}

pub(super) async fn open(value: &str) -> Result<PgPool> {
    PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(5))
        .test_before_acquire(false)
        .before_acquire(ping_idle_connection)
        .after_connect(|connection, _| {
            Box::pin(async move {
                for statement in [
                    "SET search_path = public, pg_temp",
                    "SET application_name = 'rullst-messaging-recurring-v1'",
                    "SET synchronous_commit = on",
                    "SET statement_timeout = '5s'",
                    "SET lock_timeout = '5s'",
                    "SET idle_in_transaction_session_timeout = '5s'",
                ] {
                    sqlx::query(statement).execute(&mut *connection).await?;
                }
                Ok(())
            })
        })
        .connect_with(options(value)?)
        .await
        .map_err(|_| RecurringError::Storage)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn remote_effective_host_requires_verified_tls_and_unknown_options_are_redacted() {
        for value in [
            "postgres://db.example/mail?sslmode=disable",
            "postgres://localhost/mail?hostaddr=192.0.2.10",
            "postgres://localhost/mail?host=db.example",
        ] {
            assert!(matches!(
                options(value).unwrap().get_ssl_mode(),
                PgSslMode::VerifyFull
            ));
        }
        for value in [
            "sqlite:mail",
            "postgres://db.example/mail?secret_typo=fixture",
            "postgres://db.example/mail?host=a&host=b",
            "postgres://db.example/mail#fragment",
        ] {
            assert!(matches!(
                options(value),
                Err(RecurringError::InvalidInput("database URL"))
            ));
        }
    }

    #[test]
    fn each_local_host_form_keeps_its_tls_mode() {
        for value in [
            "postgres://db.example/mail?host=/var/run/postgresql",
            "postgres://localhost/mail",
            "postgres://127.0.0.1/mail",
            "postgres://[::1]/mail",
            // SQLx connects to a loopback `hostaddr`; the name is only for TLS.
            "postgres://db.example/mail?hostaddr=::1",
        ] {
            assert!(
                !matches!(
                    options(value).unwrap().get_ssl_mode(),
                    PgSslMode::VerifyFull
                ),
                "{value}"
            );
        }
    }

    #[test]
    fn urls_are_bounded_at_exactly_8_kib() {
        let prefix = "postgres://localhost/";
        let longest = format!("{prefix}{}", "d".repeat(8_192 - prefix.len()));
        assert_eq!(longest.len(), 8_192);
        assert!(options(&longest).is_ok());
        assert!(matches!(
            options(&format!("{longest}d")),
            Err(RecurringError::InvalidInput("database URL"))
        ));
    }

    #[tokio::test]
    async fn non_orm_postgres_pool_skips_per_acquire_ping() {
        assert!(keep_if_healthy(Duration::from_millis(499), async { false }).await);
        assert!(!keep_if_healthy(Duration::from_millis(500), async { false }).await);
        assert!(keep_if_healthy(Duration::from_millis(500), async { true }).await);
        let pool = PgPoolOptions::new()
            .test_before_acquire(false)
            .before_acquire(ping_idle_connection);
        assert!(!pool.get_test_before_acquire());
    }
}
