### Security

- `rullst-security::rate_limit_middleware` now pairs its per-peer IPv4 / IPv6 `/64`
  window (120 requests/minute) with an aggregate IPv6 `/48` ceiling (480
  requests/minute) evaluated first, preventing a client rotating `/64` subnets
  within a single `/48` allocation from exhausting the 16,384-entry identity
  table.
