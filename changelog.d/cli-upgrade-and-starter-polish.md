### Fixed

- `cargo rullst upgrade` no longer reports `V13-NON-EXHAUSTIVE-MATCH` (a
  must-change finding that stopped the upgrade) for a `match` whose
  variants of a non-exhaustive Rullst enum sit inside a constructor that
  another unguarded arm matches whole, such as
  `Err(AgeError::MethodNotAllowed)` beside `Err(_)`; that arm already
  covers a variant a later release adds. The controller `make:age-gate`
  writes was reported this way.
- The worker shutdown that `make:worker` prints, and the Mail and migration
  guides, no longer end `main` with `worker_handle.shutdown().await?`.
  `shutdown` also returns the first worker error not yet read with
  `next_error()`, such as a job that failed hours earlier, so with `?` every
  normal stop after such a failure exited with an error status. The printed
  code logs that error with `tracing::warn!` instead. `WorkerHandle` is
  unchanged.
- A project made with `cargo rullst new` passes the `cargo fmt --all --
  --check` step of its own workflow: `new` passes the starter's Rust sources
  through the installed `rustfmt` (edition 2024) before writing them. Without
  `rustfmt` they are written as before, and `new` prints one warning saying
  to run `cargo fmt --all` before the first push.
- The `rustfmt` run that `new`, `make:oauth`, `make:age-gate` and
  `make:privacy` use is stopped after 10 seconds, so a
  `rustfmt` that hangs no longer hangs the command. After `rustfmt` fails to
  start or is stopped, `new` writes the remaining files unformatted without
  starting it again. When `make:oauth`, `make:age-gate` or `make:privacy`
  cannot run `rustfmt`, the error names `rustfmt` and how to install it
  instead of a bare "No such file or directory".
- `make:chat` prepares every file it writes or edits before writing any,
  refuses a dangling symlink in place of an output and a symlink inside the
  project, and removes what it wrote if a later write fails. A failure such
  as an unreadable `src/migrations` name or a missing `src/main.rs` used to
  leave the model and controller written, and the next run then refused to
  overwrite them.
- `make:age-gate --help` explains `--minimum-age` (whole years, your policy
  decision) and `--policy-version` (recorded with every age decision).
- The `Rullst.toml` of a new project names the changes that
  `[app] behavior = "13.1"` switches on (`RULLST_ENV` required in release
  builds, `Extension<Arc<SecurityConfig>>`, the added WAF rules, the rate
  limiter before the WAF and CSRF, the CSRF cookie left off shared-cacheable
  responses, strict transactions) and links the migration guide, instead
  of only the first.
- `cargo rullst doctor` run by a prerelease CLI suggests the exact version
  (`rullst = "=13.1.0-rc.2"`) for a project pinned to an older minor, as
  `make:*` does, instead of `rullst = "13.1"`, which admits no 13.1.0
  prerelease.
- `make:oauth`, `make:age-gate` and `make:privacy` no longer call themselves
  a "v13 preview" in their help and in the generated `AGE_GATE.md` and
  `PRIVACY.md`.
