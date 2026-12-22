### Added

- `cargo rullst doctor` runs the checks that `Server` runs on `Rullst.toml`
  at start-up, without starting the application, and fails
  `config.rullst_toml` with the error start-up would stop on, which names the
  setting: a value that does not parse (a `[database] sqlite_journal_mode`
  other than `"wal"` or `"delete"` included), a `[database]` pool setting, a
  `[security]` setting (for example `rate_limit_ipv6_48_per_minute` or a
  `waf_body_exempt_fields` route) or a `[server]` limit out of range. Before,
  it only parsed the file, so it passed values the application then refused
  to start with. It warns about `[server]` keys Rullst does not know
  (`config.server_keys`) and about `[database] single_statement_save = true`
  while the query timeout is on, which keeps every save in its transaction
  (`config.single_statement_save`). In a Cargo workspace it checks the root's
  `Rullst.toml` and each member's, also from a virtual workspace root, and it
  names a `Rullst.toml` it cannot read instead of skipping it (one it cannot
  look up only warns: `Server` starts as if there were none). The
  environment check follows `Server`'s precedence and now also checks
  `[app].env`, and warns when no environment is set under
  `[app] behavior = "13.1"`, where a release build refuses to start
  ([#1051](https://github.com/Rullst/Rullst/issues/1051)).
- `ServerConfig::validate` checks the `[server]` limits as `Server` start-up
  does, with the same message in the new
  `ConfigError::InvalidServerConfiguration`, and
  `ServerConfig::unknown_keys` lists the `[server]` keys of a `Rullst.toml`
  text that Rullst does not know.
