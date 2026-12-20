### Security

- `rullst-core`: a request body over 64 KiB waits at most five seconds for a
  WAF screening slot (one per available CPU, at least two); then the request
  is refused with `503`, `Retry-After: 5` and the WAF rule
  `body-screening-busy` (`refused by waf` in the access log; development
  logs the rule and passes the request). 13.1.0-rc.1 let it wait without a
  limit, each waiting request holding its body of up to 1 MiB. This applies
  under every `[app] behavior`. A request dropped while it waits gives up its
  place, and a slot is released when its screening ends. The wait starts
  once the body has been read, which the WAF does not limit in time.
- `rullst-core`: with `[app] behavior = "13.1"`, `Server::rate_limit` runs
  inside the security baseline, after the secure headers and CORS and before
  the WAF and CSRF, in the static and the hot-reload server. A request over
  its budget gets `429` before the WAF screens its path, query, headers or
  body and before CSRF reads a form body; requests that the WAF, CSRF,
  lifecycle admission or Traffic Shield refuse now take a token too. The
  client key, the health-probe and development-poll exemptions and the
  `429` response with its security headers are unchanged. Without the
  setting the 13.0.0 order is kept (the WAF and CSRF first), so the
  limitation listed for 13.1.0-rc.1 remains for those applications; rate
  limiters on the application's routes, such as the generated
  `credential_rate_limit`, still run after the WAF and CSRF, because the
  router that matches their routes is inside the baseline.
  `cargo rullst upgrade` lists the change with the other `behavior = "13.1"`
  items.
