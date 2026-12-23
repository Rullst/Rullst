### Fixed

- `rullst-ai`'s `InMemoryRagRetriever` copies only the documents a query
  returns (at most 32), not every document of the tenant, while it holds its
  lock.
