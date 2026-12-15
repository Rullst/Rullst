### Security

- `rullst-security::rate_limit_middleware` now pairs its per-peer IPv4 / IPv6 `/64`
  window (120 requests/minute) with an aggregate IPv6 `/48` ceiling (480
  admitted requests/minute), preventing a client rotating `/64` subnets
  within a single `/48` allocation from exhausting the 16,384-entry identity
  table. A request is refused at the ceiling before its `/64` takes a slot in
  that table, and is counted against the `/48` only once its own `/64` limit
  admitted it, so one `/64` that keeps sending past its limit cannot use up
  the budget of its neighbours. This is a security exception to the
  compatibility policy and applies to every application that mounts this
  middleware, whatever `[app] behavior` says, because `rullst-security` reads
  no application configuration: every IPv6 client inside one `/48` now shares
  480 requests per minute. A `/48` is the prefix commonly delegated to a
  whole site, and an operator can number many unrelated subscribers out of
  one, so four `/64`s at their own limit use the budget up and the other
  clients of that prefix receive `429` until the window ends. The two numbers
  are not configurable. An application whose clients share large prefixes
  (a campus, a carrier, an IPv6 VPC) should build its own middleware on
  `RateLimiter::check` with the key and budget it needs, or use Core's
  configurable `rullst::rate_limit_middleware`, which keys per IPv4 address
  or IPv6 `/64` and has no `/48` ceiling.
