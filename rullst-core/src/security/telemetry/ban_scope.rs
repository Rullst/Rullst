//! The addresses a honeypot ban covers, named in its telemetry record.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// The range `HoneypotLayer` (in `rullst-security`) refuses after banning
/// `ip`, as text: an IPv4 address, also one that arrives IPv4-mapped,
/// IPv4-translated or under the well-known NAT64 prefix, or else the IPv6
/// /64 (`2001:db8:1:2::/64`). It follows that layer's ban key, whose tests
/// check that both agree; `None` for a value that is not an IP address.
pub(super) fn ban_scope(ip: &str) -> Option<String> {
    let ip: IpAddr = ip.parse().ok()?;
    Some(match ip.to_canonical() {
        IpAddr::V4(v4) => v4.to_string(),
        IpAddr::V6(v6) => match v6.segments() {
            [0x64, 0xff9b, 0, 0, 0, 0, ..] | [0, 0, 0, 0, 0xffff, 0, ..] => {
                let [.., a, b, c, d] = v6.octets();
                Ipv4Addr::new(a, b, c, d).to_string()
            }
            _ => {
                let prefix = u128::from(v6) & !(u128::from(u64::MAX));
                format!("{}/64", Ipv6Addr::from(prefix))
            }
        },
    })
}

#[cfg(test)]
mod tests {
    use super::ban_scope;

    #[test]
    fn a_scope_names_the_ipv4_address_or_the_ipv6_64() {
        assert_eq!(ban_scope("192.0.2.1").as_deref(), Some("192.0.2.1"));
        assert_eq!(ban_scope("::ffff:192.0.2.1").as_deref(), Some("192.0.2.1"));
        assert_eq!(
            ban_scope("::ffff:0:192.0.2.1").as_deref(),
            Some("192.0.2.1")
        );
        assert_eq!(
            ban_scope("64:ff9b::192.0.2.1").as_deref(),
            Some("192.0.2.1")
        );
        assert_eq!(
            ban_scope("2001:db8:1:2:3:4:5:6").as_deref(),
            Some("2001:db8:1:2::/64")
        );
        assert_eq!(ban_scope("64:ff9b:1::1").as_deref(), Some("64:ff9b:1::/64"));
        assert_eq!(ban_scope("unknown"), None);
    }
}
