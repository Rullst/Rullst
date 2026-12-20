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
    let url_hostaddr = parsed
        .query_pairs()
        .find_map(|(key, value)| (key == "hostaddr").then(|| value.into_owned()));
    let environment_hostaddr = std::env::var("PGHOSTADDR").ok();
    let local = server_is_local(
        host,
        options.get_socket().is_some(),
        url_hostaddr.as_deref(),
        environment_hostaddr.as_deref(),
    );
    if !local {
        options = options.ssl_mode(PgSslMode::VerifyFull);
    }
    Ok(options
        .statement_cache_capacity(16)
        .disable_statement_logging())
}

/// Whether a connection with SQLx's parsed `host` and `socket` reaches a
/// server on this machine: the rule of `rullst_core::db::postgres_host`,
/// which this crate does not depend on (a test pins the two together).
///
/// A Unix socket decides first, as in SQLx, which ignores `hostaddr` for one.
/// Otherwise SQLx (since 0.9.1) connects to a `hostaddr` (the URL's, else an
/// IP address in `PGHOSTADDR`) and uses the host name only to name the
/// server, so that address decides; the host name decides only without one.
fn server_is_local(
    host: &str,
    socket: bool,
    url_hostaddr: Option<&str>,
    environment_hostaddr: Option<&str>,
) -> bool {
    if socket || host.starts_with('/') {
        return true;
    }
    let hostaddr: Option<std::net::IpAddr> = match url_hostaddr {
        Some(value) => value.parse().ok(),
        None => environment_hostaddr.and_then(|value| value.parse().ok()),
    };
    if let Some(address) = hostaddr {
        return address.is_loopback();
    }
    let host = host.trim_matches(['[', ']']);
    host == "localhost"
        || host
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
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
    fn a_socket_directory_is_local_whatever_the_addresses() {
        // `PGHOST=/var/run/postgresql` (or the socket SQLx finds for a URL
        // without a host) with `PGHOSTADDR` set: SQLx uses the socket.
        for (host, socket, url, environment) in [
            ("/var/run/postgresql", false, None, Some("192.0.2.10")),
            ("/var/run/postgresql", false, Some("192.0.2.10"), None),
            ("db.example", true, Some("192.0.2.10"), Some("192.0.2.10")),
        ] {
            assert!(
                server_is_local(host, socket, url, environment),
                "{host}, socket {socket}, hostaddr {url:?}, PGHOSTADDR {environment:?}"
            );
        }
    }

    #[test]
    fn pghostaddr_decides_only_without_a_url_hostaddr_and_only_as_an_ip_address() {
        for (host, url, environment, local) in [
            ("localhost", None, Some("192.0.2.10"), false),
            ("db.example", None, Some("127.0.0.1"), true),
            ("db.example", Some("::1"), Some("192.0.2.10"), true),
            ("localhost", Some("192.0.2.10"), Some("127.0.0.1"), false),
            // SQLx ignores a `PGHOSTADDR` that is not an IP address.
            ("localhost", None, Some("db.example"), true),
            ("db.example", None, Some("localhost"), false),
        ] {
            assert_eq!(
                server_is_local(host, false, url, environment),
                local,
                "{host}, hostaddr {url:?}, PGHOSTADDR {environment:?}"
            );
        }
    }

    /// Core's rule reads `PGHOSTADDR` itself, so this crate's copy is given
    /// the same value: the two agree whatever the environment of the test.
    #[test]
    fn the_rule_is_the_one_of_core() {
        let environment = std::env::var("PGHOSTADDR").ok();
        let hosts = [
            "localhost",
            "127.0.0.1",
            "127.0.0.2",
            "::1",
            "[::1]",
            "::ffff:127.0.0.1",
            "0.0.0.0",
            "db.example",
            "localhost.example",
            "LOCALHOST",
            "192.0.2.10",
            "2001:db8::1",
            "/var/run/postgresql",
            "/tmp",
            "",
        ];
        let hostaddrs = [
            None,
            Some("127.0.0.1"),
            Some("::1"),
            Some("::ffff:127.0.0.1"),
            Some("192.0.2.10"),
            Some("2001:db8::1"),
            Some("0.0.0.0"),
            Some("not-an-address"),
        ];
        for host in hosts {
            for socket in [false, true] {
                for hostaddr in hostaddrs {
                    assert_eq!(
                        server_is_local(host, socket, hostaddr, environment.as_deref()),
                        rullst_core::db::postgres_host::server_is_local(host, socket, hostaddr),
                        "host {host:?}, socket {socket}, hostaddr {hostaddr:?}"
                    );
                }
            }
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
