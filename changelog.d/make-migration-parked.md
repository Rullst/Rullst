### Fixed

- `make:migration` and the other commands that write a migration no longer
  register again a migration whose lines the project commented out in
  `src/migrations/mod.rs`; the next `cargo rullst db:migrate` would have applied
  it. They leave it out and name it. A migration file that `mod.rs` names
  nowhere is still added to the list, which the 13.1.0 entry about edited
  `mod.rs` files did not say.
- Those commands also no longer list a helper file such as
  `src/migrations/my_helpers.rs` in `get_migrations()`, which broke the build of
  the project. A file whose name does not start with `m` and a digit counts as a
  migration only when it has a public `MigrationImpl` or `fn migration()`.
