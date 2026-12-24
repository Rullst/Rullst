### Fixed

- A SQLite restore that failed could lose data of the database it was going to
  replace. When SQLite could not read that database and copying its files
  failed (a full disk, for example), or the restore failed later, SQLite had
  already deleted the original `-wal`. The restore now leaves every file as it
  was, and a copy that fails removes what it wrote.
- The free-space check of a SQLite restore counts the `-wal`, `-shm` and
  `-journal` files of the database it keeps a copy of. A database with a large
  `-wal` could pass the check and fill the disk during the copy.
- A SQLite restore to a path without a database no longer moves the `-wal` of
  a database that an application creates there during the restore, and no
  longer puts leftover files of an earlier database beside it. If leftovers
  were already set aside when that database appeared, the error says where
  they were kept.
