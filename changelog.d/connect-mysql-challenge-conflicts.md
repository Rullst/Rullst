### Fixed

- **`SqlChallengeStore` on MySQL and MariaDB repeats a save or a consumption
  that the server refused because of a concurrent one** (error 1213, a
  deadlock, or MariaDB's 1020, a row changed since the transaction's snapshot),
  at most nine times. Concurrent saves that delete rows of a full store meet
  these errors, and each was a `ChallengeError::StorageUnavailable` before. The
  repeated transactions run at `READ COMMITTED`.
