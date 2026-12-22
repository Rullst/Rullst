### Fixed

- A honeypot trap hit swept every record of the security telemetry store's
  ban table (up to 10,000) for expired bans, taking each `DashMap` shard's
  write lock in turn. Trap hits now sweep at most once per second; the
  dashboards' reads (`active_bans`, `active_banned_count`, `snapshot`) still
  sweep every time, and `is_banned` ignores an expired record either way.
