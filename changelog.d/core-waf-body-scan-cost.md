### Changed

- `rullst-core`: the Core WAF screens a request body with less CPU time, and
  no longer on the async worker thread when the body is over 64 KiB. Each
  decoded form of the text was scanned once per substring signature (13
  scans), and every `;`, `|`, `&&` or `$(` tried each shell command and SQL
  statement word in turn; one scan now checks every signature, trying only
  the words that start with the byte found there. On an AMD Ryzen 5 7520U the
  slowest crafted 1 MiB body measured took about 540 ms under
  `[app] behavior = "13.1"` and 185 ms under the 13.0 rules; the slowest now
  takes about 95 ms and 30 ms. A body over 64 KiB is screened on Tokio's
  blocking pool, so a worker keeps serving other requests meanwhile; at most
  one such body per available CPU (at least two) is screened at a time, and
  the others wait. The
  verdicts are unchanged. A screening task that does not finish (it
  panicked, or the runtime is shutting down) refuses the request with `503`.
  The WAF still runs before `Server::rate_limit` and Traffic Shield;
  `docs/src/security-layers.md` now says so and suggests rate and body-size
  limits in the reverse proxy.
