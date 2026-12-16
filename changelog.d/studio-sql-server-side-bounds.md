### Fixed

- `rullst-studio` (`/studio/sql`, new in 13.1, never released): `/studio/sql`
  bounds the work an approved statement does in the database, not only what
  the page shows. SQLite stops the statement after 5 seconds and PostgreSQL
  has `statement_timeout` set to 5 seconds; SQLite and PostgreSQL stop after
  201 rows, and MySQL and MariaDB cap a top-level `SELECT` without a `LIMIT`
  with `sql_select_limit`. MySQL and MariaDB get no server-side time limit:
  Studio stops waiting after 5 seconds and closes the connection.
