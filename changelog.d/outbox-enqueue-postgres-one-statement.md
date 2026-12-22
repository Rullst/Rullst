### Changed

- `Outbox::enqueue` and `enqueue_with_tx` on PostgreSQL send one statement
  instead of two for a new event: the insert returns the id, and the row is read
  back only when the key already exists or `rullst_outbox` has a trigger.
  Results and errors are unchanged, as are MySQL, MariaDB and SQLite.
