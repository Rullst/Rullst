### Changed

- `rullst-supervision`'s SQLite store no longer takes its single write lock
  for an operation that only reads (`authority`, `parental`,
  `learning_access`, `latest_exam`, `session`, `events`, `observations`).
  Such an operation now reads one consistent snapshot of committed state in a
  deferred transaction, with the same configuration, clock and capacity
  checks, so concurrent lesson-access checks no longer queue behind each other
  or behind a writer. A read still records a later second as the clock's
  high-water mark, in a short write of its own at most once per second, so a
  clock that goes back keeps failing with `SupervisionError::Clock`.
