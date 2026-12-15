### Fixed

- The Redis cache and Redis queue drivers kept their shared connection after a
  reply timed out and after a `READONLY` reply, so they stayed down after
  Redis came back or failed over: when the Redis host was lost without a
  connection reset, every later operation waited for its timeout on the dead
  socket until the kernel gave up on it (many minutes), and a primary demoted
  to replica refused every write while reads still answered. Both drivers now
  replace the connection after a reply that timed out (500 ms for the cache,
  10 s for the queue) and after a `READONLY` reply, so the failing operation
  still returns its error and the next one reconnects. Other error replies
  keep the connection. Present since 13.0.0.
