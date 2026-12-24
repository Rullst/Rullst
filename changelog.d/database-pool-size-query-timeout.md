### Added

- `rullst-core` / `rullst-orm`: `[database] max_connections`,
  `[database] query_timeout_seconds` and `[database] single_statement_save` in
  `Rullst.toml` size the pool that `Server` and the Artisan commands open
  (otherwise SQLx's 10 connections; the database server's own connection
  limit applies), set the ORM query timeout (0 turns it off; otherwise 30
  seconds) and allow the single-statement `save()` (otherwise off). All
  three are opt-in: without the keys nothing changes. A key applies where
  Core starts the pool; an application that started its own pool before
  `Server` gets none of them, and an `Orm::set_query_timeout` or
  `Orm::set_single_statement_save` call after start replaces the key's value.
  `max_connections = 0` or a `query_timeout_seconds` above 86,400 stops start-up
  with `ConfigError::InvalidDatabaseConfiguration` naming the setting (also
  `DatabaseConfig::validate`), and `cargo rullst deploy:doctor` reports it as
  `database_configuration`. Code that initializes the ORM itself uses
  `OrmConfig::with_max_connections`, `OrmConfig::with_query_timeout_seconds` and
  `OrmConfig::with_single_statement_save` with `Orm::init_with_config`, which
  refuses a value out of range with `Error::Validation` before connecting.
