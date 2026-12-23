### Fixed

- `rullst-labs`: when 32 or more jobs waited for a teardown the controller
  could not confirm, `SqliteLabs::cleanup_candidates` returned the same ones
  on every call, and a job whose worker was lost later stayed `Running` and
  was never returned. The call now returns the jobs it fences first, and
  `SqliteLabs::cleanup_candidates_after` (new) reads the waiting jobs in
  pages.
