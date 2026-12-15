### Fixed

- SQLite queue: a claim whose commit failed was still handed to a worker.
  Outside a transaction the claim's `UPDATE … RETURNING` commits after it
  returned the job, and SQLx's SQLite driver discarded what followed the
  first row, so when the commit failed (beside a reader that holds a
  rollback-journal database past the busy timeout, or on a full disk) SQLite
  undid the claim while `pop`/`pop_with_lease` returned the job: the job
  stayed `pending`, every poll claimed and ran it again, and the attempt
  number that fences a claim was handed out twice. The claim is now read to
  its end, so a failed commit is returned as the claim's error, the job stays
  `pending` and the worker reports the error and polls again. Present since
  13.0.0.
