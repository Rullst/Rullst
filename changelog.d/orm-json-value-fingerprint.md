### Changed

- `rullst-orm`: dirty tracking fingerprints a `serde_json::Value` column
  (also inside `Option` or `Json`) from the value itself instead of from a
  copy, which every read of a model with a `RowSnapshot` used to build. The
  fingerprint is the same, so `save()` writes the same columns. Measured on
  in-memory SQLite with 50 rows holding a 400-byte document, the capture fell
  from about 3.2 µs to 1.0 µs per row and a `get()` of the page from about
  390 µs to 265 µs. Other JSON column types keep the former fingerprint path.
