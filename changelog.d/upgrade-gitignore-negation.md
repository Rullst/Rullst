### Fixed

- `V13-CARGO-LOCK-IGNORED` ignored a later `!/Cargo.lock` that re-includes
  the root lock file. `.gitignore` patterns for it are now read in order, as
  Git does, and only the ignoring patterns after the last re-inclusion are
  reported ([#1015](https://github.com/Rullst/Rullst/issues/1015)).
