### Added

- `rullst-labs`: `LeasedJob::report_margin()` returns the seconds between the
  exercise's wall limit, counted from the claim, and the lease end: 15, or as
  little as 6 for a job claimed close to its expiry, whose lease is capped at
  that expiry. A runner can use it to stop the worker early enough that its
  `Rejected(TimeLimit)` report still reaches `complete`.
- `rullst-labs`: `StoreConfig::strict_lease_margin()` (opt-in) claims a job,
  and queues it again after reconciliation, only while more than its wall
  limit plus 15 seconds of lifetime remain, so every lease has the full
  15-second margin; `submit` then refuses shorter lifetimes (`InvalidInput`
  for `ttl_seconds`, `Expired` for the Submit permission), and a job with less
  slack ends `Expired` without running. It is not persisted: set it in every
  process that submits or claims. The default thresholds are unchanged.
