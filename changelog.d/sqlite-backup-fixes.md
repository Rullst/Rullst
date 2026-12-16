### Fixed
- `rullst-core` (SQLite backups, new in 13.1, never released): a cloud
  destination built from `RULLST_BACKUP_*` settings kept
  `CloudStorageConfig::new`'s 16 MiB object limit and 30-second deadline, so
  every snapshot above 16 MiB failed to upload whatever
  `RULLST_BACKUP_MAX_MIB` said. It now takes the backup's limit, with a
  deadline of one second per MiB (at least 120 seconds), and
  `SqliteBackupManager::new` refuses a cloud `Storage` whose object limit is
  below `max_backup_bytes` (`InvalidConfiguration`).
- `rullst-core` (SQLite restore, new in 13.1, never released): the safety
  copy, `<target>.pre-restore.bak`, held only the main file and the old `-wal`
  was then deleted, so it could miss committed transactions, and a second
  restore overwrote it. The copy is now a `VACUUM INTO` of the database, with
  every committed transaction, in a new file `<target>.pre-restore-<UTC
  time>-<id>.bak` that never replaces an earlier one; a file SQLite cannot
  read is copied unchanged with its `-wal`, `-shm` and `-journal` files
  (`SqliteRestoreReport::previous_backup_is_raw`). A restore now refuses a
  database another connection holds open (WAL mode, or inside a transaction)
  with the new `SqliteBackupError::DatabaseInUse` and changes nothing; the
  restored file keeps the permissions of the file it replaces, and its
  directory is synced after the rename on Unix.
- `rullst-core` (SQLite backups, new in 13.1, never released): with
  `with_retention_count(None)` the backup index grew by one record per backup
  and, past 256 KiB, every later backup (after uploading its snapshot) and
  `restore_latest` failed. The index now keeps the newest 256 records (older
  snapshots stay in storage), is read and size-checked before the snapshot is
  uploaded, and is updated under a process-wide lock, so concurrent backups in
  one process no longer drop each other's records.
- `rullst-core` (`sqlite_path_from_url`, new in 13.1, never released): it
  turned `sqlite:////srv/app.db` into the relative `srv/app.db`, so
  `db:restore` wrote a file the server never opens. The path now comes from
  SQLx's own parsing (`file:` names as SQLite opens them), and a URL SQLx
  refuses is refused.
- `rullst-core` (`db:backup`, new in 13.1, never released): in development,
  `db:backup` with a cloud driver and no credentials printed "SQLite backup
  complete" after writing to the in-process offline mock; it now says that
  nothing was stored.
- `rullst-core` (Bunny Storage, new in 13.1, never released):
  `Storage::bunny_storage(zone, None)` did not compile (the type of `None`
  could not be inferred). `Storage::bunny_storage(zone)` now selects the
  default region and `Storage::bunny_storage_in(zone, region)` a named one.
- `rullst-core` (SQLite backups, new in 13.1, never released): a backup checks
  the snapshot's size from the staged file before reading it into memory.
