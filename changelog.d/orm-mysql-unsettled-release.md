### Fixed

- `rullst-orm`: on MySQL and MariaDB, a statement dropped inside a
  transaction while the server answered its first preparation on that
  connection (a client that disconnected, a timeout layer, a `select!`) took
  the connection out of the pool until the server or a proxy closed it: SQLx's
  MySQL driver (0.9.1) can no longer read the answers that connection still
  owes, and the ping SQLx runs when a connection returns to the pool waits for
  them with no time limit. A pool created by `Orm::init*` now reads those
  answers itself when a MySQL or MariaDB connection returns, and closes the
  connection when the server has sent nothing for 5 s while answers are still
  owed; the server rolls back its transaction and the pool opens a new
  connection when one is needed. A connection that owes no answers reads
  nothing, so returning it costs no extra round trip. Answers that keep
  arriving are still read to the end and the connection reused, as before
  (for example the rest of a large result that a dropped stream left unread).
  A connection whose server stays quiet for 5 s (a statement still running, a
  long rollback) is now closed instead of reused, so a statement the
  application cancelled that is still running after 5 s may be aborted by the
  server; the application never saw its result either way. A MySQL pool not
  created by `Orm::init*` still waits without a limit.
