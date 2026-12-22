### Changed

- The Core WAF screens a request head whose screened parts (path and query,
  `User-Agent`, `Referer` and cookies) add up to more than 64 KiB on Tokio's
  blocking pool, in the same slots and with the same five-second wait as a
  body over 64 KiB, so the async worker that read it keeps serving other
  requests. Verdicts are unchanged; such a head that waited five seconds for
  a slot is refused with the existing `503` (`body-screening-busy`). A
  smaller head is screened on the worker, as before. This applies under
  every `[app] behavior`.
- Under `[app] behavior = "13.1"`, `Server::shield` (Traffic Shield) admits
  requests inside the security baseline, just before `Server::rate_limit`
  and before the WAF and CSRF, with the same health-probe and
  development-poll exemptions: a request it sheds gets its `503` before its
  head is screened or its body read, and an admitted request stays counted
  as active until the handler is done with it or the request is dropped.
  Lifecycle admission now runs after the shield, so a server that is
  draining and overloaded at once answers with Traffic Shield's `503`. Under
  `behavior = "13.0"` the order is unchanged.
