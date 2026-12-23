### Fixed

- Library code no longer panics when standard output or standard error is
  closed, as when the program that read it has exited. This covers the SQL
  debug lines of the ORM, its migration commands and connection warnings,
  `db:backup`, `db:restore`, the edge emulator, the error of a failed Artisan
  command, the notice of an updated HTML snapshot and the warning about a
  generated development `APP_KEY`. Their text is unchanged and a line that
  cannot be written is dropped, so a migration is always followed by its
  record. These lines are written directly to the stream, so `cargo test` no
  longer hides them in passing tests.
- `StdoutAuditLogger` returns an error when standard output refuses an audit
  line, where it panicked before. `AuditChain::record_event` returns that error
  and does not use up the sequence number. A line reported as lost does not
  appear later.
- `#[memoize]` again compiles two kinds of function that 13.0 accepted: one
  whose const parameter is hidden by a `const` item of the same name in its
  body, and an `async` one that awaits only in an `async` closure whose body has
  a comma in `::<..>`.
