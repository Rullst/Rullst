### Fixed

- `cargo rullst upgrade` suggested setting `[app] behavior = "13.1"` in
  `Rullst.toml` for a library crate, which has no `Rullst.toml`. Without that
  file, the advice is now given only for a package that builds an executable
  (`src/main.rs`, `src/bin/` or a `[[bin]]` target) ([#1011](https://github.com/Rullst/Rullst/issues/1011)).
