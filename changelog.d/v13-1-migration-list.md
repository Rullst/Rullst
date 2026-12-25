### Fixed

- `make:migration` and the other commands that write a migration no longer replace a `get_migrations()` or `pub mod` lines that the project edited in `src/migrations/mod.rs`; code there, such as `all.extend(plugin::migrations())`, was lost without a message and its migrations stopped running. They now append the new migration to a single `vec![...]` and change nothing else; with any other body they write their files and fail with the code to add and the place for it. A file nobody edited is generated again as before.
- With a syntax error in `src/migrations/mod.rs`, those commands stop before they write anything; before, `make:migration` left a file behind on every run and `auth` stopped halfway.
- `make:migration` of `rullst_orm::schema::run_artisan_with_args` replaces `src/migrations/mod.rs` only when it is as generated; otherwise it returns an error with the lines to add.
