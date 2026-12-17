### Added

- Benchmarks of the paths 13.1 changed, each under the 13.0 rules and under
  `[app] behavior = "13.1"`: the Core WAF on small, 96 KiB and 1 MiB request
  bodies (benign, and crafted to exercise the 13.1 decoding passes), eight
  large bodies screened at once, the CSRF token, `CspNonce`,
  `csrf_middleware`, and one request through the production security
  baseline with a per-request `SecurityConfig` (13.0) and the shared
  `Arc<SecurityConfig>` (13.1). They run in `bench.yml` on every push to
  `main` and on pull requests that change those paths, and publish to a new
  "13.1 hot paths" dashboard; the job fails when a ratio of two figures of
  the same run (a layer over the same request without it, 13.1 over 13.0,
  or a large body over a fixed reference workload) exceeds its limit in
  `.github/hot-path-benches/budget.toml`. On 24 hosted runners of six CPU
  models ([1](https://github.com/venelouis/rullst-ci/actions/runs/50147408730),
  [2](https://github.com/venelouis/rullst-ci/actions/runs/50149396211),
  [3](https://github.com/venelouis/rullst-ci/actions/runs/50149599458)), the
  crafted 1 MiB body of the 13.1.0-rc.1 Known limitations took 17-35 ms
  under the 13.0 rules and 48-100 ms under 13.1 (2.75 to 2.87 times as
  long), and a request through the 13.1 baseline 0.79 to 0.86 of the time
  of the same request through the 13.0 one.
  [Performance diagnostics](https://github.com/Rullst/Rullst/blob/main/docs/src/performance-diagnostics.md#6-131-hot-path-benchmarks-and-their-ratio-gate)
  lists what they do not measure.
