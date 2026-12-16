### Fixed

- `rullst-studio` (`/studio/sql`, new in 13.1, never released): the read-only
  guard could be passed with text it did not model. On SQLite, `SELECT 1 AS
  ["]; COMMIT; DELETE FROM users; SELECT 1 AS ["]` was approved, all four
  statements ran and the `DELETE` was committed: SQLite quotes identifiers
  with `[...]`, the guard read the `"` as the start of a string, SQLite had no
  read-only transaction and the failed rollback was ignored. Studio no longer
  relies on the guard alone. An approved statement now runs on a SQLite
  connection of its own, opened read-only with `PRAGMA query_only`, and on
  PostgreSQL, MySQL and MariaDB in a transaction that starts read-only, on a
  pooled connection that is closed afterwards instead of returning to the
  application's pool. Text containing `;` is refused before it reaches a
  database, SQLite and PostgreSQL receive the statement inside `SELECT * FROM
  (...) LIMIT 201`, and a rollback that fails answers `500`.
- `rullst-studio` (`/studio/sql`, new in 13.1, never released): the guard
  (`validate_read_only_sql`) now refuses what it does not model, so it refuses
  SQL it accepted before: a semicolon anywhere, inside a quoted literal too
  (one at the very end is still dropped); `[`, `]` and a backslash anywhere,
  inside a quoted literal too; a `$` that is not a numbered parameter such as
  `$1`; and control characters other than tab and line feed. Its refusals now
  say that a quoted identifier is accepted when a column or function is named
  like a keyword of its list (`replace`, `release`, `set`, …).
- `rullst-studio` (`/studio/sql`, new in 13.1, never released): with the
  default `sqlx::Any` pool, it answers `501` for an in-memory SQLite database
  (`sqlite::memory:`), which its own read-only connection cannot read; a
  database file is needed. It ran the statement on the application's
  connection before.
