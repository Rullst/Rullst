### Fixed

- **`SqlChallengeStore` on MySQL and MariaDB repeats a save or a consumption
  that the server refused because of a concurrent one** (error 1213, a
  deadlock, or MariaDB's 1020, a row changed since the transaction's snapshot),
  at most nine times. Concurrent saves that delete rows of a full store meet
  these errors, and each was a `ChallengeError::StorageUnavailable` before. The
  repeated transactions run at `READ COMMITTED`, or at the server's own
  isolation level when it logs by statement (`binlog_format=STATEMENT`), where
  conflicts can remain: with 400 saves at once into a full store of 20,
  between 23 and 112 of 4,000 still failed on MySQL 8.4 and 2,022 on MariaDB
  11.8, against none with the default settings.
