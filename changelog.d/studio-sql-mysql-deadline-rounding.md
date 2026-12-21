### Fixed

- `/studio/sql` on MySQL and MariaDB: the server-side limit Studio sets for
  the time left until its 5-second deadline was rounded down to the
  millisecond, so the server could stop a statement just before the
  deadline. A failure the server reported then read as "Database rejected the
  read-only query" (`400`) instead of the timeout (`504`), and a `SLEEP()`
  the server interrupted (which MySQL ends with the value 1 and no error)
  showed as a result. The limit is now rounded up, so it never expires before
  Studio's deadline, and an answer that is complete only at or after the
  deadline is answered `504` on every backend.
