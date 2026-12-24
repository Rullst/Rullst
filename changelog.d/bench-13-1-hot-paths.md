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
  noisy ratios are only reported. On 32 hosted runners of six CPU models
  ([run](https://github.com/venelouis/rullst-ci/actions/runs/51342765282),
  with the WAF rules of commit 9c962150b), the crafted 1 MiB body of the
  13.1.0-rc.1 Known limitations took 12.2-25.0 ms under the 13.0 rules and
  37.8-78.3 ms under 13.1 (2.96 to 3.15 times as long), and the slowest 1 MiB
  body found for the rules of this release 20.9-44.4 ms and 144-284 ms (6.1
  to 7.1 times). For one in-process request to a handler that does no work,
  with the default configuration and no query string, `Referer`, `User-Agent`
  or body, the 13.1 baseline took 0.28 to 0.87 µs less than the 13.0 one
  (0.78 to 0.90 of its time); with a browser's headers, query string and
  cookies, 0.29 to 0.62 µs less; but a 162-byte form took 0.24 to 0.82 µs
  more (separately, the 13.1 WAF rules alone cost 0.38 to 0.72 µs more on a
  90-byte form). On a CPU model the calibration
  has no row for, the ratios of the WAF on a crafted body are reported, not
  enforced.
  [Performance diagnostics](https://github.com/Rullst/Rullst/blob/main/docs/src/performance-diagnostics.md#6-131-hot-path-benchmarks-and-their-ratio-gate)
  lists what they do not measure.
