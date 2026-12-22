### Changed

- `rullst-mail`'s `PostgresSuppressionStore::lookup` no longer locks the
  namespace control row or commits a write before each send: it reads in a
  read-only transaction, so pre-send checks of all hosts sharing a namespace
  run in parallel instead of one at a time. A suppression committed before a
  lookup starts is still always seen; lookups no longer advance the
  namespace clock, which ingestion and retention still do. `SuppressionGuard`
  now looks a recipient up again after 200 ms and then after 1 s (within 15 s)
  when the store reports `StorageUnavailable`, so a brief pool or lock wait no
  longer fails the message or its queued job; only the lookup is repeated,
  never a send.
