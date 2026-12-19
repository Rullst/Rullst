### Added

- `cargo rullst upgrade` adds the must-change rule
  `V13-STUDIO-LAYOUT-STRING`: Studio's `data_browser::studio_layout` still
  takes and returns a `String`, so `html!` output passed to it no longer
  compiles, and its page interpolated in an `html!` body is escaped. The
  rule reports both, unless the file defines its own `studio_layout`
  ([#1011](https://github.com/Rullst/Rullst/issues/1011)).
