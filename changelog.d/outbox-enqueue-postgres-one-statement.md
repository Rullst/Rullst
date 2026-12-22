### Changed

- `Outbox::enqueue` and `enqueue_with_tx` on PostgreSQL send one statement
  instead of two for a new event: the insert returns the id, and the row is read
  back only when the key already exists or a `BEFORE INSERT` trigger changed the
  row. On a local server this took 41 % less time with a 200-byte payload and
  21 % less with 64 KB. Results and errors are unchanged, as are MySQL, MariaDB
  and SQLite.
