### Fixed

- `SqlQuotaStore` (`rullst-capital`, feature `quota-sql`) repeats a reservation
  or a release that MySQL or MariaDB refused because of a concurrent one on the
  same subject (error 1213, a deadlock, or error 1020 of MariaDB since 11.6.2, a
  row changed since the transaction's snapshot), at most nine times. Each was a
  `QuotaError::StorageUnavailable` before: with 16 calls at once on one subject
  of MariaDB 11.8, 596 of 960 reservations failed in a test, and none does now.
  Nothing was granted or released twice in either case. A transaction the
  application opened itself is never repeated; `reserve_with_transaction` and
  `release_with_transaction` say what to do.
- On MySQL and MariaDB, `QuotaError::LimitExceeded` could report as `used` the
  count from before concurrent reservations, even `0` for an exhausted limit.
  It now reports the count that refused the reservation.
- `SqlWebhookReplayStore` (feature `webhook-sql`) repeats its own claim and the
  release of a claim in the same way. With webhooks arriving at once, MySQL or
  MariaDB could rarely refuse the release that follows a failed handler; the
  provider's retry was then refused as a replay, and the event was lost.
- MariaDB can answer an UPDATE or DELETE stopped by `KILL QUERY` or
  `max_statement_time` with zero rows and no error. `SqlQuotaStore::release`
  then said "already released" (`Ok(false)`) while the units stayed used, and
  `reserve` could refuse a request that was within the limit. Both now return
  `QuotaError::StorageUnavailable`, and nothing is changed. The release of a
  webhook claim checks the same.
- A webhook claim that could not be released after a server error
  (`with_retry_after_server_error`) is logged as an error with `tracing`; the
  failure was silent before.
- `SqlQuotaStore::reserve_with_transaction` removes its claim also when one
  request asks for more units than the whole limit. A caller that committed
  after that `LimitExceeded`, instead of rolling back, kept the claim without
  units, and the same event then answered `CorruptState`.
