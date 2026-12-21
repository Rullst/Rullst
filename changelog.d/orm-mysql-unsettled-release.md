### Fixed

- `rullst-orm`: on MySQL and MariaDB, a statement dropped inside a
  transaction while the server answered its first preparation on that
  connection (a client that disconnected, a timeout layer, a `select!`) took
  the connection out of the pool until the server or a proxy closed it: SQLx's
  MySQL driver (0.9.1) can no longer read the answers that connection still
  owes, and the ping SQLx runs when a connection returns to the pool waits for
  them with no time limit. A pool created by `Orm::init*` now reads those
  answers itself when a MySQL or MariaDB connection returns, for at most 5 s,
  and closes the connection when they do not arrive; the server rolls back
  its transaction and the pool opens a new connection when one is needed. A
  connection that owes no answers reads nothing, so returning it costs no
  extra round trip; one whose answers take longer than 5 s to read (the rest
  of a large result that a dropped stream left unread, a long rollback) is
  now closed instead of reused. A MySQL pool not created by `Orm::init*` still
  waits without a limit.
