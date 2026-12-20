### Fixed

- `/studio/sql` reads an in-memory SQLite database that the connections of
  the application's pool share: `sqlite::memory:` with `strict-sqlite`, or,
  with any pool, a named database
  (`sqlite:file:<name>?mode=memory&cache=shared`), with the same guard, row
  bound, 5-second limit and error pages as a database file. SQLite does not
  apply `SQLITE_OPEN_READONLY` to a connection that joins a shared in-memory
  database a read-write connection opened, so Studio's connection now also
  has a commit hook that turns every commit into a rollback; until now only
  `PRAGMA query_only` and the rolled-back transaction kept a statement from
  writing there. With the default `sqlx::Any` pool, `sqlite::memory:` gives
  every pooled connection a database of its own, so there is no one database
  to read: `/studio/sql` still answers `501` for it, and for `mode=memory`
  with `cache=private` or without a name, and its text now says how to name
  the database instead of only "use a database file".
