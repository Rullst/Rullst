### Fixed

- `cargo rullst make:mfa` adds `/account/security` to the project's page smoke
  test only when it mounted the route. In a Blank project, whose routes it
  prints instead, `cargo test` failed with `404`.
- A project with `make:age-gate` or `make:privacy` names the variable that is
  not set when start-up stops with `InvalidConfiguration`.
