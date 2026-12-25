### Fixed

- **`cargo rullst`:** the Rust that `auth`, `generate:models` and the `make:*` commands write passes `cargo fmt --check` right after the command. A new file is formatted with the installed `rustfmt`; a file the project already had is formatted only when it was formatted before the command, and keeps its CRLF line endings. Without `rustfmt`, the files are written as before and the command says so.
