### Fixed

- `SqlChallengeStore` handles with `replace_oldest_when_full()`
  (`rullst-connect`) could together leave more than `max_entries` challenges
  in PostgreSQL, MySQL or MariaDB when they saved at once. The limit now holds
  on every database while each handle on the table uses the option. Saves near
  the limit run one at a time for that; saves far from it still run side by
  side. A handle that refuses when it is full is unchanged and can pass the
  limit by the number of concurrent saves. No table changes.
