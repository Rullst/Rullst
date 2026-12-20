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
- On MySQL and MariaDB the fix above covers those ORM entry points only,
  because SQLx's MySQL driver still counts a transaction after its `BEGIN`.
  Code that calls `Pool::begin` or `begin_with` on a MySQL pool itself is
  still exposed: application code, and these parts of Rullst, which a later
  change moves to the same mechanism: Nexus record create, update, delete,
  batch actions and webhook retries; Studio's data-browser row edits;
  `rullst-capital`'s `SqlQuotaStore`, `SqlWebhookReplayStore` and
  `SqlStripeEventInbox`; `rullst-connect`'s MySQL `SqlChallengeStore`;
  `rullst-auth`'s MySQL session registry; and `rullst-ai`'s `SqlChatMemory`.
- The complete fix is this Rullst version. Running `cargo update -p sqlx` in
  an application on an earlier Rullst moves it to SQLx 0.9.1, which fixes
  PostgreSQL only (MySQL and MariaDB stay affected) and changes two
  behaviours that earlier Rullst versions do not handle: the `hostaddr` rule
  described under Security, and a rollback outside a SQLite transaction,
  which now succeeds, so Studio's SQL runner no longer reports a statement
  that ended its read-only transaction.
