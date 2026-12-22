### Changed

- `make:age-gate` and `make:privacy` write `rullst-privacy` with the
  requirement `cargo rullst new` uses for `rullst`: exact for a prerelease
  CLI, a caret requirement (`"13.1.0"`) for a stable one. An existing
  `rullst-privacy` from another release is still refused, but the error now
  names its requirement and the one this CLI expects, and says to run
  `cargo rullst upgrade` (or set the version and run `cargo update`); an
  exact pin of the CLI's own version, as `cargo rullst upgrade` writes it, is
  accepted.
