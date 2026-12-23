### Changed

- `cargo-rullst`: every `make:*` command except `make:k8s` now checks the
  project's `rullst` requirement before writing anything. When it admits a
  release older than the CLI's minor (for example `"13.0"` with the 13.1 CLI,
  whose generated code uses `rullst::extract` and `rullst::middleware`) and
  `Cargo.lock` does not already resolve the CLI's minor, the command stops
  with the requirement, the locked version and the fix: `cargo rullst upgrade`
  or a current pin and `cargo update`. An earlier prerelease of the CLI's
  minor, such as `=13.1.0-rc.1` for the 13.1.0-rc.2 CLI, is stopped too,
  because it may lack items the generated code uses; `path`, `git` and workspace-inherited dependencies
  are not compared. `--allow-older-rullst` generates anyway (#997).
