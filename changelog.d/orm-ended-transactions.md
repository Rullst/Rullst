### Fixed

- `rullst-orm`: after the database rolled back a whole `Orm::transaction`
  because one statement failed (a MySQL/MariaDB deadlock, SQLite
  `ON CONFLICT ROLLBACK`), a closure that ignored the error went on outside
  the transaction: its later statements committed on their own. Later ORM
  calls in that closure now fail with `DatabaseError`.
- `rullst-orm`: `Orm::transaction` returned `Ok` and ran its `after_commit`
  callbacks when the closure ignored an error after which the database could
  not commit (any error on PostgreSQL, a deadlock on MySQL/MariaDB), although
  nothing was stored. It now returns `DatabaseError`.
- `rullst-orm`: `Orm::raw` refuses `COMMIT`, `ROLLBACK`, `END`, `ABORT` and, on
  MySQL/MariaDB, `BEGIN` and `START TRANSACTION` inside `Orm::transaction` with
  `Validation`. They ended the transaction unnoticed on PostgreSQL and
  MySQL/MariaDB, and later statements committed on their own. Return `Ok` or
  `Err` from the closure instead, or use `Orm::begin_transaction`.
- `rullst-orm`: `Orm::init` with `sqlite:////absolute/path.db` created an empty
  file under the working directory instead of the absolute path, which SQLx
  then failed to open.
