# Deep Performance & Reliability Diagnostics

Beyond the cross-framework [Benchmarks](https://github.com/Rullst/Benchmarks)
suite and the blocking PR/main ratio guard in
[`.github/check-stack-throughput.py`](https://github.com/Rullst/Rullst/blob/main/.github/check-stack-throughput.py),
Rullst maintains five reproducible internal diagnostic suites inside `Rullst/Rullst`
to isolate middleware cost, verify heap allocation overhead, guard ORM query
efficiency, and stress realtime backpressure without relaxing security layers.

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
