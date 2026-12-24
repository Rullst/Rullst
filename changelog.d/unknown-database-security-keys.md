### Added

- `Server` names each key of `[database]` and `[security]` in `Rullst.toml`
  that Rullst does not know in a start-up warning, as it does for `[server]`,
  and `cargo rullst doctor` reports them (`config.database_keys`,
  `config.security_keys`). A misspelt setting such as `query_timeout_secs` was
  ignored without a word. The application still starts.
  `DatabaseConfig::unknown_keys` and `SecurityConfig::unknown_keys` list the
  keys of a `Rullst.toml` text without a server.
