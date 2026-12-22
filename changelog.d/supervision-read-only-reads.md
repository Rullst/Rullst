### Changed

- `rullst-supervision`'s SQLite store no longer takes its single write lock
  for an operation that only reads (`authority`, `parental`,
  `learning_access`, `latest_exam`, `session`, `events`, `observations`).
  Such an operation now reads one consistent snapshot of committed state in a
  deferred transaction, with the same configuration, clock and capacity
  checks, so concurrent lesson-access checks no longer queue behind each other
  or behind a writer. The first read in a later second still records it as
  the clock's high-water mark, so a clock that goes back keeps failing with
  `SupervisionError::Clock`; when a change was committed after its snapshot,
  the read waits for it and reads again (at most three snapshots, then
  `SupervisionError::Conflict`), so it never returns a result older than a
  change recorded at an earlier second. The store's connections now cap the
  write-ahead log a checkpoint leaves at 4 MiB (`journal_size_limit`), and
  `purge_expired` ends with a best-effort `wal_checkpoint(TRUNCATE)`, so
  sustained concurrent reads no longer leave the log file growing.
