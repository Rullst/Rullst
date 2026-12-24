### Fixed

- `make:migration` and the other commands that write a migration no longer replace the body of `get_migrations()` in `src/migrations/mod.rs`. They add and remove single entries and `pub mod` lines, so comments, attributes and entries of the project stay. When the function is not a single `vec![...]` (for example `all.extend(plugin::migrations())`), the file is left unchanged and the command, after writing its files, fails with the lines to add; before, that code was lost without a message and its migrations stopped running.
