### Fixed

- `rullst-orm`: a transaction whose future was dropped while the database was
  answering its `BEGIN` (a client that disconnected, a timeout layer, a
  `select!`) could return its connection to the pool still inside a
  transaction that SQLx did not count. Later requests on that connection then
  ran inside it: they held its row locks, their writes were never committed
  although they reported success, and after one failed statement every
  statement on the connection failed. This happened with SQLx 0.9.0 on
  PostgreSQL and with every SQLx 0.9 release on MySQL and MariaDB.
  `Orm::begin_transaction`, and with it `Orm::transaction` and the generated
  `save()`, `delete()`, `restore()` and `force_delete()`, now run the `BEGIN`
  round trip of a PostgreSQL or MySQL pool in its own Tokio task, which
  finishes it and rolls back the transaction nobody received. SQLite was not
  affected. Rullst now requires `sqlx` 0.9.1, whose PostgreSQL driver also
  rolls back a cancelled `Pool::begin`, and `cargo rullst new` writes
  `sqlx = "0.9.1"`.
- SQLx's MySQL driver still counts a transaction after its `BEGIN`, so on
  MySQL and MariaDB application code that calls `Pool::begin` or `begin_with`
  on a pool itself is still exposed; `Orm::begin_transaction` and
  `Orm::transaction` are not. The transactions Rullst's other crates open on
  MySQL have their own entry in this section.
- The complete fix is this Rullst version. Running `cargo update -p sqlx` in
  an application on an earlier Rullst moves it to SQLx 0.9.1, which fixes
  PostgreSQL only (MySQL and MariaDB stay affected) and changes two
  behaviours that earlier Rullst versions do not handle: the `hostaddr` rule
  described under Security, and a rollback outside a SQLite transaction,
  which now succeeds, so Studio's SQL runner no longer reports a statement
  that ended its read-only transaction.
