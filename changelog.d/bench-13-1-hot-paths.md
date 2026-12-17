### Added

- Benchmarks of the paths 13.1 changed, each under the 13.0 rules and under
  `[app] behavior = "13.1"` of the same build: the Core WAF on small, 96 KiB
  and 1 MiB request bodies (benign, and crafted to exercise the 13.1 decoding
  passes), eight large bodies screened at once, the CSRF token, `CspNonce`,
  `csrf_middleware`, and requests through the production security baseline
  with a per-request `SecurityConfig` (13.0) and the shared
  `Arc<SecurityConfig>` (13.1). They run in `bench.yml` on every push to
  `main` and on pull requests that change those paths, and publish to a new
  "13.1 hot paths" dashboard. The job fails when a ratio of two figures of
  the same run (a layer over the same request without it, 13.1 over 13.0,
  or a large body over a fixed reference workload) leaves its bounds in
  `.github/hot-path-benches/budget.toml`, calibrated per CPU model; a few
  noisy ratios are only reported. On 32 hosted runners of seven CPU models
  ([A](https://github.com/venelouis/rullst-ci/actions/runs/50160979732), [B](https://github.com/venelouis/rullst-ci/actions/runs/50163250088), [C](https://github.com/venelouis/rullst-ci/actions/runs/50165977757),
  [D](https://github.com/venelouis/rullst-ci/actions/runs/50173444593)), the crafted 1 MiB body of the 13.1.0-rc.1 Known
  limitations took 16.4-36.5 ms under the 13.0 rules and 47.0-107.0 ms under
  13.1 (2.76 to 2.98 times as long). For one in-process request to a handler
  that does no work, with the default configuration and no query string,
  `Referer`, `User-Agent` or body, the 13.1 baseline took 0.17 to 0.94 µs
  less than the 13.0 one (0.78 to 0.94 of its time); with a browser's
  headers, query string and cookies, 0.36 to 1.16 µs less; but a 162-byte
  form took 0.32 to 0.86 µs more (separately, the 13.1 WAF rules alone cost
  0.42 to 1.00 µs more on a 90-byte form). On a CPU model the calibration
  has no row for, the ratios of the WAF on a crafted body are reported, not
  enforced.
  [Performance diagnostics](https://github.com/Rullst/Rullst/blob/main/docs/src/performance-diagnostics.md#6-131-hot-path-benchmarks-and-their-ratio-gate)
  lists what they do not measure.
