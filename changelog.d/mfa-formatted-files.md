### Fixed

- `cargo fmt --check` passes right after `cargo rullst make:mfa` in a project
  that passed it before: the generated files, the routes it mounts and the
  second step it adds to a provider sign-in are written as rustfmt writes them.
