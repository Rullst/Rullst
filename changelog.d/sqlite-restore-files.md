### Fixed

- A SQLite restore that failed could lose data of the database it was going to
  replace. When SQLite could not read that database and copying its files
  failed (a full disk, for example), or the restore failed later, SQLite had
  already deleted the original `-wal`. The restore now leaves every file as it
  was, and a copy that fails removes what it wrote. With
  `--no-previous-backup` that holds only for a database without a valid SQLite
  header and for an empty file with sidecar files.
- The free-space check of a SQLite restore counts the `-wal`, `-shm` and
  `-journal` files of the database it keeps a copy of. A database with a large
  `-wal` could pass the check and fill the disk during the copy. A restore
  that just fitted before can now be refused with `InsufficientSpace`;
  `--no-previous-backup` needs no room for the copy.
- A SQLite restore to a path without a database no longer moves the `-wal` of
  a database that an application creates there during the restore, and no
  longer puts leftover files of an earlier database beside it. If leftovers
  were already set aside when that database appeared, the error says where
  they were kept.
- When an interrupted restore left an empty directory with the database's
  name, the next restore names it and says to remove it with `rmdir`, instead
  of a bare file-system error.
