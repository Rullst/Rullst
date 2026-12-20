### Fixed

- `rullst-auth`: `SessionRegistryError::Unavailable` discarded the database
  error behind it, so the logs did not say why sign-in and session checks
  failed. The registry now logs a `warn` event (target
  `rullst_auth::session_registry`) with the error's kind, the database's error
  code (the SQLSTATE on PostgreSQL and MySQL, the extended result code on
  SQLite) and the I/O error kind; never its message, SQL text, bound values or
  connection settings.
