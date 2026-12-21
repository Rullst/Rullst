### Changed

- `rullst-orm`: the single-statement `save()` of 13.1.0-rc.1 (one statement
  without `BEGIN`/`COMMIT` for a direct save of a model without auditing,
  hooks, a policy or observers) is now an opt-in:
  `Orm::set_single_statement_save(true)`, `[database] single_statement_save
  = true` in `Rullst.toml` or `OrmConfig::with_single_statement_save`, off by
  default, besides the query timeout off that it already needed. In rc.1 the timeout alone
  (`Orm::set_query_timeout(0)`, a setting 13.0 applications may use)
  selected it, so such an application lost the transaction around those
  saves without asking; it now keeps it, as in 13.0. An application that
  relied on the rc.1 behaviour adds the call or the key. `[app] behavior = "13.1"` does
  not turn it on, because two outcomes differ from a transaction (an insert
  whose `id` does not decode keeps its row, and a dropped save may still
  persist). `rullst_orm::schema::set_single_statement_save` and
  `is_single_statement_save_enabled` are the switch's setter and getter.
