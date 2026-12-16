### Added

- `cargo rullst doctor` warns (`project.rullst_version`) when the project's
  `rullst` requirement is on the CLI's major but admits an older minor
  (`13.0.0` or `13` with the 13.1 CLI): code that `make:*` generates uses items
  added in the CLI's minor, such as `rullst::extract` and `rullst::middleware`,
  so the fix asks to update the pins (`rullst = "13.1"`) first. Exit status is
  unchanged; a warning does not fail `doctor`.
