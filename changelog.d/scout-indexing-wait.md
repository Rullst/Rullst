### Added

- `rullst-orm`: `without_indexing_wait()` on `MeilisearchEngine`,
  `AlgoliaEngine` and `ElasticsearchEngine` (opt-in, `scout-http`): a save or
  delete of a searchable model returns once the engine has accepted the
  write, instead of waiting until it is searchable. Meilisearch and Algolia
  tasks are then watched in the background (at most 64 per engine; beyond
  that the call waits as before), and one that fails or does not finish
  within 10 seconds is logged at `warn` level through `tracing`;
  Elasticsearch omits `refresh=wait_for`. `waits_for_indexing()` reports the
  mode.
