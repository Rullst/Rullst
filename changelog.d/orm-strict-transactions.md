### Changed

- `rullst-orm`, `rullst-core`: `[app] behavior = "13.1"` turns on strict
  transactions for the pool that `Server` or an Artisan command opens; an
  application that calls `Orm::init` itself sets them in code
  (`OrmConfig::with_strict_transactions` or `Orm::set_strict_transactions`). On PostgreSQL, `Orm::transaction`
  then returns `DatabaseError` instead of `Ok` when its closure ignored a
  failed statement, because PostgreSQL stored nothing, and `Orm::raw` refuses
  `COMMIT`, `ROLLBACK`, `END`, `ABORT`, `PREPARE TRANSACTION` and, on
  MySQL/MariaDB, `BEGIN` and `START TRANSACTION` inside the closure with
  `Validation`. When such a statement (or DDL on MySQL/MariaDB) sent through
  `execute_query!` or `dispatch_executor!` ended the transaction, the call
  returns `DatabaseError` instead of `Ok`. Without it all keep their 13.0
  result, the first two with a warning.
  `cargo rullst upgrade` lists the change.
