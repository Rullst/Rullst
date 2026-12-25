### Fixed

- **CLI:** `cargo rullst generate:ai-context` accepts a `Rullst.toml` that
  sets `[security] waf_body_exempt_fields`. In 13.1.0-rc.2 it failed, because
  the keys of that table are routes.
- **Core:** `[security] waf_body_exempt_fields` accepts a literal route beside
  a parameter route that also matches it, such as `/posts/new` and
  `/posts/{id}`. A request for `/posts/new` has the fields of that route alone,
  the one the router picks.
- **CLI:** `cargo rullst upgrade` links the migration guide also when it finds
  nothing to change, does not take a quoted workflow name in a `workflows:`
  list for a command, and gives no `[app] behavior` advice to a program that
  starts no `Server` and has no `Rullst.toml`.
- **Docs:** the recommended `[server] request_head_timeout_seconds` behind a
  proxy is 150. Caddy keeps an idle connection to the application for two
  minutes, so with the earlier 75 a form sent after a quiet minute could get a
  502.
