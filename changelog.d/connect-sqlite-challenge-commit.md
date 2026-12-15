### Security

- `rullst-connect`: `SqliteChallengeStore` could hand out a login challenge
  and keep it consumable. Outside a transaction its `DELETE … RETURNING`
  commits after it returned the row, and SQLx's SQLite driver discarded what
  followed the first row, so when the commit failed (beside a reader that
  holds a rollback-journal database past the busy timeout, or on a full disk)
  SQLite undid the delete while `remove`/`take` returned the challenge, and
  the same challenge could be taken again until it expired or was purged. The
  statement is now read to its end, so a failed commit returns
  `ChallengeError::StorageUnavailable("consume challenge")` and the challenge
  is consumed at most once. Replaying a callback this way still needs the
  victim's `HttpOnly` challenge cookie and an authorization code the provider
  accepts again. PostgreSQL and MySQL stores were not affected. Present since
  13.0.0.
