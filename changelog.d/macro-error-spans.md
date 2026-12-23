### Fixed

- An unterminated comment in `html!` is reported at its `<!--`, and a missing
  `default` in `i18n::catalog!` at the first argument. Both pointed at the
  whole macro call.
