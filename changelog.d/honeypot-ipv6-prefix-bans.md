### Security

- `HoneypotLayer` bans the whole IPv6 /64 of a peer that hits a trap, as the
  rate limiters key IPv6 peers, and a peer that arrives IPv4-mapped
  (`::ffff:192.0.2.10`) shares its IPv4 address's ban. Before, a ban covered
  the exact address, so a client rotating addresses inside its /64 was never
  refused after the first hit. Clients that share one /64 now share its ban,
  including proxies or load balancer nodes numbered from one /64 when the
  application sees their addresses. Peers under the well-known NAT64 prefix
  `64:ff9b::/96` or in the IPv4-translated form (`::ffff:0:a.b.c.d`) are
  banned per embedded IPv4 address; a translator on any other prefix puts its
  IPv4 clients in one /64.
  Behind a reverse proxy, set `[security] trusted_proxies`; behind a
  stateless translator on any other prefix, do not mount `HoneypotLayer`.
  `HoneypotState::is_banned` and `ban_ip` use the same keys; telemetry still
  records the exact address, and its ban record (`reason`) and the `warn`
  line name the range the ban covers.
