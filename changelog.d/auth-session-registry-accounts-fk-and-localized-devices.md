### Added

- `rullst-auth`: `SessionRegistry::with_accounts_table(table, column)` (via `SessionRegistryBuilder::create_table` and `::open`) creates `rullst_auth_sessions.user_id` with `REFERENCES <table>(<column>) ON DELETE CASCADE` across SQLite, PostgreSQL, and MySQL/MariaDB after validating SQL identifiers (`#830`).
  An existing `rullst_auth_sessions` is kept, so the builder then reads the
  database's catalog and fails with the new
  `SessionRegistryError::MissingForeignKey` when the table has no such key
  (for example a table that `SessionRegistry::open` created), instead of
  returning a registry whose rows outlive a deleted account; add the key in
  a migration first; the table is then left as it was, indexes included.
  On SQLite, `REFERENCES <table>` without a column is accepted for the
  table's single-column primary key. The referenced column must be
  `INTEGER` (`INT` on MySQL/MariaDB).
- `rullst-auth`: `DeviceSummary::describe(&self, locale: &str)` localizes browser/platform summaries for `en`, `pt-BR`, and `es` tags with deterministic English fallback (`#831`).
