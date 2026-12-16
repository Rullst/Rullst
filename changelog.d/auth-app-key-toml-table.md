### Security

- `rullst-auth`: `get_app_key` and `parse_app_key_from_toml` read `app_key`
  or `key` from `Rullst.toml` only at the top level or under `[app]`. Before,
  a line `key = "..."` in any table (for example a search or mail provider's
  key) was taken as the application key when `APP_KEY` was not set in the
  process environment or `.env`, so a staging or production deployment
  sealed sessions with that unrelated value instead of failing with
  `AuthError::MissingAppKey`. A deployment that relied on such a line now
  fails to start with `MissingAppKey` in staging and production, and gets a
  development key elsewhere: set `APP_KEY`, or move the line to the top level
  or `[app]`. `get_app_key` logs a warning (without the value) when it
  ignores such a line. A `Rullst.toml` that is valid TOML is read with the
  TOML parser, so multi-line strings, inline tables and quoted table names
  cannot move a line into or out of `[app]`; in a file that does not parse,
  every table header other than `[app]` ends the application table. Keys at
  the top level or under `[app]` resolve exactly as before, so existing
  sessions stay readable. Present since 13.0.0.
