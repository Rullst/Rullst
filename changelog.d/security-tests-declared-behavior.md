### Fixed

- `cargo-rullst`: the generated `src/security_tests.rs` checked the WAF rules
  of 13.0 in a project with `[app] behavior = "13.1"`, which `cargo rullst new`
  writes, because its router carried no `BehaviorVersion` and the WAF fell
  back to the process-global configuration. The router under test now carries
  the `[app] behavior` of `Rullst.toml`, as `Server` does, and the new
  `the_waf_applies_the_rules_of_the_declared_behavior` test checks that a
  request only the 13.1.0 rules refuse (`?q=<svg>`) is refused under
  `behavior = "13.1"` and accepted under 13.0. Existing projects can copy
  the changes from a new project (#1021).
