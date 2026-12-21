### Security

- `HoneypotLayer` bans the whole IPv6 /64 of a peer that hits a trap, as the
  rate limiters key IPv6 peers, and a peer that arrives IPv4-mapped
  (`::ffff:192.0.2.10`) shares its IPv4 address's ban. Before, a ban covered
  the exact address, so a client rotating addresses inside its /64 was never
  refused after the first hit, and its hits could evict other clients' bans
  from a full ban list. Clients that share one /64 now share its ban.
  `HoneypotState::is_banned` and `ban_ip` use the same keys; telemetry still
  records the exact address.
