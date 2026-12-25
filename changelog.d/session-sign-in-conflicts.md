### Fixed

- `MySqlSessionRegistry` repeats a sign-in or a revocation that MySQL or
  MariaDB refused because of a concurrent one (a deadlock, or "Record has
  changed since last read"), up to ten times. It answered
  `SessionRegistryError::Unavailable` before. Since 13.1.0-rc.1, two sign-ins
  at the same moment on an account that already had 50 sessions met this
  nearly every time on MariaDB with `innodb_snapshot_isolation=ON`, the
  default since 11.6.2.
