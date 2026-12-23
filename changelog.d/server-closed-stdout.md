### Fixed

- `Server` no longer panics at start-up when its standard output is closed, as
  when the program it was piped to has exited. Its start-up lines are dropped.
