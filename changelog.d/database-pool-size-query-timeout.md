### Added

- `rullst-core` / `rullst-orm`: `[database] max_connections` and
  `[database] query_timeout_secs` in `Rullst.toml` size the pool that
  `Server` and the Artisan commands open (otherwise SQLx's 10 connections)
  and set the ORM query timeout (0 turns it off; otherwise 30 seconds). Both
  are opt-in: without the keys nothing changes. `max_connections = 0` or a
  `query_timeout_secs` above 86,400 stops start-up with
  `ConfigError::InvalidDatabaseConfiguration` naming the setting (also
  `DatabaseConfig::validate`), and `cargo rullst deploy:doctor` reports it as
  `database_configuration`. Code that initializes the ORM itself uses
  `OrmConfig::with_max_connections` and `OrmConfig::with_query_timeout_secs`
  with `Orm::init_with_config`, which refuses a value out of range with
  `Error::Validation` before connecting.
