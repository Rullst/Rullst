### Fixed

- `rullst-auth`: on MySQL and MariaDB, concurrent first sign-ins of accounts
  with no session row could deadlock, and the session registry answered
  `SessionRegistryError::Unavailable` to all but one of them (the generated
  login page says "Error starting session"). The per-account `DELETE` of
  expired sessions took an InnoDB gap lock that each sign-in then waited on
  for its `INSERT`. A sign-in now deletes the account's expired sessions in a
  statement of its own before the transaction that counts, evicts and
  inserts, so that transaction holds no gap lock. Results are unchanged on
  every database. Present since 13.0.0.
