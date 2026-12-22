### Changed

- `rullst-core` (SQLite backups, changed since 13.1.0-rc.1): snapshots are
  streamed instead of held in memory. A backup hashes and uploads its
  `VACUUM INTO` copy in 64 KiB buffers, and a restore writes the snapshot to
  its temporary file as it arrives, hashing it on the blocking thread pool,
  so memory use no longer grows with the database. The 256 MiB ceiling on
  `max_backup_bytes` (`RULLST_BACKUP_MAX_MIB`) is gone; the default stays
  64 MiB, a backup checks the database's pages in use against it before
  writing the copy, and a restore checks the snapshot's recorded size before
  downloading. S3 and R2 receive a snapshot above 5 GiB in parts with the
  `storage-multipart` feature (without it such a backup fails before
  uploading). Each streamed request gets one second per MiB it moves, at
  least the cloud client's deadline; a destination built from
  `RULLST_BACKUP_*` settings now keeps 16 MiB and 120 seconds for its other
  requests, and `SqliteBackupManager::new` no longer refuses a cloud
  destination whose object limit is below `max_backup_bytes`. Backups taken
  by 13.1.0-rc.1 restore unchanged; backups taken now restore with
  13.1.0-rc.1 within its 256 MiB limit (#995).
