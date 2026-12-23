### Fixed

- The billing controller that `cargo rullst new --blueprint saas` and
  `make:billing` generate resolves staging and production with
  `rullst::config::project_environment()`. Since 13.1.0-rc.1 `main` reads the
  billing settings before `Server` starts, when `RullstConfig::global()` does
  not know `.env` or `Rullst.toml` yet: with the environment set only there,
  incomplete production settings were refused by the first billing request
  instead of at start-up, and every start logged a warning about an early
  read. In a project generated earlier, replace
  `rullst::RullstConfig::global().environment()` with
  `rullst::config::project_environment()` in the billing controller.
- `admin:mfa-reset`, which `make:mfa` generates, finds a database whose URL is
  only under `[database]` in `Rullst.toml`; it answered that no database was
  configured.
- The JWT middleware of `make:jwt` passes `cargo clippy -- -D warnings` with
  Rust 1.100 (`needless_as_bytes`).
