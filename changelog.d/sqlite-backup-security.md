### Fixed
- `rullst-core` (SQLite backups, new in 13.1, never released): the `VACUUM
  INTO` copy of the whole database was staged in the system temporary
  directory with mode `0644` (under the usual umask) for the duration of the
  upload, readable by every local user. Each run now stages in its own
  directory created with mode `0700` on Unix (on Windows it inherits the
  staging directory's access control list) and removes it when it ends;
  entries older than a day that a killed run left behind are removed by the
  next run.
- `rullst-core` (Bunny Storage, new in 13.1, never released): the `AccessKey`
  request header, which carries the zone password, was not marked sensitive,
  so `Debug` output of a request and HTTP/2 header compression could expose
  it. It is now marked sensitive, like the SigV4 headers.
- `rullst-core` (SQLite backups, new in 13.1, never released): entries of the
  backup index whose key is not a snapshot directly under the configured
  prefix are now skipped with a warning, so a tampered index can no longer
  make a backup delete, or `restore_latest` install, another object of the
  bucket.
