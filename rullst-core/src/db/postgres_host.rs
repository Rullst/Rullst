//! Whether a PostgreSQL connection reaches a server on this machine, for the
//! stores that require verified TLS (`sslmode=verify-full`) for any other
//! server: the mail suppression list, recurring message schedules, the shared
//! passkey ceremony store and the account recovery store. `rullst-privacy`,
//! which does not depend on Core, applies the same rule itself.
//!
//! SQLx (since 0.9.1) opens its TCP connection to `hostaddr` when the URL or
//! the `PGHOSTADDR` environment variable sets one, and keeps the host name
//! only to name the server for TLS. That address therefore decides; the host
//! name decides only without one. A Unix socket is always local.

use std::net::IpAddr;

/// Whether a connection with SQLx's parsed `host` and `socket`, and the
/// `hostaddr` value of the URL it was parsed from, reaches a server on this
/// machine. Without a URL `hostaddr`, `PGHOSTADDR` is read as SQLx reads it.
pub fn server_is_local(host: &str, socket: bool, url_hostaddr: Option<&str>) -> bool {
    let environment = std::env::var("PGHOSTADDR").ok();
    is_local(host, socket, hostaddr(url_hostaddr, environment.as_deref()))
}

/// The address SQLx connects to instead of the host name: the URL's value
/// (which SQLx refuses unless it is an IP address), else a `PGHOSTADDR` that
/// is one (SQLx ignores any other).
fn hostaddr(url: Option<&str>, environment: Option<&str>) -> Option<IpAddr> {
    match url {
        Some(value) => value.parse().ok(),
        None => environment.and_then(|value| value.parse().ok()),
    }
}

fn is_local(host: &str, socket: bool, hostaddr: Option<IpAddr>) -> bool {
    if socket || host.starts_with('/') {
        return true;
    }
    if let Some(address) = hostaddr {
        return address.is_loopback();
    }
    let host = host.trim_matches(['[', ']']);
    host == "localhost" || host.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

#[cfg(test)]
mod tests {
    use super::{hostaddr, is_local, server_is_local};

    #[test]
    fn a_hostaddr_decides_over_the_host_name() {
        assert!(!server_is_local("localhost", false, Some("192.0.2.10")));
        assert!(server_is_local("db.example", false, Some("127.0.0.1")));
        assert!(server_is_local("db.example", false, Some("::1")));
        assert!(!is_local("127.0.0.1", false, "192.0.2.10".parse().ok()));
    }

    #[test]
    fn without_a_hostaddr_the_host_name_decides() {
        for host in ["localhost", "127.0.0.1", "[::1]", "::1"] {
            assert!(is_local(host, false, None), "{host}");
        }
        for host in [
            "db.example",
            "192.0.2.10",
            "[2001:db8::1]",
            "localhost.example",
        ] {
            assert!(!is_local(host, false, None), "{host}");
        }
    }

    #[test]
    fn a_unix_socket_is_local_whatever_the_addresses() {
        assert!(is_local("db.example", true, "192.0.2.10".parse().ok()));
        assert!(is_local(
            "/run/postgresql",
            false,
            "192.0.2.10".parse().ok()
        ));
    }

    #[test]
    fn the_url_hostaddr_overrides_pghostaddr_and_only_ip_addresses_count() {
        let remote = "192.0.2.10".parse().ok();
        let loopback = "127.0.0.1".parse().ok();
        assert_eq!(hostaddr(Some("127.0.0.1"), Some("192.0.2.10")), loopback);
        assert_eq!(hostaddr(None, Some("192.0.2.10")), remote);
        assert_eq!(hostaddr(None, Some("db.example")), None);
        assert_eq!(hostaddr(None, None), None);
    }
}
