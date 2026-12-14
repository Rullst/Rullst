### Added

- `rullst-auth`: `SessionRegistry::with_accounts_table(table, column)` (via `SessionRegistryBuilder::create_table` and `::open`) creates `rullst_auth_sessions.user_id` with `REFERENCES <table>(<column>) ON DELETE CASCADE` across SQLite, PostgreSQL, and MySQL/MariaDB after validating SQL identifiers (`#830`).
- `rullst-auth`: `DeviceSummary::describe(&self, locale: &str)` localizes browser/platform summaries for `en`, `pt-BR`, and `es` tags with deterministic English fallback (`#831`).
