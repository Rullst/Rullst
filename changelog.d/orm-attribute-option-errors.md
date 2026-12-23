### Fixed

- An unknown `#[orm(..)]`, `#[sqlx(..)]` or `#[nexus(..)]` option, or Nexus
  field kind, is reported with the valid ones and the nearest match. The error
  named only the unknown one.
- `#[derive(Nexus)]` reports an unknown `kind`, and a `primary_key` or `tenant`
  that names no field, at that value instead of at the whole field or struct.
