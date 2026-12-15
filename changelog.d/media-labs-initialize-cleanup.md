### Fixed

- `rullst-media` and `rullst-labs`: an `initialize` that failed after creating
  the database file (`StorageTimeout`, `Storage`, a clock error) left the file
  behind, and every later `initialize` refused it with `Configuration` until
  someone deleted it by hand, although `StorageTimeout` says to try again.
  `SqliteMedia::initialize` and `SqliteLabs::initialize` now remove the file
  they created when they fail before their schema commits; a file that
  already existed is never removed.
