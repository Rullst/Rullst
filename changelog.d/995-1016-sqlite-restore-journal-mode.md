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
- `rullst-core` (SQLite backups): a restore to a database path that did not
  exist checked it once, before the download, and then renamed the snapshot
  over whatever was there; an application that started meanwhile and created
  its database lost it, without the lock check or a safety copy. The restore
  now installs a new file only if nothing appeared at that path (a hard link,
  or a check just before the rename where hard links are not supported) and
  otherwise fails with `TargetExists`. The directory is synced after the
  replaced database's sidecar files are set aside and again after the rename.
