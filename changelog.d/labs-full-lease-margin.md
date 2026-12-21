### Fixed

- `rullst-labs`: a job claimed close to its expiry got a lease cut short at
  that expiry, as little as 6 seconds after the exercise's wall limit instead
  of the documented 15, and `claim_next` takes the job closest to expiry
  first, so under a backlog this was common. A runner that stopped the
  attempt at the wall limit and reported `Rejected(TimeLimit)` within 15
  seconds then missed the lease, and the learner saw an expired job instead
  of a time limit. A job is now claimed, and queued again after
  reconciliation, only while more than its wall limit plus 15 seconds of
  lifetime remain (was 5), so every lease ends 15 seconds after the wall
  limit. `submit` refuses a `ttl_seconds` of at most the wall limit plus 15
  seconds with `InvalidInput` (was 5) and a shorter Submit permission with
  `Expired`; grant Submit for the expected queueing time plus that margin.
