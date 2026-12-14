### Fixed

- `cargo-rullst upgrade`: tracked multiline `if`/`elif` conditions and local helper functions in JavaScript, TypeScript, and Python browser/smoke scripts for `V13-CSRF-TOKEN-COMPARED`, and resolved explicit `use super::Name;` / `use super::super::Name;` imports without glob imports for `V13-NON-EXHAUSTIVE-LITERAL` (`#841`).
