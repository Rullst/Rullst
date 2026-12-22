### Fixed

- `rullst-orm`: after the database rolled back a whole `Orm::transaction`
  because one statement failed (a MySQL/MariaDB deadlock, MariaDB's snapshot
  conflict 1020, SQLite `ON CONFLICT ROLLBACK`), a closure that ignored the
  error went on outside the transaction: its later statements committed on
  their own and the call could return `Ok`. Later ORM calls in that closure
  and the call itself now fail with `DatabaseError`, also in a
  `#[rullst_orm::test]` sandbox.
- `rullst-orm`: on PostgreSQL, a closure that ignored a failed statement and
  then called a generated save stored part of its work: the save's `SAVEPOINT`
  failed, SQLx rolled the whole transaction back, and later statements
  committed on their own while the call returned `Ok`. Later ORM calls in that
  closure now fail and nothing is stored.
- `rullst-orm`: `Orm::init` with `sqlite:////absolute/path.db` created an empty
  file under the working directory instead of the absolute path, which SQLx
  then failed to open.
