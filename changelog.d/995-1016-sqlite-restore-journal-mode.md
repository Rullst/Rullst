### Fixed

- `rullst-core` (SQLite backups): `db:restore` brought a database that was in
  WAL mode back in rollback-journal (`delete`) mode, because `VACUUM INTO`
  writes its copy in that mode (#1016). A backup now records the source's
  `PRAGMA journal_mode` in its metadata (`SqliteBackupRecord::journal_mode`),
  and a restore puts a WAL database back in WAL mode before installing it. A
  snapshot without a recorded mode (made by 13.1.0-rc.1, or restored with
  `--sha256`) takes the mode of the database it replaces.
- `rullst-core` (SQLite backups): when the final rename of a restore failed,
  the replaced database had already lost its `-wal`, `-shm` and `-journal`
  files. They are now set aside and put back if the rename fails, and deleted
  only once the restored file is in place. A restore checksums and writes the
  snapshot off the async runtime threads, as a backup now checksums it (#995).
