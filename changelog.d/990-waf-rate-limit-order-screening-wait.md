### Security

- `rullst-core`: a request body over 64 KiB that has waited five seconds
  for a WAF screening slot (one per available CPU, at least two) when a slot
  reaches it is refused with `503`, `Retry-After: 5` and the WAF rule
  `body-screening-busy` (`refused by waf` in the access log; development
  logs the rule and passes the request), and the slot goes to the next
  request in line. 13.1.0-rc.1 let it wait without a limit, each waiting
  request holding its body of up to 1 MiB. The deadline is checked when a
  slot frees rather than by a timer, so it needs no Tokio timer and a
  request is refused at the latest when the first screening running at its
  deadline ends. This applies under every `[app] behavior`; a short burst of
  more than about five seconds of screening work now answers `503` to the
  large bodies behind it where rc.1 delayed them. A request dropped while it
  waits gives up its place, and a slot is released when its screening ends.
  The wait starts once the body has been read, which the WAF does not limit
  in time.
- `rullst-core`: `Server::rate_limit` and Traffic Shield exempt only a bare
  `GET`/`HEAD` of `/health` or `/ready`: one whose body is empty (by end of
  stream) and whose query string and headers hold at most 4 KiB. A probe
  with a body or a larger head now takes a token and can be shed; before,
  the WAF read and screened its body (up to 1 MiB) with no budget at all.
  This applies under every `[app] behavior`.
- `rullst-core`: with `[app] behavior = "13.1"`, `Server::rate_limit` runs
  inside the security baseline, after the secure headers and CORS and before
  the WAF and CSRF, in the static and the hot-reload server. A request over
  its budget gets `429` before the WAF screens its path, query, headers or
  body, before a signed webhook is verified and before CSRF reads a form
  body; requests that the WAF, CSRF, lifecycle admission or Traffic Shield
  refuse now take a token too. The default client key, the exemptions and
  the `429` response with its security headers are unchanged; a custom key
  extractor runs before the WAF step and CSRF, so it no longer sees an
  extension that a `MachineRequestVerifier` attached or `CsrfToken`. Such a
  `429` closes the connection with the body unread, so a client still
  sending may see a reset. With a CORS policy every `OPTIONS` request is
  answered before the limiter, as before. Without the setting the 13.0.0
  order is kept (the WAF and CSRF first), so the limitation listed for
  13.1.0-rc.1 remains for those applications; rate limiters on the
  application's routes, such as the generated `credential_rate_limit`,
  still run after the WAF and CSRF, because the router that matches their
  routes is inside the baseline. `cargo rullst upgrade` lists the change
  with the other `behavior = "13.1"` items.
