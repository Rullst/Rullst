### Fixed

- `SqlChatMemory` (feature `sql-memory`) on MariaDB: a statement that the
  server stopped is reported as `ChatMemoryError::StorageUnavailable`, and
  nothing is changed. `append_exchange` could answer `RevisionConflict` then,
  and `delete_conversation` that there was nothing to delete.
- The MySQL/MariaDB login-challenge store of `rullst-connect` answers
  `StorageUnavailable` instead of `NotFound` in the same case.
