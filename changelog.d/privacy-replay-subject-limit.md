### Added

- **A bound per subject in the replay stores of `rullst-privacy`**:
  `with_subject_limit(SubjectLimit::new(max, key)?)` on `SqliteReplayStore`,
  `PostgresReplayStore` and `MemoryReplayStore` refuses the next claim of a
  subject that holds `max` unexpired ones with the new
  `AgeError::SubjectCapacity`, so one account cannot use the capacity all
  subjects share. It is off by default. It needs schema version 2, reached
  with a migration that keeps the claims: `SqliteReplayStore` runs it in
  `with_subject_limit`, and `PostgresReplayStore::prepare_subject_limit` is a
  step for the deployment role. Rullst 13.0 and 13.1.0-rc.1 refuse a
  version 2 store, so upgrade every process first. `ReplayStore` gains the
  provided method `claim_for`, and `SubjectBinding` the accessors `subject`
  and `tenant`.
