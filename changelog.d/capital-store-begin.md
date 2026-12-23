### Added

- `rullst-capital`: `SqlQuotaStore::begin` and `SqlWebhookReplayStore::begin`
  open a transaction on the store's pool for `reserve_with_transaction`,
  `release_with_transaction`, `check_and_record_event_key_with_transaction` and
  `check_and_record_payload_with_transaction`. On MySQL and MariaDB, a future of
  `store.pool().begin()` dropped while the server answers `BEGIN` returns its
  connection to the pool inside a transaction; the new methods run `BEGIN` in
  their own Tokio task there, as the stores' own operations do. The guides now
  use them. `pool()` and the `*_with_transaction` methods are unchanged, so an
  application that calls `store.pool().begin()` on MySQL or MariaDB should
  replace it with `store.begin()`.
