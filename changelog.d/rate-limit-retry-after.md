### Added

- The `429` of `Server::rate_limit`, `rullst::rate_limit_middleware` and, in
  `rullst-security`, `rate_limit_middleware` and `peer_rate_limit_middleware`
  carries `Retry-After`: the whole seconds until the refused client's bucket
  holds a token again, or until the window that refused it ends. The header is
  left out when the limiter cannot tell: a limit that never admits, or a
  full table of clients.
