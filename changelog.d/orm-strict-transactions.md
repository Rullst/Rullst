### Changed

- `rullst-orm`, `rullst-core`: `[app] behavior = "13.1"` turns on strict
  transactions (`OrmConfig::with_strict_transactions` and
  `Orm::set_strict_transactions` in code). On PostgreSQL, `Orm::transaction`
  then returns `DatabaseError` instead of `Ok` when its closure ignored a
  failed statement, because PostgreSQL stored nothing, and `Orm::raw` refuses
  `COMMIT`, `ROLLBACK`, `END`, `ABORT`, `PREPARE TRANSACTION` and, on
  MySQL/MariaDB, `BEGIN` and `START TRANSACTION` inside the closure with
  `Validation`; sent through `execute_query!`, `dispatch_executor!` or SQLx on
  the shared handle they are not detected. Without it both keep their 13.0 result and log a warning.
  `cargo rullst upgrade` lists the change.
