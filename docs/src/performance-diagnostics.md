# Deep Performance & Reliability Diagnostics

Beyond the cross-framework [Benchmarks](https://github.com/Rullst/Benchmarks)
suite and the blocking PR/main ratio guard in
[`.github/check-stack-throughput.py`](https://github.com/Rullst/Rullst/blob/main/.github/check-stack-throughput.py),
Rullst maintains six reproducible internal diagnostic suites inside `Rullst/Rullst`
to isolate middleware cost, verify heap allocation overhead, guard ORM query
efficiency, stress realtime backpressure without relaxing security layers, and
time the paths 13.1 changed under both `[app] behavior` settings.

## 1. Middleware Layer-by-Layer Isolation

`.github/stack-throughput` builds both the minimal Axum router (`/text`,
`/json`, `/html`) and isolated layer stacks using Rullst's production defaults:

| Stack identifier | Active layers |
| :--- | :--- |
| `minimal` | Raw Axum routes only |
| `layer:headers` | `headers_middleware` (CSP, HSTS, X-Frame-Options, Referrer-Policy, COOP) |
| `layer:waf` | `waf_middleware` only |
| `layer:csrf` | `csrf_middleware` only (cookieless token mint + HMAC sign) |
| `layer:baseline` | Full `apply_security_baseline` (`13.0` mode: headers + CORS + cookies + WAF + CSRF + owned `SecurityConfig` clone) |
| `layer:baseline-shared` | Full `apply_security_baseline_shared` (`13.1` `[app] behavior = "13.1"` mode sharing `Arc<SecurityConfig>`) |
| `generated-no-log` | Full `Server` stack with `RULLST_ACCESS_LOG=off` and `/static` mount |
| `generated` | Full `cargo rullst new` `Server` stack (cookieless `/json`) |
| `generated-cookie` | Full `Server` stack sending a pre-minted `rullst_csrf` cookie |

`--layers` measures throughput for the eight stacks other than
`layer:baseline-shared`, which only the allocation profiler (section 2) runs:
no throughput figure exists yet for the `behavior = "13.1"` mode
([#966](https://github.com/Rullst/Rullst/issues/966)). The `generated*` stacks
start `Server` in a directory without `Rullst.toml`, so they measure the 13.0
defaults, not the `behavior = "13.1"` that `cargo rullst new` writes. Run the
eight stacks with `bombardier` 2.0.2 pinned across separate CPU pairs:

```bash
python3 .github/check-stack-throughput.py --layers --report-only \
  --bombardier /path/to/bombardier \
  --work target/stack-layers \
  --out target/stack-layers-results
```

## 2. Deterministic Per-Request Heap Allocation Profiler

Hosted CI runner CPUs vary across models; heap allocation counts do not. The
`alloc_profile` binary inside `.github/stack-throughput` installs a counting
`GlobalAlloc` wrapper and drives `minimal`, each individual `layer:*`,
`layer:baseline` and `layer:baseline-shared` (each with and without
`rullst_csrf`) through `tower::ServiceExt::oneshot` on a single-threaded Tokio
runtime over `/text`, `/json`, and `/html`. It measures the router in process:
no `Server`, access log, socket or request body. The 13.1 changelog's figures
for `layer:baseline-shared` (23 to 25 fewer allocations per request than the
same stack before the change, 53.3 % to 54.5 % of the allocations it added
over `minimal`) come from the
[#958](https://github.com/Rullst/Rullst/pull/958) pull request, 2,000 requests
per stack; no `perf-profile.yml` run has recorded them on a release candidate
yet:

```bash
cp Cargo.lock .github/stack-throughput/Cargo.lock
cargo run --release --manifest-path .github/stack-throughput/Cargo.toml \
  --bin alloc_profile -- --json target/alloc-profile.json
```

## 3. ORM vs Plain SQLx Statement Count Parity

[`rullst-orm/tests/orm_vs_sqlx_statements_test.rs`](https://github.com/Rullst/Rullst/blob/main/rullst-orm/tests/orm_vs_sqlx_statements_test.rs)
records every `sqlx::query` event and `rullst.orm.transaction.begin` span
sent to SQLite and fails CI if common ORM operations emit hidden extra queries
or per-row transactions compared to equivalent plain SQLx queries:

- `save()` insert (`1` statement, `0` transactions with the single-statement save opted in and the timeout `0`)
- `find(id)`, `all()`, filtered/ordered/limit-offset `get()`, and `count()` (`1` statement, `0` transactions)
- `paginate()` (`2` statements: `COUNT(*)` + `SELECT LIMIT/OFFSET`, `0` transactions)
- Tracked single-column dirty `save()` (`1` `UPDATE ... RETURNING *`, zero hidden `SELECT`)
- Full-row model `save()` update (`1` `UPDATE`, `0` transactions)
- `update_partial()` (`1` reload `SELECT` + `1` `UPDATE`, `1` transaction)
- `delete()` (`1` `DELETE`, `1` transaction)
- Batched updates inside `Orm::transaction` (`1` transaction total across N writes)

What it does not count. SQLx emits no `sqlx::query` event for `BEGIN`,
`SAVEPOINT`, `RELEASE`, `COMMIT` or `ROLLBACK`, so transaction control is
counted only through the `rullst.orm.transaction.begin` span, and savepoints
not at all. A "transaction" above is therefore two more round trips that plain
SQLx does not send (`BEGIN` and `COMMIT`): `delete()`, `update_partial()` and,
unless the application opted in to the single-statement save
(`Orm::set_single_statement_save(true)` with the query timeout off, which the
file sets), `save()` itself. These direct calls, and `force_delete()`,
`restore()`, `restore_revision()` and an auditable `save()`, open no savepoint
inside their own transaction (since 13.1.0-rc.2; before, `delete()` sent
`BEGIN`, `SAVEPOINT`, `DELETE`, `RELEASE`, `COMMIT`, and `update_partial()`
two savepoints). The driver contract's `own_transaction_savepoints` checks
that on PostgreSQL and MySQL/MariaDB, where SQLx logs `COMMIT`, `ROLLBACK`
and the savepoint releases and rollbacks. Each `save()` inside
`Orm::transaction` runs in a savepoint, so N saves there send N `SAVEPOINT` and
N `RELEASE` statements besides `BEGIN`, the N writes and `COMMIT` (three saves:
11 round trips, where plain SQLx in one transaction sends 5). The file runs on
SQLite only (the driver contract's `save_paths` checks `save()` statements and
transactions on PostgreSQL and MySQL too) and measures counts, not time.

## 4. Realtime SSE & WebSocket Load and Backpressure

[`rullst-core/tests/realtime_load_test.rs`](https://github.com/Rullst/Rullst/blob/main/rullst-core/tests/realtime_load_test.rs)
exercises `BroadcastManager`, `TenantRealtime`, `PresenceTracker`, `RealtimeSse`,
and `rullst_core::ws::WebSocket` under concurrent load:

- High-fanout SSE (24 streams) where 1 intentionally stalled consumer lags past
  the 100-message ring buffer and disconnects cleanly without stalling the 23 fast consumers.
- Concurrent 12-tenant SSE isolation on identical logical room names, verifying
  zero cross-tenant leakage and zero leaked permits (`open_connections() == 0`).
- Concurrent 24-worker `PresenceTracker` multi-connection churn across 4 rooms.
- Loopback Axum + `tokio_tungstenite` WebSocket fanout (12 concurrent clients)
  with 2 abrupt mid-stream drops verifying server task cleanup and zero stalled broadcasts.

## 5. On-Demand CPU Hotspot & Profiling Workflow (`perf-profile.yml`)

Manual-only workflow [`.github/workflows/perf-profile.yml`](https://github.com/Rullst/Rullst/blob/main/.github/workflows/perf-profile.yml)
combines `--layers`, `alloc_profile`, and `perf record` / `perf report` into one
artifact bundle (`perf-profile-results-<sha>`). Per `MAINTAINING.md`, heavy
diagnostic and profiling runs may be dispatched on a synced maintainer fork
(such as `venelouis/rullst-ci`) to preserve organization runner headroom, while
recording the exact commit SHA and run URL for any resulting optimization.

## 6. 13.1 Hot-Path Benchmarks and Their Ratio Gate

Two Criterion benches of `rullst-core` time the paths that 13.1 changed, each
under the 13.0 rules and under `[app] behavior = "13.1"` (the last part of
each benchmark name). Both modes run in the same build: `13.0` is the
compatibility mode of this release, not the 13.0.0 release itself. The
`13.1 hot-path benchmarks` job of
[`bench.yml`](https://github.com/Rullst/Rullst/blob/main/.github/workflows/bench.yml)
runs them on every push to `main`, weekly, and on pull requests that change
the security middleware, the configuration, the benches or the gate, and
publishes them on the
[13.1 hot paths dashboard](https://rullst.github.io/Rullst/benches/hot-paths/).

| Bench | Groups | What one iteration is |
| :--- | :--- | :--- |
| `waf_bench` | `waf_body`, `waf_body_large` | One `POST` with a browser `User-Agent` through `waf_middleware`, the rules taken from a `BehaviorVersion` extension: a 90-byte form, 96 KiB and 1 MiB of benign JSON, and 96 KiB and 1 MiB text bodies built like the slowest shapes of [#984](https://github.com/Rullst/Rullst/pull/984), which give the 13.1 decoding passes work, and `crafted_text_1mib_worst`, the slowest 1 MiB text found for the rules of 13.1.0-rc.2. `no_waf` is the same request through the same extension and `from_fn` layers with a pass-through middleware in place of the WAF. |
| `waf_bench` | `waf_concurrent` | Eight crafted 1 MiB bodies at once on a four-worker runtime: the screening slots on Tokio's blocking pool. Reported, not gated. |
| `security_baseline_bench` | `csrf`, `csp_nonce` | `generate_csrf_token`, `mask_csrf_token`, `CspNonce::generate`, and the deferred nonce the header layer stores and a page reads. |
| `security_baseline_bench` | `csrf_middleware` | `csrf_middleware` alone: minting a token (no cookie), masking it (cookie sent) and verifying a masked `X-CSRF-Token` on a `POST`. |
| `security_baseline_bench` | `security_stack` | One request through the production baseline: `13.0` is `apply_security_baseline`, which clones an owned `SecurityConfig` per request, with the 13.0 WAF rules; `13.1` is `apply_security_baseline_shared` ([#958](https://github.com/Rullst/Rullst/pull/958)) with the 13.1 rules, as `Server` builds them; `no_layers` is the same request on the same routes. Four requests carry only what their name says (`text_mint` no cookie, `text_cookie`, `html_cookie`, `post_verify` with an `X-CSRF-Token` header and an empty body); `browser_get` (an HTML page with a query string, `User-Agent`, `Accept*`, `Referer` and three cookies) and `browser_form` (the same headers and a 162-byte form carrying `_token`) are closer to what a browser sends. |
| both | `reference` | Work that does not call Rullst: an FNV-1a hash of 1 MiB, and 64 random bytes in base64. |

Before timing, each bench checks the status of every request it measures (a
refused request would time a shorter path) and sends each router a request
that only the 13.1 rules refuse, so a benchmark named `13.1` cannot run the
13.0 rules, or the reverse.

```bash
cargo bench -p rullst-core --bench waf_bench -- --output-format bencher | tee hot.txt
cargo bench -p rullst-core --bench security_baseline_bench -- --output-format bencher | tee -a hot.txt
python3 .github/check-hot-path-benches.py hot.txt --report-only
```

### The gate

Absolute times on shared hosted runners depend on the CPU model GitHub
assigns, so
[`.github/check-hot-path-benches.py`](https://github.com/Rullst/Rullst/blob/main/.github/check-hot-path-benches.py)
limits ratios of two medians of the same run, listed in
[`.github/hot-path-benches/budget.toml`](https://github.com/Rullst/Rullst/blob/main/.github/hot-path-benches/budget.toml):
a layer over the same request without it, the 13.1 path over the 13.0 one,
and a body over 64 KiB over the FNV reference.

- Each calibrated CPU model (at least three calibration runners) has its own
  limit, about 10 % above that model's highest figure.
- On another model, the first two kinds of ratio (up to 1.37 times apart
  between models, at most 1.16 times within one) use one limit about 10 %
  above the highest figure of all runners. A ratio to the reference differs
  up to 1.69 times between models (at most 1.13 times within one for the
  gated ones), so on a
  model without a row it is reported in the job summary, not enforced, and
  the summary says so.
- The 13.1 rules over the 13.0 ones on a crafted body also have a lower
  bound, so a benchmark that stopped running the 13.1 rules fails.
- Reported only, on every model: 1 MiB of benign JSON, which varied up to
  1.15 times between runners of one model and also moved between runs on
  one runner (the same binary started later for the JSON benchmarks alone,
  on the same runner, took 1.07 to 1.35 times as long; whether what ran
  before it in the process or the later start explains this is not
  established), and the CSRF and nonce primitives (31 to 137 ns, printed in
  whole nanoseconds, about 3 % per step at 31 ns, and up to 1.23 times apart
  on one model). `csrf_middleware/*` and `security_stack/*` gate
  those primitives inside a request.

The job fails on a ratio out of its bounds or a benchmark that no longer
runs; its summary gives each ratio, the limit and where it came from, and a
suggested limit.

Calibration ran the steps of the job itself (`cargo bench` after building,
the same actions and environment) with `--report-only` on 32 runners in four
batches started between 21:23 and 22:30 UTC on 17 December 2026
([A](https://github.com/venelouis/rullst-ci/actions/runs/50160979732), [B](https://github.com/venelouis/rullst-ci/actions/runs/50163250088), [C](https://github.com/venelouis/rullst-ci/actions/runs/50165977757),
[D](https://github.com/venelouis/rullst-ci/actions/runs/50173444593)): one evening, not a spread of days. On the gate's first run
after calibration, six ratios on an AMD EPYC 9V74 were already 0.2 to 2.3 %
above that model's highest calibrated figure (within the limit), so the gate
may fail on a day the runners are slower without a real regression; a failed
run is worth one rerun before it is read as one. `budget.toml` lists
the runners per CPU model; a model with fewer than three has no row. An
earlier calibration ([1](https://github.com/venelouis/rullst-ci/actions/runs/50147408730), [2](https://github.com/venelouis/rullst-ci/actions/runs/50149396211),
[3](https://github.com/venelouis/rullst-ci/actions/runs/50149599458)) ran a binary built once and downloaded to each runner;
the gate's first runs on its pull request
([1](https://github.com/Rullst/Rullst/actions/runs/50152485753),
[2](https://github.com/Rullst/Rullst/actions/runs/50154529698)) then measured
1 MiB of benign JSON 11 % to 31 % faster than it had on the same CPU models,
the other figures within about 5 %, so those runs set no limit.

The `waf_body*` limits were set again on 23 December 2026 for the firewall
rules of 13.1.0-rc.2 (commit 9c962150b), the same way, on 32 runners of six
CPU models in one [run](https://github.com/venelouis/rullst-ci/actions/runs/51342765282).

### What the calibration measured

Lowest to highest over the 32 runners of the
[run](https://github.com/venelouis/rullst-ci/actions/runs/51342765282) of 23 December
2026; the ratios are per runner. The WAF's rules changed slightly between the
commit it measured and the release.

- The crafted 1 MiB text body of the 13.1.0-rc.1 Known limitations, which
  measured about 30 ms under the 13.0 rules and 95 ms under 13.1 on a laptop
  CPU with rc.1: 12.2-25.0 ms and 37.8-78.3 ms, the 13.1 rules costing 2.96 to
  3.15 times the 13.0 ones. 1 MiB of benign JSON: 5.1-9.7 ms and 5.7-10.6 ms
  (reported, not gated).
- The slowest 1 MiB text found for the 13.1 rules: 20.9-44.4 ms and
  144-284 ms, 6.1 to 7.1 times. It was found by searches, so a slower one may
  exist.
- Eight crafted bodies sent at once on runners with four logical CPUs
  finished 1.9 to 2.2 times as fast as one after another.
- The 90-byte form with a browser `User-Agent`: the WAF made the in-process
  request 2.1 to 2.4 times as long as the same layers with a pass-through
  under the 13.0 rules, 2.4 to 2.9 times under 13.1; the 13.1 rules cost
  0.38 to 0.72 µs more than the 13.0 ones.
- The production baseline, for one in-process request (about 0.4 to 2.0 µs
  without layers) to a handler that does no work, with the default
  `SecurityConfig`: a `behavior = "13.1"` request took 0.78 to 0.90 of
  the time of the same request under 13.0 for the four requests that carry
  only a path, the CSRF cookie or header and an empty body (0.28 to 0.87 µs
  less; 13.1 no longer copies `SecurityConfig` per request, but it also
  changes the WAF rules, and no benchmark separates the two), and 0.91 to
  0.94 for `browser_get` (0.29 to 0.62 µs less). For `browser_form` it took
  1.03 to 1.08 times as long (0.24 to 0.82 µs more): the 13.1 rules screen
  its 162-byte form body. Not measured, but inferred from the 90-byte form: a
  request with a textual body of about 100 bytes likely comes out about even,
  and a larger body likely makes 13.1 slower.
- `mask_csrf_token`: 70-132 ns; `CspNonce::generate`: 31-49 ns.

The gate's own runs in `Rullst/Rullst` are listed in the pull requests that
change these paths; the first, on the pull request that added the gate
([run](https://github.com/Rullst/Rullst/actions/runs/50152485753), Intel Xeon
6975P-C, four logical CPUs, the benches before the `browser_*` probes and the
pass-through `no_waf`), measured the crafted body at 21.8 ms under the 13.0
rules and 61.6 ms under 13.1 (2.82 times).

### What it does not measure

No network, socket, `Server`, access log, rate limiter or Traffic Shield:
the figures are in-process router calls on a single-threaded runtime, so
they say what a layer adds to a request, not how many requests a server
answers (section 1 measures that, still without a `behavior = "13.1"` row).
One run gives one median per benchmark: no tail latency, no memory or
allocation figure (section 2 counts allocations; the 23 to 25 fewer
allocations of #958 are still not a tracked run). Only text bodies are
crafted, not JSON, form or multipart ones, and only one `SecurityConfig`
(the default). Each figure depends on the runner's CPU model, printed in the
job summary. Not yet benchmarked from
[#1002](https://github.com/Rullst/Rullst/issues/1002): the
`rullst-security` rate limiter and its IPv6 /48 ceiling, the AI guardrail on
Markdown and HTML replies, `html!` loops and `save()` without a per-row
transaction, `RedisLoginGuard`, and the stack-throughput rows with
`behavior = "13.1"`.
