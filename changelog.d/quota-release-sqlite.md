### Fixed

- `SqlQuotaStore::release` on SQLite failed with `StorageUnavailable` for about
  half of the calls when two or more ran at once, and the units of those grants
  stayed counted. `QuotaGate`, which releases the grant of an operation that
  failed, was affected too. The release now takes SQLite's write lock with its
  first statement and waits for other writers, as a reservation does. Other
  databases were not affected.
