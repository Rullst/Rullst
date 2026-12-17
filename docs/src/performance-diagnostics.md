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

- `save()` insert (`1` statement, `0` transactions when timeout = `0`)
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
with the default 30-second query timeout, `save()` itself. Each `save()` inside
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
each benchmark name). The `13.1 hot-path benchmarks` job of
[`bench.yml`](https://github.com/Rullst/Rullst/blob/main/.github/workflows/bench.yml)
runs them on every push to `main`, weekly, and on pull requests that change
the security middleware, the configuration, the benches or the gate, and
publishes them on the
[13.1 hot paths dashboard](https://rullst.github.io/Rullst/benches/hot-paths/).

| Bench | Groups | What one iteration is |
| :--- | :--- | :--- |
| `waf_bench` | `waf_body`, `waf_body_large` | One `POST` through `waf_middleware` with the rules in a `BehaviorVersion` extension: a small form, 96 KiB and 1 MiB of benign JSON, and 96 KiB and 1 MiB text bodies built like the slowest shapes of [#984](https://github.com/Rullst/Rullst/pull/984), which give the 13.1 decoding passes work. The bench refuses to measure a body the WAF refuses. `no_waf` is the same request without the layer. |
| `waf_bench` | `waf_concurrent` | Eight crafted 1 MiB bodies at once on a four-worker runtime: the screening slots on Tokio's blocking pool. |
| `security_baseline_bench` | `csrf`, `csp_nonce` | `generate_csrf_token`, `mask_csrf_token`, `CspNonce::generate`, and the deferred nonce the header layer stores and a page reads. |
| `security_baseline_bench` | `csrf_middleware` | `csrf_middleware` alone: minting a token (no cookie), masking it (cookie sent) and verifying a masked `X-CSRF-Token` on a `POST`. |
| `security_baseline_bench` | `security_stack` | One request through the production baseline: `13.0` is `apply_security_baseline`, which clones an owned `SecurityConfig` per request, with the 13.0 WAF rules; `13.1` is `apply_security_baseline_shared` ([#958](https://github.com/Rullst/Rullst/pull/958)) with the 13.1 rules, as `Server` builds them; `no_layers` is the same request on the same routes. |
| both | `reference` | Work that does not call Rullst: an FNV-1a hash of 1 MiB, and 64 random bytes in base64. |

```bash
cargo bench -p rullst-core --bench waf_bench -- --output-format bencher | tee hot.txt
cargo bench -p rullst-core --bench security_baseline_bench -- --output-format bencher | tee -a hot.txt
python3 .github/check-hot-path-benches.py hot.txt --report-only
```

**The gate.** Absolute times on shared hosted runners depend on the CPU model
GitHub assigns, so
[`.github/check-hot-path-benches.py`](https://github.com/Rullst/Rullst/blob/main/.github/check-hot-path-benches.py)
limits ratios of two medians of the same run, listed in
[`.github/hot-path-benches/budget.toml`](https://github.com/Rullst/Rullst/blob/main/.github/hot-path-benches/budget.toml):
a layer over the same request without it, the 13.1 path over the 13.0 one,
and a body over 64 KiB over the FNV reference. The first two vary little
between CPU models; the third varies up to 1.5 times between models and
mostly within 3 % on one model, so each calibrated model has its own limit.
The limits are about 10 % above the highest figure of 24 runners of six CPU
models in three calibration runs
([1](https://github.com/venelouis/rullst-ci/actions/runs/50147408730), [2](https://github.com/venelouis/rullst-ci/actions/runs/50149396211), [3](https://github.com/venelouis/rullst-ci/actions/runs/50149599458)).
The job fails on a ratio above its limit or a benchmark that no longer runs,
and its summary suggests a limit for a CPU model the budget does not list.

**What the calibration runs measured** (lowest to highest over the 24
runners; the ratios are per runner):

- The crafted 1 MiB text body of the 13.1.0-rc.1 Known limitations, which
  measured about 30 ms under the 13.0 rules and 95 ms under 13.1 on a laptop
  CPU: 17-35 ms and 48-100 ms (AMD EPYC 7763: 35 ms and 100 ms), the 13.1
  rules costing 2.75 to 2.87 times the 13.0 ones. 1 MiB of benign JSON:
  8.7-15.7 ms and 9.1-16.2 ms.
- Eight such bodies sent at once finished about twice as fast as one after
  another (1.9 to 2.1 times; 1.5 on Intel Xeon Platinum 8370C), on runners
  with four logical CPUs.

The gate's first run in `Rullst/Rullst`, on the pull request that added it
([run](https://github.com/Rullst/Rullst/actions/runs/50152485753), Intel Xeon
6975P-C, four logical CPUs), measured that crafted body at 21.8 ms under the
13.0 rules and 61.6 ms under 13.1 (2.82 times), and a `behavior = "13.1"`
baseline request at 0.80 to 0.85 of the 13.0 one; every ratio was within its
limit.
- A small form: the WAF made the in-process request 3.4 to 4.0 times as long
  as without it under the 13.0 rules, 4.3 to 5.2 times under 13.1 (1.2-2.2 µs
  and 1.6-3.1 µs added).
- The production baseline: a `behavior = "13.1"` request took 0.79 to 0.86
  of the time of the same request under 13.0, for each of the four requests,
  although 13.1 also applies more WAF rules.
- `mask_csrf_token`: 71-129 ns; `CspNonce::generate`: 31-50 ns.

**What it does not measure.** No network, socket, `Server`, access log, rate
limiter or Traffic Shield: the figures are in-process router calls on a
single-threaded runtime, so they say what a layer adds to a request, not how
many requests a server answers (section 1 measures that, still without a
`behavior = "13.1"` row). One run gives one median per benchmark: no tail
latency, no memory or allocation figure (section 2 counts allocations; the
23 to 25 fewer allocations of #958 are still not a tracked run). Only text
bodies are crafted, not JSON, form or multipart ones, and only one
`SecurityConfig` (the default). Each figure depends on the runner's CPU
model, printed in the job summary. Not yet benchmarked from
[#1002](https://github.com/Rullst/Rullst/issues/1002): the
`rullst-security` rate limiter and its IPv6 /48 ceiling, the AI guardrail on
Markdown and HTML replies, `html!` loops and `save()` without a per-row
transaction, `RedisLoginGuard`, and the stack-throughput rows with
`behavior = "13.1"`.
