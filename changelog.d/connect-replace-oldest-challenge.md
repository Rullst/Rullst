### Added

- **`MemoryChallengeStore::replace_oldest_when_full` and
  `SqlChallengeStore::replace_oldest_when_full`** (`rullst-connect`): a save
  into a store that is still full after dropping expired challenges replaces
  the one that expires first, instead of failing with
  `ChallengeError::CapacityExceeded`. The default still refuses. A full
  store that refuses ends new sign-ins, and one that replaces ends the oldest
  sign-ins in progress; keep a budget on the start route in both cases. Every
  process that shares a table needs the option with the same `max_entries`: a
  save through a smaller limit deletes live challenges down to that limit.
