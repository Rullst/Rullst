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
  `sqlx = "0.9.1"`. Existing applications get it with the next Rullst
  version, or now with `cargo update -p sqlx`. Code that calls `Pool::begin`
  on a MySQL pool directly is still exposed until SQLx fixes its MySQL driver.
