### Fixed

- `/studio/sql` on MySQL and MariaDB: Studio answered `504` after 5 seconds
  and closed its connection, but the server kept running the statement (a
  server only notices a closed connection when it writes to it). Studio now
  sets a server-side limit for the time left until its deadline, MySQL's
  `max_execution_time` or MariaDB's `max_statement_time` (chosen from
  `SELECT VERSION()`), so the server stops the statement by itself. MySQL
  does not apply `max_execution_time` to a `SELECT` that calls a stored
  function which modifies data. The MySQL 8.0 and MariaDB 11.3 CI flows
  check the limit and that no statement is left running.
