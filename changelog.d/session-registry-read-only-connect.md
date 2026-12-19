### Fixed

- `rullst-auth`: `SessionRegistry::with_accounts_table` could not be used by a
  least-privilege database role. Its builder's `create_table` and `open` always
  run `CREATE TABLE IF NOT EXISTS` and `CREATE INDEX IF NOT EXISTS`, which
  PostgreSQL and MySQL refuse to a role without the privilege to create them,
  even when the table and indexes exist, and the failure was reported as
  `Unavailable`. The new `SessionRegistryBuilder::connect(pool)` checks that
  `rullst_auth_sessions` exists with the cascading foreign key without any
  DDL, and the builder reports a missing privilege as the new
  `SessionRegistryError::PermissionDenied` (PostgreSQL SQLSTATE `42501`;
  MySQL errors 1044, 1142, 1143 and 1227). `SessionRegistry::open`,
  `create_table` and `connect` are unchanged (#1017).
