### Fixed

- `cargo rullst upgrade --all-rules` no longer asks for a review of code that
  the starters and `make:*` generators of the same CLI just wrote. The starters and the `make:*` generators mark
  the lines that already follow a review rule with
  `rullst-upgrade: reviewed <code>` and a short reason: the `no-referrer`
  pages, the `Mail` sends, the signed or token-checked
  `with_machine_endpoints` routes, the session registry errors wrapped in
  `DatabaseError`, the presence tracking of `make:chat`, the GitHub provider
  of `make:oauth`, the AI client of `make:chat-session`, and the `nexus`
  dependency of a starter made without `--ai`. `V13-SIGNED-WEBHOOK-WAF-BODY`
  leaves out the callback that `make:oauth apple` lists in
  `csrf_signed_webhook_paths`: it is a sign-in callback, not a signed
  webhook, and the WAF still inspects its body. A test now runs the check on
  fresh starters and on a SaaS starter after every code generator.
- New SQLite projects no longer get an empty `rullst.db` file. Development
  uses `db.sqlite` from `DATABASE_URL`, created on the first start, and the
  container keeps its database in the data volume; a project made earlier
  can delete its empty `rullst.db`.
- When `src/models` or another folder did not exist, a `make:chat` that
  stopped on a failed write removed the files it wrote but left the empty
  folders it created; it now removes them too, unless something else was
  written into them.
- The output of `make:oauth` says to set `[security] trusted_proxies` behind
  a reverse proxy, and names the start budgets `STARTS_PER_MINUTE` and
  `NETWORK_STARTS_PER_MINUTE` in `src/controllers/oauth/mod.rs`.
- The `V13-SERVER-FUNCTIONS-REMOVED` guidance of `cargo rullst upgrade` and
  the migration guide name `rullst::extract::Json` for a JSON reply
  (`rullst::web::axum::Json` before 13.1).
