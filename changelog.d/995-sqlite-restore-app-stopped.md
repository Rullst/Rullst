### Changed

- `rullst-core` (SQLite backups, changed since 13.1.0-rc.1): a restore over a
  database in rollback-journal mode, or over an empty file, now fails with
  `SqliteBackupError::InUseUnknown` before anything is downloaded, because an
  idle connection in that mode holds no lock and the in-use check cannot see
  it. Stop the application and confirm it with `db:restore --app-stopped`
  (`SqliteRestoreOptions::with_application_stopped`). A database in WAL mode is
  checked with its lock as before (#995).
