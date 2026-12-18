### Fixed

- `cargo rullst upgrade` wrote its backup and report to
  `<project>/target/rullst-upgrades` even when `CARGO_TARGET_DIR` or
  `build.target-dir` pointed elsewhere, leaving an untracked `target/` in a
  project nested in another repository. It now uses `cargo metadata`'s
  `target_directory` (falling back to `<project>/target`), prints the
  directory before writing to it, and `--restore` accepts a backup there as
  well as under `<project>/target/rullst-upgrades` ([#1022](https://github.com/Rullst/Rullst/issues/1022)).
