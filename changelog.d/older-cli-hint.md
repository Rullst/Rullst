### Fixed

- **`cargo rullst`:** when a command fails for a reason the CLI does not
  recognise and the CLI is older than the project's `rullst` version in
  `Cargo.lock`, "How to fix" names both versions and the command that installs
  the matching CLI. An older CLI called a valid `Rullst.toml` invalid because of
  a newer key. `cargo rullst doctor` warns about the same difference; it compared
  only the requirement in `Cargo.toml`.
