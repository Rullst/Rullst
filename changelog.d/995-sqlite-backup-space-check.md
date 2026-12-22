### Added

- `rullst-core`: `SqliteBackupError::InsufficientSpace`. Before writing, a
  SQLite backup checks that its staging directory has room for the
  database's pages in use (and the `local` driver that the backup directory
  has room for the snapshot), and a restore that the database's directory
  has room for the snapshot plus the copy of the replaced database it keeps;
  a shortfall fails before anything is written there. Checked on Unix
  (`statvfs`) and Windows; the check does not reserve the space (#995).
