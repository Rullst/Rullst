### Fixed

- **ORM:** `#[derive(Orm)]` compiles in a file that also has `use sqlx::Connection;`. The generated code called `begin()` as a method, which was ambiguous between that trait and `sqlx::Acquire`.
