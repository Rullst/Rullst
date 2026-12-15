### Fixed

- `rullst-media`: an intent left behind by a call that failed or timed out (a
  failed webhook refresh, a metadata update after a create, a restart) made
  `update`, `delete`, `refresh` and `publish` return `Busy` on every retry
  until someone called `reconcile`, although the documentation says to retry
  `Busy` with backoff. Once its 45-second lease has run out, or when it was
  never claimed, these calls now drive that intent first, as `reconcile` does,
  and then do their own work from the revision it leaves. An intent under a
  live lease is still `Busy`, a stopped one is still `Conflict`, and a stale
  revision is still `Conflict`.
