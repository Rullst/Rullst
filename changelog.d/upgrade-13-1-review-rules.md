### Added

- `cargo rullst upgrade` reports, for review, the 13.1 changes that a 13.0
  application may need to look at although its code still builds:
  `V13-AUDIT-IGNORE-SQLITE-ADVISORY` (a CI workflow, `Makefile`, `justfile`,
  root shell script, `deny.toml` or `.cargo/audit.toml` line that still
  ignores `RUSTSEC-2026-0459`) and `V13-LIBSQLITE3-SYS-UPDATE` (a
  `libsqlite3-sys` below 0.39 in `Cargo.lock` or a manifest requirement)
  ([#1052](https://github.com/Rullst/Rullst/issues/1052));
  `V13-WORKER-HANDLE-DROPPED` (the `let _worker_handle = …start_workers(..)?`
  that the 13.0 `make:worker` printed, and a `?` on a worker's
  `shutdown().await`); `V13-SHUTDOWN-CTRL-C-ONLY` (a `run_with_shutdown`
  future that waits only for Ctrl+C, as tutorial 34 showed in 13.0);
  `V13-AI-GUARDRAIL-IMAGES` and `V13-AI-TRUNCATED-REPLIES` (once per file that
  uses the AI client, guardrail or providers, or `OpenAiCompatibleProvider`);
  `V13-MAIL-MOCK-CHECKS` (the SMTP and SES drivers in code, a `.env` file or
  `Rullst.toml`); and `V13-LOCAL-ACCESS-ERRORS` (a match on
  `LocalAccessRequiresDebugBuild` without
  `LocalAccessRequiresDevelopmentEnvironment`). The migration guide lists
  them on their rows.
