### Fixed

- MariaDB can answer an UPDATE or DELETE stopped by `KILL QUERY` or
  `max_statement_time` with zero rows and no error. `SqlChatMemory` (feature
  `sql-memory`) then reported `RevisionConflict` without another writer, and
  `delete_conversation` said that there was nothing to delete; both now
  return `ChatMemoryError::StorageUnavailable` and change nothing. The MySQL
  login-challenge store of `rullst-connect` answers `StorageUnavailable`
  instead of `NotFound` in the same case.
