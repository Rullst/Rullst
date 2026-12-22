### Added

- `[security] waf_max_bodies_in_flight` (`SecurityConfig::waf_max_bodies_in_flight`,
  unset by default) bounds the request bodies the WAF holds at once while it
  reads, waits to screen and screens them. When set, a request whose body the
  WAF would read while that many are held is refused at once with `503`,
  `Retry-After: 5` and rule `body-screening-busy`, before its body is read;
  the development report logs it and passes the body on uninspected.
  Without it, clients sending many large or stalled bodies hold up to 1 MiB
  of memory each with no limit. Pair it with `[server]
  request_body_timeout_seconds`, so a body that stops arriving gives its
  place back. `SecurityConfig::validate` accepts 1 to 65,536.
