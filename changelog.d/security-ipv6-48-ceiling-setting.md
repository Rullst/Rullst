### Added

- `rullst_security::rate_limit_middleware`: the ceiling that all IPv6
  clients of one /48 share is configurable, which removes the 13.1.0-rc.1
  known limitation that it was fixed. Set `rate_limit_ipv6_48_per_minute`
  under `[security]` in `Rullst.toml` (Core's
  `SecurityConfig::rate_limit_ipv6_48_per_minute`), or build a
  `PeerRateLimiter` with `try_with_ipv6_48_per_minute` (or
  `from_security_config`) and mount it with `peer_rate_limit_middleware`.
  The default stays 480 requests per minute, so nothing changes for an
  application that sets nothing. Accepted values are 120 (the per-client
  limit, which stays fixed) to 4,096, which keeps one /48 to about half of
  the 16,384-key per-client table; a `Server` refuses to start outside that
  range with an error naming the setting, and the builder returns the new
  `RateLimitError::Ipv6PrefixCeilingOutOfRange`. The ceiling cannot be
  turned off. `rate_limit_middleware` reads the setting from
  `RullstConfig::global()` at the first request it handles; without a
  `Server`, publish the configuration with `RullstConfig::set_global` first.
  `cargo rullst deploy:doctor` knows the new key.
