### Fixed

- **ORM schema:** `enum_col` followed by `not_null()`, `default(…)` or `unique()` works on MariaDB, which refused the table with a syntax error (1064) because the `CHECK` came before them; the migrations of `make:chat` and `make:chat-session` failed there. The `CHECK` is now the last part of the column definition on every database, with the same constraint. Existing tables and applied migrations need no change.
