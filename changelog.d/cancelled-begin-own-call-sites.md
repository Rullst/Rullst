### Fixed

- On MySQL and MariaDB, the transactions that Rullst's other crates open on
  a pool had the defect described in the `rullst-orm` entry of this section:
  a request dropped while the server was answering `BEGIN` returned its
  connection to the pool inside a transaction. They now begin in their own
  Tokio task, as the ORM's do: Nexus record
  create, update, delete, batch actions and webhook retries; Studio's
  data-browser row edits; `rullst-capital`'s `SqlQuotaStore`,
  `SqlWebhookReplayStore` and `SqlStripeEventInbox`; `rullst-connect`'s MySQL
  `SqlChallengeStore`; `rullst-auth`'s MySQL session registry; and
  `rullst-ai`'s `SqlChatMemory`, whose `sql-memory` feature now enables
  Tokio's `rt` feature. Nothing else changes in these operations, and
  PostgreSQL and SQLite were not affected.
- Known limitation, in SQLx's MySQL driver (0.9.1): a statement dropped
  inside a transaction while the server answers its first preparation on
  that connection takes the connection out of the pool. In a measurement on
  MySQL 8.4.13 the pool had not freed its slot after 30 s. A pool created by
  `Orm::init*` now closes such a connection after 5 s (its own entry in this
  section); a pool built otherwise keeps it until the server or a proxy
  closes it (for the server, `wait_timeout`), which was not measured. A
  statement still in the connection's statement cache is not affected, and
  neither is a statement outside a transaction (the pool replaces that
  connection).
