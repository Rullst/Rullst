### Changed

- `rullst-orm`: Meilisearch and Algolia indexing tasks are polled 10, 20 and
  40 ms apart and then every 50 ms, instead of every 100 ms, within the same
  10-second bound (at most 202 polls per task instead of 100), so a save of a
  searchable model that waits for its task returns closer to the moment the
  task finishes. The default still returns only once the write is
  searchable.
