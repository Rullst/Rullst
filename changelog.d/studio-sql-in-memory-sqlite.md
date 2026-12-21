### Fixed

- `/studio/sql` on SQLite: Studio's own connection now also has a commit hook
  that turns every commit of that connection into a rollback. SQLite does not
  apply `SQLITE_OPEN_READONLY` to a connection that joins a shared in-memory
  database (`sqlite::memory:` with `strict-sqlite`, or
  `sqlite:file:<name>?mode=memory&cache=shared`) that a read-write connection
  opened, so the hook makes sure nothing Studio's connection does is
  committed there.
- `/studio/sql` answers `501` for every in-memory SQLite database that may be
  private to each connection of the application's pool, with a text that
  says how to name a database the connections share: `sqlite::memory:` with
  the default `sqlx::Any` pool, a name that is not a `file:` URI
  (`sqlite://<name>?mode=memory`), a private cache (with the default pool;
  under `strict-sqlite` Studio cannot see it and reads an empty database), or
  a spelling whose sharing Studio cannot tell. It read such a database before as a new, empty
  one, or answered `501` with "use a database file". CI now runs the
  `/studio/sql` flow on a named in-memory database with the default pool, and
  on a file, `sqlite::memory:` and a named in-memory database with
  `strict-sqlite`.
