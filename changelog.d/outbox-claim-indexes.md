### Fixed

- `Outbox::claim_next` (and the `OrmOutboxRelay` of `rullst-messaging` built on
  it) read every row its stream ever held on each claim, delivered history
  included, on SQLite while holding the write lock; on PostgreSQL, MySQL and
  MariaDB draining a backlog read the delivered rows before the first pending
  one on every claim. A claim now fixes one status per statement and
  `Outbox::install` adds the indexes `rullst_outbox_claim_idx (stream, status,
  id)` and `rullst_outbox_attempts_idx (stream, status, attempts)`, also to an
  existing table. With 100,000 delivered rows, an idle poll on SQLite went from
  27 ms to 0.1 ms; with 100,000 delivered and 100,000 pending rows, a claim went
  from 76 to 2 ms on SQLite, 81 to 3 ms on PostgreSQL, 421 to 4 ms on MySQL and
  258 to 3 ms on MariaDB. Claim order, leases, dead-lettering and
  idempotency are unchanged. An `OutboxMigration` that already ran is not run
  again: run `Outbox::install()` once from a new migration to add the indexes;
  without them claims behave the same, more slowly.
- On MySQL/MariaDB, a concurrent `Outbox::claim_next`, `acknowledge` or `fail`
  that InnoDB chose as a deadlock victim (error 1213) returned the error to
  the worker: with 16 workers on 1,500 events, hundreds per run. A claim there
  now takes no range lock: a plain read finds the rows, and each is locked by
  primary key and checked again. The same run then has no deadlock at all and
  finishes about three times as fast on MySQL and 1.7 times on MariaDB.
  Rows at the attempt limit are now dead-lettered before the claim's
  transaction. A deadlock with a worker of an earlier version or with an
  application transaction runs again up to three times, after a random pause
  that doubles per retry, before the error is returned.
- The lease `Outbox::claim_next` returns starts when the row is claimed. It
  started before rows at the attempt limit were dead-lettered, so a long
  backlog of those used up part of it, or all of it.
