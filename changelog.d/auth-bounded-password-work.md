### Security

- **`hash_password_async` and `verify_password_async` run at most one Argon2id
  hash per available CPU at once in a process** (at least four), which bounds
  the memory they hold; `SqlRecoveryStore` hashes through them. Further calls
  wait in arrival order, without a time limit: a burst of hashing delays the
  logins that arrive after it in proportion to its length, so keep a rate limit
  on the route and use a timeout where a request must not wait. The synchronous
  functions do not count towards the limit. The results are unchanged.
