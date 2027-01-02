<!-- Read this specification before generating framework code or documentation. -->

# Rullst Specification 📄
### *"The Single Source of Truth (SST) for Framework Architecture & Conventions"*

This document is the **Single Source of Truth (SST)** for the **Rullst Framework**. It specifies the exact conventions, API structures, naming rules, directory standards, and subsystem maturity lifecycles across all monorepo crates.

> [!IMPORTANT]
> **AI & Human Alignment Directive:**
> Whenever updating, refactoring, or generating code/documentation for Rullst, **always** refer to this specification as the baseline. 
> Every capability in the framework is strictly tagged with its implementation lifecycle status:
> - 🟢 **`[Implemented / Bounded]`**: A defined implementation exists with automated tests for the stated scope. This is not a deployment, provider-homologation, or certification claim.
> - 🟠 **`[Partial]`**: Useful foundations exist, but a named interoperability, architecture, or conformance boundary is still incomplete.
> - 🟡 **`[Offline Test Mock]`**: Deterministic offline sandbox fixtures for local development and offline CI without external API dependencies.
> - 🔵 **`[Roadmap / Under Development]`**: Planned architecture, traits or domain models; consult each entry for what exists and what remains unimplemented.

---

## 📂 1. Directory Structure Conventions

A standard Rullst application scaffold strictly adheres to this folder hierarchy:

```text
my-app/
├── src/
│   ├── controllers/      # Route controllers (async request handlers)
│   │   └── mod.rs
│   ├── models/           # Active Record & Repository Models (rullst-orm entities)
│   │   └── mod.rs
│   ├── pages/            # Shared HTML views, templates, and layouts
│   │   └── mod.rs
│   ├── middlewares/      # Custom application middleware layers
│   │   └── mod.rs
│   ├── migrations/       # Schema migrations (database-backed projects)
│   │   └── mod.rs
│   └── main.rs           # Application entrypoint, server bootstrap & central routing
├── static/               # Same-origin static assets (HTML starters)
├── Cargo.toml            # Project cargo dependencies
└── Rullst.toml           # Framework configuration (database, environment, secrets)
```

The SaaS starter creates every folder above. The Blank and API starters begin
with `src/main.rs` and, for a database profile, `src/migrations/`; the `make:*`
generators create the other folders and their `mod.rs` on first use. A
`--no-database` Blank project has no `Rullst.toml`. Every starter also writes
`.env.example`, `AGENTS.md`, `.llms.txt` and `.rullst/context-map.json`
(section 11.1). Since 13.0.0-alpha.5 every starter except the hot-reload
layouts writes `src/security_tests.rs` with a `PAGES` list (each
parameterless page and the status a signed-out visitor receives) checked with
`TestResponse::assert_status`, `assert_security_headers` and
`assert_html_hygiene` (`rullst::testing::html_issues`), and `new` writes
`.github/workflows/ci.yml` and `.github/dependabot.yml` unless `--no-ci` is
given; every action is pinned by commit SHA. `cargo rullst add
browser-tests` adds `tests/browser/` and a `browser-tests.yml` workflow
and never overwrites an existing file. See
[Testing your application](testing-your-app.md).

---

## 🛠️ 2. Naming Conventions

To guarantee consistency, both humans and AI coders must adhere to the following naming normalization rules:

* **File Names:** Standard Rust `snake_case` (e.g. `users_controller.rs`, `post_model.rs`, `billing_service.rs`).
* **Struct / Model / Trait Names:** Standard `PascalCase` (e.g. `UsersController`, `PostModel`, `PaymentProvider`).
* **URL Paths:** Lowercase kebab-case (e.g. `/users`, `/user-profiles`, `/billing/webhooks`).
* **Database Identifiers:** Snake case (e.g. `user_id`, `created_at`, `billing_accounts`).

### Optional browser graphics example (v13)

`examples/webgpu` is a non-publishable teaching application served by Core's
production security baseline. It demonstrates two-source wave interference with
browser-native WebGPU and a lower-resolution Canvas fallback. No GPU dependency
or default feature is added to the framework, and no GPU work runs on the server.
The example starts paused, bounds resolution and frame submission, handles GPU
startup failure/device loss, and explicitly disposes resources on removal or
navigation. It uses same-origin assets without a bundler, external service or
capture permission. Client results are illustrative, never authorization or
grading evidence. Automated Chromium/software-GPU checks are bounded example
acceptance, not physical-device, browser-universal or performance evidence.

---

## ⚡ 3. Framework Crates & Capability Matrix

The [v13 maintenance scope decision](v13-maintenance-scope.md) governs future
investment and proposed extension boundaries. It does not describe an already
completed package split or change current APIs, defaults, support obligations
or publication inventory. The implemented capability matrix below remains the
source of truth until individual migrations are reviewed and validated.

Each crate also has a v13 [maturity tier](maturity.md): **Core** (`rullst`,
`rullst-core`, `rullst-macros`, `rullst-orm`, `rullst-orm-macros`,
`rullst-security`, `cargo-rullst`), **Extension** (`rullst-auth`,
`rullst-connect`, `rullst-mail`, `rullst-capital`, `rullst-ai`, `rullst-nexus`,
`rullst-studio`, `rullst-messaging`, and since 13.0.0-alpha.5 `rullst-iot`,
`rullst-privacy`, `rullst-supervision`, `rullst-media` and `rullst-labs`, which
were **Experimental** until then). Since 19 November 2026 there is no
Experimental tier: every part of a crate has the crate's tier, and the
documentation states what each part is tested against, such as the `s3`
adapter of `rullst-media`, which is tested offline only. The tier
sets the 13.x stability and validation promise; the matrix below records what
each crate implements.

| Crate | Responsibilities | Status & Capabilities |
| :--- | :--- | :--- |
| **`rullst-core`** | Kernel HTTP runtime, `routes!`, Server bootstrap, HTML engine, async task queues, WebSockets, Server-Sent Events for realtime channels (`RealtimeSse`), circular telemetry buffers, the process-local security telemetry store (`rullst_core::security::SecurityStore` and its bounded `LiveSecurityEvent` buffer, which the `rullst-security` layers record into and Studio and Nexus read), storage facade, and the default baseline CSRF/WAF/header/PII stack. | 🟢 **`[Implemented / Bounded]`**: Routing, server lifecycle, `html!` engine, graceful shutdown, backpressure guard, queues, and local storage with path-traversal protection. The process-local `RateLimiter` keys IPv6 peers per /64 and tracks at most 100,000 buckets, dropping refilled ones and evicting the least recently used beyond that cap. `ApplicationLifecycle` adds an opt-in process-local monotonic startup/ready/draining/stopped state, at most 32 immutable component readiness bits, secret-minimized `/ready`, fail-closed admission and a bounded drain wait. `Server` marks ready after binding, begins drain before Axum's graceful wait, and accepts an explicit supervisor shutdown future; deterministic tests cover startup failure, in-flight completion, rejection after drain and lock poisoning. It does not run dependency checks, coordinate replicas/load balancers or authorize domain requests. SQLite and Redis persist `dispatch_at` timestamps for at most 366 days and never claim them early; Redis promotion uses server time and a digest-pinned live CI/release contract. The Redis cache and queue drivers share one lazily opened multiplexed connection per driver and reconnect after a connection-level failure, a reply that timed out or a `READONLY` reply (a primary demoted to replica) instead of opening a connection per operation. Execution starts on the first later worker poll and is at-least-once. The worker never cancels an in-flight claim; graceful shutdown requeues a job claimed after the request. Timeout and shutdown record a handler's own result when it finishes before cancellation takes effect, so only a cancelled handler is failed as timed out or requeued. Stalled-lease recovery runs at worker start and then every `min(stalled_after, 60 s)` over every processing lease of the shared SQLite table or Redis namespace, and in v13 workers claim with `QueueDriver::pop_with_lease` so SQLite and Redis store each claim's own `stalled_after` lease and recovery honours it; only claims without a lease need every sharing worker's `stalled_after` to exceed the longest `job_timeout` among them; SQLite and Redis count stalled leases per job and fail the job at its fifth stalled lease instead of requeuing it forever (`retry_failed_job` restarts the count; the v13 `try_with_max_stalled_leases` driver builders accept 1–1,000). Worker transitions are fenced by the claimed attempt number in SQLite and Redis, so a stale lease cannot complete, fail or requeue a recovered and re-claimed job; custom drivers inherit unfenced defaults, and SQLite and Redis `retry_failed_job` keep the counter so the fence holds across retries. A worker without a handler for a claimed job's name hands it back with a five-second delay in SQLite and Redis instead of failing it, until the claim's 720th attempt fails it (section 4.3); custom drivers without `requeue_attempt_after` still fail it. Redis retains at most 10,000 failed jobs and 10,000 dead letters by default (1–100,000 via `try_with_failure_retention`), evicting the oldest atomically, and implements bounded `list_all_jobs` (at most 1,000 rows), `retry_failed_job` and `purge_failed_jobs`. The v13 `QueueDriver::list_job_previews` returns those records with each payload and error cut to a caller-chosen byte budget on a UTF-8 boundary; SQLite cuts them in SQL and Redis in one atomic Lua script, while custom drivers inherit a projection of `list_all_jobs`. Worker and scheduler handles buffer at most 256 undrained errors; overflow is dropped, counted by `dropped_errors()` and logged as a `tracing` warning. `Server` drains the scheduler handle it owns, logging each task failure, and returns a scheduler error at shutdown only for a failed scheduler loop. Custom drivers fail closed for future scheduling until implemented. `TenantStorage`, `TenantCache`, `TenantRealtime` and `TenantPresence` bind those facades to a validated `TenantContext`, apply immutable tenant namespaces and prove same-name local non-interference; the realtime wrappers also bound channel/event/identity names and payload size. `BroadcastManager` retains a channel only while it has a subscriber or an outstanding handle (publishing never creates one) and `PresenceTracker` counts connections per user and drops empty rooms, so neither registry grows with abandoned names. Memory and Redis caches expose an opt-in, at-most-200-entry metadata snapshot containing logical key, UTF-8 value length and remaining TTL but never the value; custom drivers fail explicitly unless they implement that method. Remote bucket policy, distributed transport/liveness, cache operator authorization and application room authorization remain deployment/application work. In a supervised debug Development process (`RULLST_DEV_GENERATION` set by `cargo rullst dev`/`dash`), `Server` also serves `GET /_rullst/dev-telemetry` to loopback peers with a loopback `Host`: bounded request counters and the newest 64 requests (method, query-free path, status, duration), outermost `rullst.orm.query` operation counts with the newest 16 slow operations, and the pending count of a queue passed to the v13 `Server::with_dev_queue`, plus the newest 16 possible-N+1 findings (an ORM label fingerprint that one request, identified by its matched route, repeated at least three times, using the shared `rullst_core::query_patterns` rule that Studio's threshold also uses); bodies, headers, query strings, SQL, bindings and error text are never recorded, and release builds, Staging and Production never mount it. For deployed applications, the opt-in 13.0.0-alpha.3 `Server::with_monitor` serves the authenticated read-only `GET /_rullst/monitor/v1` document instead (section 10.1.1).<br/>🟢 **`[Implemented / Bounded]`**: The in-memory upload admission contract enforces a hard size/allowlist boundary, canonical tenant/name, recognized signature versus MIME/extension, active-text denial, randomized tenant quarantine keys, SHA-256 binding and fail-closed scanner release. It is not a deep parser, remote persistence or a production malware engine. Since 13.0.0-alpha.2 `uploads::Multipart` reads `multipart/form-data` under an explicit `MultipartPolicy`, streaming each file to memory or a private temporary file and recognizing content with the same signatures (section 4.1, "Multipart Form Uploads").<br/>🟢 **`[Implemented / Bounded]`**: Validated environment precedence is `RULLST_ENV`, legacy `APP_ENV` (from the process, then from the `.env` that `Server` reads, which `RullstConfig::environment` also honours once a `Server` has started), then `[app].env` (`config::project_environment`, since 13.0.0-rc.2, resolves the same order before a `Server` exists). `RullstConfig::global()` read before `Server` starts returns the defaults, which `Server` then replaces with the loaded `Rullst.toml` (a warning names the early read when they differ); invalid values fail instead of silently enabling development. Without any of them the environment is Development, and since 13.0.0-rc.1 a `Server` running as Development or Test on a non-loopback address logs a `warn` event naming `RULLST_ENV` in release builds too (it still starts).<br/>🟢 **`[Implemented / Bounded]`**: `apply_security_baseline` and `Server` compose configured CSP nonce headers, exact-origin CORS with explicit credential opt-in, bounded WAF, double-submit CSRF and optional PII masking in one tested order, with the per-application config installed outside every middleware. Browser/proxy/TLS deployment evidence and application-owned session/auth/tenant/authorization remain separate, and the extended `rullst-security` stack is still composed explicitly. The opt-in v13 `Server::trusted_proxies` stage resolves clients behind listed reverse-proxy networks outside that baseline (section 4.1).<br/>🟢 **`[Implemented / Bounded, v13]`**: Optional `storage-s3` private S3/R2 operations are tested with signature/protocol fixtures and, in CI, against a disposable Garage S3-compatible server; no test runs against an AWS S3 or Cloudflare R2 account, so interoperability with owner accounts is not validated. See section 4.4. |
| **`rullst-orm`** | Active Record & Repository patterns, parameterized SQLx connection pool (PostgreSQL, MySQL/MariaDB, SQLite), typed Turso/libSQL primary profile, schema migrations, AES-256-GCM privacy, Scout search, typed pgvector queries, Redis native structures, and optional capability-oriented persistence adapters. | 🟢 **`[Implemented / Bounded]`**: Relational CRUD, eager loading, type-safe queries, migration runner, versioned field encryption, and connection-pool resilience for supported SQLx drivers/features. PostgreSQL, MySQL, MariaDB and SQLite have distinct executable matrix contracts, while MariaDB intentionally shares SQLx's MySQL protocol/backend.<br/>🟢 **`[Implemented / Bounded]`**: `#[derive(Orm)] #[orm(backend = "turso")]` supplies typed CRUD, equality filters, ordering, pagination/counts and generated/app-assigned keys through a process-wide `TursoOrm`. Its migrations are ordered, checksummed, drift-detecting and reversible. The blank/API CLI profile generates, compiles, migrates, reports status and rolls back locally, while the same typed contract passes against the official remote libSQL server. Unsupported SQLx-specific model behaviors fail during macro expansion rather than being ignored. Other SQLx-specific blueprints, ORM relations/hooks, schema auto-diff, seed generation and transparent embedded-replica synchronization are not part of this bounded Turso profile.<br/>🟢 **`[Implemented / Bounded]`**: The optional persistence boundary supplies portable document CRUD for SurrealDB and the deterministic store, explicit parameterized Turso/libSQL SQL/transactions, and bounded read-only ISO GQL through SurrealDB (MongoDB and DuckDB are application recipes since 13.0.0-alpha.5). These capability APIs do not claim shared semantics or cross-store transactions. External adapters select deterministic offline behavior for empty or `mock_*` credentials where documented; SurrealDB uses its HTTP protocol rather than embedding the BSL-licensed SDK.<br/>🟢 **`[Implemented / Feature-gated]`**: `scout-http` provides bounded Meilisearch, Elasticsearch and Algolia indexing/search adapters plus deterministic mocks. Meilisearch has a digest-pinned live lifecycle; Elasticsearch/Algolia have protocol fixtures, not hosted-provider certification. Generated projections are process-local post-commit effects unless the application explicitly composes the transactional outbox.<br/>🟢 **`[Implemented / Feature-gated]`**: `pgvector` with `strict-postgres` supplies typed SQL vector helpers. `qdrant` supplies a separate bounded dense-vector collection/upsert/delete/cosine-query contract, while `redis` supplies namespaced Hash, Set and Sorted Set operations. All three have digest-pinned live lifecycles; RAG orchestration, authorization, production ANN tuning and Redis cluster/failover remain application/deployment boundaries.<br/>🟢 **`[Implemented / Benchmark Evidence]`**: A lockfile-pinned Criterion target compares five equivalent typed-SQLite shapes through one Rullst, Diesel and SeaORM connection under the same schema, seed and SQLite policy. It is per-run evidence, not a superiority, negligible-overhead, networked-database or full-application claim. |
| **`rullst-auth`** | Argon2id password hashing, encrypted cookie sessions (AES-256-GCM), opt-in application JWTs, Passkey ceremony foundations, RBAC context guards. | 🟢 **`[Implemented / Bounded]`**: Non-blocking Argon2id hashing on threads of its own, bounded and in arrival order (13.1.0), versioned expiring AES-256-GCM sessions with opt-in per-user session-epoch revocation and an opt-in server-side login-session registry (`session_registry`, SQLite/PostgreSQL/MySQL over the application's pool: digest-only rows, sign-out that ends every copy of a cookie, a device list and per-session revocation), fail-closed `RequireRoleLayer`, compile-validated `#[rullst::require_role]`, named `Policy<User, Resource>` decisions, and a feature-gated application JWT policy with required versioned claims, bounded TTL/scopes, strong HS256 keys, `kid` rotation and revocation contracts that reject process-local state in production mode.<br/>🟢 **`[Implemented / Feature-gated]`**: `sqlite` supplies bounded shared local auth state. `SqliteJwtRevocationStore` persists JTI expiry and monotonic subject session versions through serialized transactions, stored quota/configuration and async verification. `SqlitePasskeyStore` persists validated public credentials, bounded device inventory/rename/revocation and optimistic signature-counter CAS; executable restart, replay, quota, corruption/configuration and two-instance contention evidence covers both stores. Authentication, role persistence, resource/tenant/device ownership, trusted file permissions/encryption, backup and multi-host replication remain application/deployment boundaries.<br/>🟠 **`[Partial]`**: Passkey registration/assertion validates the documented ES256/`none`-attestation scope; the compatible `PasskeyAuth` challenge state remains process-local. The optional `passkey-postgres` v13 candidate adds a separate shared manager with bound single-use PostgreSQL ceremonies; independent-process/database-restart and Chromium virtual-authenticator contracts pass, and PR #223 passed hosted workspace/archive source acceptance. The v13 opaque-session inventory/logout increment extends the recovery store with process/database evidence and passed hosted source/package admission in PR #236. Normative WebAuthn conformance or adoption of an audited full server library, refresh tokens and complete recovery/session UX remain required before a general stable claim. |
| **`rullst-security`** | Explicit extended defense-in-depth layers: bounded RASP, authenticated Vault, Login Jail, Secure Headers, rate limiting, DLP and security telemetry (recorded into Core's `SecurityStore`, which this crate re-exports at `rullst_security::SecurityStore`). | 🟢 **`[Implemented / Bounded]`**: AES-256-GCM envelopes with rotation/AAD, bounded URI/header/body RASP heuristics, local abuse controls, CSWSH origin guard, OS-random TOTP with SVG enrollment QR, strict JSON transport inspection plus an explicitly mounted reusable JSON Schema 2020-12/OpenAPI 3.1-component policy, explicit log redaction, file-backed SRI hashes, and a versioned/bounded `LiveSecurityEvent` v1 dashboard envelope. `DurableSiemSpool` preserves the compatible unsigned local format, while `AuthenticatedSiemSpool` offers an explicit HMAC-SHA256-chained format with named active/historical keys, zeroized key material, sequence/predecessor validation and byte/record quotas. Restart, forgery, wrong/missing keys, reordering, interior deletion, quota, symlink and external-length-change paths fail closed. Whole valid-tail rollback requires a separately trusted checkpoint, and the caller owns directory/key trust, permissions, retention and exclusive-writer operation. Schema construction caps bytes/nodes/depth, accepts only local references, disables network/filesystem resolution and uses linear-time regexes; auth/ownership/domain rules and query/header/form validation remain application contracts. A deterministic Sentinel classifies three caller-supplied aggregate patterns and can issue HMAC-authenticated, subject-bound, expiring, one-shot process-local proof-of-work challenges; it is not AI attribution, automatic blocking or distributed replay protection. The CLI emits bounded fail-closed evidence and a CycloneDX 1.5 Cargo SBOM; it does not certify the application.<br/>🟢 **`[Implemented / Feature-gated]`**: `redis-rate-limit` provides namespaced atomic Redis fixed-window counters over one lazily opened multiplexed connection per limiter (shared by its clones and replaced after a command that broke it, that got no reply within the client's response timeout or that Redis refused with `READONLY`), hashes client keys and exposes an explicit process-local offline mode that production can reject with `require_distributed()`.<br/>🟠 **`[Partial]`**: Recovery-code consumption must be persisted transactionally by the application. The two-replica deployment acceptance (PR #224) shows two processes sharing one Redis rate-limit budget; Redis eviction and failover evidence is still required. CSP nonce composition is shared, but Core and Security are not yet one canonical Server stack; WebSocket CSRF tickets/frame crypto, trusted rollback checkpoints, spool compaction/remote acknowledgement and external SIEM delivery are not implemented. |
| **`rullst-ai`** | Multi-provider LLM client (Gemini, OpenAI, Claude, DeepSeek, Ollama, explicit OpenAI-compatible endpoints), prompt injection defenses, PII masking, bounded tenant-aware RAG, guarded local tools, and conversational memory. | 🟢 **`[Implemented / Bounded]`**: Guarded `AiClient`, heuristic prompt filter, PII masking, machine-readable provider capabilities, configurable bounded live-request deadlines, a versioned deterministic injection/jailbreak/PII regression corpus, and a capability-declared OpenAI-compatible adapter. The adapter separates literal-loopback-IP HTTP(S) from HTTPS cloud configuration, supports optional Bearer authentication, disables ambient proxies/redirects, and bounds image/response bodies; unrelated protocols use `AiProvider`. A separate static-dispatch `StreamingAiClient<P>` enforces chunk/output ceilings and explicit cancellation; exact OpenAI-compatible configurations may declare strict incremental SSE with a required terminal marker and cancellation raced against request/body reads. `AdaptiveAiEvaluator<P>` runs caller-defined multi-turn strategies with independent turn/prompt/response/deadline limits, cancellation, typed pass/fail/inconclusive decisions and a versioned report that retains no raw prompt, response or provider error. Repository fixtures prove orchestration, not live-model behavior.<br/>🟢 **`[Implemented / Bounded]`**: Strict URL/resolved-IP/redirect/resource policy plus an opt-in deny-by-default HTTPS fetcher with exact-host allowlist, DNS pinning, proxy bypass, peer verification and streaming limits. Explicit vision helpers accept application-admitted bytes, canonical exact-root local files or URLs only through that fetcher; capability and prompt checks precede I/O, input is capped at 10 MiB, supported image signatures are sniffed and a supplied remote media type must match. Local tool dispatch separately requires allowlist, principal authorization, closed bounded JSON, call budget, audit sink, and payload-bound approval for destructive/financial calls. `RagPipeline::answer` composes guarded embedding, a static-dispatch application retriever, Unicode-safe context budgets, guarded generation, source metadata, and required secret-minimized terminal audit under a trusted `TenantContext`; a bounded tenant-partitioned process-local cosine retriever supplies the offline contract. `DurableRagAuditTrail` and `DurableToolAuditTrail` synchronously append minimized events to distinct versioned local files under byte/record quotas and fail closed on restart corruption, symlink targets, competing-writer growth or durability uncertainty. Their SHA-256 frames detect corruption but do not authenticate events. The separate opt-in `AuditDeliveryClient` exports a caller-minimized, at-most-16-KiB JSON envelope with an exact HMAC-SHA256 signature, key/timestamp metadata, stable event identity across bounded transient retries, explicit cancellation and a closed event-bound acknowledgement. Cloud delivery requires HTTPS and literal-loopback HTTP(S) is development-only; the receiver still owns freshness verification, deduplication, authorization, persistence, retention and key operations.<br/>🟢 **`[Implemented / Feature-gated]`**: `StatefulChat<M>` loads bounded tenant/conversation history, performs guarded generation and atomically appends one user/assistant exchange through a static `ChatMemory`. The bounded in-memory store is always available; `sql-memory` supplies fixed-schema SQLite/PostgreSQL/MySQL/MariaDB storage with an even monotonic revision and transactional compare-and-swap, so stale cross-process writers fail instead of silently reordering. Raw message encryption/retention, authenticated ownership within a tenant, provider audit, backups and conflict UX remain application contracts; the CLI scaffold remains the Turso/custom-model path.<br/>🟠 **`[Partial]`**: The egress fetcher is not automatically mounted around provider transports, RAG or arbitrary application clients; hosted-provider SSE conformance, non-compatible streaming protocols, image decoder safety, host path trust/authorization, provider-native tool calling, cancellation for ordinary non-streaming calls, automatic provider retries, durable audit outbox/receiver operations, approver authentication, first-party external vector-store retrievers, authoritative datastore/domain authorization, ingestion/deletion, maintained application-specific eval corpora and output policy remain application or roadmap work. Exact live-model evaluation execution/results and provider behavior remain external evidence.<br/>🟡 **`[Offline Mock]`**: Deterministic offline chat/vision/embedding fallbacks. |
| **`rullst-capital`** | Provider-neutral SaaS billing contracts, SaaS MRR/ARR metrics, verified webhooks, quotas and entitlements, with supported Stripe and InfinitePay adapters. | 🟢 **`[Implemented / Bounded]`**: `BillingProvider`/`MeteredBillingProvider` contracts, the Stripe adapter, pooled fail-closed HTTP clients, explicit mock credentials, and signature/freshness/replay foundations for the methods documented by each adapter. Applications integrate other gateways by implementing these traits ([custom providers](capital-custom-provider.md)).<br/>🟢 **`[Implemented / Feature-gated]`**: `webhook-sql` persists bounded provider-scoped payload digests or caller-supplied stable event identifiers across processes on SQLite, PostgreSQL, MySQL, and MariaDB. Immutable capacity/TTL, serialized claims, expiry, restart, contention, configuration drift, and fail-closed full/storage states have executable evidence. A caller-owned relational transaction can bind one semantic event claim to its domain mutation. Middleware admission and cross-system exactly-once are not implied; external effects still require an outbox, idempotent consumers, and reconciliation.<br/>🟢 **`[Implemented / Bounded]`**: Static-dispatch metered billing uses the current Stripe Meter Events request shape, binds accepted responses to the original event, caps response bodies, forwards a bounded provider identifier and exposes deterministic non-live mocks.<br/>🟢 **`[Supported / Bounded]`** (since 13.0.0-alpha.5): InfinitePay creates one-off payment links on its public Checkout API and confirms each unsigned notification with `payment_check` against the server-side amount; plan-only checkout and the recurring operations return `UnsupportedOperation`, and an empty or `mock_*` handle keeps deterministic offline fixtures.<br/>🟠 **`[Partial]`**: Uniform live method coverage, provider-account interoperability, cross-system exactly-once, and reconciliation are incomplete.<br/>⚪ **`[Removed in v13]`**: Paddle, Lemon Squeezy, Polar, Razorpay, Mercado Pago, Alipay, Coinbase Commerce and PicPay adapters, the Wise payout adapter and payout contracts, and the NFS-e fiscal preparation pipeline; see the [migration guide](migration-v13.md). |
| **`rullst-connect`** | Social login / OAuth2 / OIDC providers (Google, Apple, GitHub, Discord, Microsoft, Facebook, LinkedIn, X, Auth0, Cognito and generic OIDC) with PKCE and rotating JWKS. | 🟢 **`[Implemented / Bounded]`**: OAuth2/OIDC clients with constant-time PKCE comparison, validated discovery, bounded JWKS refresh/cache policy (the generic `OidcProvider` verifies a token without `kid` only against a single-key JWK Set whose key fits its asymmetric `alg`, per OIDC Core 10.1, and treats profile claims such as `name` as optional), deterministic mock credentials (empty or `mock_*` values, served only with the `mock` feature; without it the constructors (`try_new`; the infallible `new` ones were removed in 13.0.0-alpha.6) reject them as `InvalidConfiguration` for `credentials`; the mock authorization URL is the configured callback with the fixed code `mock_authorization_code` and the state) and a credential-free `UniversalProfile` projection. `ConnectUser` serialization omits access/refresh tokens; deserializing that form restores a credential-free profile with an empty access token. Category-aware remote revocation rejects malformed or oversized tokens before transport: Google, Discord and Apple accept the documented access/refresh categories, GitHub accepts access tokens, and Auth0/Cognito accept refresh tokens; protocol fixtures bind method, endpoint, client authentication and form/JSON shape, while request/response `Debug` omits credentials, bodies and URL query data. Other providers fail explicitly as unsupported, and remote success does not clear application sessions or persistence. `AutoRefreshingSession<P>` validates and user-binds token generations, detects expiry with a bounded early-refresh window, serializes provider refresh through static dispatch, retains/rotates refresh credentials and swaps the access token only after a complete valid response; a rejected same-user response, or a `ConnectError::RefreshIncomplete` whose profile/ID-token step failed after the grant (carrying the issued tokens to direct callers), still keeps its valid rotated refresh token and advances the generation so the consumed credential is never retained. Callers waiting behind a successful refresh reuse that state. Its state/leases redact secrets. `EncryptedTokenSnapshot` supplies a bounded, versioned AES-256-GCM envelope that authenticates key ID, provider and trusted local-account binding, preserves the validated generation and rejects copied-owner/tampered records. The optional `sqlite` store persists only a pseudonymous binding digest, generation/key metadata and that ciphertext under an immutable row ceiling; `BEGIN IMMEDIATE`, exact-successor compare-and-swap and conditional deletion reject stale shared-local writers, with restart, contention, quota, configuration, corruption, key and symlink evidence. The application still owns secret-manager key custody/rotation, account authorization, a lease around the remote provider call, running an in-flight refresh to completion (dropping the `access_token()` future after the grant loses a rotation), losing-call reconciliation, retry/backoff, trusted directory/backup, reauthentication and multi-host replication. The optional Axum/tower-sessions lifecycle generates a ten-minute state + PKCE challenge, adds nonce for OIDC, keeps verifier/nonce server-side, removes and immediately saves the sole active challenge before validation and rejects sequential replay/expiry/mismatch. The host still owns durable session storage and cookie/TLS/account policy; the generic session-store API is not distributed compare-and-delete, so simultaneous already-loaded callbacks require idempotent effects or a stronger application store. The v13 `challenge` module (from 13.0.0-alpha.3) is that stronger store without a session layer: `begin_login` keeps the challenge in a `ChallengeStore` (bounded memory, or `SqlChallengeStore` over the application's SQLite, PostgreSQL or MySQL pool with the `sqlite`, `postgres` or `mysql` feature, which creates `rullst_connect_login_challenges`) under a SHA-256 digest of an opaque 256-bit `ChallengeId`; `ChallengeCookie` carries only that id (`HttpOnly`, `SameSite=Lax`, at most ten minutes, path-scoped, ambiguous duplicates refused); `finish_login` consumes it with one atomic removal (`DELETE … RETURNING`, or `SELECT … FOR UPDATE` then `DELETE` on MySQL) so exactly one of concurrent callbacks wins, refuses expired, altered and other-provider challenges, compares the state in constant time before trusting a provider error and passes the stored verifier and nonce to the exchange. A store at its entry limit refuses a save, or with `replace_oldest_when_full` (13.1.0) replaces the challenge that expires first; since 13.1.0 the MySQL adapter repeats a save or a consumption that the server rolled back to end a deadlock, or that MariaDB refused because a row changed since the transaction's snapshot, at most nine times, at `READ COMMITTED` or, where `binlog_format=STATEMENT` does not allow that, at the server's own isolation level, where some conflicts can remain. `ChallengeCookie::for_cross_site_post` (v13) makes the cookie `SameSite=None; Secure` for a provider that POSTs the callback cross-site (`response_mode=form_post`). From 13.0.0-alpha.3 `GithubProvider` reports the `primary` address of `GET /user/emails` with GitHub's `verified` flag (falling back to the public profile email with `email_verified: None` when the call fails or lists no primary), `MicrosoftOidcProvider` signs in with the Microsoft identity platform for an explicit `MicrosoftTenant` (RS256 ID token against the tenant keys, issuer bound to its `tid`, tenant admission, subject `<tid>:<oid>`, `email_verified` only with `xms_edov: true`), and `AppleProvider` adds `verify_signing_key` (the ES256 client secret can be signed) and `name_from_user_field` (the bounded, unsigned first-login name). Entry limits are exact on SQLite and in memory and may be exceeded on PostgreSQL and MySQL by concurrent saves, by at most one less than the number of database connections they use (PostgreSQL can hold more while they run if the limit is below the square of that number); the next save of a store that replaces the oldest returns it to the limit. SQLite contracts run in the workspace tests; the PostgreSQL and MySQL contracts run against owned servers in CI (`check-connect-sql.py`). `ReqwestClient` also exposes explicit HTTP(S) corporate-proxy constructors, which `OidcProvider::discover_with_client` also uses for discovery: endpoint shape is bounded, URL credentials are rejected, authenticated remote proxies require HTTPS, system-proxy lookup is disabled and a local protocol fixture proves routing/auth headers.<br/>🟢 **`[Implemented / Local Test Fixture]`**: The explicitly mounted Axum Mock IdP accepts only configured HTTP-loopback issuer/callback origins, binds one exact client, bounds process-local grants/tokens, consumes expiring authorization codes once, verifies S256 PKCE, signs nonce-bound EdDSA ID tokens and publishes discovery/JWKS. The deterministic key and credentials are public test fixtures; interactive login/consent, refresh/device/federation flows, durability, rotation, public exposure and OIDC conformance are not claimed.<br/>🔵 **`[Roadmap]`**: PAC/WPAD, SOCKS, proxy mTLS identity and enterprise deployment certification are not implied. Message brokers live in `rullst-messaging`, not this OAuth-focused crate. |
| **`rullst-messaging`** | Broker-neutral event envelopes, idempotent publication, consumer groups, acknowledgement leases, retry, dead letters, durable local SQLite state, and future remote adapters. | 🟢 **`[Implemented / Bounded Foundation]`**: `rullst.messaging.v1` envelopes, bounded identifiers/headers/payloads/batches/retention, topic-scoped exact-replay idempotency, fan-out between groups, competing consumers, expiring single-use ACK leases, bounded retry/attempt ceilings, dead-letter views, explicit terminal purge, consumer-group retirement and opt-in retained/receive byte ceilings (both 13.1, see "13.1 messaging group retirement and byte ceilings"), injectable time and a reusable static-dispatch contract suite. Debug output redacts keys/tokens/header values/payloads. A canonical bounded v1 envelope codec rejects unknown versions, non-canonical/truncated/oversized frames and namespace mismatch; a deterministic digest fixture freezes its bytes. Validated W3C version-00 `traceparent` and a conservative `tracestate` subset propagate through only those two allowlisted headers; arbitrary baggage, sampling and export remain host work. `InMemoryBroker` remains deterministic/process-local. The opt-in `SqliteBroker` uses a fixed schema and serialized `BEGIN IMMEDIATE` mutations for publications, subscriptions, claims, ACK/retry/DLQ and purge; exact limits are persisted per namespace. Its explicit AES-256-GCM profile encrypts header values plus payload with randomized nonces and AAD binding to immutable row metadata. A bounded primary/prior-key ring rejects missing keys until old records are purged, and plaintext/encrypted profiles cannot mix. The opt-in static `OrmOutboxRelay` binds one relational outbox stream to one topic, validates claimed JSON, publishes the durable event key scoped by its stream (SHA-256 of the stream, `/`, event key) as broker idempotency, so streams sharing a topic never deduplicate against each other, and only then ACKs the exact ORM lease; a publish-before-ACK crash/reclaim test produces an exact replay and one broker message. Shared-contract, raw-storage/restart, wrong-key/tamper/row-swap, symlink, rotation, expired-lease, two-instance contention, configuration-drift and malformed-row repair regressions are executable.<br/>🟠 **`[Partial]`**: Delivery is at least once. The default profile is plaintext. Even in the encrypted profile, topic/event/content metadata, IDs, timestamps, idempotency keys, fingerprints, rotation key IDs and delivery state remain visible; key custody, permissions, backup/rollback detection, retention, disk operations, topic/tenant authorization and destination-side idempotency belong to the host. Profile migration requires a new namespace/database and application-owned republishing. The outbox database and broker publication are not one atomic transaction; worker supervision, cleanup and destination idempotency remain application work. The local adapter does not provide replication or automatic failover. The envelope codec is not a remote transport and does not preserve caller publication keys or broker acknowledgements by itself. The optional standalone Redis Streams adapter has Rullst-owned indexes, verified TLS, exact replay, server-time lease fencing, partial-write quarantine and restart/fault/outbox tests, run in CI against a disposable Redis server (see the Redis messaging guide below). Kafka, RabbitMQ, NATS/JetStream, SQS/SNS, Google Pub/Sub and Pulsar adapters, replication/failover and native Redis group interoperability remain roadmap work. |
| **`rullst-iot`** | `no_std` sensor telemetry/protocol helpers and an Ed25519-signed firmware-manifest verification gate. | 🟢 **`[Implemented / Bounded]`**: Ed25519 manifest verification with target/hash/length/counter checks, an explicit durable monotonic-CAS store boundary, `no_std` telemetry/frame models, bounded MQTT 5 PUBLISH and RFC 7252 CoAP base-request encoders, a credential-free local HTML snapshot renderer, and a safe telemetry-module CLI scaffold. Protocol vectors and restart/retry/conflict tests prove these local contracts; a BBC micro:bit V2 (nRF52833) ran them on 2026-11-10, which proves one board, not a broker, network or other device.<br/>🟠 **`[Partial]`**: GPIO state, I2C/Modbus frames, BLE GATT records, RSSI topology, power recommendation and Digital Twin JSON are data/helpers only, not hardware, network or realtime drivers.<br/>🔵 **`[Roadmap]`**: Concrete hardware-backed counter/boot integration, firmware download/flashing, MQTT/CoAP transports and state machines, hardware drivers/HSM and audited ML-KEM. |
| **`rullst-mail`** | Transactional email engine with Resend, SendPulse, optional SMTP (implicit TLS on 465, mandatory STARTTLS on other ports), optional native AWS SES v2, and offline fixtures. | 🟢 **`[Implemented / Bounded]`**: Mandatory pre-flight pipeline, anti-CRLF validation, a 2 KiB subject and 2 MiB per-body bound enforced by rejection before linear-time disposable-domain/security/DLP heuristics, provider-specific transports (other providers are application-owned `MailDriver` transports; v13 removed SendGrid, Postmark, Mailjet, Mailtrap and ACS), seven safe scaffold variants (including bounded commercial payment receipts and explicit D+1/D+3/D+7 dunning), and expiring purpose-bound HMAC tracking tokens. `TenantMailResolver` selects an in-process driver directly from an explicit authenticated Core `TenantContext`; invalid IDs and unavailable registry state fail closed, and tests prove two contexts do not cross-deliver. `MailError` classifies permanent/transient/rate-limit outcomes; the in-process `FailoverDriver` forwards tenant context and delivery IDs to each driver it tries and sends another provider only transport/HTTP 5xx/429/transient-SMTP failures, stops at a fallback's permanent or fail-closed guard error and returns it typed, captures bounded delta `Retry-After`, fails closed on circuit-state errors and emits structured tracing without provider response bodies. The `Mail` facade fills a missing sender from a validated `MAIL_FROM`/`[mail] from` default (v13) and real transports never invent one. `Mail::enqueue` preserves tenant and bounded due-time metadata through SQLite/Redis without early claims; the worker consumes that timestamp only once it is due, allowing at most 300 s of worker clock lag behind the queue server. Direct Resend retains provider-native scheduling and rejects schedules beyond its documented 30-day window before network, while real SMTP/SendPulse/Log and SES paths reject future direct delivery; all four built-in offline modes (Resend, SendPulse, the SES offline fixture and SMTP) run the same message checks as their live delivery before capturing. The shared attachment contract accepts at most 32 items, 20 MiB each and 25 MiB raw aggregate; validates safe basenames, parameter-free MIME and unique HTML-referenced CIDs; redacts bytes from `Debug`; and feeds provider-native Resend, SendPulse (non-inline), native SES, the SES v2 bearer-proxy `Simple.Attachments` payload and nested SMTP MIME serialization. The opt-in static `AttachmentInspectionGuard` fails before transport on executable magic, executable/script-host extensions, spoofed known types, active PDF/SVG, recognized secrets and unsafe text links, choosing checks from the case-insensitive declared type, filename extension and content signature together, and classifying markup by root element and namespace as browsers parse it (strict mode also rejects HTML extensions/markup, script URIs, unknown extensions and declared types it does not inspect other than `application/octet-stream`); external scanners can implement the same contract. The provider-neutral `SuppressionGuard` checks process-local or opt-in shared-local SQLite state before transport, keyed by the bare address that one recipient parser extracts for the pipeline, the disposable-domain check, verified feedback and every store (display-name forms are normalized, internationalized domains are keyed by their IDNA A-label, unparsable forms and non-ASCII local parts fail closed as validation errors); verified event identities are replay-bound, suppression reasons escalate monotonically and immutable quotas are transactional. `ObservedMailDriver` emits only a bounded provider label, terminal outcome, latency, attachment count and scheduling/tenant booleans through a non-failing observer. With `aws-ses`, `AwsSesDriver` sends SES v2 Simple messages through the official AWS SDK and SigV4, including temporary credentials, caller-owned rotating providers/config, HTML/text, RFC 8058 headers and attachments/CID; it rejects provider field limits and an encoded estimate over 40 MiB before network, caps `Retry-After`, gives each send a five-second connection and a 30-second operation deadline where the SDK config leaves them unset and always a single attempt, replacing the config's retry policy (13.1, so a stalled connection ends and an accepted `SendEmail` is never resent by the SDK), and a loopback contract asserts the signed regional `ses/aws4_request` request plus typed/redacted rejection. The legacy constructor remains only an offline-fixture or explicit trusted bearer-proxy boundary, never an unsigned AWS request; the proxy payload carries attachments/CID under the same SES field and 40 MiB bounds instead of dropping them. Payment receipts never claim tax authorization; dunning does not infer billing state or scheduling.<br/>🟠 **`[Partial]`**: Exact execution time, exactly-once delivery, live-account SES acceptance and inbox delivery are not implied. The local attachment inspector is not antivirus, sandboxing, recursive archive inspection or CDR; provider/account limits may be tighter. Provider webhook authentication/adapters, multi-host suppression replication, file encryption, distributed breaker/telemetry operations, durable encrypted tenant credentials, rotation and cross-process distribution remain application/deployment concerns; tracking payloads are authenticated but not confidential. SES identity/domain verification, sandbox exit, IAM least privilege, quotas, reputation and provider operations remain AWS/account/deployment work.<br/>🟡 **`[Offline Mock]`**: Memory/Log plus `mock_*` provider credentials, and empty ones outside staging and production (there the `Mail` facade returns `ConfigError` for an empty provider credential or SMTP host); SMTP only for an empty/`mock_*` host or a `mock_*` credential, so a real host without credentials is a real unauthenticated relay and partial SMTP credentials are rejected. |
| **`rullst-studio`** | Local Developer Control Room (`http://127.0.0.1:5555`), clean route navigation, live system telemetry visualizers. | 🟢 **`[Implemented / Bounded]`**: Local control center, `RadarSnapshot` telemetry, database/migration surfaces when configured, and explicit `Unavailable` states for unconnected probes. The data browser reads/filters SQLx tables with 25-row pages, 256-character cells and 256-byte search terms and, only after the verified debug-loopback/same-origin middleware installs an unforgeable request marker, can update primitive non-key values or delete exactly one complete-primary-key-selected row. A table whose key includes a column outside the identifier boundary or column cap stays read-only, and each write commits in a transaction only when exactly one row changed. Values are bound, request/schema/value cardinality is bounded, backend-specific types remain read-only and SQLite/PostgreSQL/MySQL/MariaDB have executable mutation contracts. This is not application tenant/RBAC, audit, rollback or shared-production administration. The supplied queue snapshot exposes only backend records; SQLite can explicitly retain 1–100,000 successful jobs with atomic pruning and purge while deleting them by default. Retained payload access/policy belongs to the host. An explicitly supplied memory/Redis `Cache` exposes at most 100 metadata rows in the UI; logical keys become process-bound HMAC tokens, values never leave the driver, and only individual local invalidation is available. A separately mounted push-only trace router accepts 1–128 attribute-free v1 spans under 128 KiB after HMAC-SHA256, source/ID/clock/nonce validation and atomic replay rejection; the bounded in-process viewer derives slow-query and repeated-label heuristics without SQL or bindings. It is not OTLP, durable trace storage, a key manager or remote Studio authentication. Successful feature-flag toggles invalidate all warm `DbFeatureDriver` caches in the same process through a constant-size epoch. Cross-process/direct-writer invalidation remains TTL-bound unless the application distributes the signal. |
| **`rullst-nexus`** | Auto-generated Admin CMS (`/nexus`), dynamic model CRUD, AI Admin Assistant (`/nexus/chat`, `ai` feature; `rullst` facade `nexus-ai`), SOC Threat Radar. | 🟢 **`[Implemented / Bounded]`**: `#[derive(Nexus)]` emits registered named-field metadata with inferred primitive or explicit semantic widgets; the panel provides parameterized CRUD/search/sort/pagination plus bounded selected-record delete/deactivate. Construction is fail-closed, requires an authentication policy and admin role layer, validates bounded unambiguous model/field/enum/relation metadata, enforces server-side field policy, caps form pairs and field bytes, rejects unknown/protected/duplicate or semantically invalid form values, minimizes database errors returned to clients, and escapes record/model metadata on audited paths. Boolean widgets are inferred; enum options and multiline intent are explicit because an unrelated Rust field type does not expose those semantics to the struct derive. Deactivation requires a writable Boolean `is_active`/`active`. In v13 an opt-in application policy admits each request through the host's own sign-in (`NexusAuthorizer`), models may declare composite primary keys, and date/time fields bind typed values that native PostgreSQL/MySQL date and time columns accept.<br/>🟢 **`[Implemented / Opt-in Bounded]`**: a registered text `tenant` column scopes every built-in read, create, update, delete and batch operation to a trusted Core `TenantContext`; create injects the context value and missing context fails closed. `with_required_audit` transactionally couples successful mutations to a minimized fixed-schema row containing the built-in authenticated actor, optional tenant, table/action, optional known key, count, committed outcome, correlation ID, timestamp and format version (a batch writes one row with its count, or with `with_required_record_audit` one row with the key of each record it matched, refusing a key the audit cannot hold); missing audit storage rolls back the mutation. The audit table is in the same relational database, mutable by its administrators, records no denied attempts, and may omit an automatically generated create key. Host identity/membership/domain policy, global-model and custom-route authorization, database privileges, schema/type compatibility, retention/backup/replication and immutable external audit delivery remain application/deployment contracts. |
| **`rullst-macros`** | Procedural macros (`html!`, `#[memoize]`, `#[require_role]`, `#[derive(Billable)]`). ORM derives live in `rullst-orm-macros`; `rullst::runtime::main` re-exports Tokio's entry-point macro. | 🟢 **`[Implemented / Bounded]`**: Compile-time `html!` escaping into composable `Markup` with explicit `RawHtml`, role/billing/memoize attributes, and `trybuild` diagnostics. `#[island]`, `#[live_component]`, `#[live_event]` and the typed browser RPC attribute were removed in 13.0.0-alpha.5. |
| **`cargo-rullst`** | Developer CLI toolkit, scaffolding generators (`make:*`), three project starters (Blank, API, SaaS), AST IDOR static route scanner. | 🟢 **`[Implemented / Bounded]`**: Interactive wizard, generators, heuristic IDOR scanner, CycloneDX exporter, and a toolchain doctor (13.0.0-alpha.5 removed the Academy evidence diagnostic, `academy:doctor`, with the Academy production preset). Deterministic generation can explicitly select the starter (`--blueprint blank|api|saas`; since 13.0.0-alpha.4 the LMS, Blog, Portfolio and ERP blueprints are repository examples under `examples/`, and asking for one fails before anything is written with a report naming the example), primary database or database-free blank profile, AI, Redis and additive persistence capabilities. It deliberately fixes generated database-backed application code to Active Record and full-stack rendering to server-side `html!` plus HTMX; Repository/Data Mapper and the Pico.css and Tera foundations remain application APIs rather than equivalent v12 generator profiles. The optional storage multi-select remains public and accepts zero or more Turso/libSQL and SurrealDB add-ons with their distinct capability boundaries. SQLx manifests disable the umbrella and direct `rullst-orm` defaults and select one strict primary backend. Since 13.0.0-alpha.4 generated manifests also carry a `[profile.dev]` (line tables for the application, no debug information for dependencies; the release profile is unchanged), and the SaaS starter no longer declares the `rullst-connect` dependency its code does not use (`make:oauth` enables the facade's `oauth-*` feature). A structural gate retains 10 internal layouts: five directly linked public shapes and five legacy DLL regression shapes. A minimal four-case matrix still checks legacy templates and the SaaS release boundary without advertising DLL runtime support. Seven additional public-CLI profiles exercise the Blank, API and SaaS starters plus distinct database/AI/Redis/polyglot axes; the CLI-level polyglot case compiles while dedicated ORM matrices own adapter runtime evidence. `dash` uses bounded logs/input, probes application and Studio availability, observes its child process, reports configured rather than presumed-connected persistence, runs migrations asynchronously and restores terminal/process state on exit; neon motion is optional and has reduced-motion/color-free modes. In v13 `dash` also polls the application's loopback `/_rullst/dev-telemetry` feed once a second for requests/s, p50/p95 latency, 5xx errors, recent requests and, only when the application reports them, ORM operation and queue figures and a possible-N+1 panel (route, label fingerprint, count, hint); a missing feed shows a "telemetry not available" panel with enabling steps instead of numbers. `r` restarts the owned process from its current snapshot and `?` opens help, while `dev` stays plain apart from one hint line. Also in v13, `new` runs an interactive wizard only in a terminal (starter descriptions — Blank, API, SaaS — with file-tree previews from the real generators, database and optional-feature questions, a review with create/back/cancel); profile flags skip their questions, a run without a terminal requires `--default`, and `new --dry-run` prints the plan, file tree and commands without writing. `new` also initializes a Git repository like `cargo new` unless the destination is inside a work tree (`--vcs none` skips it), and `add <capability>` enables the `mail`, `auth`, `ai`, `nexus` or `studio` facade feature through a comment-preserving manifest edit, appends placeholder or `mock_*` variables to `.env.example`, prints the wiring snippet instead of editing application source, changes nothing on a second run and previews its diff with `--dry-run`. `tour` is an offline walkthrough, `doctor --json` emits `rullst.cli-doctor.v1` and exits 1 when a check fails, `completions <shell>` prints a completion script, `info [--json]` reports `rullst.cli-info.v1`, and `inspect routes --json` and `audit --json` emit `rullst.cli-routes.v1` and `rullst.cli-audit.v1`. Since 13.0.0-alpha.4 every `--json` command follows one contract (CLI reference, "Machine-readable output"): standard output is exactly one JSON document with a top-level `schema` field (`rullst.<name>.v1`; earlier documents keep their `schema_version` with the same value), human messages and failures go to standard error and exit statuses are unchanged; `inspect models --json`, `inspect schema --json` and `pkg list --json` emit `rullst.cli-models.v1`, `rullst.cli-schema.v1` and `rullst.cli-pkg.v1`. `audit --report` writes a Markdown, HTML or JSON (`rullst.cli-audit-report.v1`) static evidence report mapped to OWASP ASVS 5.0.0 Level 1, with a personal-data inventory, accessibility heuristics and a `NOT EVALUATED` list; it is not a certification and exits 1 when a check reports `FINDINGS` or `ERROR`. `cargo rullst footprint` (`green` in 13.0.0-alpha.4, renamed without an alias in 13.0.0-alpha.5) reports only measured figures, each with its method (release binary size, a named local image's size through `docker`/`podman image inspect`, the app's idle resident memory on Linux, macOS and Windows, the `Cargo.lock` third-party package count and, since 13.0.0-alpha.6, the number of those packages Cargo compiles for the project (`cargo tree --locked --offline --edges normal,build` for the host platform and the default features) and the start-up time of the release binary it starts (the median of up to five cold starts, from the spawn to the first HTTP answer to `--path`, probed every 5 ms, with the number of starts reported; not measured for `--url`), with `--bench` the app's CPU time and served response bytes during a bounded closed-loop loopback load and per request, sent with `Accept-Encoding: zstd, br, gzip` and counted as served, and with `--page-weight` a page's same-origin first-visit and repeat-visit bytes and requests under its own cache headers, with third-party origins listed and never fetched); `--check-budget` (or `--budget FILE`) checks those figures against the `[footprint.budgets]` limits of `Rullst.toml` (or that file), exits 1 when one is exceeded and reports a limit whose figure was not measured as skipped, never passed, in a `budgets` section; `--monitor-url` reads the per-route response bytes an application served in production from its `rullst.monitor.v1` document over HTTPS (plain HTTP only to loopback, no redirects) with the token from `RULLST_MONITOR_TOKEN`, never a command-line argument; it measures no energy, gives a carbon figure only as an SCI (ISO/IEC 21031:2024) estimate labelled `estimate` from the measured CPU time, the user's `--cpu-watts` and `--grid-intensity` (and optional `--embodied` and `--network-kwh-per-gb`, a network term over the measured bytes), reports unavailable values as `NOT MEASURED`, emits `rullst.footprint.v1` with `--json`, and is a measurement and an estimate, not a certification or an environmental claim; an application that publishes its figures is responsible for their wording. `cargo rullst ai`, the terminal assistant of the earlier 13.0 prereleases, was removed in 13.0.0-alpha.4: any `cargo rullst ai …` prints its replacement and exits 1. Since 13.0.0-alpha.4 `deploy` has one path: it writes a Dockerfile, `compose.yaml` and `Caddyfile` for a Linux VM with Docker or Podman ([VM deployment](vm-deployment.md)), and since 13.0.0-alpha.6 that `Caddyfile` compresses pages (`encode zstd gzip`), whose CSRF token is masked per response; the Foundry, `nixify`, Buildah and `make:grpc` generators and the Fly.io, Render and Railway targets were removed. A bare `cargo rullst` opens a context-aware home with a command palette (non-interactive runs print the commands and exit 0); failures render as one report with secrets masked, and unknown commands exit 2 with suggestions. The public development commands now use supervised process restart: coalesced source/asset/configuration changes trigger a real build, compile failures retain the current application, and successful candidates run from owned executable snapshots. A debug/development-only same-origin generation probe drives browser refresh and verifies startup identity; process state resets and shutdown is bounded. The CLI rejects legacy DLL profile generation after the Windows LMS/ORM state-split finding. The retained legacy loader is not a public v12 workflow or stable Rust ABI; see the release audit and supervised-reload tutorial. `make:chat-session` emits registered SQLx or Turso-primary models, reversible migrations and application-owned bounded chat memory; materialized contracts run persistent mock conversations on both backends and prove collision refusal. `make:billing --model` likewise emits SQLx persistence (since 13.0.0-alpha.5 it refuses a Turso-primary project before writing anything) plus Stripe pricing, authenticated checkout/portal and mandatory signed-webhook code; its materialized contract compiles, migrates, persists, denies cross-owner subscription mutation before customer binding and refuses existing outputs on both backends.<br/>🟢 **`[Implemented / Bounded]`**: The LMS example (`examples/lms`, generated by `--blueprint lms` until 13.0.0-alpha.4) is a small learning application: a catalog of courses, modules and lessons, an accessible lesson player, enrollment, owner-bound idempotent lesson progress, Argon2id sign-in/registration and a Nexus admin. v13 retired the complete Academy scaffold (school-scoped assessment/publication/completion, roles, leaderboard, automation/outbox/workers, in-app notifications and the privacy-request foundation) and its `--lms-modules` profiles. Its SSR catalog performs limited, ORM-parameterized title/category filtering; its pages use the Core CSP nonce without remote page dependencies and include keyboard landmarks, visible focus and reduced-motion handling. Lesson presentation distinguishes video/audio, accepts only HTTPS or root-relative media sources, requires a captions track URL for video and a bounded transcript/language for both. Its own tests (`cargo test -p rullst-lms-example`, part of the workspace suite) cover the production security baseline, catalog query bounds, progress idempotency keys and the learning service's owner boundary, not player rendering, real-browser playback or caption quality. It reloads through supervised process restart (`cargo rullst dev`); the public CLI rejects DLL hot-reload generation (the hidden legacy `--hot-reload` flag) for every starter.<br/>🟠 **`[Partial]`**: DLL hot-reload generation, complete generated frontend alternatives, full Turso-primary parity beyond Blank/API, media upload/hosting/transcoding, advanced/localized search, caption/transcript quality and localization, WCAG/browser evidence, distributed failover, PostgreSQL/MySQL isolation, visual authoring, exported telemetry and the separately operated Academy remain roadmap or release-engineering work. |

The matrix omits `rullst-orm-macros`, which ships the ORM derives described in
section 5, and the v13 Extension crates `rullst-privacy`, `rullst-supervision`,
`rullst-media` and `rullst-labs` (all four in the release inventory and first
published in the 13.0.0-alpha.1 prerelease); the v13 sections below specify
their boundaries.

### Offline mocks and deployment environments

External integrations (payment gateways, OAuth2 providers, mail transports,
LLM providers, storage and database adapters) have a deterministic offline
mock, so tests, local sandboxes and developer tools run without live
credentials. An explicit `mock_*` value selects it in every environment. An
empty or missing credential, endpoint or URL selects it only in development
and test: in staging and production (`Environment::requires_secure_defaults()`)
the code that reads the settings returns its typed configuration error naming
the setting, at start-up or first use, because the mock would report success
for work that never reached the service. This applies to the `Mail` facade,
`AiClient::auto()` and the code `cargo rullst` generates (the Turso starter
and billing). Constructors that take the values from the caller, such as
`StripeProvider::new` or `TursoStore::connect`, keep the empty-value
convention, and `rullst-orm` and `rullst-media` do not read the runtime
environment themselves: `TursoOrm::init_from_env` and `S3Credentials::from_env`
keep their 13.0 fallback for compatibility, while
`TursoConfig::with_secure_defaults(bool)`,
`TursoOrm::init_from_env_with_secure_defaults(bool)` and
`S3Credentials::from_env_with_secure_defaults(bool)` (from 13.1) refuse an empty
or unset value when passed `Environment::requires_secure_defaults()` (see
[scope and limits](scope-and-limits.md)).

### v13 roadmap package boundaries

The [`rullst-labs`](rullst-labs-roadmap.md) library is an implementation
candidate in the 13.0 release inventory, first published in the
`13.0.0-alpha.1` prerelease. It is a
**bring-your-own-runner** library: it owns trusted, versioned orchestration and
grading contracts and never executes learner code. The separately deployed
`rullst-labs-runner` candidate (a Linux Rust-to-Wasm/Wasmi executor that passed
source admission in PR #228, with
[recorded hosted evidence](labs-first-profile.md#recorded-linux-acceptance))
was removed from the workspace for 13.0; its source remains in git history.
Applications deploy their own runner against the documented
[controller contract](labs-runner-contract.md). Neither `rullst-labs` nor any
runner may become a default framework dependency, execute learner code inside
the HTTP process, or require the application to expose a container control
socket. A complete offensive CTF arena is external, separately governed
deployment infrastructure even when it uses Rullst identity, challenge, score
and receipt contracts.

Protocol version 1 defines one profile: a bounded Rust pure-function exercise
(`solve(i64, i64) -> i64`) whose identifiers name a pinned Rust toolchain,
import-free WebAssembly and a pinned Wasmi interpreter. This is not a native
Rullst server, Cargo dependency, WASI or arbitrary shell profile.
`rullst-labs` must not depend on an executor or spawn submitted code; the
workspace boundary check rejects an execution-engine dependency in any member.
Its default surface is validated contracts; opt-in shared-local SQLite stores
dedicated, encrypted job content with current application authorization,
idempotent submission, cancellation, leased execution, retention and result
reconciliation. It must not reuse the application's authentication/database
secrets as job keys. Keep both existing 90% line-coverage floors; `rullst-labs`
remains in the framework-library aggregate.

The application-owned runner's trusted controller accesses only that dedicated
job plane, its receipt signing seed and runner-owned tools. It must never give
submitted code the job database, signing keys, expected answers, application
secrets, inherited environment, network or control sockets. Keep the content
key and signing seed in owned private regular files under protected ancestors,
and validate the opened no-follow descriptor and exact key length. Execution
isolation, resource limits, observed enforcement and teardown are host
responsibilities: `rullst-labs` binds pinned tool digests and verifies signed
receipts but cannot check that isolation happened. Unsupported environments
must fail closed without a less restrictive execution fallback. The removed
candidate's [first-profile threat model](labs-first-profile.md) records one
reviewed Linux design (delegated cgroups v2, unprivileged namespaces, seccomp,
separate Landlock domains and observed probes) as a reference baseline.

Only an integrity-bound result matching the current job/lease, tenant, learner,
exercise, grader, toolchain, source and execution profile may become a grade.
Expected answers remain in the trusted grader; worker outputs are bounded data,
not a passing-grade authority. Cancellation/expiry fence late results; worker
loss never means success. A runner that stops an attempt at the wall limit and
confirms its teardown reports `Rejected(TimeLimit)`, a `Failed` job distinct
from a learner's cancellation, before its lease ends. A lease ends 15 seconds
after the wall limit, counted from the claim, or at the job's expiry when that
comes first: a job is claimed while more than its wall limit plus 5 seconds
remain, so the margin can be as short as 6 seconds. Since 13.1
`LeasedJob::report_margin()` returns that margin, so a runner can stop early
enough to report, and the opt-in `StoreConfig::strict_lease_margin()` claims,
queues again after reconciliation and accepts a job only with more than the
wall limit plus 15 seconds, so every lease has the full margin (`submit` then
returns `InvalidInput` or `Expired` for shorter lifetimes, and a job with less
slack ends `Expired` without running). It is not persisted, so every process
that submits or claims must set it. The default is unchanged from 13.0. The enums a new profile or outcome would extend,
and the store-returned views, are `#[non_exhaustive]`; `ExecutionProfile` is
the extension point for another language, while protocol v1 types keep their
names and wire form. Offline simulation is explicit and cannot establish
execution evidence. Authorized course maintenance must expire queued submissions
and remove their source without requiring a supported/available executor. It
must not clear a running lease or infer teardown. Withdrawn exercise revisions
may be removed only after every referencing job has been purged; immutable
revision identifiers must not be reused after removal.
Independent isolation review of the deployed runner and the roadmap's
adversarial acceptance remain required before any production-ready
untrusted-code claim.

### v13 managed-video implementation boundary

The optional `rullst-media` candidate, first published in the 13.0.0-alpha.1
prerelease, owns managed private video,
starting with Bunny Stream. This differs from Core's object-storage facade:
remote video creation, upload capabilities, asynchronous processing, playback
grants and lifecycle reconciliation require a separate explicit domain.
It has no Core/Auth/ORM runtime dependency and no default network/database features.
Core is a test-only dependency for the real HTTP/browser security composition.
`bunny` selects the reviewed HTTP/signature adapter; `sqlite` selects durable
shared-local asset/operation state and static-dispatch application orchestration.
PRs #227 and #239 supply hosted source and extracted-package evidence. The
standalone package now enters the v13 release inventory, without a facade
dependency. It was first published in the 13.0.0-alpha.1 prerelease. A production
application uses the Bunny adapter with a real Bunny Stream library; transcoding and
CDN edge cases are not covered by Rullst's own tests.

The host supplies authenticated actor/course membership and current management
or playback entitlement through a checked authorization trait. Local asset IDs
bind an immutable tenant/course/provider-library scope; provider IDs and signed
webhooks never establish that ownership. Service operations recheck permission
and local revision/state after external work and use bounded durable leases to
reject concurrent/stale mutation results. Playback is a read: it takes no lease,
so viewers never wait on one another's provider reads and an abandoned request
leaves no intent; its short local transactions still serialize, and a lock or
connection wait over 5 seconds is `Busy`; it fences withdrawal/deletion in the transaction that issues the grant. SQLite state binds its schema, provider mode,
library, store-wide capacity and an optional per-tenant asset quota for shared
stores, refuses clock rollback and requires trusted local files,
backup policy and operator-owned keys. Multi-host replication is separate work.
Only confirmed-deleted or explicitly discarded local tombstones may be purged,
in batches up to 100 and after at least 24 hours; the host must retire purged
creation IDs because their idempotency memory ends at that point. Tombstones
keep no digest of the deleted title or description. Provider backups/cache erasure is separate.

Creation is journaled before remote dispatch. Bunny's documented creation API
does not supply an idempotency key: ambiguous creation must reconcile a persisted
random opaque creation marker, never blindly retry or claim exactly-once remote
creation. A first create whose connection never opened reached no provider, so
since 13.1 its lease ends at once and the next management call sends it
(`VideoProvider::create_reporting_unsent`; a provider that does not implement
it keeps the search-only rule). Updates/deletion are reconciled against authoritative reads; a
metadata update writes and verifies the same documented `description` meta tag,
never Bunny's separate top-level Description that Smart Generate may rewrite.
A create or update that fails for a non-transient reason (definitive refusal,
unconfirmed marker search, missing remote video, full tag list or failed
verification) stops with a bounded non-secret reason instead of staying pending;
it is never retried automatically and an authorized host explicitly retries or
discards it. Retrying an unconfirmed creation repeats only the marker search;
discarding a creation leaves a local tombstone and may orphan an undiscovered
remote video. Webhook
v1 authenticates exact body bytes with the read-only library key but has no
signed timestamp; bounded durable duplicate suppression and serialized provider
refresh prevent replay/reordering from granting access or publishing assets.
Webhook status numbers and API video status numbers are distinct protocols.

Publication is an explicit application mutation after current provider readiness;
processing completion alone cannot publish. `Processing` (`#[non_exhaustive]`
since 13.0.0-alpha.6) maps Bunny's API status 4 (`Finished`) to `Ready` and,
since 13.0.0-alpha.6, status 8 (`JitPlaylistsCreated`, just-in-time encoding) to
`Playable`; status 7 (`JitSegmenting`) stays `Processing`. A `Playable` video
can be published and receives only `PlaybackKind::Embed` grants, because Bunny
supports just-in-time playback only in its own player; `Hls` and `Mp4_720p` are
`Unsupported` until `Ready`, which still means finished. A published video whose
current read is neither withdraws publication. Playback requires current entitlement,
fresh playable state and configured provider protection; withdrawal/deletion stop
new grants but cannot immediately invalidate previously issued bearer tokens or
provider caches. Upload grants are scoped and expiring, not cryptographic proofs
of a one-shot upload, file type or byte limit. Library upload quotas and direct
file protection remain required configuration. Embed SHA-256, TUS SHA-256 and
CDN advanced HMAC-SHA256 directory tokens have independent documented formats.
Redirects/ambient proxies/arbitrary remote endpoints are disabled; request,
response, retry and total-operation budgets are finite. The total-operation
budget of a `MediaService` call is 20 seconds by default and, since 13.1,
`with_operation_timeout` sets it from 5 seconds (one SQLite lock wait must fit)
to 120 seconds (beyond the slowest operation the adapters' fixed request limits
allow); another value is `MediaError::OperationTimeoutOutOfRange` at
construction. It covers authorization, SQLite and the call's provider requests,
never upload bodies, which the browser sends to the provider. A claimed intent
is leased for 45 seconds or the timeout plus 25 seconds, whichever is longer,
so the lease outlives the call that holds it; a call that passes its deadline
returns `Uncertain` and its intent is reconciled after the lease. Secret-bearing errors,
credentials, grants and debug output must not leak keys or bearer URLs.

An upload-only Bunny configuration (13.0.0-alpha.5) holds only the library API
key: it signs upload grants and manages library videos, while playback grants and
webhook verification return `Unsupported` and no delivery-protection assertion
is made. `VideoProvider::list` reads one bounded, validated page of the provider
library (at most 100 videos, 1 MiB) and grants no ownership; adapters without a
listing return `Unsupported`. `create_with_metadata` keeps the random marker as
the creation identity and applies metadata in a second request. The opt-in
`conformance` feature (13.0.0-alpha.5) checks a `VideoProvider`, or a wrapper
around a built-in one, with `conformance::check_video_provider`; a capability
declared absent must return `Unsupported`
([Provider conformance kits](provider-conformance.md)). Application-owned
adapters create grants with `UploadGrant::new` and `PlaybackGrant::new`
(13.0.0-alpha.5), which bind the adapter's library and mode and accept only
bounded credential-free HTTPS URLs (HTTP only in `ProtocolFixture` mode),
visible-ASCII signatures and expiry times from 1970 to 9999; their `list`
builds pages with `ListedVideo::new` and `VideoPage::new`, which bound titles
(1 to 1024 bytes), durations (one week), thumbnails (HTTPS) and page size.

Empty or `mock_*` credentials select deterministic offline behavior; mixed modes
fail configuration. Production rejects mock or loopback-fixture capabilities.
Automated protocol/browser/disposable-state evidence is required. No automated
test runs against a live Bunny account: actual Bunny account,
transcoding/CDN interoperability and paid DRM are not validated or implied by
the automated suite. The `bunny_live_check` example is a manual check against a
dedicated test library, never run by CI; it refuses to start without
`RULLST_BUNNY_LIVE_TEST=1` and its credentials, prints no key or account
identifier, and deletes the video it created even after a failed step
([Validating against a real account](managed-video.md#validating-against-a-real-account)).
See the [supported delivery target](managed-video-roadmap.md).

The opt-in `s3` feature of the Extension `rullst-media` adds S3-compatible
object storage (AWS S3,
Cloudflare R2, MinIO) behind the same provider, grant and SQLite contracts. It
stores and serves the original object without transcoding. Keys are
server-generated; uploads use host-authorized presigned `PUT` grants bound to a
declared content type and exact length, playback uses presigned `GET`
(`PlaybackKind::Original`), both expire within 900 seconds, and `HEAD` confirms
size and type before an asset becomes ready. Signing reuses Core's `aws-sigv4`
signer, not a second S3 SDK. It is tested offline only, against the offline
mock and a loopback protocol fixture; no automated test runs against a live
S3, R2 or MinIO service, so provider interoperability is not yet validated.
See [S3-compatible object storage](managed-video.md#s3-compatible-object-storage-s3-r2-minio).

### v13 privacy and age-assurance boundary

Core and Security header layers share `apply_referrer_policy`: a response that
explicitly supplies a canonical `no-referrer` value retains that restriction
through composition, normalized to one header even if duplicate values exist.
The Security layers replace other values with their configured policy;
missing/invalid optional Security configuration retains its existing behavior.
The Core baseline adds each security header, including `Referrer-Policy`, only
when the response has none, so an explicit application value wins over it, and
it leaves every security header alone on a response that an inner
`SecureHeadersLayer` marked with `SecurityHeadersApplied` (omitted headers stay
absent; `Cache-Control: no-store` and the shared `CspNonce` are unchanged).
This narrow rule does not attempt to order every Referrer-Policy value.
Since 13.0.0-alpha.6 its Content-Security-Policy carries the request nonce
only on a response that can be an HTML document (`text/html`,
`application/xhtml+xml` or no `Content-Type`); other responses get the policy
without a nonce, derived once from `[security] csp` like
`render_csp_policy(template, None)`. Since 13.0.0-alpha.6 the baseline's CSRF
check and secure headers run in every environment, development, test and the
hot-reload server included; outside staging and production
`Strict-Transport-Security` is sent only over HTTPS and the WAF only reports
(development) or does not run (test). Generated routers no longer add
`csrf_middleware` or `headers_middleware` themselves.

`rullst-privacy` is an opt-in v13 release candidate, first published in the
13.0.0-alpha.1 prerelease. Its initial
`age-assurance` feature owns bounded risk policies, server-issued challenges,
minimal signed age attestations, explicit decisions and replay-store contracts.
Low-risk declarations, facial estimates and verified age attributes have
different assurance semantics; configured policy determines their eligibility.
No camera, image retention, external inference, database or Core dependency is
enabled implicitly. Production must reject offline mock evidence and
process-local replay protection. The host owns authentication, tenant/subject
binding, risk/legal assessment and durable shared state.

The v13 persistence contract uses static-dispatch asynchronous nonce claims.
Verification samples a trusted server clock before validation and after the
claim; expiry or clock rollback during storage cannot return permission.
A claim that the high-water check rejected only because a concurrent request
committed a later second is repeated, at most twice, with a fresh sample that
has advanced past the rejected one; the check itself is never relaxed.
The optional `sqlite` adapter is shared-local only: a private file-backed pool,
WAL with full synchronization, serialized quota/expiry/claim transactions and
persisted configuration/clock high-water state. It stores only domain-separated
nonce digests and expiry. No unexpired claim may be evicted. Cancellation or an
uncertain commit returns no assessment; the host must request fresh evidence
when consumption is uncertain. File custody, clock synchronization and storage
durability are deployment obligations. Restoring an older database requires
quiescing verification and invalidating all outstanding challenges through a
new policy/key epoch; SQLite cannot detect arbitrary backup rollback. Network
filesystems and multi-host replication are outside this adapter's boundary.

The v13 PostgreSQL adapter uses a separately enabled `postgres` feature and a
private bounded pool against one authoritative writable database. Explicit
deployment initialization creates the fixed `rullst_age_replay` schema; normal
connection never creates or repairs missing state. Transactional startup locking
and a metadata row lock serialize schema initialization and quota/expiry/nonce
claims across application hosts. Metadata persists the schema version, capacity
and accepted clock high-water mark. Tables must be permanent and WAL-logged;
`fsync`, full-page writes and synchronous commit are required. Claims store only
the same domain-separated nonce digest and expiry as SQLite. Remote connections
require certificate/hostname-verified TLS; loopback and local sockets support
disposable development databases. Errors must not expose connection credentials.
Bounded pool acquisition, statement/lock waits and idle transactions prevent
unbounded database waits; the caller still owns an overall request deadline.
All verifiers must use that same authoritative database and synchronized trusted
clocks. Replication configuration, failover fencing, durable hardware and backup
restore remain operator obligations; asynchronous replica promotion or database
rollback cannot be advertised as preserving consumed proofs automatically.
The adapter's focused real-database tests cover concurrent initialization and
claims, a restricted runtime role, quota, schema/durability drift, cancellation,
clock changes during a row-lock wait and server restart. Combined hosted
acceptance and deployment-specific failover/TLS evidence remain separate.

This first contract does not implement a facial model, vendor transport,
guardian verification or global privacy compliance. The
[privacy and age-assurance roadmap](privacy-age-assurance-roadmap.md) defines
the remaining consent, rights, retention, provider and jurisdiction work.
The owner-approved 13.0.0 delivery scope prioritizes the independent foundation
and an authenticated first-party declaration journey for policies that permit
that assurance. An external provider is optional and requires separate native
protocol and sandbox acceptance before any live claim. A local facial engine is
follow-up work. Neither an absent provider nor a failed check may downgrade the
required assurance or make a declaration authorize a stronger-policy action.
Publication of the privacy package still requires explicit acceptance of its
advertised API, durable state, consumer behavior and release configuration.

The release inventory (`.github/release-order.json`, 20 packages) lists this
independent package before the umbrella. The facade exposes only explicit
`privacy-*` features and `rullst::privacy`; default builds acquire no privacy,
age, consent or database dependency from this addition. CLI age/privacy consumers
select the matching registry version by default, with an explicit matching local
source override for development. Existing dependency sources, versions and
features must be checked before composing two consumers; no silent source switch
is permitted. Both commands refresh the bounded project context after scaffolding,
reporting a refresh failure without concealing the completed source edits.
Archive-only acceptance must install the packaged CLI and compile
generated SaaS consumers with both opt-ins and no workspace source paths.

The native `DeclarationGate` contract processes an authenticated first-party
`AgeDeclaration` without requiring an external issuer or a signing key for the
declaration itself. It accepts only a retained server-issued `SelfDeclaration`
challenge under the exact current policy and tenant/subject/session/action
binding. It shares the signed verifier's durable one-use claim and post-storage
expiry/clock checks. An affirmative answer can return only `Assurance::Declared`;
negative or declined answers deny the operation. An estimated/verified method
or stronger policy cannot be downgraded through this entry point. The host owns
authentication, CSRF protection, explicit user choice and trusted challenge
retention/transport. This contract is not a determination of the person's age.

The optional `challenge-tokens` transport uses a bounded, versioned,
HMAC-SHA256-authenticated server challenge with an explicit active key and at
most seven previous verification keys. It authenticates the version, key ID and
exact encoded payload before decoding challenge JSON. Opening revalidates the
current policy, authenticated binding, clock and exact configured lifetime.
There is no client-supplied algorithm or key discovery. Tokens contain only the
existing opaque challenge references and are authenticated, not encrypted;
applications must not put cookies, email addresses or document numbers into
those references. A token restores a server-issued challenge, never an age
decision or an authorization grant. Production still consumes its nonce in the
shared durable replay store. The host owns independent secret provisioning,
rotation/retirement, TLS, CSRF and endpoint limits; no external age provider is
needed for this transport.

The v13 `make:age-gate` consumer is an explicit opt-in for the recognized SaaS
starter. It protects the existing dashboard action with an authenticated GET
challenge and POST declaration; it never sets a reusable age-verified account
flag. Both routes retain the starter's authentication, CSRF, headers and Server
baseline. Policy version and threshold are chosen explicitly at generation time;
the SaaS profile also requires its fixed application tenant. Low-assurance
declarations are identified as such. Opaque
binding references are domain-separated keyed digests of server-resolved user,
tenant and authenticated session, never request-supplied identities. Application
keys and replay storage are mandatory; initialization, timeout, stale context or
unknown/negative answers cannot grant access. SQLite and PostgreSQL are explicit
profiles with their existing deployment obligations. Since 13.1.0-rc.2 the
generated `submit` consumes one token of a `rullst::RateLimiter` bucket keyed
by the authenticated account id (`DECLARATIONS_PER_MINUTE`, six, per process)
after the challenge token opens and before the assessment claims its nonce,
and answers `429` without it. The replay stores themselves have no
per-subject quota unless the application sets one: `with_subject_limit`
(13.1.0) refuses a subject's next claim with `AgeError::SubjectCapacity` while
it holds that many unexpired ones, needs schema version 2 (the SQLite call
migrates the file, `PostgresReplayStore::prepare_subject_limit` the schema)
and stores an HMAC of the subject and tenant. The gate and the verifiers claim
through `ReplayStore::claim_for`, whose default ignores the subject.
Generation refuses unknown
or already-modified route shapes before writing. This command selects the matching
registry dependency unless the caller explicitly supplies a matching local source
(`--privacy-source`). Other blueprint adapters,
provider flows, persistent age permissions and deployed browser acceptance remain
separate work.

v13 removed this generator's LMS target together with the complete Academy
scaffold; the LMS example (the former LMS starter) has no school membership to
bind.

The v13 fuzz inventory adds two isolated privacy targets for authenticated
challenge transport and signed attestations. Deterministic fuzz-only keys permit
mutation beyond signature validation; assertions bind accepted results to the
current context, assurance and one-use replay contract. These targets enable no
database or network integration. They expand v13's required inventory to 42;
the immutable v12 release line retains 40. Short diagnostics are not full release
evidence, and the durable database lifecycle keeps its separate acceptance gates.

The v13 `consent` contract is independent of age assurance and concerns only
optional processing that the operator has assigned to an explicit purpose and
notice version. Absence, refusal, withdrawal, version mismatch and expiry deny
processing. An affirmative choice uses the exact observed revision; withdrawal
atomically advances that revision even when its form is stale, preventing an
earlier affirmative form from undoing it. The authenticated subject and tenant
are server-owned inputs, never browser identity fields. The explicit submission
also binds the displayed purpose/notice version to current server configuration,
so a policy change cannot borrow an old form's unchanged revision. A bounded store must
serialize reads/updates against a persisted clock high-water mark and preserve
withdrawal tombstones; production rejects process-local state. The gate retries
an operation that lost the lock to a later second the same bounded way. Permission must
be checked immediately before each processing action, including deferred jobs.
Already-started external effects are not cancelled retroactively by a later
withdrawal, and consent does not authorize essential processing or establish
age/guardian authority. The optional `consent-sqlite` adapter initializes a new
local file explicitly; ordinary opening never creates or repairs missing state.
It serializes reads/updates with `BEGIN IMMEDIATE`, WAL/full synchronization,
a bounded private pool, immutable quota and persisted clock metadata. It retains
scope digests, latest choices/versions/revisions and timestamps, without raw
subject IDs. Those digests are pseudonymous data. Expired records and withdrawal
tombstones are never evicted to create capacity. All processes must use that same
trusted local file; multi-host replication is unsupported. Restoring stale state
requires quiesced processing, reconciled withdrawals and fresh purpose versions.
Deployment retention/restore review and hosted acceptance remain required
before release admission.

The owner-selected PostgreSQL consent increment passed combined source admission
in PR #239. Its separate
`consent-postgres` feature exposes `PostgresConsentStore::initialize` for
deployment bootstrap and `connect` for ordinary runtime access. Both accept a connection string and immutable capacity.
One authoritative writable database owns the fixed `rullst_consent` schema.
Explicit initialization serializes concurrent bootstrap without resetting
existing state. A private bounded pool enforces verified TLS for remote TCP,
fixed name resolution, synchronous commits and bounded acquisition/SQL waits.
Every read/update validates permanent WAL-logged tables and locks the metadata
row, serializing clock observations, quota and revision changes across hosts.
Withdrawals remain durable tombstones; no expiry/capacity cleanup removes them.
Stored subjects remain domain-separated digests. Replication fencing, clock
synchronization, hardware durability and stale-backup reconciliation remain
deployment obligations. The facade feature `privacy-consent-postgres` must not
enable age assurance or add a database dependency to default builds. The
existing CLI privacy consumer remains explicitly SQLite until separately
extended; an ordinary typed application can use the PostgreSQL store directly.
Disposable-database concurrency, restricted-role, cancellation, clock, restart,
consumer and hosted acceptance are required before completion is claimed.

The opt-in `make:privacy` consumer mounts authenticated preferences,
an explicitly optional personalized greeting and an own-account JSON export
inside the starter's existing CSRF/header/security boundary, or, since
13.0.0-alpha.5, inside an application's own sign-in through its
authentication contract (`require_account`, `find_account`,
`session_binding`). It composes
with the age consumer while preserving both consumers' dependency features.
Choice forms bind the displayed notice/version and current revision, with a
bounded expiring HMAC proof tied to the authenticated account, tenant and session;
an old tab cannot apply a choice after switching accounts or sessions. Identity
comes only from the authenticated user and the fixed application tenant.
The export projects only account ID, name and email with explicit output bounds;
it exposes no credential fields, produces no public artifact and does not mark
broader queued rights requests as fulfilled. Its direct private response needs no
retained export file and remains independent of optional-consent storage
availability. Refusal/withdrawal changes the next greeting to generic content.
Local materialized SaaS fixtures cover both age/privacy installation orders and
both dependency sources, real authenticated profile queries, explicit choices,
withdrawal/stale forms, session/account changes, CSRF, expiry, bounded input and missing or
failed state. A normal SaaS using PostgreSQL as its primary database compiles;
this is not live PostgreSQL consumer or browser/deployment acceptance. Bootstrap
explicitly initializes a new private consent file; ordinary opening never
recreates it. The generated consent profile remains shared-local SQLite only.

The separate [SaaS triage](saas-v12-1-v13-triage.md) assigns the examples' reported
defects to compatible v12.1 maintenance and v13 contracts; it is not fix evidence.

### v13 source-train and adoption preparation

The v13 release train uses one version, currently `13.1.1`, for every
publishable package, and exact (`=13.1.1`) internal requirements.
`rullst-privacy` joins the v13 package inventory with explicit optional facade
features; it was first published in the 13.0.0-alpha.1 prerelease on
October 11, 2026.

The `rullst-upgrade-rules-v4` migration catalog recognizes source majors 12 and
13 and carries the v12 → v13 source rules (see the assisted upgrade contract);
v5/v6 applications, including their v11-era ecosystem crates, first upgrade
to v12 with the v12 CLI. It keeps
exact target-major CLI selection and rejects downgrades. Preparations from a
previous catalog require fresh preparation and verification. The [12.1-to-13 source inventory](migration-v13.md) adds opt-in privacy APIs,
consumer generators and security header composition, and lists the changed
APIs and behavior that the catalog reports as `must-change` or `review`
findings. Automatic preparation remains limited to supported dependency
manifests and the existing compiler/check/test workflow; it must not invent code
rewrites, enable age or consent policies, bootstrap privacy state, replace
authentication or deploy an application. Source fixes stay with the developer,
guided by each finding's migration row (section 12).
Migration evidence must distinguish small offline updater protocol fixtures
from generated SaaS consumers and the workspace examples compiled against actual framework source.
Release-time inventory and package checks must revisit this boundary as more
v13 changes land.

13.0 intentionally removes supported commands, features and providers, among
them `make:omni`, `cargo rullst omni` and the `offline-sync` feature (section
13); the Foundry, Nix, Buildah and gRPC generators and the Fly, Render and
Railway deploy targets; the self-updater's binary replacement (section 12);
`cargo rullst ai` (section 11.3); the Capital providers of section 6.4 and the
Mail transports of the v13 Mail provider scope below; and the LMS, Blog,
Portfolio and ERP starters (LMS and Blog are now applications in `examples/`;
the Portfolio and ERP examples were removed in 13.0.0-alpha.5). The
[migration guide](migration-v13.md) lists every break; retain each in the
migration inventory.

### v13 formal-verification pilot boundary

The [Verus pilot](verus-roadmap.md) has a locally verified candidate for production
age-policy method decisions, with later evaluation of Auth authorization predicates
and Capital integer money calculations. Specifications must remain linked to
the executable implementation, with explicit trusted assumptions and external
contracts. No dedicated public crate is proposed. A pinned, isolated verifier
and manual workflow precede any required v13 check; compatibility, reproducible
proofs, negative controls and measured CI cost are promotion criteria. This
plan adds no v12.1 release gate or framework-wide correctness claim.

The first implementation candidate verifies the existing `AgePolicy::permits`
body with its actual enum variants and policy fields, extracted from Rust syntax.
No public API or production dependency changes are required. Extraction must
check the reviewed signatures/types and original structural equality derives,
copy the executable body unchanged and record source/type/body fingerprints.
Only verifier annotations, structural-equality support, a specification accessor
and an erased reveal step may be added to the projection. The proof covers all
nine risk/method combinations without narrowing valid runtime inputs; it does
not prove age evidence, policy validation, timestamps, storage or authorization.
The isolated verifier must reject weakened restricted/elevated policies and a
denied low-risk policy as negative controls. This is a bounded pilot candidate,
not a promotion into required release checks.

### v13 shared passkey ceremony increment

The next Auth increment follows the [shared ceremony contract](shared-passkey-ceremonies.md).
Keep the existing synchronous process-local API compatible. Add a separate generic
shared manager in `rullst-auth`, backed first by opt-in authoritative PostgreSQL,
with tenant/account/session/RP binding, bounded expiry/quotas, atomic single use
and fail-closed outage/cancellation. Reuse private cryptographic validation; do
not expose a stateless acceptance bypass. Application credential ownership,
revocation and signature-counter CAS remain mandatory before session issuance.
Real independent-manager/database/process and HTTP/browser acceptance must precede
an implemented claim. No new crate or broad blueprint expansion is required.

### v13 deployment acceptance increment

Before expanding deployment generators, exercise two independent application
processes behind one digest-pinned existing reverse proxy. Keep readiness,
unhealthy-node exclusion, bounded shutdown, forwarded identity and WebSocket
behavior explicit. Ordinary HTTP admission must remain counted until the response
body completes, errors or is dropped, including streaming data and trailers;
returning response headers alone is not completion. This counts application body
lifetime, not client receipt or TCP acknowledgement. Upgraded connections and
background tasks require separate application-owned termination. Prove the body
boundary locally before using it in deployment acceptance. No new gateway crate,
automatic host administration or general availability guarantee is introduced.

### v13 local deployment diagnostic

`cargo rullst deploy:doctor` is an offline, read-only command of the main CLI.
It inspects the selected bounded `Rullst.toml` snapshot (`--config`, or
documented defaults) and optionally one explicit literal environment file
(`--env-file`) or the three allowlisted process variables `RULLST_ENV`,
`APP_ENV`, `APP_KEY` (`--process-env`), against a `--target` of `production`
(the default) or `staging`. Never silently combine environment
sources or search parent dotenv files. Reuse Core environment resolution and
the security, `[database]` and `[server]` validation; report obvious application-key mistakes separately from
unobserved key generation/custody. Config validity cannot prove mounted middleware,
webhook verification, proxy trust, shared state, TLS, backups or deployed behavior.

Emit deterministic text/JSON with fixed check codes, source categories, actionable
messages and explicit uninspected controls. Do not print values, input paths,
parser details or secret-derived hashes. Reject malformed, duplicate, oversized,
linked/special-file and unsupported interpolated inputs without executing them.
No subprocess, network access, configuration/global-environment mutation or
automatic repair belongs in this command. Test the installed command with real
generated configuration and negative inputs; retain full hosted acceptance.

### v13 supervision observation extension

The owner explicitly requested the reusable proctoring base on September 20.
Extend `rullst-supervision`, not a second proctoring crate. Keep legacy visibility
APIs working, but new sessions must persist an exact selected collection set and
require matching acknowledgement at start/resume. Default selection remains
page visibility. New browser event kinds are focus, copy/cut/paste occurrence
and fullscreen transitions, never clipboard content or other-window inventories.
Optional camera/microphone/screen capture-status reports are distinct from
optional camera-presence/audio-activity adapter observations; preserve provenance
and inconclusive/unavailable outcomes without a misconduct score.

Add bounded, typed, statically dispatched analysis interfaces. Permission and
active session/tenant/subject/revision must be checked before analysis and again
before storing its result. Keep borrowed media samples bounded and out of durable
event state/logs. No camera/audio model, identity inference, hidden recording,
grading or automated accusation is introduced. Selected capabilities do not
establish browser permission or prove media belongs to the learner; the host
must bind capture to the authenticated session and implement adapter cancellation.

Since 13.0.0-alpha.5 a camera adapter can report `PresenceObservation::Obscured`
(covered, dark or blocked view) and can receive `LuminanceStatistics` (mean,
standard deviation, sample count) instead of a frame, so a privacy-preserving
client sends no image. An audio-activity adapter can likewise receive
`LoudnessStatistics` (mean and peak frame level in dBFS, share of frames above
the client's activity threshold, window length of at most five seconds)
instead of PCM, so the client sends no audio. Both are range-checked client
reports, not attestations, and each goes only to an adapter of its kind. Stores created from alpha.5 accept the new observation
code; an earlier store opens and works unchanged and records it only after the
host calls `upgrade_event_schema`, which rebuilds the events table in one
transaction without changing rows. Opening never rebuilds a store.

The SQLite candidate moved to schema v2 before its first publication, with
explicit rejection of old schemas. Never silently rewrite a v1 database: preserve it for review and
require a fresh independently named store/epoch and authority provisioning for
this prepublication transition. Session pause/end/expiry and policy revisions
must reject pending results. Retain all existing capacity, sequence, clock,
reviewer authorization and retention invariants.

Expose new browser collection only by explicit application selection (the
removed `make:supervision` generator selected it by CLI option) and a matching
visible notice. The collector must bound its queue and stop on session control,
expiry or failure; it must not prevent copying, request fullscreen/capture or
start media analysis automatically. The crate's SQLite tests cover local
adapter faults, disallowed capabilities, persistence, source attribution and
legacy visibility compatibility; the extension passed hosted admission in PR #226.

### Conditional v13 supervision crate

The owner requested transparent learner/exam supervision and parental controls
as the first additional priority after the required v13 deliveries have been
implemented and validated. `rullst-supervision` is now an implementation
candidate, first published in the 13.0.0-alpha.1 prerelease, with bounded domain
contracts and shared-local SQLite state. Its
local generated-consumer and Chromium journeys passed before v13 removed that
generated LMS consumer (`make:supervision`). The baseline also passed
hosted checks and archive rehearsal in PR #222; the observation extension passed
PR #226 and its retrospective archive check. The combined source passed PR #239.
The package now enters the v13 release inventory with no default facade dependency.
It was first published in the 13.0.0-alpha.1 prerelease on October 11, 2026.

Keep supervision policy/session/event and reviewer-access contracts separate
from `rullst-privacy` age and consent primitives. Exam supervision and parental
controls need distinct modules and authorization policies. The initial candidate
had to deliver one real generated LMS journey (retired in v13 with the complete
Academy scaffold; applications now integrate the crate directly), visible session status, explicit
permissions, revocation, bounded collection/retention and actual application-side
enforcement, with cross-school/subject and unauthorized-reviewer negatives.
Parental time/content restrictions initially concern this application only.
The host must establish guardian/reviewer authority independently; age results,
account ownership, a checkbox or a claimed family relationship do not prove it.

Browser observations are untrusted client reports, never proof of misconduct,
identity or an automatic reason to change grades or impose a penalty. Collect
only the documented minimal events with visible active/paused/ended state;
do not add covert camera/microphone/location capture or unrelated browsing data.
Native device-wide controls, camera inference and managed operating-system agents
need separate platform integration and acceptance. Global legal compliance is
not inferred from these controls. The exact API/storage boundary and its threat
model must be specified before scaffolding the crate. Empty contracts or a mock
alone do not meet its admission criteria, and it must not delay required release
gates; retain it for a subsequent v13 release if capacity is insufficient.

The initial implementation contract is now the
[bounded supervision design](supervision.md). Use a separate package
with optional `exam`, `parental`, `sqlite` and `analysis` features, no Core/default dependency,
and a concrete SQLite adapter generic over a trusted clock. Tests use real local
SQLite and an injected deterministic clock; no memory mock is needed for this
initial backend. One private initialized database owns scoped authority,
sessions, parental enrollment/policy and allowlisted events. Serialize changes
with `BEGIN IMMEDIATE` (reads use a consistent snapshot of committed state and
take the write lock only to move the clock high-water mark to a later second,
in the same transaction, reading again when a change committed after the
snapshot; `purge_expired` truncates the write-ahead log, best effort),
persist configuration, a clock high-water mark and a
global revision counter, and enforce bounded quotas and retention. One learner
has bounded retained-session and unexpired-event quotas inside the store-wide
limits, and rows already past retention never block admission. An opener
must supply the independently retained deployment epoch. This detects epoch
mismatch, not restoration of an old database with the same epoch.

v13 removed `make:supervision` together with the complete Academy LMS it
targeted. Applications depend on the crate directly with an exact version and
default features disabled; the removed generator remains in the git history.

Only trusted operator provisioning can establish expiring `ExamReview` or
`ParentalManage` authority after independent relationship verification. The host
binds current authenticated identity, school membership and resource access;
the store rechecks its own scoped grants atomically on each operation. Those
two authorization layers are not one transaction unless the host composes them
that way. In-flight results cannot be recalled after external membership changes.
Session start/resume requires explicit current policy/notice acknowledgement;
pause/end and policy changes use exact revisions. Events are only visible/hidden
page reports with an exact next client sequence and server receipt time. Their
absence or contents never influence grading. Parental enrollment is operator
managed: an enrolled subject with absent, expired or denied policy is denied;
an unenrolled subject retains existing application authorization. Revoking a
manager does not remove the subject's restrictions. The integrating application
must enforce them on its original lesson/progress routes; the removed generated
opt-in did so for the Academy scaffold.

### Versioned release-branch boundary

Release policy schema 4 binds major 13 to development `main` and major 12 to
maintenance `v12`. Schemas 2 and 3 retain their historical bindings; no existing
tag or receipt is reinterpreted. The former transitional `v13` integration
branch (schema 3) was promoted to `main` and retired.
The source-admission gate requires a canonical matching tag, the exact
checked-out/tagged commit at the current protected branch head, and every
publishable inventory package at the tagged version before artifact builds.
All declared automatic release workflows accept `main` and `v12`; their
triggers still list the retired `v13` ref.
Required manual/native/security evidence and the protected crates.io approval
remain separate mandatory gates. Archive evidence requires the named archive
job to succeed on the exact candidate; a green workflow with that job skipped
is insufficient. Incompatible manual package selectors must fail explicitly.
Observational CI reports may describe failed checks, but must stop on cancellation
so an obsolete run cannot retain the concurrency slot needed by its replacement.
Fuzz evidence must come from the candidate's
release line and a source carrying that same policy; v12 results cannot be
credited to v13 merely because they are recent. The existing immutable v12
tags retain their original workflow and policy.

### Stateless login cookie and session epoch (v13)

`make_login_cookie` issues a stateless `rullst_session` cookie: a `v1.`
AES-256-GCM token bound to `APP_KEY` that holds the user id and an expiry 30
days ahead. The server keeps no session list. `make_logout_cookie` only asks the
browser to delete its copy, so a copied cookie stays valid until it expires or
`APP_KEY` changes, which signs out every user, and a password change does not
end other sessions. v13 keeps the format, lifetime and validity of these
cookies.

Revocation is opt-in and additive. `make_login_cookie_with_epoch(user_id,
epoch, max_age)` and `encrypt_session_with_epoch` issue `v2.` tokens whose
payload `user_id|epoch|expires_at` is authenticated with its own associated
data, so neither version can be relabelled as the other. `max_age` counts whole
seconds from 1 second to 400 days and sets both the token expiry and the cookie
`Max-Age`. `decrypt_session_claims` returns `SessionClaims` for `v2.` tokens and,
with epoch 0, for `v1.` tokens; tokens over 4096 bytes, unversioned, tampered,
wrongly keyed, malformed or expired tokens fail, and a token remains valid
through its `expires_at` second. `SessionClaims::verify_epoch` compares the
token's epoch with the stored value in constant time and returns
`AuthError::SessionRevoked` on a mismatch. `decrypt_session` rejects `v2.`
tokens, so a path that still uses it fails closed instead of skipping the
epoch check. `rullst-auth` has no session middleware: the application stores
the epoch per user, checks it on every request and increments it atomically for
sign-out everywhere, a password change or reset, and account deactivation.

For an application that keeps its own users table, v13 adds single-use
password-reset token primitives. `PasswordResetToken::generate` draws 32 bytes
from the operating system's CSPRNG and encodes them as 64 lowercase hex
characters (which the mail pipeline's secret redaction leaves intact in a
`token=` link); `Debug` redacts it and its memory is zeroed on drop. Only
`digest()`, a domain-separated SHA-256 (`rullst.auth.password-reset.v1`) in
lowercase hex, is stored. `password_reset_token_digest` returns `None` for any
submitted value that is not 64 lowercase hex characters, so malformed input
never reaches a lookup, and `password_reset_digests_match` compares a stored
digest in constant time and never matches a stored value that is not a
64-character digest. Expiry, single use and one live token per account are
rules of the application's store.

The `cargo rullst auth` and SaaS scaffolds (and the LMS example) store `users.session_epoch`
(`BIGINT NOT NULL DEFAULT 0`, excluded from ORM writes with
`#[orm(db_default)]` so a save cannot undo a bump), issue epoch cookies at sign-in and
registration, refuse a cookie with another epoch in `auth_middleware`, and add
`POST /logout/everywhere`, which increments the epoch in one `UPDATE`, deletes
the account's registered sessions and clears the browser cookie. Since
13.0.0-alpha.6 these scaffolds also register every sign-in in the
[login-session registry](#server-side-login-session-registry-v13): logout
deletes the session, so a copied cookie stops working, and `/sessions` lists the
account's devices and signs out one or all others. The LMS example keeps epoch
cookies only.

The same scaffolds generate a password change and a password reset by email
(`src/controllers/password_controller.rs`, `src/models/password_reset.rs` and
a `password_reset_tokens` migration) and enable the `mail` feature. Every
submission is behind CSRF and `credential_rate_limit` (a budget per client and
a share per IPv6 /48, kept in the application process), and every new password
follows the registration policy (12 characters to 72 bytes) and must match its
confirmation. The client's budget is taken before the share, as the generated
code can only take an attempt, not look at one: while the share of a /48 is
used up, each refused submission of a client in it still takes an attempt from
the client's own budget, so that client can stay refused for up to a minute
after the share has refilled. This delays recovery; it lets no submission past
either budget.

- `GET`/`POST /password/change`, behind `auth_middleware`, verifies the current
  password with Argon2id away from the async workers (an account without a
  password hash never passes) and answers a wrong one with the generic "The
  current password is incorrect". `User::change_password` stores the new hash
  and increments the epoch in one `UPDATE` that applies only while the account
  is still at the epoch of the asking cookie; the account's registered
  sessions are deleted and that browser receives a new session at the new
  epoch, so only it stays signed in, and the account's reset token
  is deleted, so a link requested before the change no longer works. A cookie
  revoked meanwhile changes nothing and is sent to `/login`.
- `POST /password/forgot` answers with the same page, after at least 400 ms,
  whether or not the email has an account. For an account it issues a
  `PasswordResetToken` and stores only its digest with Unix-second expiry and
  creation times in `password_reset_tokens`, whose primary key is `user_id`:
  one live token per account, replaced by a new request, except that a request
  less than 60 seconds after the previous one for the same account issues and
  sends nothing. Tokens expire after `RESET_TOKEN_LIFETIME_MINUTES` of
  `src/models/password_reset.rs` (30 minutes as generated), which a
  compile-time assertion bounds to 10 minutes through 24 hours; the stored
  expiry, the reset email ("This link expires in 30 minutes.", or "2 hours"
  for whole hours) and the forgot-password answer all state that one value
  (from 13.0.0-alpha.3; alpha.2 hard-coded "30 minutes" in the answer and
  `AccountMail` refused more than 30). The link is
  `RULLST_PUBLIC_ORIGIN/password/reset?token=…` (process environment, then
  `.env`), validated by `ActionLink` and never derived from the request; when
  the origin is unset, development and test use `http://localhost:3000`, and
  staging and production log an error and send nothing. `AccountMail`
  delivers it through the `Mail` facade in a background task, so delivery
  never delays the answer. In a debug build in development without
  `MAIL_DRIVER`, where the default log driver records only metadata, the link
  is also printed to standard output.
- `GET /password/reset?token=…` shows the form only for a live token, with
  `Cache-Control: no-store` and `Referrer-Policy: no-referrer`. `POST
  /password/reset` looks the digest up before any Argon2 work, then, in one
  transaction, deletes the token only while it is still live, stores the new
  hash and increments the epoch; afterwards the account's registered sessions
  are deleted. A malformed, unknown, expired, used or replaced token changes
  nothing. A completed reset signs nobody in: it redirects to
  `/login?reset=done`, which shows a notice.
- A completed change or reset emails a "password changed" notice. Deleting an
  account leaves its reset token row, which no longer redeems.
- Account emails are written in the language of the request that caused them:
  the `rullst::i18n::Locale` that `LOCALES.layer()` negotiated when the router
  has one, else the `Accept-Language` header, each matched by language to the
  `MailLocale` set (English, Brazilian Portuguese, Spanish), else the editable
  `DEFAULT_MAIL_LOCALE` (English). The product name in their subject and
  heading is `APP_NAME` (process environment, then `.env`) or the editable
  `APPLICATION_NAME` constant, whose generated value is the package name.

`cargo rullst make:oauth google|github|microsoft|apple` (v13, from
13.0.0-alpha.3) adds sign-in with that provider to the same account model
without `tower-sessions`; each provider is one run, and the first creates the
shared flow, the `oauth_identities` table and its only migration.
`GET /auth/<provider>` and the callback sit behind CSRF and the password
login's `credential_rate_limit`; the login challenge (state, PKCE verifier,
OIDC nonce, provider, same-site return path) is stored with
`rullst_connect::challenge` in `rullst_connect_login_challenges` of the
application database, keyed by a digest of an opaque 256-bit id that is the
only value in the `rullst_oauth_challenge` cookie (`Path=/auth/<provider>`,
ten minutes, `HttpOnly`, `SameSite=Lax`, `Secure` in staging and production
and on HTTPS). Since 13.1.0-rc.2 the generated `start` stores a challenge
only after two in-memory token buckets of `rullst::RateLimiter` admit it,
first one per IPv6 /48 of the client address (`NETWORK_STARTS_PER_MINUTE`,
60; IPv4 and IPv4-mapped clients have none; subscribers of one residential
or mobile operator can share a /48 and then this bucket), then one for all
clients (`STARTS_PER_MINUTE`, `MAX_LIVE_CHALLENGES` divided by a challenge's
lifetime in minutes plus one, 909 as generated, and never below one); a
refusal is `429` with the login
page, before the challenge store is used, and leaves the challenge cookie
unchanged, and a refusal by the second bucket is written to standard error at
most once a minute, without the client address. A refused start has passed
the route's per-client limiter and spent one of its tokens. An admitted start
first removes, with `ChallengeStore::remove`, the challenge named by the
request's challenge cookie (read as the callback reads it: nothing for a
missing, malformed, unknown or ambiguous value), and a failed removal is
logged and does not stop the start. The provider handlers pass the request's
`ConnectInfo<SocketAddr>`, which `[security] trusted_proxies` replaces with
the forwarded client. The budgets are per process, and a provider added to a
flow of an earlier CLI is generated without that argument. The callback
consumes the challenge atomically before
validating state, PKCE and, for OpenID Connect, the ID token and its nonce. A
provider subject already in `oauth_identities` (provider and subject unique,
user id cascading) signs in. Otherwise only an email the provider verified is
used: an unknown one creates a password-less account linked to the subject,
and one that already belongs to an account (including one that signed in with
another provider) is refused unless the application switches
`EXISTING_ACCOUNT_POLICY` to `LinkAndResetPassword`, which links it (only when
the stored address is exactly the verified one), removes
the password and increments the session epoch in one transaction. Subjects and
verified emails are: Google, the ID token `sub` and `email_verified`; GitHub
(OAuth 2.0), the numeric account id and the `primary` address of
`GET /user/emails` marked `verified`; Microsoft (`MicrosoftOidcProvider` with
the required `MICROSOFT_TENANT` of `common`, `organizations`, `consumers` or a
directory ID), `<tid>:<oid>` and the `email` claim only with `xms_edov: true`;
Apple, the ID token `sub` and `email_verified`. Apple answers with a
cross-site form POST, so its challenge cookie is `SameSite=None; Secure`, its
callback also accepts POST and is listed in `csrf_signed_webhook_paths` (the
challenge's state replaces the CSRF token), its client secret is a five-minute
ES256 JWT signed with the `.p8` key from `APPLE_PRIVATE_KEY` (checked at
startup, never written to a file), and the unsigned first-login name only
names a new account. Sign-in uses `make_login_cookie_with_epoch` with the
account's current epoch, refusing an account the password login refuses.
Unset credentials turn a provider off; an incomplete or mock configuration
without the `oauth-mock` application feature, mock credentials in staging or
production, and a missing callback origin there stop startup.

Since 13.0.0-alpha.5 an application with its own sign-in can satisfy a small
authentication contract instead of the starter's account files:
`src/auth_contract.rs` declares `ContractAccount { id, email, name }`,
`require_account` (route middleware inserting `Extension<i32>`),
`find_account`, `find_account_by_email`, `sign_in_cookie`, `end_sessions`,
`session_binding` and `create_account` (inside the caller's ORM transaction).
`make:mfa`, `make:oauth` and `make:privacy` use the recognized starter
accounts first and the contract otherwise, check the items each calls before
writing, and never edit the application's router, sign-in handler or sign-in
page in that mode. With the contract, `make:oauth` refuses every verified
provider e-mail that already belongs to an account (the contract cannot remove
a password) and stores `oauth_identities.user_id` without a foreign key.
`make:age-gate` remains SaaS-only. When `make:mfa` is present (in either
installation order) the shared OAuth flow calls its second step before issuing
a session.

### Server-side login-session registry (v13)

From 13.0.0-alpha.6, `rullst_auth::session_registry` (features
`session-registry-sqlite`, `session-registry-postgres`,
`session-registry-mysql`; facade `auth-session-registry-*`) keeps one row per
`rullst_session` login in the table `rullst_auth_sessions` of the
application's SQLx pool. `SessionRegistry::create_table` creates the table and
its indexes (kept when present; on PostgreSQL under an advisory lock) for a
migration whose rollback drops it, `connect` uses an existing table and
creates nothing, and `open` creates it on first use and connects, the
fallback for applications without such a migration. The generated
applications own it by a `*_create_rullst_auth_sessions_table` migration.
Applications that do not enable the registry are unchanged. The registry does
not know the accounts table, so its `user_id` has no foreign key and the rows
of an account deleted with SQL stay until they expire (30 days by default);
since 13.0.0-rc.1 the migration `cargo rullst auth` and the SaaS starter
generate links it to `users (id)` with `ON DELETE CASCADE` (SQLite: created
with the key before `create_table`; PostgreSQL and MySQL/MariaDB: `ALTER
TABLE ... ADD CONSTRAINT` after it).

- `create_session`/`sign_in` issue `v3.` tokens: AES-256-GCM under `APP_KEY`
  with their own associated data around `user_id|epoch|expires_at|secret`,
  where the secret is 32 bytes from the operating system's CSPRNG. The row's
  primary key is a domain-separated SHA-256 of the secret in hex, and the
  account-visible `SessionRef` is 16 bytes of another domain's digest; neither
  turns back into a cookie. `decrypt_session_claims` and `decrypt_session`
  refuse `v3.` tokens.
- `authenticate`/`authenticate_request` open the token, look the row up by
  primary key and require the same account and an unexpired row; there is no
  cache, so revocation applies on the next request of every process sharing
  the database. The last-seen time is stored as the start of the hour and
  written at most once an hour. The application still compares the token's
  epoch (`claims().verify_epoch`).
- `sign_out`, `revoke` and `revoke_token` delete the current row;
  `revoke_session(user_id, reference)` deletes one row of that account only;
  `revoke_other_sessions` keeps the current row; `revoke_all_sessions` deletes
  every row of the account, and `revoke_all_sessions_on` does so on the
  caller's connection or transaction. On MySQL/MariaDB, one that deleted
  nothing looks for the sessions again. When some are stored it deletes up to
  twice more, except on the caller's connection, and then fails with
  `Unavailable`. `list_sessions` returns at most 50 live
  rows, most recently used first. A request is authenticated when it starts,
  so one already running when its session is revoked completes.
- Long-lived responses: `SessionRegistry::revalidation(&current)` is the
  `rullst_core::realtime::Revalidate` check of a session for
  `RealtimeSse::channel_revalidated`/`subscribe_revalidated` and
  `WebSocket::with_revalidation`, which check every revalidation interval
  (15 seconds by default, 1 second to 5 minutes, 5-second deadline, failing
  closed) and when the check signals a change. Every revocation through a
  registry of the same process signals the checks of the sessions it ends,
  so their responses end at once; a revocation by another process is seen
  within one interval.
- A row holds the account id, the creation time, the last-seen hour, the
  expiry and a browser and platform family from the sign-in's `User-Agent`;
  no IP address, raw header or request history. An account keeps at most 50
  rows, the next sign-in evicting the least recently used (exact on SQLite,
  briefly exceedable by concurrent sign-ins elsewhere). A sign-in or a
  revocation that MySQL/MariaDB refuses because of a concurrent one is
  repeated up to ten times; one in the caller's transaction is not. A sign-in deletes its
  account's expired rows and `purge_expired` deletes at most 1,000 expired
  rows per call. Every database call has a five-second deadline and a failure
  never authenticates.
- Unit and SQLite contracts run in the workspace; the PostgreSQL, MySQL and
  MariaDB contracts run against owned servers (`.github/check-auth-session-registry.py`),
  and generated-SaaS contracts cover sign-out of a copied cookie, the device
  page, revoking the others, the epoch, the password flows, an SSE stream
  ending at sign-out and the OAuth `LinkAndResetPassword` revocation.

### v13 active-session management (source admitted, prerelease)

Extend the existing opt-in `SqlRecoveryStore` rather than introducing another
authentication registry or crate. A currently valid opaque session may list
only its account's at-most-20 active sessions, revoke a selected sibling or
revoke all siblings. Management identifiers are purpose-separated keyed
digests, never bearer credentials. Current-session logout keeps the existing
revocation API. Every protected request still verifies authoritative SQL state;
encrypted-only cookies and independent JWTs do not acquire revocation implicitly.

Inventory may expose creation/expiry times, a current-session marker and an
explicit bounded display label. Do not collect IP addresses, raw user agents,
device fingerprints or activity history. Old sessions without the additive
metadata keep working and report unknown creation/label values. Metadata follows
expired-session retention, logout and password-reset deletion in the same transactions.
An operator-owned task purges at most 100 expired sessions per transaction;
time passing alone does not physically delete rows. Session operations have a
ten-second database deadline; an error does not prove an uncertain write rolled
back, and applications reconcile authoritative state before reporting success.
Management requires current authentication inside its SQL transaction; selective
revocation binds the target to that account and rejects the current session.
Logout of siblings also advances the account session version while preserving
the current session, fencing previously issued password-authentication proofs.

The application supplies trusted server time and mounts management behind its
authenticated tenant selection, CSRF, security headers, WAF and ingress limits.
Account stores remain explicitly separated by application/tenant database and
keys as documented in the recovery contract; request data cannot choose either.
No device label proves device identity. Already-authorized in-flight operations,
WebSockets and sessions managed by another identity system need separate policy.
Required acceptance includes SQLite and PostgreSQL transactions, cross-account
and cross-store denial, independent-process request verification, restart,
expiry, password recovery, concurrent revocation and fail-closed storage errors.
Source/package admission passed in PR #236.

### v13 email-login implementation contract

The owner-selected email-login increment passed combined hosted source/package
admission in PR #239. See
[the operational contract](email-login.md). It must stay
explicitly optional in Auth, with SQLite shared-local and PostgreSQL shared
state profiles composed with the existing authoritative recovery account/session
registry. It must not turn a password-reset token into a login credential or
silently enable email login for every existing account.

The selected journey requires an explicit server-configured application/tenant
namespace and account opt-in established through existing authenticated account
proof plus the host's tenant/MFA policy. The application resolves membership and
ordinary authorization; namespace strings from URLs are never authority. Email
access alone does not satisfy a stronger authentication requirement.

Issuance generates separate random 256-bit emailed and browser-held secrets,
binds their digests to the account, namespace and current authentication epoch,
and queues a minimized encrypted notice atomically. Known, unknown, disabled and
throttled accounts receive the same public acknowledgement. Storage, account and
request limits must remain bounded. Tokens expire after a fixed 15-minute
lifetime and are invalidated by replacement, account-policy changes or a changed
authentication epoch. Database time observations and post-storage expiry checks
must prevent rollback or long lock waits from authenticating stale evidence.

GET/HEAD requests may render the landing page but never consume a token or mint
a session. Redemption requires deliberate CSRF-protected POST, the matching
browser-held secret and the current configured context. Token consumption and
creation of the existing revocable opaque session must commit in one database
transaction. Any uncertain outcome returns no authentication credential.
The session retains existing limits, inventory, logout and epoch revocation.

Landing and destination URLs are explicit server configuration, with HTTPS in
production, no request-derived host/redirect and no third-party page content.
Responses require no-store and no-referrer protections; secret-bearing URLs,
cookies and messages must not enter logs. A fenced encrypted delivery outbox
supports bounded retries and stable delivery identifiers, with a dedicated Mail
security template and deterministic delivery fixtures. An email scanner's GET
must not invalidate the user's login. These token and prefetch choices draw on
[OWASP's URL-token guidance](https://cheatsheetseries.owasp.org/cheatsheets/Forgot_Password_Cheat_Sheet.html#url-tokens)
and [Supabase's documented prefetch behavior](https://supabase.com/docs/guides/auth/auth-email-templates#email-prefetching).

Required acceptance includes both relational backends, concurrent redemption,
account/namespace/browser mismatch, account-policy and password-reset races,
outbox failure/retry, session limits, server restart, a real HTTP/browser journey
and extracted-package consumers. Production credentials and live inbox delivery
remain outside the owner's authorized testing scope. The existing reset journey
keeps its separate behavior and must retain its regression evidence.

### v13 application API-token implementation contract

The third owner-selected increment is a separate optional Auth lifecycle for
opaque application API tokens, with SQLite shared-local and PostgreSQL shared
state. It must compose the authoritative recovery account epoch and private
database connection safeguards without enabling email-login, JWT or OAuth by
default. Provider credentials and browser-session tokens are separate purposes.

Issuance requires a current password-authentication proof from the same account
registry plus the host's tenant/MFA/permission approval. An immutable server
namespace and literal scope allowlist bound every token. Requested scopes are
nonempty, bounded and exact (no wildcards); the application intersects its
current account permissions before issuance and checks current tenant/resource
authorization on every domain request. A client-supplied namespace or subject
never establishes authority. API tokens cannot mint other tokens through this
management API.

Return a random 256-bit secret once, with a separate opaque management ID and
an unmistakable versioned prefix; persist only a purpose/namespace-bound HMAC.
Store bounded labels, literal scopes, expiry and revision, without IP, user-agent
or usage history. Enforce a per-namespace row quota, at most 20 active tokens per
account, and a configured maximum lifetime no greater than 30 days. Verification
must read authoritative state, validate the account epoch, exact required scope
subset and trusted time, and fail on missing/unavailable/revoked state. Never
cache a positive verification as a replacement for these checks.

Owner-only inventory, idempotent revocation and atomic compare-and-swap rotation
are required. Rotation keeps the management ID and scopes, advances the revision,
replaces the secret and may renew only within the configured lifetime. A stale
rotation cannot overwrite a newer credential or revive a revoked token. Deleting
a token is authoritative revocation: caller-selected IDs cannot recreate it.
Account epoch changes invalidate all older tokens. Concurrent checks have a
documented database linearization point; already authorized external work cannot
be recalled or made atomic with a later revocation.

Reuse verified remote TLS, bounded private pools/SQL deadlines, durable storage
checks, namespace configuration binding and persisted clock observations. An
uncertain issuance/rotation returns no credential, and restart, expiry during
lock waits, rollback, foreign-account management, scope escalation, token-purpose
confusion and concurrent rotation/revocation need executable evidence. Document
backup anti-rollback and host-owned authorization boundaries. Full workspace,
native protocol/process, authenticated HTTP and extracted-package admission are
required before a supported feature claim; no external provider accounts are
needed or authorized.

HTTP composition adds an explicit Core `MachineEndpoint::verified_bearer`
constructor using the existing exact-route `MachineRequestVerifier` contract.
Auth supplies a verifier that requires one Authorization bearer header, reads
current token state and inserts a redacted principal. It never accepts cookies,
origin-bearing browser requests or URL tokens as machine authentication. The
existing static bearer constructor retains its behavior; only an authenticated
exact method/path receives the machine CSRF exception, with WAF/headers retained.


### v13 shared PostgreSQL mail-suppression implementation contract

The fourth owner-selected increment extends Mail's existing suppression traits
with an optional PostgreSQL store and facade feature. It must preserve verified
event replay binding, conflict rejection, monotonic reason precedence, immutable
recipient/event quotas and final pre-dispatch checks through `SuppressionGuard`.
It is not a new transport and must not change default Mail/SQLite features.

Each instance selects an immutable server-owned namespace, quotas and a strong
secret HMAC key. Persist purpose/namespace-bound keyed recipient/event identifiers
and event fingerprints, not raw recipient addresses, provider event IDs, message
bodies or delivery history. Keep only the authoritative reason/provider and
first/last observation times needed by the existing record contract. Configuration
and key drift fail closed. A namespace chosen in a request is never authority;
the host authenticates tenant membership and verified provider events before
selecting the corresponding store/driver. Memory remains the explicit offline
test implementation; production database failures cannot silently use it.

Provide explicit deployment initialization and ordinary startup without DDL or
missing-state repair. Runtime operates without schema mutation privileges, on
one authoritative writable PostgreSQL database with verified remote TLS,
permanent tables, durable commit settings, bounded pools/waits and whole-operation
deadlines. Serialize event application and retention through the namespace
control row; since 13.1 a lookup reads in a read-only transaction without that
lock or a write, and sees every suppression committed before it starts. Atomically record replay evidence and recipient state;
cancellation, conflicting events or quota failures must not leave partial state.
Recheck persisted server time and storage durability before reporting outcomes.
The persisted time is a monotonic high-water mark: a host clock at most 300
seconds behind it is cross-host skew and adopts the recorded time; a larger
regression fails closed.

Retention may prune replay identifiers after the host-selected provider replay
window, but never remove recipient suppression as a side effect. Lookup/storage
faults block delivery. Check immediately before dispatch, while documenting
that a suppression committed after that check cannot recall in-flight external
mail. This does not promise exactly-once provider delivery, inbox acceptance,
backup anti-rollback, automatic failover, legal compliance or automatic opt-in
after a complaint. Required evidence includes independent pools/processes,
concurrent replay/conflicts/quotas, rollback/cancellation, restricted roles,
service restart, real guard/worker composition and extracted-package consumers.

### v13 durable recurring-publication implementation contract

The fifth owner-selected increment belongs to the existing Messaging crate as
optional `schedules-postgres`, with an explicit facade feature. It coordinates
bounded UTC cron occurrences across instances through one authoritative PostgreSQL
database and relays them to the existing static `MessageBroker` contract. Core's
process-local `Scheduler` retains its API; it evaluates POSIX five-field
expressions in UTC (weekday 0/7=Sun, either restricted day field matches), or
in a named IANA zone through the opt-in `scheduler-tz` `task_in_tz` (section
4.3). Since 13.0.0-alpha.6 new recurring definitions use the same UTC syntax
(below). A broker publication is
not proof of handler completion or an exactly-once external effect.

Require a server-owned namespace, immutable limits and explicit encrypted storage
keys. Schedule names are bounded application configuration, not tenant authority.
The host authenticates authoring/inspection/cancellation and selects the correct
namespace and broker. Creation is idempotent for the same immutable definition;
conflicting reuse fails. An edit requires cancellation and a new schedule name,
with immutable generation identities protecting retained occurrence keys.

Evaluate a new definition's five fields with Core's POSIX evaluator in UTC
(weekday 0-7 with 0 and 7 Sunday, names accepted, a day matching either
restricted day field, each field valid on its own), with a one-minute minimum
resolution, bounded
definitions/payloads, explicit first-after time and explicit missed-run policy.
Each stored definition records its syntax. A definition created before
13.0.0-alpha.6 has no such record and keeps the legacy `cron`-crate projection
(weekday 1=Sun through 7=Sat, calendar-day and weekday restrictions
intersect, a field starting or ending with `,`, `-` or `/` joined with its
neighbour); the legacy syntax is deprecated and its reading is planned for
removal in 14.0. `RecurringDefinition::syntax()` and
`RecurringMetadata::syntax()` return the `#[non_exhaustive]`
`CronSyntax::Posix` or `CronSyntax::Legacy`, and
`RecurringDefinition::posix_equivalent()` returns the POSIX expression with
exactly the same occurrences, or `None` when none exists (both day fields
restricted, joined tokens, over 128 bytes). `RecurringDefinition::new`
rejects legacy-only expressions with a distinct `InvalidInput` message;
stored legacy rows keep running, and `create` accepts a legacy definition
deserialized from earlier JSON. Creating a definition equal to a stored
legacy one except for its syntax replays the stored metadata (`Legacy`, with a
logged warning); any other definition under a legacy name fails with
`RecurringError::LegacyDefinition`. A 13.0 prerelease before alpha.6 cannot
read definitions that record their syntax.
Bounded catch-up emits the oldest due occurrences within the caller's tick budget;
coalescing emits one oldest outstanding occurrence and advances after the observed
current time. Advancing the schedule and persisting frozen occurrence content
must be atomic. Storage quota exhaustion cannot silently discard due occurrences.

Persist definitions and occurrence content using authenticated encryption bound
to namespace, schedule generation and occurrence identity. Do not silently adopt
plaintext storage. Lease ownership, attempts, retry deadlines and terminal state
are authoritative SQL data. Leases are unpredictable and exactly fenced; stale
workers cannot acknowledge/retry/revive a cancelled or superseded occurrence.
Broker requests use deterministic purpose-separated occurrence idempotency keys,
and retries preserve exact content. Recheck a live lease immediately before
publication and acknowledge only after successful broker acceptance. If acceptance
precedes an uncertain ACK, retain evidence of acceptance and reconcile/retry the
same key. A cancellation after the final check cannot recall an in-flight broker
request; consumers must deduplicate/authorize at their side-effect boundary.

Expose bounded inventory/terminal inspection, explicit failed-occurrence retry,
permanent cancellation and retention of terminal rows only. Automatic attempts
and the delivery window are bounded. Deadlines, clock rollback beyond a
five-second cross-instance skew tolerance (a trailing instance adopts the
monotonic recorded namespace time), namespace/key drift and
non-durable/unavailable state fail closed. Reuse verified TLS, bounded
pools/SQL deadlines, explicit initialization and runtime without DDL privileges.
Document UTC-only behavior, unchanged per-process cron, broker deduplication
retention, backup/failover obligations and host-owned authorization. Required
acceptance includes independent instances/processes, real PostgreSQL rollback,
restart and restricted roles, cancellation/lease races, durable broker consumption,
publication-before-ACK replay and extracted-package/facade consumers.

### v13 durable outgoing-webhook implementation contract

The sixth owner-selected increment extends Messaging behind opt-in `webhooks`
and facade `messaging-webhooks`. Compose the existing encrypted SQLite broker
as a private durable outbox rather than adding a second queue. The first profile
supports independent processes sharing one local database file; remote/multi-host
webhook state remains separate. Do not change default dependencies. App-domain
SQL transactions and this outbox are distinct; applications needing atomic
domain publication must bridge from their existing transactional outbox.

One server-approved immutable destination, signing identity, delivery window
and bounded policy belong to each server-owned namespace. Persist an encrypted
control publication with a fixed idempotency key: configuration/secret drift
must conflict, not redirect queued data. Never expose this private broker or
purge/subscribe to its control topic. Freeze bounded JSON bytes and event kind;
retries keep the stable message ID and exact body. The host authorizes publishing,
inspection, cancellation and manual retry before selecting the namespace.

Production accepts only explicitly configured HTTPS destinations, with verified
TLS, no proxies/redirects, bounded timeouts and fresh public-address resolution
pinned to the actual connection. Deny private, loopback, link-local, multicast,
reserved, documentation and transition address ranges, including mixed DNS
answers. An explicit literal-loopback development mode and deterministic offline
mode may support owned fixtures; production configuration rejects both. Empty or
mock signing credentials select offline delivery, never a network fallback.

Sign exact body bytes, stable ID, kind, key ID and attempt timestamp with a
purpose-separated HMAC-SHA256 contract. Provide strict constant-time receiver
verification with bounded time skew; receivers must also store processed IDs
and authorize the event. Do not claim signatures prevent replay by themselves.
Keep signing/storage keys separate and redact credentials, URL, payload and
response bodies from Debug/errors/terminal inspection.

Use bounded attempts/backoff and an immutable delivery window. Revalidate the
actual SQL lease immediately before external dispatch, after DNS work. A late
worker cannot acknowledge/retry/revive another worker's claim or cancelled work.
Acceptance before an uncertain ACK remains an at-least-once condition; preserve
the accepted HTTP status/ID and retry the same identity. Retry transient failures,
terminally reject redirects and permanent failures, and expose bounded minimized
terminal inspection, explicit retry within the original window, cancellation
and terminal retention. Retention must not delete active work or control state.
The host owns disciplined trusted time, persistent disk/backup policy, receiver
deduplication, endpoint approval and worker supervision. Native acceptance must
include actual HTTP/TLS protocol fixtures, SSRF/redirect/signature/replay negatives,
independent instances/process restart, SQL cancellation/outage/lease contention,
retry/dead-letter/retention and extracted-package/facade consumers. Real provider
accounts are not required or implied.

### v13 SQLite messaging lock-time correction

Before composing outgoing webhooks, real lock-contention tests demonstrated
that SQLite broker operations sampled time before `BEGIN IMMEDIATE`: an ACK
could be accepted after its lease expired while waiting, and a new claim could
already be expired on acquisition. Publication, claim, ACK, retry and dead-letter
operations must sample trusted time after acquiring their write transaction.
Retry availability and new lease duration start from that admitted instant.
Expired workers fail with `LeaseExpired`; their work remains recoverable. The
process-local `InMemoryBroker` (also the Redis mock backend) likewise samples
time after acquiring its state lock. This
correction preserves public API/schema and does not add persistent clock
anti-rollback or change at-least-once delivery semantics.

### 13.1 messaging group retirement and byte ceilings

Until 13.1 a consumer group could not be removed. A message is terminal, and
`purge_terminal` removes it, only when every group registered on its topic has
acknowledged or dead-lettered it, while the retained-message limit counts the
whole namespace: one group that no consumer reads any more kept its topic from
being purged and, after `max_retained_messages` publications, made `publish`
fail with `CapacityExceeded` for every topic. `MessageAdmin::retire_group`
(`RetireGroupRequest` → `RetireGroupReceipt`) removes one group of one topic
with its pending, in-flight and dead-letter state, in one `BEGIN IMMEDIATE`
transaction (SQLite), under the state lock (in memory) or in one script (Redis
Streams, under the same dirty-marker quarantine as every mutation). Its
outstanding acknowledgement tokens answer `LeaseNotFound`, its dead letters
can no longer be listed, its subscription slot is released, and each message
it had not finished stops waiting for it. The receipt reports whether a group
was removed and how many messages it had not finished (pending or in flight);
retiring an unregistered group changes nothing. A topic with no group is still
never purged, so the messages of a topic whose last group was retired stay
retained until a group is registered again; a `StartPosition::Latest` group
makes them terminal. The trait method has a default body returning the new
`MessagingError::Unsupported`, so implementations written against 13.0 still
compile.

`BrokerConfig::with_retained_byte_limit` and `with_receive_byte_limit` are
opt-in; without them the limits count messages only, as in 13.0. The retained
ceiling (at least the payload limit) refuses a publication that would take the
namespace's retained bytes above it with `CapacityExceeded { resource:
"retained message bytes" }`: the in-memory broker counts payload bytes, and
`SqliteBroker` sums its stored payload column (`length(payload)` over the
namespace's retained rows, queried only when the ceiling is set), which with
encryption also holds the sealed headers, nonce and tag. The receive ceiling stops a batch before the message
whose payload would take it above the ceiling, always returning at least one
message; messages left out stay pending. Neither ceiling is persisted with the
SQLite namespace limits: each process enforces its own values.
`RedisBrokerConfig::try_new` refuses both, because the live Redis adapter keeps
its fixed 64 MiB retained and 4 MiB per-response ceilings over encoded
envelopes; its `mock_*` broker applies no byte budget, as in 13.0. With
encrypted SQLite storage a stored record holds, besides the payload, its
serialized headers (at most 16,545 bytes, because JSON escapes `"` and `\` in
values), a 4-byte header length, the 8-byte format marker, the primary key ID
with its length byte (at most 65 bytes), the 12-byte nonce and the 16-byte tag:
16,586 bytes plus the key ID's length, at most 16,650 bytes beyond the payload.
`SqliteBroker::connect_encrypted` and `connect_encrypted_with_clock` refuse a
retained ceiling below the payload limit plus that overhead for the primary key
(`Invalid { field: "retained byte limit" }`), so the ceiling always holds one
record of the payload limit.

### v13 shared-local SQLite bootstrap connections

The Labs, Media and Supervision stores and the Privacy consent and age-replay
SQLite stores bound every wait for a pooled connection at 5 seconds, while
statements and commits wait for the disk. Establishing a connection (opening
the file and its WAL, and in `initialize` the WAL conversion with its full
syncs) runs inside that bound. Loaded hosted Windows runners stall a process's
file I/O for 5 to 12 seconds at times, so `initialize` failed there with
`Storage` or `Busy` and left a new file that a second `initialize` refuses.
Since 13.0.0-alpha.3, the steps of `initialize` and `open` (for the age-replay
store, `open`, which also creates a missing file) are tried again when their
connection times out, three attempts in total (about 15 seconds): no other task
can use the new pool yet, so the timeout means a slow establishment, not
contention. Another connection or process that keeps the file locked also
delays a step, and SQLite's busy handler waits 5 seconds for that lock, as long
as the pool: on hosted Windows runners the pool's wait ended first, on Linux
SQLite's, milliseconds later, could, and its busy result was not tried again.
Since 13.0.0-alpha.6 a step is tried again when either wait runs out (the
pool's `PoolTimedOut`, or `SQLITE_BUSY` with any extended code), so a lock held
past the wait behaves the same on every platform, and a step whose wait runs
out at all three attempts fails with a typed error that only these calls
return: `LabError::StorageTimeout`, `MediaError::StorageTimeout`,
`SupervisionError::StorageTimeout` (also from `upgrade_event_schema`, whose
transaction starts the same way), `ConsentError::StoreTimeout` and
`AgeError::StoreTimeout`. Nothing was changed, so the caller may try again
later. Since 13.1 a Labs or Media `initialize` that fails before its schema
commits removes the file it created, so it can be called again; a file that
already existed is never removed. Every other operation keeps the single 5-second bound and its `Busy` or
`Storage` result. Tests on every platform hold the file under SQLite's
exclusive lock while `open` connects, with the waits shortened to fractions of
a second and one of them much shorter than the other, so that which one runs
out is decided rather than raced: each store tries again after a busy result
and after a pool timeout, opens once the lock is released, and returns its
timeout error when the lock outlives the three attempts. Labs keeps the SQLite
result code, I/O error kind or pool condition behind the last `Storage` or
`StorageTimeout` error of a thread for its test fixtures, never a message, SQL
text or path.

`rullst-messaging`'s SQLite constructors (`SqliteBroker::connect` and its
variants) and `WebhookOutbox::open` wait up to 30 seconds for a pooled
connection (SQLx's default) and for SQLite's lock. Until 13.0.0-alpha.5 the
constructors had no outer bound and no retry, while `WebhookOutbox::open`, which
runs inside the outbox's 10-second storage deadline, failed with `Timeout` when
a stall on a hosted Windows runner outlasted it (13.0.0-alpha.4 and earlier).
Since 13.0.0-alpha.5 `open` tries again when that deadline expires, and since
13.0.0-alpha.6 the constructors do the same through the same helper: each
attempt opens its own pool, which no other task uses yet, within a 10-second
deadline, three attempts in total (about 30 seconds). Every opening step is
idempotent, so an expired attempt either rolled back or left committed state
that the next attempt verifies. The deadline is shorter than SQLite's waits, so
it is what ends an attempt on every platform. When all three attempts expire,
the constructors fail with `MessagingError::StorageTimeout { operation:
"connect" }` and `open` with `WebhookError::Timeout`. Every other broker
operation keeps SQLite's 30-second waits, and every other outbox call the single
10-second deadline and its `Timeout` result. Tests on every platform hold the
file under SQLite's exclusive lock with the deadline shortened to fractions of a
second: opening succeeds once the lock is released after the first retry, and
fails with the timeout error when the lock outlives every attempt.

### v12 audit correction invariants

**12.1 account mail:** `rullst-mail::ActionLink` validates an exact
application-configured origin (HTTPS, or explicit loopback HTTP); action URLs
and `Message` contents are redacted from Debug. The compatible `Message`
pipeline preserves only bounded opaque `token` query values inside safe body
URLs, including HTML-escaped query separators. This context-aware exception
does not apply to subjects, arbitrary non-URL text, URL credentials, other
secret parameters, fragments, provider errors or telemetry. Applications own
the destination authorization; a generic body URL is not an identity proof.
`AccountMail` builds versioned deterministic English, Portuguese and Spanish
account notices. A link's remaining lifetime is stated as 1–1440 minutes (24
hours) for `PasswordReset` and 1–30 minutes for the verification and
email-change links, in minutes or, when whole, hours ("1 hour", "24 hours");
anything else is a validation error. Reset issuance expires after 20 minutes; delivery uses an
absolute UTC expiry so a stable idempotency key retains identical content.
Templates generate neither action tokens nor marketing consent and add no
tracking. Provider tracking configuration remains a separate obligation.
`LogDriver` records only delivery metadata.

Opt-in Auth `recovery-postgres`/`recovery-sqlite` owns an authoritative account
registry, purpose-separated keyed token digests, revocable opaque sessions and
an AES-GCM transactional outbox. Account creation enqueues welcome; password
replacement, reset consumption, sibling invalidation, session revocation and a
password-change notice commit atomically. The facade `account-mail-*` features
compose this store with Mail without another publishable crate. Existing
password tables and encrypted-only cookies require explicit migration; no
implicit application rewrite or cross-database transaction is promised.
Bounded claims, retry, idempotency propagation and Resend/Svix feedback
verification are additive foundations; the 12.1 ACS Managed Identity transport
was removed in 13.0. Redis recovery,
other identity-action transactions, marketing consent and audited administrative
resend are not implemented by this contract. See [account mail](account-mail-v12-1.md)
for exact limits, deployment obligations and external acceptance boundaries.

**12.1 additional Mail transports:** native SendPulse static Bearer authentication
preserves the mandatory pipeline and deterministic offline credentials. Real
sends require an explicit verified sender, due message, bounded JSON and
validated success body. SendPulse requires account-level tracking configuration
and rejects inline CID/unsubscribe-header messages outside its reviewed REST
contract. The local `MailTrap` harness is not the hosted Mailtrap service.
Provider account acceptance and durable operation reconciliation remain
external; no exactly-once promise is inferred from a delivery ID. HTTP failures
omit provider bodies while retaining status and bounded retry metadata. The
Mailjet and Mailtrap transports added in 12.1 were removed in 13.0.

**13.1 Mail reliability:** `LocalAttachmentInspector` scans an attachment of
64 KiB or more on a thread of its own, not on Tokio's blocking pool, where a
caller in `Handle::block_on` could wait for the thread it holds. At most one scan
per CPU runs at a time, and the others wait in arrival order; a scan that cannot finish is
`Unavailable`, so the guard refuses the message. `TrackingVerifier` drops expired tokens in expiry order instead of
walking every remembered token on each call; it still refuses a new token while
`max_entries` live ones are remembered. A queued mail job carries an optional
`delivery_id`, generated when it is enqueued, in the unchanged schema version 1:
13.0 workers ignore it and 13.1 workers deliver 13.0 jobs without one. The
worker passes it to `send_with_delivery_id` or, for a tenant,
`MailDriver::send_for_tenant_with_delivery_id`, whose default keeps the tenant
and drops the ID; every built-in wrapper and the tenant resolver forward both.
Only Resend uses it (`Idempotency-Key`, 24 hours), so delivery stays
at-least-once elsewhere. While Resend still handles an earlier request with the
ID (409), the driver repeats after 1 and 3 seconds, then returns the transient,
never failed-over `MailError::DeliveryInProgress`. `PaidInvoiceDelivery::deduplicated` opts in to sending
its `delivery_key` as that ID. Suppression keys keep the exact local part;
`CaseInsensitiveSuppressionStore` opts in to ignoring its ASCII case over any
store by recording and looking up the lowercase address beside the exact one,
so existing keys, including PostgreSQL's HMACs, stay valid and hosts without
the wrapper keep finding their own.

**v13 Mail provider scope:** `rullst-mail` keeps Resend, AWS SES (native SigV4
behind `aws-ses`, or the offline fixture and explicit bearer proxy), SendPulse
and SMTP, the `log`, `memory` and offline `mock_*` drivers, and the shared
pipeline, failover, tenant resolver, attachment inspection, suppression,
observation, feedback and queue support. The SendGrid, Postmark, Mailjet,
Mailtrap and Azure Communication Services transports, their `MAIL_DRIVER`
values and the settings only they read were removed; the code remains in Git
history and the 12.x line. A `MAIL_DRIVER` or `[mail] driver` naming a removed
transport must fail facade resolution with `MailError::ConfigError` naming the
driver and the migration row, and must never fall back to `log`, `memory` or
an offline mock. Queued `rullst_mail_send` jobs carry no provider name, so a
13 worker delivers 12.x jobs through its configured driver or fails them
visibly. Suppression rows and observations keep free-form provider labels and
stay readable. `Message::reply_to` (13.0.0-alpha.5) is validated by the
pipeline like `from` (no CR/LF, one mailbox, display name allowed) and sent by
every built-in transport: Resend `reply_to`, SendPulse `reply_to` object, SES
`ReplyToAddresses` (7-bit form, native and proxy) and the SMTP `Reply-To`
header; it is omitted from the serialized message when empty, so queued jobs
without it decode unchanged. Applications implement other providers with `MailDriver`
([Writing your own mail transport](mail-custom-transport.md)); the
[migration guide](migration-v13.md) lists the removed names, and
`cargo rullst upgrade` reports them as `V13-MAIL-REMOVED`. The opt-in
`conformance` feature (13.0.0-alpha.5) checks such a transport against the
built-in drivers' contract with `conformance::check_mail_driver`
([Provider conformance kits](provider-conformance.md)).

**13.1 SMTP connection reuse:** `SmtpDriver` opens and closes one connection
per message unless `with_connection_reuse(SmtpReuse)` or
`MAIL_SMTP_REUSE_CONNECTIONS=true` turns reuse on. Reuse is bounded by
`MAIL_SMTP_MAX_CONNECTIONS` (1 to 100, default 3, busy and idle together),
`MAIL_SMTP_IDLE_SECONDS` (1 to 600, default 30) and
`MAIL_SMTP_MESSAGES_PER_CONNECTION` (1 to 10,000, default 100); an invalid
value is `MailError::ConfigError` naming the setting. A reused connection that
ends before message content was sent is replaced once. After content was being
sent, the driver must report an error and must not send the message again. A
failed or cancelled send never returns its connection, changed connection
settings never use an earlier connection, and a connection is used only on the
Tokio runtime that opened it.

**12.1 one-time Stripe foundation:** a separate fixed-price `mode=payment`
contract checks active provider catalog amount/currency before creation and
binds session, owner, customer, attempt, price and mode. Receipt reads validate
the expanded PaymentIntent/charge, with partial refunds and disputes preventing
`Paid`. Signed event hints must be reconciled through application-owned durable
inbox/entitlement transactions. Existing generated billing remains recurring;
new sandbox evidence and merchant refund/dispute operations are still required.

**12.1 authenticated machine endpoints:** an immutable `MachineEndpointPolicy`
on `Server` exempts only registered write-method/path pairs from browser CSRF after
proving a strong bearer secret or an explicit host-supplied signed-webhook/mTLS
verifier. Since 13.0.0-alpha.5 `MachineEndpoint::address_token` registers the
`AddressTokenWithSourceConfirmation` category for a provider that cannot sign
its notifications: the verifier checks a high-entropy per-resource token in the
request address, which authenticates only knowledge of that address (no body
signature, freshness or replay protection), so the handler must confirm the
notified state with the source before acting.
Since 13.1.0-rc.2 `pii_masking_middleware` adds a `security::PiiMasking`
extension to the request; `PiiMasking::review(stored, submitted)` returns
`MaskedInput::Store`, `KeepStored` (the value is the stored one as the masked
page showed it) or `Refuse` (an edited value that still holds masked text), so
an application's own edit form does not store the asterisks. Masked text in
the submission is accepted only if `stored` holds it at least as often and the
masked page showed it exactly as often as `stored` holds it.
Since 13.1.0 `mask_pii`, and with it the middleware, `PiiMasking::review` and
the prompt masking of `rullst-ai`, ends a card-like digit run at an identifier
and leaves its digits unchanged: a UUID; a hexadecimal token of at least 32
characters with at least four letters and at least three alternating stretches
of letters and digits; 16 hexadecimal digits, at least one a letter, between
two dots before a static-asset extension; and a hexadecimal token of at least
16 characters with four such stretches and no 13 digits in a row. A token
counts only when no other ASCII letter or digit touches it (a percent-escape or
`\n`, `\r`, `\t` before it does not count). The numbers of an SVG `points`
attribute, and of path data that starts with a move to a point of two numbers
in a `d` attribute or as a whole string or element, are left unchanged when
none of those in the run has more than three digits; the decimals of the first
one, behind a digit and a point, may have any length. A quote or `>` around the
data may be escaped more than once (`&amp;quot;`), so masking an escaped page
equals escaping the masked text.
Every other run of 13 or more digits is masked up to its last four, also beyond
19 digits (a card number and a number beside it). No check digit decides,
because long phone, bank and national numbers are masked with it; so short
hexadecimal keys with 13 digits in a row are masked as before. No setting
exempts a path: an application applies `pii_masking_middleware` to chosen
routes instead of `enable_pii_masking`.
Since 13.1.0-rc.2 a handler argument, `security::MachineCaller`
(`FromRequestParts`), requires that proof: it reads the private
authentication marker the policy attaches after verification, checks that it
names the request's method and path (`OriginalUri`, the path the request
arrived with, so a `nest` prefix inside the application's router does not
matter) and otherwise rejects with `MachineCallerRejection`: `401`,
`WWW-Authenticate: Bearer`, `Cache-Control: no-store`, the fixed body
`Machine request rejected`, access-log layer `machine-caller`. It compares no
credential and sees none. A route outside the policy, or an application
without one, therefore fails closed in every environment. The baseline must
wrap the outermost router, as `Server` does: applied to an inner router that
is then `nest`ed, the policy matches and marks the inner path (`/c`) while
the extractor compares the outer one (`/v1/c`), so every request is refused.
The proof names the path the request arrived with; a handler reached by an
in-application re-dispatch that rewrites the URI still accepts it, and
`MachineCaller::route` reports the registered pattern of the original path.
The machine layer's own `401` carries the same `WWW-Authenticate: Bearer`
challenge (since 13.1.0-rc.2). The API starter's
`create_message` and the `make:controller --api` write handlers take it.
Cookie/Origin/Sec-Fetch-Site inputs are rejected on these routes; body
size is bounded and WAF/secure headers remain composed. The development
hot-reload server (`Server::new_hot`) authenticates the same routes in front of
each reloaded router. A path segment after the first may be a `{name}` placeholder
(v13). It matches the segments the router binds to it, so every request that
reaches the route's handler is authenticated: any text up to the next `/`,
compared as sent (`.`, `..` and percent-encoded text included), and an empty
segment when another one follows (`/api//posts/7` for
`/api/{tenant}/posts/{id}`) but not as the last one. In 13.0.0 a placeholder
did not match `.`, `..` or an empty segment, while the router still dispatched
such a request to the handler, checked only for the browser CSRF token. Two
routes with the same method that one request path could match are refused. Wildcards and weak secrets fail at construction; a static bearer token needs 32–200 printable
ASCII bytes with at least 8 distinct values. Applications own ingress limits, replay storage,
certificate trust and authorization; an unverified proxy header is not mTLS.

The current [release audit](v12-release-audit.md) reopens earlier readiness
claims. A historical score, checked roadmap item or green mainline run is not
evidence that the current revision satisfies these contracts.

- Core's production COEP remains `require-corp` by default. Application
  configuration accepts only `require-corp`, `credentialless`, or
  `unsafe-none`; choosing a less isolated policy and the matching CSP/media
  allowlist is an explicit application threat-model decision. The `html!`
  parser accepts and strips source-only `<!-- ... -->` comments; comments do
  not create a raw-HTML trust boundary or client-visible output.
- Generated safe ORM projections validate column identifiers. Empty membership
  predicates match nothing. Mandatory tenant, global and soft-delete scopes
  remain grouped outside application `OR` expressions; nested queries preserve
  validation errors. Bulk mutation must not bypass model authorization.
- Queries inside a managed transaction use its executor. Callbacks that already
  borrow a mutation executor must fail explicitly on unsupported reentrant ORM
  access rather than deadlock or silently use an unrelated connection.
- Local durable stores use SQLx-owned transactions so dropping a cancelled
  operation schedules rollback. A cancellation racing an already dispatched
  commit can still have an uncertain outcome and requires reconciliation.
- Authentication validates expiry independently of clock-skew allowances;
  provider-specific identity claims, nonce and refresh semantics cannot be
  replaced by successful offline fixtures.
- Payment adapters must not fabricate live checkout prices, portal URLs or
  mutation success. Unsupported provider operations fail explicitly. Signed
  webhook bytes still require provider-specific schema and lifecycle validation.
- Development restart owns builds, application snapshots and migrations. It is
  not a stable Rust DLL ABI or production rolling-deployment mechanism. Windows
  descendant cleanup remains best effort without a Job Object implementation.

These describe required behavior, not a declaration that every final release
gate has passed. The audit records the current evidence and remaining work.

### Application-key maintenance invariant (12.1.1 and v13)

Application-key validation rejects public scaffold/documentation placeholders
after trimming and case normalization. Legacy `Rullst.toml` discovery accepts
only exact `app_key` or `key` field names, not fields sharing a prefix. It keeps
the historical value before the next `=` so valid existing sessions remain
readable; it does not rewrite configuration or silently rotate secrets.
Prefer `APP_KEY` for new values containing `=`. Since 13.0.0-alpha.5 the
development fallback never writes a secret into the source tree: it reads an
existing `.rullst_dev_key` in the current directory, otherwise uses or creates
a per-project key in the per-user state directory (`rullst/dev-keys/` under
`$XDG_STATE_HOME`, `~/.local/state` or `%LOCALAPPDATA%`), and a test harness
(an executable in a Cargo `deps` directory) keeps a new key in memory only.
Moving an existing TOML value
must preserve its effective bytes or explicitly rotate the secret and invalidate
sessions. Session operations and optional JWT signing-key construction reject
the documented placeholders before accepting session/token processing.
The maintenance correction is carried from v12 PR #259 and was published in
12.1.1; v13 release admission is separate from its presence in development
source.

The corresponding facade fuzz harnesses exercise real configuration parsing,
authenticated session decryption/tamper rejection, tenant membership resolution
and tenant-scoped realtime publication, with deterministic positive/negative
controls. The realtime target does not exercise TCP/WebSocket frame decoding.
Historical runs of the replaced no-op/weak-fixture harnesses are not evidence
for these contracts. v13 campaign admission remains outstanding; the port does
not import the v12-specific source-equivalence policy.

### Studio browser composition invariant (12.1.0)

Studio browser composition in the published 12.1.0 maintenance release preserves
both root and `/studio`-nested same-origin asset routes. A raw browser without
a supplied cache renders an explicit unavailable state and exposes no cache
mutation endpoints. The full local builder installs the configured cache once
and retains its verified-loopback/same-origin protection. Assets and navigation
fixes do not constitute a shared-production authentication mode; existing
application-level workaround routes must be removed before upgrading.

### Mobile presentation invariant (12.1.0, carried forward to v13)

The published 12.1.0 mobile maintenance contract keeps Nexus navigation
dismissible by close control, backdrop, Escape and links, with keyboard focus
containment/return and visible no-JavaScript navigation. The Portfolio
scaffold had to reflow at phone widths and wrap long content instead of hiding
overflow; its example (`examples/portfolio`) was removed in 13.0.0-alpha.5.
These are presentation fixes, not changes to server authorization; pre-existing
generated source and showcase HTML-rewriting workarounds need explicit migration.

### Pre-release scaffold source invariant

An unpublished pre-release `cargo-rullst` may reuse only local framework crates
whose package names and versions exactly match that CLI. The invocation directory
is preferred; otherwise the exact still-present checkout from which the CLI was
compiled is used. Stable or version-mismatched packages fall back to crates.io.
This permits evaluation outside the repository without silently mixing release
trains, but generated absolute path dependencies remain non-portable until the
matching immutable release is published.

### Distributed operation tracing candidate (v13, source admitted)

The fifth approved September increment extends Core/facade's optional
`telemetry` capability, using the maintained OpenTelemetry SDK and OTLP/HTTP
protobuf transport. The existing process-local `SpanCollector` and authenticated
Studio ingestion remain separate interfaces. A new explicit configuration must
select service and bounded operation labels, a trusted collector, bounded queue,
batch and export deadlines, and an owned flush/shutdown lifecycle. It must not
infer user identity or authorization from trace identifiers.

Context propagation accepts canonical nonzero W3C version-00 `traceparent` only
after an explicit upstream trust decision. Untrusted ingress starts a new trace;
arbitrary baggage and vendor tracestate are not propagated by this minimized
profile. An actual independent producer/consumer journey must preserve parent
relationships through the existing Messaging carrier and reach a disposable
standard collector. Export only bounded approved operation/service names,
trace/span relationships, timing, kind and status; omit application attributes,
events, error descriptions, SQL, tokens, bodies and ambient resource metadata.
This profile does not sanitize other tracing/logging layers.

Export must run outside request execution with a compatible SDK processor/client,
bounded response handling and no redirects or ambient proxies. Production uses
verified HTTPS; literal-loopback HTTP is an explicit test/local-collector choice.
Remote failure never falls back to a fake success. Malformed propagation, queue
pressure, unavailable/slow collectors, TLS denial, exact package consumption and
flush/shutdown require executable evidence. Sampling, retention, collector access,
durability, availability and deployment operations remain host responsibilities;
trace delivery is best effort, not an audit ledger or application transaction.
`DistributedTelemetry::layer` returns an opaque
`impl tracing_subscriber::Layer<S> + Send + Sync + 'static` (since
13.0.0-alpha.6), so the OpenTelemetry crates behind it are private
dependencies that a 13.x release may update.
The implementation and actual collector/TLS/process evidence are documented in
[the tracing guide](distributed-tracing.md). Hosted source/package admission
passed in PR #236. Legacy initialization uses compatible threaded export and the corrected
OTLP/HTTP endpoint; it retains its separate general logging/metadata policy.

### Realtime Server-Sent Events (v13.0.0-alpha.5)

Server push uses Server-Sent Events over the in-process realtime channels.
`rullst::realtime::RealtimeSse` (also `rullst::RealtimeSse`) turns a
`BroadcastManager` channel, or a `TenantRealtime` subscription, into one
`text/event-stream` response per request: each `RealtimeMessage` becomes an
event named after its `event` with its `payload` as data, which the htmx SSE
extension swaps into the page (`hx-ext="sse"`, `sse-connect`, `sse-swap`).
HTML scaffolds write the htmx 2 extension (`htmx-ext-sse` 2.2.4) to
`static/htmx-ext-sse-2.2.4.js`, beside htmx 2.0.11, so pages need no CDN and
no relaxed CSP. It is the unmodified upstream file with recorded registry
integrity and SHA-256: its reconnect backoff doubles up to 64 s and resets
when a connection opens, so the patch Rullst carried on the htmx 1.9.12
extension (whose backoff used the bitwise XOR `2 ^ retryCount` and never
grew) is no longer needed.

`RealtimeSseConfig` bounds every connection, clamping each setting: keep-alive
comments (default 15 s, 1 s–5 min), the reconnect delay every stream sends
first as its `retry:` field (1 s, 100 ms–5 min), a maximum lifetime after
which the stream ends and the browser reconnects through the route's
authentication again (30 min, 1 s–24 h; see below for a client that does not
read), connections shared by every clone
(1,024, 1–65,536) and the event payload (64 KiB). A request beyond the limit,
or after `shutdown()`, opens no channel: it receives a `200` stream with a
comment naming the reason and a `retry:` of a random 5–10 s (once to twice
the reconnect delay when that is longer), which ends at once. Browsers honour
that `retry:`, while `EventSource` ignores `Retry-After` and the htmx
extension retries an error status on its own schedule (the first time within
half a second), so an error status would give no backpressure. The
channel's fixed broadcast queue is the only per-connection buffer: a connection
that falls behind it ends instead of buffering without limit, and messages
with an event name outside 1–128 bytes of `[A-Za-z0-9._:/-]` or a larger
payload are skipped. Since 13.1.0-rc.2 the streams `channel` and
`channel_revalidated` open share each message's encoding: once such a stream
has opened on the channel, `Channel::broadcast` also queues one shared
encoding of each message (made when it sends, or, when the channel had no such
stream at that moment, by the first stream that subscribed meanwhile), and
every stream of the channel writes the same bytes, so a subscriber no longer copies and re-encodes
the payload. As in 13.0, a stream or receiver subscribed before `broadcast`
sends the message receives it, and `broadcast` counts the receivers that the
sends reached. Streams of `subscribe`/`subscribe_revalidated` still
encode each message themselves, because their `broadcast::Receiver<RealtimeMessage>`
hands each one its own copy; to share the encoding, pass the channel name
(`TenantRealtime::namespaced_channel` gives a tenant's) to `channel` or
`channel_revalidated` instead. The bytes on the wire are unchanged.
`shutdown()` ends every stream and refuses new ones, so
open streams do not hold the server's graceful drain. A stream ends itself
when the server asks it for its next event, which the server does not do
while the connection's send buffer is full. Since 13.1.0 `Server` therefore
closes, over HTTP/1.1, a connection that is waiting to write when its
stream's maximum lifetime ends (`server/limits/stream_end.rs`), so a client
that stopped reading no longer keeps its stream, its place in the connection
count and its socket for as long as it stays connected. Such a client, and
one that reads slower than the stream sends, sees the connection close
without the stream's last bytes and final chunk. `shutdown()`, revalidation and
a queue that ran over do not reach a stream while its client is not reading:
it ends at its lifetime, or earlier with `[server]
response_write_timeout_seconds` or, in a shutdown, with
`shutdown_drain_timeout_seconds`. Under another server (`axum::serve`), over
HTTP/2 and in the development hot-reload server the lifetime ends only a
stream whose client reads. Responses carry
`Cache-Control: no-cache` and `X-Accel-Buffering: no`. Delivery is
process-local and best effort; authentication, authorization of the channel
and cross-instance fan-out remain application responsibilities.

13.0.0-alpha.5 removed the Live components (`LiveComponent`, `Live::mount`,
`live_ws_handler`, `#[live_component]`/`#[live_event]`, `make:live` and the
`live::recovery` candidate), the Wasm islands (`#[island]`, `make:island`,
`build:client`) with the typed browser RPC that existed so islands could call
the server (its attribute, the `rpc` module, the versioned client envelope and
the `wasm32` caller). Rullst's 13.0 interactivity model is
htmx for server interaction, Server-Sent Events for server push and native
HTML (`<dialog>`, `popover`, `<details>`) for client-only behaviour; a
component that needs data, such as an Alpine.js one, fetches JSON from an
ordinary route registered with `routes!`. The default CSP has no
`'wasm-unsafe-eval'`, so WebAssembly is not part of the default browser
surface. See
[the migration guide](migration-v13.md#upgrading-an-alpha4-application-to-alpha5).

### Remote messaging candidate (v13, source admitted)

The first remote adapter is an opt-in Redis Streams profile in the existing
`rullst-messaging` crate. Redis stores the canonical envelope log; Rullst owns
bounded group, retry, dead-letter and single-use lease indexes. These are Rullst
consumer groups, not interoperability with arbitrary native `XREADGROUP` clients.
Every lease mutation must check authoritative server time and the exact current
capability atomically. Publication replay must retain the original receipt until
explicit terminal purge. Empty/mock credentials select an explicit process-local
fixture; a failed live connection must never downgrade to that fixture.

The initial profile targets a dedicated standalone Redis 7.4+ database with
verified TLS outside an explicit literal-loopback test mode. Exact configuration
and an application-supplied deployment generation bind persisted namespaces;
provisioning is explicit and normal connection must not recreate lost state.
The TLS adapter preserves an installed Rustls process provider and otherwise
installs aws-lc-rs, the framework's Rustls provider, before Redis creates its
client, avoiding implicit-provider panics when dependency features enable
multiple providers. Applications requiring a
different provider install it before broker startup; trust and hostname checks
remain mandatory.
Lua mutations are isolated but do not roll back on runtime errors: a persistent
in-progress marker must quarantine partial changes rather than silently continue.
An operation reads and checks first and sets the marker at its first write
(since 13.1), so a command that Redis refuses before anything was written leaves
the namespace usable; damage that a check finds quarantines it in every case.
Bounded batches, retained bytes, subscriptions, operation deadlines and admission
limits are required. AOF/no-eviction, clock discipline, credentials/ACLs, backups,
restore reconciliation, topic authorization and destination idempotency remain
deployment responsibilities. Cluster, replication/failover, native-group mixing,
automatic repair and exactly-once effects are excluded from this profile.

Admission requires the shared broker contract plus an actual disposable Redis
restart, conflicting publication, concurrent consumer, expired/late ACK, retry,
DLQ, outbox replay, configuration-loss and partial-write failure evidence.
The implementation candidate and its capability/operational limits are described
in [the Redis messaging guide](redis-messaging.md). Hosted source/package
admission passed in PR #236.

### OAuth authorization request invariant

The built-in Connect authorization-code providers explicitly request
`response_type=code`. With ordinary authorization endpoints, the plain URL,
state, PKCE, and combined trait variants each contain exactly one response
type and retain the configured client, redirect, scopes and encoded state/PKCE.
Apple retains `response_mode=form_post`; offline mock redirects remain local
fixtures rather than real authorization requests. The managed `AuthSession`
extractor reads only the callback query string, so it does not complete Apple's
cross-site POST callback; an Apple host keeps its state, PKCE verifier and
nonce behind a `SameSite=None; Secure` challenge cookie and validates the
posted form itself. The v13 `AuthSessionForm` extractor consumes the
same managed challenge from a `POST` `application/x-www-form-urlencoded` body of
at most 16 KiB, rejecting another method, content type or oversized body before
touching the challenge; the `SameSite=None; Secure` cookie requirement remains. Application configuration,
nonce/callback validation and provider-account interoperability remain separate.
The generic `build_oauth_params` helper and exported redirect macro remain
response-type-neutral for downstream custom providers. Callers own optional
endpoint query data and must not supply conflicting reserved parameters.

### Client-supplied token invariant

`Provider::get_user_from_token` is a profile lookup for a token the server
obtained for its own client. It is not an authentication primitive for a token
supplied by a native or mobile client: except for Apple, the adapters ask the
provider's userinfo/profile endpoint about the bearer token, which does not
prove that the token was issued to the configured `client_id`. Sign-in must use
the application's own authorization-code exchange or an ID token verified for
this client's issuer, audience, expiry, signature and nonce. Apple's adapter
validates an ID token's audience there, but checks no nonce. In v13,
`GoogleProvider::verify_id_token` and
`OidcProvider::verify_id_token` are that audience-bound entry point: they
require a non-empty expected nonce, reuse the code-exchange ID-token validation
(JWKS signature, exact issuer, `aud`/`azp` equal to the client ID, except that
Google's `verify_id_token` also accepts an `azp` from its explicit bounded
native-presenter list while `aud` stays exact, `exp`/`iat`,
nonce) and never call userinfo. Since 13.1.0-rc.2 every ID-token check of
Connect also requires `iss` to be one string and refuses an `nbf`, when
present, more than 60 seconds ahead of the clock, the leeway of `exp` and
`iat`. An `nbf` of `null` is refused, as an `azp` of `null` is.

An error built from a provider's response carries the OAuth `error` code (128
bytes) and the provider's `error_description` or `message` (512 bytes). Since
13.1.0-rc.2 any other body is described by its field names, or its kind and
size, never by its values, because it can hold a token. The error for an
ID-token header that cannot be read does not quote the header.

### Shared-local facade composition invariant

The umbrella features `auth-sqlite`, `capital-quota-sql`, `oauth-sqlite`,
`mail-sqlite`, `messaging-sqlite`, and `queue-sqlite` may deliberately share one
file-backed SQLite database for a bounded single-host deployment. Each subsystem
owns a fixed, distinct table namespace. The host prepares and checks every
store sequentially and keeps `ApplicationLifecycle` unready until all required
components have succeeded. Restart must reuse the same validated database URL,
quotas, namespaces, and encryption keys; all handles must close before a host
copies, restores, or replaces the file.

The executable facade contract proves persistence and idempotent replay across
restart, encrypted token/message plaintext absence from the database/WAL/SHM,
queue recovery, aggregate readiness, and fail-closed token corruption without
breaking an unrelated mail read. It does not create a cross-subsystem
transaction, consistent online backup, key manager, distributed database, or
multi-host coordination. Whole-file snapshot consistency, filesystem trust,
permissions, key/backup operations, contention policy, and recovery drills are
host responsibilities. Separate databases remain preferable where failure
isolation or write throughput matters.

### Native relational enum invariant

`rullst-orm` has one bounded native-enum contract. `#[derive(Enum)]` generates
a closed label set shared by `Display`, parsing, Serde, `RullstValue` and SQLx
codecs. A database enum has 1–64 unique labels; its type identifier and labels
use the documented bounded ASCII allowlists. `Blueprint::native_enum` emits:

- a named PostgreSQL enum with exact existing-label drift detection only under
  `strict-postgres`;
- an inline `ENUM` for MySQL/MariaDB; and
- a `TEXT CHECK` constraint for SQLite.

The PostgreSQL type is created as a quoted, case-preserving identifier, and the
generated SQLx codec names it quoted as well, so a mixed-case `type_name`
resolves to exactly that type. A manual `sqlx::Type` implementation for a
mixed-case `DatabaseEnum::TYPE_NAME` must quote the name the same way.

PostgreSQL enum creation, its label drift check and
`Schema::drop_native_enum` run through the task-scoped transaction when one is
active, exactly like the table DDL: they roll back with it, and dropping the
type after its tables in one transaction cannot block on that transaction's
own locks from a second pooled connection.
Generated builder comparisons (`=`, `!=`, `<`, `>`, `IN`, `BETWEEN`, with
their `or_`/`not_` and `where_<column>` forms) on a persisted field whose type
implements `DatabaseEnum` bind the value as `CAST(? AS "<type_name>")` on
PostgreSQL, where a text parameter has no operator against a named enum; the
other backends keep `?`. The live PostgreSQL matrix filters such columns.
PostgreSQL through SQLx Any must fail before DDL because that driver cannot
decode custom PostgreSQL types. Adding, removing or reordering variants,
deployment order, dependent-object removal and rollback remain explicit,
reviewed migration work. The schema helper does not auto-migrate an existing
type or infer application compatibility.

`Blueprint::timestamps()` adds nullable `created_at`/`updated_at` columns
that default to the database's current time. With a strict driver feature they
are `timestamp_tz()` columns (below), read as `rullst_orm::Timestamp`. The SQLx
`Any` pool cannot read date/time values, so there they stay `TEXT` columns for
`String` fields: SQLite and PostgreSQL receive `DEFAULT CURRENT_TIMESTAMP`, and
MySQL/MariaDB, which accept a default on `TEXT`, `BLOB`, `JSON` or `GEOMETRY`
columns only as an expression, receive `DEFAULT (CURRENT_TIMESTAMP)`; the
builder parenthesizes every other non-`NULL` default on those column types
(MySQL 8.0.13+, MariaDB 10.2.1+). The strict-pool columns are a v13 change;
alpha.1 created `TEXT` on every pool.

### Schema constraints, indexes and date/time columns

The `Blueprint` declares constraints and indexes next to the columns, and every
table, column, constraint and index name passes the identifier grammar
(`validate_table_name`); constraint and index names are at most 63 bytes so
PostgreSQL never truncates them.

- `Column::unique()` emits a column-level `UNIQUE`. `unique(&[cols])` emits
  `CONSTRAINT <table>_<cols>_unique UNIQUE (...)` inside `CREATE TABLE`.
- `index(&[cols])` and `unique_index(&[cols])` (`<table>_<cols>_index` /
  `_unique`) run as `CREATE [UNIQUE] INDEX IF NOT EXISTS` after `CREATE TABLE`
  on PostgreSQL and SQLite and are `INDEX` clauses of `CREATE TABLE` on
  MySQL/MariaDB, which has no `IF NOT EXISTS` for indexes.
- `foreign(col).references(table, col)` emits `CONSTRAINT <table>_<col>_foreign
  FOREIGN KEY ... REFERENCES` with the quoted, PostgreSQL-folded referenced
  table and optional `ON DELETE`/`ON UPDATE` `CASCADE`, `RESTRICT`, `SET NULL`
  or `NO ACTION`; `foreign_id(col, table)` also adds the `INTEGER NOT NULL`
  column and references `table(id)`. `SET NULL` on a `NOT NULL` column fails the
  build.
- `check(expr)` emits `CHECK (expr)`. The expression is trusted developer SQL:
  the build rejects an empty or longer than 512-byte expression and one with
  `;`, `--`, `/*`, `*/`, `\`, `$`, a backtick, a control character, unbalanced
  parentheses or an unterminated quote, so it cannot leave its clause; it is
  never built from request data. MySQL enforces CHECK from 8.0.16, MariaDB
  from 10.2.1.
- On MySQL/MariaDB a key (column `UNIQUE`, unique constraint, index or foreign
  key) on a column whose type is `TEXT`, `BLOB` or `JSON` fails the build:
  those servers index such columns only by a prefix, which would make a unique
  key compare only the prefix.

`Schema::create` validates every statement before running the first. Without a
table name, `Blueprint::build()` leaves the default constraint names to the
database and omits the separate PostgreSQL/SQLite index statements.

`Schema::table` alters an existing table: `ALTER TABLE ... ADD COLUMN` per
column, then `ADD CONSTRAINT ... UNIQUE`, `CREATE [UNIQUE] INDEX`, `ADD
CONSTRAINT ... FOREIGN KEY` and `ADD CHECK`, all validated first and run in
order in the task-scoped transaction when one is active (MySQL/MariaDB commit
each DDL statement). SQLite cannot add a constraint to an existing table: a
unique constraint or `unique()` column becomes the equivalent `CREATE UNIQUE
INDEX`, and a foreign key on a column added in the same call becomes that
column's `REFERENCES` clause (the column must then be nullable without a
non-`NULL` default). A SQLite foreign key on an existing column, a second
foreign key on the same new column (one `REFERENCES` clause fits), a CHECK, a
primary-key column, a `NOT NULL` column without a default and a current-time
default return `Error::UnsupportedSchemaChange { driver, change }` before any
statement runs.

`date()`, `time()`, `timestamp()` and `timestamp_tz()` are columns for
`rullst_orm::Date`, `Time`, `DateTime` and `Timestamp` fields (module
`rullst_orm::temporal`, also `rullst::orm::*` and `rullst::db::*`). Since
13.0.0-alpha.6 these Rullst-owned types replace `chrono`'s `NaiveDate`,
`NaiveTime`, `NaiveDateTime` and `DateTime<Utc>` (RUSTSEC-2026-0543 marks
`chrono` unmaintained): SQLx 0.9 has date/time codecs only for `chrono` and
`time`, and the orphan rule keeps the ORM from implementing SQLx's traits for
jiff's types. Each wraps the `jiff` 1 type of the same role
(`jiff::civil::Date`, `civil::Time`, `civil::DateTime`, `jiff::Timestamp`),
converts to and from it with `From`, dereferences to it and is `Copy`, `Ord`
and `Hash`; `Timestamp::now()` reads the system clock. `rullst_orm::jiff`
(`rullst::orm::jiff`) re-exports the crate, and `rullst_orm::chrono` no longer
exists. They write exactly the bytes the `chrono` codecs wrote and read every
form those read, so stored data needs no migration (text, defaults and range
below). They map to `DATE`, `TIME`,
`TIMESTAMP` and `TIMESTAMPTZ` on
PostgreSQL; `DATE`, `TIME(6)` and `DATETIME(6)` (a UTC instant for
`timestamp_tz`, because `TIMESTAMP` ends in 2038, with SQLx setting the session
time zone to `+00:00`) on MySQL/MariaDB; and ISO-8601 `TEXT` on SQLite in the
forms SQLx writes (`YYYY-MM-DD`, `HH:MM:SS[.f]`, `YYYY-MM-DD HH:MM:SS[.f]`,
`YYYY-MM-DDTHH:MM:SS[.f]+00:00`), so values of one column sort as text. A
`ColumnDefault::CurrentTimestamp` default is the current UTC time in the
column's form (`CURRENT_TIMESTAMP` for `TIMESTAMPTZ`, `CURRENT_TIMESTAMP AT
TIME ZONE 'UTC'` for the zone-less PostgreSQL types, `CURRENT_TIMESTAMP(6)`,
`(CURRENT_DATE)` or `(CURRENT_TIME(6))` on MySQL/MariaDB, and on SQLite
`strftime('%Y-%m-%dT%H:%M:%f+00:00', 'now')` for `timestamp_tz`). These
columns and date/time fields need a strict driver feature: on the SQLx `Any`
pool `Schema::create`/`Schema::table` reject the native helpers on PostgreSQL
and MySQL/MariaDB with `Error::Validation` before DDL, because a table holding
such a column could not be read. `RullstValue` has `Timestamp`,
`CivilDateTime`, `CivilDate` and `CivilTime` variants (they replaced the
`chrono` variants `DateTime`, `NaiveDateTime`, `Date` and `Time` in
13.0.0-alpha.6), bound through the types' own codecs on strict pools and as
that ISO-8601 text on the `Any` pool. On the MySQL/MariaDB pool a UTC instant,
in a filter, an `Orm::raw` binding or a generated write of a `Timestamp` or
`Option<Timestamp>` field, is sent as its UTC wall time in a `DATETIME`
parameter (a civil `DateTime`), because
MariaDB turns SQLx's `TIMESTAMP` parameter into `NULL` outside 1970–2038
(since 13.0.0-alpha.5).

The four types keep what applications observed of the `chrono` types:
`Display`, `Debug` and serde write chrono's text byte for byte (a `Timestamp`
displays as `2026-10-15 09:30:00.500 UTC` and serializes as
`"2026-10-15T09:30:00.500Z"`; the jiff value behind `Deref` formats in jiff's
style), `FromStr` and serde read every text chrono read first and then jiff's
forms (`FromStr::Err` is `jiff::Error`), and `Default` is chrono's (the Unix
epoch, 1970-01-01T00:00:00, 1970-01-01 and midnight). They bind and decode with
a strict driver feature as the `chrono` types did: the same
PostgreSQL and MySQL/MariaDB binary parameters (PostgreSQL microseconds since
2000 truncated toward 2000; the MySQL/MariaDB length-prefixed date and time
fields), the same SQLite text, the same `DATETIME` parameter for an instant in
generated writes, filters and `Orm::raw` on MySQL/MariaDB, and every stored form
the `chrono` decoders read (on SQLite, RFC 3339 and SQLx's other text forms,
Unix-second integers and Julian-day reals), so rows written by either type mix
in one column. Reading differs at the ends of jiff's range, without clamping:
`DateTime`, `Date` and `Time` hold years -9999 to 9999 and `Timestamp`
-9999-01-02T01:59:59Z to 9999-12-30T22:00:00.999999999Z, so a value outside
(including the sentinel `9999-12-31 23:59:59` in a `timestamptz` or `DATETIME`
read as a `Timestamp`; `WHERE col > '9999-12-30 22:00:00+00'` finds such rows)
is a decode or parse error whose message suggests NULL in an
`Option<Timestamp>` field, a value within the range, or reading the column as a
civil `DateTime`, which keeps the full range; a leap second reads as second 59
with its fraction; a few lenient forms that only `chrono` read from stored
text (a space before the offset, a `UTC` suffix) no longer decode; PostgreSQL
`infinity` is an error, where `chrono` panicked; and a MySQL/MariaDB zero or
truncated binary value is an error, where SQLx's `chrono` decoder could panic.
None of these is a value Rullst writes. `rullst::db::*` also exports the four
names, so together with `use chrono::prelude::*` the name `DateTime` is
ambiguous. The `RullstValue` variants bind as the `chrono` variants bound the
same value (as text on the `Any` pool, which decodes neither type), and Redis
query-cache keys are those of an equal `chrono` value.
`soft_deletes()` keeps a `TEXT` `deleted_at` column. The Turso adapter
(`TursoMigration`, `TursoModel`) writes its own SQL, so none of these builders
or date/time codecs apply to it; its timestamps stay text.

`Blueprint::float` is an `f64` column on every driver: `DOUBLE PRECISION` on
PostgreSQL (whose `REAL` is single precision and cannot decode as `f64`),
`DOUBLE` on MySQL/MariaDB and `REAL` (8-byte) on SQLite. `Column::col_type`
still reads `REAL` before the schema is built; an explicitly replaced
`col_type` is emitted unchanged. This affects DDL built from now on; columns
created by earlier versions keep their type until a reviewed migration alters
them (for example `ALTER TABLE t ALTER COLUMN c TYPE DOUBLE PRECISION`).

`Blueprint::boolean` is a `bool` column: `BOOLEAN` on PostgreSQL, which has
no implicit integer/boolean casts for bound parameters or decoding, and an
`INTEGER` 0/1 flag on MySQL/MariaDB and SQLite. On PostgreSQL an integer
`ColumnDefault` of `0`/`1` renders as `FALSE`/`TRUE` and any other integer
default fails the build. `Column::col_type` still reads `INTEGER` before the
schema is built. Only newly built DDL changes: an existing PostgreSQL column
stays `INTEGER` until migrated (`ALTER COLUMN c TYPE BOOLEAN USING c <> 0`),
and a model that paired `boolean()` with an integer field on PostgreSQL must
use `bool` for new tables.

The Capital row also includes one implemented, feature-gated quota boundary:
`BillingSubject` binds a shared team/workspace counter to trusted tenant state,
`Billable::quota_request` derives the limit from the subscription owner, and
`QuotaStore` atomically reserves idempotent units before resource creation. The
deterministic local store is always available; `quota-sql` uses fixed-schema
SQLx transactions on SQLite/PostgreSQL/MySQL/MariaDB, with exact replay/release
and a caller-owned transaction path for atomic domain writes. Live container
contracts exercise all four protocols. Membership establishment, plan state,
migrations, reconciliation and non-relational adapters remain application
boundaries.

### 3.1. Generated Academy activity boundary (removed in v13)

v13 replaced the complete Academy scaffold with the LMS starter, which became
the LMS example (`examples/lms`) in 13.0.0-alpha.4. The generated
`ActivityEvaluator`, activity attempts, `ScoreEvent` recording, leaderboards and
the spaced-review queue are no longer generated. Their design remains in the
git history and on the frozen v12 branch; an application that adds them owns
the same server-authoritative controls.

## ⚡ 4. Core API Specifications (`rullst-core`)

`rullst-core` provides the runtime kernel. Database and queue drivers are modular and feature-gated.

### 4.1. Server & Routing (`rullst::routing`)
* **Routing Macro:** Central declarative routing declared via the `routes!` macro wrapping Axum routing handlers:
  ```rust
  use rullst::{response::Html, routes};

  async fn home() -> Html<&'static str> {
      Html("Home")
  }

  async fn posts_index() -> Html<&'static str> {
      Html("Posts")
  }

  let router = routes![
      get("/" => home),
      get("/posts" => posts_index),
  ];
  ```
* **Axum items in the facade:** `rullst::extract`, `rullst::middleware`
  (`Next`, `from_fn`, `from_fn_with_state`, and since 13.1.0 `map_response`
  and `map_response_with_state`), `rullst::response`, `rullst::http` and,
  since 13.1.0, `rullst::body` (`Body`, `Bytes`, `to_bytes`) and
  `rullst::routing::AxumRouter` (the `axum::Router` that `Router::nest_axum`,
  `merge_axum` and `into_axum` take or return) re-export Axum's items
  unchanged, so an application needs its own `axum` dependency only for
  what Rullst does not re-export.
* **Server Lifecycle & Graceful Shutdown:**
  ```rust,no_run
  use rullst::{Server, routes};

  async fn serve() -> Result<(), rullst::server::ServerError> {
      let router = routes![get("/" => || async { "OK" })];
      Server::new(router).run(3000).await
  }
  ```
  `ApplicationLifecycle` is the opt-in orchestration contract behind a
  lifecycle-aware server. Its phase is monotonic, its immutable registry has at
  most 32 validated required-component labels, and request admission requires
  both `Ready` and every component bit. Exact `GET`/`HEAD` health probes bypass
  admission, and the `Server` rate limiter and Traffic Shield (since
  13.1.0-rc.2 only a probe whose body is empty, by end of stream rather
  than by its headers, and whose query string and headers hold at most
  4 KiB; another takes a token and can be shed, under every
  `[app] behavior`), so `/ready` can
  return a bounded `503` during startup, dependency failure or drain while
  `/health` stays process-only. The JSON reports counts,
  not labels or dependency errors. Since 13.0.0-alpha.6 it carries no
  framework version (until 13.0.0-alpha.5 the `version` field told any
  visitor the exact Rullst release); the authenticated production monitor
  reports it as `framework.version`. The v13 `health_router_with_version` and
  `health_router_with_lifecycle_and_version` add only the application's own
  version, as `app_version`. `Server::run_with_shutdown` accepts a
  caller-owned future; when it resolves, the lifecycle changes to draining
  before Axum waits for accepted requests and then becomes stopped. Dependency
  checks/timeouts, component updates, replica consensus, load-balancer timing,
  authorization and the deployment termination deadline remain host contracts.
* **Connection and request limits (13.1.0-rc.2, opt-in):** five settings,
  none set by default, each read from the `[server]` table of `Rullst.toml`
  and replaced by the `Server` builder method of the same purpose:
  `request_head_timeout_seconds` (`Server::request_head_timeout`),
  `request_body_timeout_seconds` (`Server::request_body_timeout`),
  `response_write_timeout_seconds` (`Server::response_write_timeout`),
  `max_connections` (`Server::max_connections`) and
  `shutdown_drain_timeout_seconds` (`Server::shutdown_drain_timeout`). A
  timeout of zero or over 86,400 seconds (builder: zero or over 24 hours) and
  a `max_connections` of zero or over 1,048,576 stop start-up with
  `ServerError::Configuration` naming the key or method; a `[server]` key
  that is none of these is ignored and named in a start-up `warn` event.
  `ServerConfig::validate` (error `ConfigError::InvalidServerConfiguration`,
  with the same message) and `ServerConfig::unknown_keys` run both checks on
  the file's values without a `Server`; `cargo rullst doctor` uses them, with
  `RullstConfig::validate`. Since 13.1.0 start-up and the doctor treat an
  unknown key of `[database]` and `[security]` the same way
  (`DatabaseConfig::unknown_keys`, `SecurityConfig::unknown_keys`): a warning
  that names it, never an error. Other tables, unknown tables and `[app]` are
  not checked. With none of the five settings
  set, `Server` serves with `axum::serve`, whose connections it only closes
  itself when it is still waiting to write at the end of a server-sent event
  stream (since 13.1.0, see `RealtimeSseConfig`). With any of them
  set it accepts connections with its own loop (`server/limits/connections.rs`),
  which speaks HTTP/1.1 with upgrades only: `axum::serve` also answers a
  client that opens with the HTTP/2 preface (HTTP/2 over cleartext) when the
  build enables hyper's HTTP/2 support, and the limited loop closes such a
  connection without an answer and logs one warning per start. The development hot-reload server ignores
  the five settings.
  - The **head deadline** is hyper's `header_read_timeout`: a connection
    that has not sent a complete request head within the deadline of being
    accepted, or of its previous response on a keep-alive connection, is
    closed without a response, so it is also the keep-alive idle limit.
  - The **body deadline** is a layer outside the security baseline (whose
    WAF and CSRF check read bodies) and inside the log of refused requests.
    It starts when the request reaches the layer, right after its head was
    read, and covers the whole body. When the deadline has passed while a
    reader (the WAF, CSRF, an extractor, a handler streaming the body) waits
    for the next part, that read fails, and whatever the reader answered is
    replaced by `408 Request Timeout` with `Connection: close`,
    `Cache-Control: no-store` and `X-Content-Type-Options: nosniff`; the
    access log writes `refused by body-timeout`, and the connection closes
    after the response without reading the rest of the body. A client still
    sending then may get a connection reset instead of the `408` (the
    system resets a connection closed with data arriving, and a Windows
    client discards a received response when the reset arrives; the loopback
    test accepts either on Windows). A part already received is still delivered, so a
    body read to its end in time, a request without a body, the time a
    handler spends after reading the body, response streams (server-sent
    events) and WebSocket messages are not affected. `408` was chosen over
    closing the connection silently because the reader that failed is
    inside the request's service, which can still answer, and RFC 9110
    defines `408` with `close` for exactly this case. The layer sits outside
    the baseline, so the `408` carries only the headers listed here.
    Because the deadline counts from the head, a handler that works longer
    than the deadline before it starts reading a large body gets `408`
    however fast the client sends.
  - The **write-stall limit** is checked in every write to the socket,
    response and upgraded WebSocket bytes alike: when a write finds the
    send buffer full, a timer starts; a completed write stops it; if it
    runs out first the write fails with `TimedOut`, which ends the
    connection and releases its place. It measures a stall, not a
    response's length: a download is not cut while the client takes about
    a third of the send buffer within each limit, and a slower reader of a
    large response is cut. A connection with nothing to write (a quiet
    event stream or WebSocket, a handler still working) is never timed.
    Each write in the limited loop hands the system at most 256 KiB
    (`WRITE_CHUNK`, whatever the limits set): Windows takes the whole of a
    non-blocking write of any size while the send buffer is not full, so
    one large body would be taken at once, the connection would end and
    free its place, and the system would hold the response for a client
    that never reads it, without the stall limit ever starting. Linux and
    macOS take only what fits, so there the cap costs at most a system call
    per 256 KiB. The operating system buffers
    some bytes before a write waits, so a small response completes on the
    server's side whatever the client does. A write is woken when the
    system reports room in the send buffer, which Linux does once about a
    third of it is free, so a client must take about that much (up to about
    1.4 MiB with the default 4 MiB `net.ipv4.tcp_wmem` maximum) within the
    limit. Planned with a margin of about 1.5 MiB per limit, a 30-second
    limit keeps readers of about 100 KiB/s or more. When the limit closes
    a connection, a `debug` event names the limit, without client data, so
    operators can tell how often it cuts connections.
  - **`max_connections`** is a semaphore taken before each `accept`: at the
    limit the server stops accepting, further connections wait in the
    operating system's listen queue and are accepted as open ones close.
    The place is released when the socket closes, so a keep-alive connection
    between requests, a server-sent event stream and a WebSocket connection
    after its upgrade each hold one. With HTTP/1.1 a connection carries one
    request at a time, so this also bounds the requests and request bodies
    in progress; a bound on bodies alone would leave idle and half-sent
    heads, upgraded connections and file descriptors unbounded. Without the
    two deadlines a client can hold every place by sending nothing, and
    without the write-stall limit by never reading a large response. The
    limits bound connections that make no progress; a client that keeps
    completing requests within the head deadline, reads a small response
    slowly, or keeps an event stream or WebSocket open keeps its
    place, and at the limit such connections stop every new accept, health
    probes included. Connections per client address belong to the reverse
    proxy. Each place can also hold one buffered request body (up to 1 MiB
    where the WAF or CSRF check reads it) for the length of the body
    deadline.
  - The **drain deadline** starts when the shutdown future resolves: the
    server stops accepting, asks every connection to end after its current
    response (an idle one closes at once) and waits; at the deadline it
    aborts the connections still open, which drops their handlers' futures,
    logs a `warn` event with their count and returns. Without it the wait
    has no limit, as before. WebSocket connections run on tasks of their
    own after the upgrade and were never part of the drain; they end when
    the process exits.
  Loopback tests (`rullst-core/src/server/limits_*_tests.rs`) cover a
  stalled half body (`408`, then closed, at the deadline), a body still
  arriving steadily (cut at the deadline too), the head and keep-alive
  deadlines, the connection limit with a plain and an upgraded connection,
  a client that never reads a 64 MiB response (closed at the write-stall
  limit, its place freed) next to a slow but steady reader, a quiet event
  stream and a WebSocket that keep working and a WebSocket whose client
  stops reading being closed, the drain deadline ending a slow handler, a
  drain without deadline waiting for one, and a slow but progressing upload
  succeeding with no limit and within every limit. These settings may
  become defaults in 14.0.
* **WebSocket message size:** Rullst sets no message or frame limit. A
  `WebSocketUpgrade` (`rullst::extract::WebSocketUpgrade`, Axum's) uses the
  defaults of `tungstenite` 0.29: `max_message_size` 64 MiB and
  `max_frame_size` 16 MiB. A message is buffered until complete, so one
  connection can hold up to 64 MiB, and `ws::WebSocket::recv` copies the
  message into a `String` (about twice the message while it is delivered).
  Neither the body deadline nor the `[server]` limits bound it; an
  application lowers the limits with `WebSocketUpgrade::max_message_size` and
  `max_frame_size` before `on_upgrade`. A Rullst default is not set in 13.x
  because it would change what existing applications accept (14.0 material).
  See [WebSocket message size](security-layers.md#websocket-message-size).
* **Access log and default log filter:** `Server` prints one `[HTTP] METHOD
  path -> status (ms)` line per request on stdout, never with the query
  string. Since 13.1.0 a request that matches no route has its line also
  when there is a `static/` directory and the application sets no fallback of
  its own; before, the `/static` mount answered it outside the access log
  (`server/unmatched.rs`). Files under `/static/` have no line. Since 13.0.0-alpha.6 a background thread writes the lines: a
  request queues its line (at most 8192 lines and 2 MiB) and never waits for
  stdout; when the queue is full the line is dropped and the next batch
  reports the count (`[HTTP] access log: N lines dropped because stdout did
  not keep up`), and a graceful shutdown waits up to one second for queued
  lines. `RULLST_ACCESS_LOG` (process environment, then `.env`) chooses the
  requests: `on` (the default) and `off` (the layer is not installed), with
  the switch values of `RULLST_LOG_HEALTH_PROBES` below, `errors` (status 400
  and above) or `1/N` (those and one in `N` of the others, `N` from 1 to
  1000000); any other value stops startup with `ServerError::Configuration`. Since 13.0.0-alpha.5 the path is chosen by
  `config::AccessLogPaths` (`[app] access_log_paths` in `Rullst.toml`,
  replaced by `Server::access_log_paths`): `auto` (the default) writes the
  route template that matched (axum's `MatchedPath`, such as
  `/booking/{token}`) in Staging and Production and the request path in
  Development and Test, `route` writes the template and `full` the request
  path in every environment. Under `route`, a request that matched no route
  (a `404`, or a path under a nested service) writes its path cut to 128
  bytes, ending in `…` when cut, with bytes outside visible ASCII written as
  `%XX`; the health-probe and development-poll rules below still look at the
  request path. An unknown value fails `Rullst.toml` parsing. Since 13.1.0,
  `config::BehaviorVersion` (`[app] behavior` in `Rullst.toml`) selects `"13.0"`
  (the default when omitted, keeping 13.0 startup defaults) or `"13.1"` (the
  default written by `cargo rullst new`, under which release builds refuse to
  start unless `RULLST_ENV`, `APP_ENV`, or `[app].env` is set, `Server`'s
  security baseline installs `Extension<Arc<SecurityConfig>>` without cloning
  an owned `SecurityConfig` on every request, so a handler that extracts
  `Extension<SecurityConfig>` must extract `Extension<Arc<SecurityConfig>>`
  or its route answers `500`, the WAF adds the rules introduced in 13.1.0
  (see WAF Rules by Behavior Version below), and since 13.1.0-rc.2
  `Server::shield` and then `Server::rate_limit` decide inside the security
  baseline before the WAF and CSRF (see WAF Body Screening and Rate-Limit
  Order below), and the CSRF middleware withholds its cookie from every
  response that a shared cache may store (see CSRF Cookie on Cacheable
  Responses below), and the pool that `Server` or Artisan opens has strict
  transactions (see ORM Transactions); `apply_security_baseline_shared`
  offers the same shared-`Arc` baseline for custom routers, and removes an
  owned `SecurityConfig` that a layer outside it installed, so the innermost
  baseline's configuration is the one its middlewares read;
  `cargo rullst upgrade` reports available opt-in behavior versions). Since 13.0.0-alpha.3, in
  Staging and Production a `/health` or `/ready` request with a status below
  400 is not printed (a failing probe still is); `RULLST_LOG_HEALTH_PROBES`
  (`true`/`false`, also `1`/`0`, `yes`/`no`, `on`/`off`, from the process
  environment and then `.env`) overrides that default in every environment, and
  any other value stops startup with `ServerError::Configuration`. The tracing
  subscriber that `Server::run` and `telemetry::init_telemetry` install reads
  `RUST_LOG`; when it is unset or does not parse, the filter is
  `info,sqlx=warn`, so SQLx's own connection and statement events below WARN
  are dropped while `rullst_orm` spans stay at INFO. Since 13.1.0 that
  subscriber creates the `rullst.orm.*` spans only once something records
  them: the development dashboard endpoint or the production monitor's
  recording layer is mounted, or, in the `telemetry` build, from the start; a
  `RUST_LOG` with a span directive (`target[span]=level`) keeps them all.
  Until then an event logged during an ORM call carries no ORM span, and
  event filtering is unchanged. Lines are queued as
  responses finish, so the log is in completion order, not arrival order.
  Since 13.0.0-rc.1 a request that one of `Server`'s layers answers itself
  (the CSRF check, machine-endpoint authentication, the enforcing WAF, the
  rate limiter, Traffic Shield, lifecycle admission) is written too, by a
  layer outside them, with ` refused by <layer>` (`csrf`,
  `machine-endpoint`, `waf`, `rate-limit`, `traffic-shield`, `lifecycle`,
  `body-timeout`; and `machine-caller` for a handler's `MachineCaller`
  argument, written by the inner access log)
  after the elapsed time; the layer marks its response, and a refusal inside
  the application's router is written once, by the inner access log. The
  hot-reload server of `cargo rullst dev` does the same.
* **Trusted-Proxy Client Resolution (v13):** The socket peer
  (`ConnectInfo<SocketAddr>`) is the default client identity.
  `security::TrustedProxyLayer` implements `ProductionMiddlewareStage::TrustedProxy`
  and `Server::trusted_proxies(TrustedProxyConfig)` mounts it outside the
  security baseline, lifecycle, Traffic Shield and rate limiter in both the
  static and hot-reload servers (the hot-reload server now supplies
  `ConnectInfo` too). It never rejects a request, so exact health probes keep
  their rate-limit and Traffic Shield exemption behind it. `TrustedProxyConfig::new` validates at most 64 IPv4/IPv6
  addresses or CIDR networks, rejects `/0`, host bits and duplicates, and
  normalizes IPv4-mapped IPv6; an empty policy never reads forwarding headers.
  Only a trusted socket peer's `X-Forwarded-For` (default) or RFC 7239
  `Forwarded` header is read, never both. The list is walked right to left,
  skipping trusted hops; the first untrusted address is the client, or the
  left-most when every hop is trusted. Text left of the client entry is never
  parsed, and at most 4,096 bytes and 32 entries are examined. Ports, brackets
  and IPv4-mapped forms are normalized; `unknown`, obfuscated identifiers and
  malformed entries are rejected. A missing, malformed, oversized or over-long
  header keeps the peer without failing the request and emits one `tracing`
  event without header contents. On success `ConnectInfo` becomes the client
  IP with port 0; every request with peer metadata receives a `ClientAddr`
  extension without a public constructor. `trust_forwarded_proto(true)`
  reports the trusted peer's scheme (one `X-Forwarded-Proto` value or the
  selected `Forwarded` element's `proto=`) as `ClientAddr::forwarded_proto`.
  `Rullst.toml` accepts the same policy as `[security]` `trusted_proxies`,
  `trusted_proxy_header` and `trust_forwarded_proto`, validated with the rest
  of the security configuration; an explicit builder policy replaces it. Only
  the real proxy networks may be listed, because any host inside them can
  choose the client address. Since 13.0.0-alpha.2 the static server's
  startup line (`Rullst framework serving on http://<address>`) marks an
  address that covers every interface (`0.0.0.0` or `::`, the staging and
  production default without `HOST`) and, when a trusted proxy policy is
  enabled, suggests `HOST=127.0.0.1` so a proxy on the same host cannot be
  bypassed; since 13.0.0-alpha.4 the same line says to keep `HOST=0.0.0.0`
  when the proxy reaches the application over a container network, as in the
  generated compose deployment, and since 13.0.0-alpha.5 it says that a
  container sharing the host network (`--network host`, Quadlet
  `Network=host`) behind a proxy on the host still needs `HOST=127.0.0.1`.
  Since 13.1.0-rc.2 an earlier start-up line names the resolved environment and
  the setting it came from, never the setting's raw value: `Rullst environment:
  staging (from RULLST_ENV in the process environment)`.
  The default bind address is unchanged.
* **Default Dynamic Cache Boundary:** `headers_middleware` supplies
  `Cache-Control: no-store` only when the handler has not already selected an
  explicit cache policy. Versioned public/static responses can therefore opt
  into reviewed caching without weakening the default for dynamic data. The
  standard `/static` mount does so (v13): `2xx`/`304` responses for a
  content-hashed file name get `public, max-age=31536000, immutable`, other
  static files `no-cache` with `ServeDir`'s `ETag`/`Last-Modified` validators;
  see [static assets](tutorials/10-static-assets-and-compression.md#step-3-cache-headers).
  Since 13.0.0-alpha.5 `rullst::assets::url(path)` returns
  `/static/<stem>.<hash16>.<ext>` (the first 16 hex characters of the file's
  SHA-256) for a file the mount hashed at start (at most 10,000 files of
  32 MiB, 16 levels; symbolic links, hidden paths and names needing
  percent-encoding excluded), and the plain `/static/<path>` otherwise or
  outside a server. The mount resolves a current hashed name to the real file
  (siblings, validators and traversal checks unchanged) as `immutable`, and
  answers an outdated hash with `307` to the current URL and `no-store`;
  each hashed request rechecks the file's size and modification time. Debug
  builds also refresh the links after edits
  ([frontend guide](frontend.md#content-hashed-asset-urls)). Core's
  `render_page*` links `rullst.css` and the htmx client
  (`htmx-2.0.11.min.js`, or the `htmx-1.9.12.min.js` of an application
  created before 13.0.0-alpha.5 while it is the only one `static/` holds)
  through `assets::url` since 13.0.0-alpha.5 (the favicon keeps its plain
  URL).
  Since 13.0.0-alpha.2 `rullst::cache_control` offers explicit policies for
  dynamic routes: `cache_control::public(max_age)` and `private(max_age)`
  are layers that set `public, max-age=<seconds>` or `private,
  max-age=<seconds>` on the `2xx`/`304` responses of the routes they wrap
  when the response has no `Cache-Control` yet (errors keep `no-store`), and
  `CacheControl` can also be returned from a handler as a response part. The
  CSRF middleware never sets its cookie on a response that shared caches may
  store (a `Cache-Control` with `public` or `s-maxage` and without `private`
  or `no-store`).
* **CSRF Cookie on Cacheable Responses (13.1):** A first `GET` or `HEAD`
  without a valid `rullst_csrf` cookie mints a token, and the cookie that
  carries it must never reach a shared cache, which would serve one
  visitor's token to others. Under RFC 9111 section 3 a shared cache may
  store any response with explicit freshness or a heuristically cacheable
  status unless it has `no-store` or `private`; `no-cache` and
  `must-revalidate` only require revalidation, after which a `304` without
  `Set-Cookie` lets the cache serve the stored one. Without
  `[app] behavior = "13.1"` the cookie is withheld only from a response whose
  `Cache-Control` has `public` or `s-maxage` and neither `private` nor
  `no-store`. With `behavior = "13.1"` it is withheld from every response
  that has a `Cache-Control` naming neither `no-store` nor a `private` that
  covers `Set-Cookie` (unqualified, or `private="…"` listing `Set-Cookie`
  as one token or in one quoted list; a qualified `private` naming other
  fields, or a malformed argument, does not cover it). A response without
  `Cache-Control` keeps the cookie, because the secure headers outside CSRF
  label it `no-store`. Since 13.1.0, under either behavior, a
  `304 Not Modified` never gets the cookie: it has no body to carry a form,
  and a cache revalidating a stored response copies the `304`'s header
  fields into it. A withheld cookie is logged at `debug` level with the path
  and status. The middleware decides from the response as it leaves the
  handler: `Server` runs it outside every application layer, while a
  standalone `csrf_middleware` sees only the `Cache-Control` set inside it,
  so a cache layer applied outside it labels the response after the decision
  and the cookie is set under either behavior. The handler still receives
  `CsrfToken`; withholding was chosen over adding `private` to such a
  response because it leaves the application's cache policy as written. The
  rule covers the cookie, not the body: a page that renders a form or the
  token keeps `no-store` or sets `private` under either behavior and for
  every visitor, because a shared cache that stores it hands the masked
  token in its body, which unmasks to that visitor's cookie value, to
  everyone. `Server` passes the project's `[app] behavior`;
  `csrf_middleware` and `apply_security_baseline` outside `Server` read a
  `BehaviorVersion` request extension, else the process-global
  configuration.
* **Strict Transport Security (v13):** `headers_middleware` adds
  `Strict-Transport-Security` when the response has none, built from
  `[security]` `hsts_max_age_seconds` (default 31,536,000),
  `hsts_include_subdomains` (default `true`) and `hsts_preload` (default
  `false`): `max-age=31536000; includeSubDomains` by default. `preload` is an
  opt-in consent to the browsers' preload list; `SecurityConfig::validate`
  (and therefore `Server` startup) rejects it without `includeSubDomains` or
  with a max-age below 31,536,000. 13.0.0-alpha.1 always sent
  `max-age=63072000; includeSubDomains; preload`.
  `rullst_security::SecureHeadersConfig::default()` uses the same default
  value.
* **WAF Body Exemptions and Development Report (v13):**
  `[security]` `waf_body_exempt_paths` lists routes (invalid entries fail
  startup) whose request bodies `waf_middleware` neither reads nor inspects,
  a deliberate per-route risk acceptance; their path, query, cookies,
  `Referer` and `User-Agent` stay inspected. A route is an absolute path of
  literal segments and, since 13.1.0, `{name}` parameters
  (`/posts/{id}/edit`), with at least one literal segment; wildcards,
  queries, fragments and dot segments are invalid. A request path is the
  route when it has the same number of segments, each literal segment is
  equal byte for byte and each parameter stands for one segment that is
  neither empty nor `.` or `..`; the path is compared as it was sent,
  without percent-decoding, as the router compares it. Since 13.1.0
  `waf_body_exempt_fields` maps a route to field names
  (`{ "/profile" = ["bio"], "/posts/{id}/edit" = ["body"] }`; a name is 1 to
  64 ASCII letters, digits, `_` or `-`). The body of such a route is read and
  inspected, and only the value of a listed field that the body holds
  exactly once under exactly that name skips the body signatures: a pair of
  an `application/x-www-form-urlencoded` body made only of the bytes a form
  serializer writes (ASCII letters and digits, `-_.!~*'()`, `+`, `%`, `&`,
  `=`), the string of a top-level key of a body that is one JSON object, and
  a `multipart/form-data` text field that `uploads::Multipart` reads. A name
  sent twice (in a form, in any percent-encoding), a name in another case, a
  JSON value that is not a string, a nested key, a body that does not parse
  and a `text/*` or XML body exempt nothing, and the whole body is
  inspected. Field names, every other field, the size, encoding and UTF-8
  checks, the request line, the headers and CSRF are unchanged. Startup fails
  for a route without fields, an invalid or repeated field name, and two
  entries of the two settings that one request path can match, except two
  routes of `waf_body_exempt_fields` of which one is literal where the other
  has a parameter (`/posts/new`, `/posts/{id}`): of the listed routes, the
  request then has the fields of the literal one alone, as the router picks
  it. A route with parameters or fields holds no empty segment (`//`). In
  development `apply_security_baseline`
  mounts a report-only WAF instead of none: it applies the same rules,
  passes every request (replaying bodies over the 1 MiB limit in full) and
  logs a `warn` event (target `rullst::security::waf`) with only the rule
  name and path for each request staging and production would refuse. The
  WAF never reads a `multipart/form-data` body; it marks such a request on a
  non-exempt path so that `uploads::Multipart` inspects each text field it
  reads (see Multipart Form Uploads).
* **WAF Rules by Behavior Version (13.1):** Without `[app] behavior = "13.1"`
  the WAF applies the rules of 13.0.0: one percent-decoding pass, the text
  checked with each closed `/* … */` comment in place and replaced by a
  space, and the 13.0.0 signatures (`onload=` and `onerror=` as substrings),
  two of which have since 13.1.0 one context that passes (below).
  `behavior = "13.1"` adds, without removing a check:
  `<svg` followed by a space, `/`, `>` or the end of the text;
  `onload`/`onerror`/`onfocus`/`onmouseover` at a word start followed by
  optional spaces and `=`; numeric HTML character references of printable
  ASCII decoded as a browser reads them (leading zeros, optional `;`); a
  second percent-decoding pass, also of the path; the content of MySQL
  executable comments (`/*!50000 … */`, and MariaDB's `/*M! … */` since
  13.1.0-rc.2) checked in place of the comment;
  and, since 13.1.0-rc.2, `sleep`, `benchmark` and `load_file` with any
  whitespace or comments (MySQL's, line comments and the nested ones of
  PostgreSQL) between name and parenthesis, or named in backticks or double
  quotes, and not when the name continues a word after a letter, unless the
  argument is recognised as prose: it consists of words, numbers with or
  without a unit, currency and sentence punctuation, and holds something no
  server parses, such as two values side by side in "sleep (7 to 9 hours)",
  or is a range that rises ("sleep (6-8)"); for `benchmark` also two small
  numbers. Words alone pass unless a SQL condition or `select` precedes the
  name, and so do a number with something glued to it ("sleep (8h)") and an
  amount ("sleep ($5)"), which MySQL and MariaDB can read as column names;
  as the whole argument of `sleep` or `load_file`, a unit of the letters a to
  f and x alone ("sleep (3d)") is refused whatever stands before the name. A
  `+` is prose where no server parses the call: "sleep (C++ and Rust)", and
  words in `benchmark` without a comma ("benchmark (CPU + GPU)"). Everything
  else is refused, "sleep (7/10)" and "sleep (5)" included, except that every
  rule reads a `+` as a space and decodes percent escapes, also outside a form, where an expression that
  holds one is therefore judged less exactly;
  `pg_sleep`, `pg_sleep_for` and `pg_sleep_until` before a parenthesis with
  any separators and any argument, also in double quotes (in backticks by
  the rule for `sleep`), and an identifier with Unicode escapes (`u&"…"`)
  before a parenthesis; a line comment or a nested comment between the words
  of `union select`, `waitfor delay`, `into outfile`, `into dumpfile` and of
  a statement chained behind `;`, with an executable comment read both as
  executed and as skipped; `union` directly behind a number; `truncate`
  chained behind `;` with table names and options up to the end of the
  statement, without the word `table`; the chained forms of `insert`,
  `replace`, `update`, `delete`, `select`, `with`, `drop`, `create` and
  `alter` in which the grammar of MySQL, MariaDB, PostgreSQL or SQLite lets
  optional words stand between the verb and what follows, or does not need
  the word that the 13.0 signature expects, and the chained `merge`, `do`
  block, `copy` with a program and `values row`, each read until what follows
  is SQL where a sentence may start the same way; what is read on from a place
  in the text is paid from one budget of steps in proportion to its length
  (one for all readings of a JSON body and its strings), and a text that
  spends it is refused under the rule of its place; references to whitespace
  (`&#9;`, `&tab;`, `&newline;`) decoded like the printable ones, and the
  signatures of 13.1.0-rc.1 also judged with them as they stand; a vertical
  tab read as a space by
  every signature; and `javascript:` with its colon as `&colon;` or with
  tabs, line feeds or carriage returns between its characters, raw or as
  character references
  (decimal or hexadecimal with any leading zeros and an optional `;`,
  `&tab;`, `&newline;`), judged with them taken out in the context that
  applies to `javascript:`. The default JSON path still reads a duplicated
  key as `serde_json::Value` does (the last value), which is what Rullst's
  extractors read: `Json<T>` with a derived struct refuses duplicate
  fields, and a map or `Value` keeps the last one.
  These refuse ordinary content (inline SVG, `window.onload = init`), which
  is why they are opt-in. `Server` passes the project's setting; outside it
  `waf_middleware` and `apply_security_baseline` read a `BehaviorVersion`
  request extension, else `RullstConfig::global()`; `uploads::Multipart`
  inspects text fields with the rules of the request. Three changes apply
  under every setting. Since 13.1.0 `javascript:` passes inside a sentence,
  that is after a letter and one or more spaces when whitespace or the end
  of the text follows the colon ("In JavaScript: use let"), and is refused
  in every other position (at the start of a value, after a quote, `=`,
  `(`, `<`, `>`, another delimiter, a digit, a tab or a line break, and
  whenever a character other than whitespace follows the colon); `sleep(`
  passes when its argument starts with a Rust `Duration` constructor
  (`Duration::from_<unit>(`, alone or behind `time::`, `std::time::`,
  `core::time::` or `tokio::time::`, without whitespace) and is refused with
  any other argument. The shell-command and `../` signatures are unchanged;
  `waf_body_exempt_fields` is the way to accept such text in one field. A
  JSON body that `serde_json::Value` cannot parse (a
  typed handler may still read it) is inspected as raw text, as before, and
  since 13.1.0 also string by string with JSON escapes decoded, so an
  escaped signature beside an out-of-range number, a lone surrogate or deep
  nesting is refused. A request that the machine-endpoint policy matches as
  `MachineEndpoint::signed_webhook` is authenticated in the WAF step before
  the body rules: a verified one is passed on with its body uninspected (the
  signature authenticates the bytes; path, query, cookies, `Referer` and
  `User-Agent` stay inspected), a refused one gets the machine endpoint's
  `401`. Bodies of `csrf_signed_webhook_paths` routes and of address-token,
  bearer and mutual-TLS endpoints stay inspected.
* **WAF Body Screening and Rate-Limit Order (13.1):** A textual body over
  64 KiB is screened on Tokio's blocking pool, at most one per available CPU
  (at least two) at a time; the others wait for a slot in arrival order.
  Since 13.1.0-rc.2, under every `[app] behavior`, so is the request head
  when the parts the WAF screens there (the path and query, the first
  `User-Agent` and `Referer` values and every `Cookie` value) add up to more
  than 64 KiB: they are screened in a slot (the URI and header values are
  shared, reference-counted clones; only the `User-Agent` blocklist is
  copied), with the same
  verdicts, the same wait and the same `503 body-screening-busy` refusal
  (its message still names request bodies); a smaller head is screened on
  the worker thread, as before. Without a Tokio runtime both are screened
  in place.
  Since 13.1.0-rc.2, under every `[app] behavior`, a body that has waited
  five seconds when a slot reaches it is refused with `503`,
  `Retry-After: 5`, `Cache-Control: no-store` and the WAF rule
  `body-screening-busy` (the access log writes `refused by waf`; the
  development report logs the rule and passes the request), and the slot
  goes to the next request in line. The deadline is checked when a slot
  arrives, not by a timer, so it needs no Tokio timer: a request is refused
  at the latest when the first screening running at its deadline ends,
  each screening being bounded by its 1 MiB body. A request dropped while
  it waits gives up its place and takes no slot, and a slot taken is
  released when its screening ends, even if the request was dropped
  meanwhile. The wait starts after the body has been read (at most 1 MiB,
  with no time limit). A burst of more than about five seconds of
  screening work turns the large bodies behind it into `503`, where rc.1
  delayed them. `[security] waf_max_body_bytes_in_flight` (13.1.0-rc.2, unset
  by default, 1 MiB to 1 TiB) bounds the bytes of the bodies the WAF holds
  at once while reading, waiting for a slot or screening them, counted
  frame by frame as they arrive; a body whose next bytes would exceed it
  gets the same `503` and the rest is not kept (the development report
  logs it and passes the body on uninspected). The count is process-wide
  and excludes multipart, exempt-path and signed-webhook bodies; a body's
  bytes are given back when its screening ends, it is refused or the
  request is dropped. `[server] request_body_timeout_seconds` is off by
  default; without it a body that stops arriving keeps its bytes until its
  connection closes (`cargo rullst doctor` warns), and under
  `behavior = "13.0"` the rate limit runs after the WAF. Under `behavior = "13.1"` `Server::rate_limit` (static and
  hot-reload servers) runs inside the security baseline after the secure
  headers and CORS and before the WAF and CSRF, with the same key
  extractor, health-probe and development-poll exemptions: a request over
  its budget gets the limiter's `429` (with `Retry-After` since 13.1.0)
  without its head or body being
  screened or read, and every request it does not exempt takes a token,
  including those the WAF, CSRF or lifecycle admission then refuse. The key
  extractor therefore runs before the WAF step and CSRF: it no longer sees the request a `MachineRequestVerifier::verify` returned
  (an extension the verifier attached, such as a verified machine
  identity) nor `CsrfToken`, and an extractor that keyed on them falls back
  to its own default; key on what the client sends (the socket peer after
  `TrustedProxyLayer`, or a header) instead, or limit verified identities
  in the handler. With a CORS policy, tower-http answers every `OPTIONS`
  request as a preflight before the limiter, in either order. A `429` sent
  before the body was read closes the connection, so a client still
  sending its body may see a reset. Since 13.1.0-rc.2, under
  `behavior = "13.1"`, `Server::shield` admits in the same place, before
  the limiter, with the same health-probe and development-poll exemptions:
  a request it sheds gets Traffic Shield's `503` (or its 25 ms pause under
  moderate pressure comes first) before its head is screened, its body is
  read or it takes a limiter token, and an admitted request stays counted
  as active until the WAF, CSRF, lifecycle admission, the routes and its
  response future are done with it (it is released when that future ends
  or is dropped: a response, a panic, a client that goes away or a body
  deadline). The request bodies of shed requests are therefore no longer
  read or screened, and a shed response carries no CSRF cookie (CSRF never
  ran). An admitted request counts as active while its client is still
  sending its body, since it is admitted before the body is read: use the
  shield with `Server::request_body_timeout`, and limit connections per
  client address at the reverse proxy, so slow bodies cannot hold the
  active count; lifecycle admission now runs after the shield, so a
  draining server that is also overloaded answers with the shield's `503`
  instead of lifecycle's. Under `"13.0"` lifecycle admission, then Traffic
  Shield, then the limiter run after the baseline, as in 13.0.0. Rate
  limiters on the application's router or routes run after the WAF and
  CSRF under either setting.
* **Double-Submit Form Contract:** `csrf_middleware` installs a
  request-scoped `CsrfToken` for the token of the CSRF cookie on eligible
  `GET` and `HEAD` requests (HEAD mirrors GET's headers, including a new
  cookie, so a `get` route extracting the token also answers HEAD) and after a
  valid state-changing request. Server-rendered forms
  must echo that value in `_token`; HTMX/JavaScript may instead send it through
  `X-CSRF-Token`. Since 13.0.0-alpha.6 (BREACH defence) `CsrfToken::as_str()`
  is masked per request: `mask || (token XOR mask)` in URL-safe base64 without
  padding, with a fresh mask of the token's length from the operating
  system's random source (`rand::rngs::SysRng`; the request answers `500`
  `CSRF token unavailable` if that source fails), so no two responses embed
  the same value; `rullst_core::security::mask_csrf_token` masks a value read
  from the cookie. Verification accepts exactly two forms for the request's
  cookie: a masked value that unmasks to it (decoded only at the exact
  masked length) and the cookie value itself, for clients that read the
  cookie; the token bytes are compared with `subtle::ConstantTimeEq`, and
  only the public lengths decide earlier. The cookie value is unchanged
  (32 alphanumeric characters when minted, 1 to 128 of `A-Z a-z 0-9 - _`
  accepted); a masked value is 86 characters for a minted token, at most 342.
  Masking protects only the CSRF token: other secrets an application
  reflects next to request input in a compressed page remain its concern
  (security layers, "Compressed pages and BREACH"). A `multipart/form-data` form (such as a file upload) must
  place its `_token` field before any file input: the middleware reads at most
  the first 64 KiB of that body to find the field (a value of at most 342
  bytes), compares it in constant time and then passes the whole body on
  unchanged. Since 13.0.0-alpha.2 a
  multipart body without a readable `_token` field is refused with a `403`
  that names this rule (`Missing CSRF token: a multipart/form-data form must
  send its _token field before any file field …`) instead of the generic
  `Invalid or missing CSRF token`; a readable but wrong token keeps the
  generic text. A `GET` or `HEAD` for a
  static file never mints a token or sets the cookie; since 13.0.0-alpha.2 it
  still receives the `CsrfToken` of a valid existing cookie. Since
  13.0.0-alpha.6 a static file is a path below one of the `[security]`
  `csrf_static_prefixes` (default `/static/` and `/.well-known/`, each entry
  an absolute path ending with `/`) or equal to one of the
  `csrf_static_paths` (default `/favicon.ico`, `/robots.txt`, `/sitemap.xml`,
  `/manifest.webmanifest` and `/sw.js`); a list in `Rullst.toml` replaces its
  default, `SecurityConfig::with_csrf_static_prefix` and
  `with_csrf_static_path` add entries, `SecurityConfig::validate` rejects
  `/`, wildcards, route parameters, dot segments and duplicates, and
  `SecurityConfig::is_csrf_static_path` reports the decision. Every other
  page, a dynamic `/report.json` included, gets the token on its first
  visit; until 13.0.0-alpha.5 a `.txt`, `.xml`, `.ico`, `.json`, `.css`,
  `.js`, `.png`, `.jpg`, `.jpeg`, `.svg`, `.webp` or `.wasm` suffix also
  counted as static. These settings never change the verification of
  state-changing requests. Nested application and `Server` baseline composition is
  request-idempotent: exactly one CSRF layer owns token validation/cookie
  emission, so an explicitly protected router remains valid when the production
  server wraps it. The cookie intentionally remains script-readable and must
  not be confused with an authentication or session cookie.
* **Secure Framework Cookies over HTTPS (v13):** the `rullst_csrf`
  cookie carries `Secure` in staging and production and, since
  13.0.0-alpha.2, in any environment when the request arrived over HTTPS: an
  `https` request URI (HTTP/2 over TLS or an absolute-form target) or a
  `ClientAddr::forwarded_proto` of `https`, which only `TrustedProxyLayer`
  sets for a trusted peer with `trust_forwarded_proto`; a forwarding header
  from any other peer is ignored. `apply_security_baseline` (and so `Server`)
  mounts a layer outside CSRF in every environment that appends `; Secure` to
  each `Set-Cookie` of a `rullst_*` cookie (such as the `rullst_session`
  cookie of `rullst-auth`) without it on a response to such a request. Other
  cookies are untouched and `Secure` is never removed.
* **Multipart Form Uploads (v13):** `uploads::Multipart` is an
  axum extractor for `multipart/form-data` (a missing or malformed boundary is
  `NotMultipart`, 415); `Multipart::read(&MultipartPolicy)` parses the body
  incrementally into an `UploadForm` of text fields and `UploadedFile`s.
  `MultipartPolicy::default()` allows 10 MiB per file, 16 MiB per body (a
  larger `Content-Length` is refused before reading), 4 files, 32 text fields
  of 64 KiB, 128-byte field names, 32 KiB of each file in memory (at most
  1 MiB) and 30 s between body chunks; part header blocks are limited to
  8 KiB. Exceeding a limit stops reading with a typed `MultipartError` (413
  for sizes and counts, 400 for a long name, oversized headers, malformed
  structure or a non-UTF-8 field, 408 for the idle timeout). The parser
  accepts a body that starts with the first boundary, CRLF or `--` after each
  boundary, never reads past the closing boundary, rejects nested `multipart/*`
  parts, repeated `Content-Disposition`/`Content-Type` headers and repeated
  disposition parameters, and stays linear for tiny frames and many tiny parts.
  A part with `filename=""` and no content (an empty file input) is skipped
  and not counted. Larger files stream to `.rullst-upload-<uuid>.part` in
  `temp_dir` (default `std::env::temp_dir()`), created with `create_new` and
  mode `0600` on Unix and removed when the `UploadedFile` drops, also on every
  error. Before a process first writes a temporary file to a directory, and
  again once 24 hours have passed (13.0.0-alpha.3), it sweeps the leftovers of
  a crashed process there: regular files named exactly
  `.rullst-upload-<32 lowercase hex>.part` and modified at least 24 hours ago,
  never a symbolic link or a directory, examining at most 10,000 entries and
  removing at most 1,000; a failure is a `rullst::uploads` warning and the
  upload continues. `UploadedFile::persist_to` never overwrites (an existing path or
  symbolic link is `PersistTargetExists`), requires a file name in an
  existing directory without `..` (`InvalidPersistTarget`), hard-links on the
  same file system, copies otherwise, and syncs the new `0600` file.
  `allowed_kinds` and `expect_signature` (1–64 bytes) check the bytes while
  they stream, with the `UploadPolicy` signature and plain-text rules
  (`ContentDenied`, 415); the declared type and the sanitized
  `display_name` (last path segment, no control or invisible format
  characters, at most 255 bytes) are metadata only. The extractor ignores
  axum's `DefaultBodyLimit`. Where the WAF runs and the path is not in
  `waf_body_exempt_paths`, it marks multipart requests and `read` applies the
  WAF signatures to each text field name and value: `WafRefused` with the
  WAF's `403` in staging and production, a `warn` log (rule
  `multipart-field-signature`, path only) in development. The value of a
  field that `waf_body_exempt_fields` lists for the route is not inspected
  (its name is); when the form holds that name twice, both values are. A
  first `_token`
  field that ends after the first 64 KiB without an `X-CSRF-Token` header is
  `CsrfTokenTooLate` (`403`, the middleware's text) in every environment.
  Error responses are fixed plain text with `Cache-Control: no-store`.
* **Database URL Resolution:** `Server` and Artisan (`artisan!`,
  `check_and_run_artisan`, `db:*`, `studio`) share one resolver: a
  `Server::with_db` value when `Server::run` intercepts the command, the process
  `DATABASE_URL`, `DATABASE_URL` in `./.env` (never overriding the process
  environment), then `[database].url` parsed as TOML. Both initialize the
  pool with the `[database] sqlite_journal_mode`, `max_connections`,
  `query_timeout_seconds` and `single_statement_save` of `Rullst.toml` (see ORM
  Driver Selection); a non-boolean `single_statement_save` is a parse error,
  and a
  `max_connections` of 0 or a `query_timeout_seconds` above 86,400 stops either
  before it connects with an error naming the setting
  (`ConfigError::InvalidDatabaseConfiguration`, since 13.1.0-rc.2). There is no implicit
  SQLite fallback: a `db:*` command without a configured database, and any
  configuration or `Orm::init` failure, exits with status 1. Parse errors
  report positions only, never file content. `Server::run` has no migration or
  seeder registry, so a `db:*` command it intercepts (because the application
  never called `artisan!`) exits with status 1 and names `rullst::artisan!`
  instead of reporting success for an empty registry; `studio` still runs.
  Like `Server`, Artisan never loads `.env` into the process environment
  (13.0.0-alpha.1 did after resolving the database), so a migration or seeder
  reads other `.env` values with `rullst::config::project_setting` and behaves
  the same under `cargo run` and `cargo run -- db:seed`; the legacy `studio`
  page checks AI provider keys the same way.
  Rullst Studio reuses an existing ORM pool; only when none exists does its
  first database view resolve the current directory with this same resolver
  and initialize the pool once. Without a configured database Studio reports
  its database tools as unavailable and creates nothing.
* **Startup Migrations (v13):** `Server::auto_migrate(bool)` and
  `RULLST_AUTO_MIGRATE` (`true`/`false`, `1`/`0`, `yes`/`no`, `on`/`off`;
  the process environment, then `.env`, overrides the builder; default off)
  apply the migrations registered with `Server::with_migrations` (feature
  `orm`) after the pool opens and before binding, through the ORM `migrate`
  command, in both the static and the hot-reload server. PostgreSQL and
  MySQL/MariaDB runs hold the runner's advisory/`GET_LOCK` lock; an SQLite
  file run also holds an exclusive OS lock on `<database>.rullst-migrate.lock`
  (in-memory databases take none). A failed migration, a missing registry or
  database, an unparsable value or an untakeable lock stops startup with
  `ServerError::Migration` (or `ServerError::Configuration` for the value);
  without the `orm` feature an enabled setting is `ServerError::Database`.
  Since 13.0.0-alpha.2 the SQLx starters that `cargo rullst new` generates
  (Blank, API and SaaS, including their internal hot-reload layouts; the LMS,
  Blog, Portfolio and ERP starters of that release are now examples) call `with_migrations` with their registry and
  leave `auto_migrate` unset, so only `RULLST_AUTO_MIGRATE` turns it on. Turso
  starters register none: their migrations run through `db:migrate`, and the
  variable set to true there fails startup with `ServerError::Migration`.
* **Transactional Migrations (v13):** A migration whose
  `within_transaction()` returns `true` runs `up()` (or `down()`) and its
  `migrations` record inside one `Orm::transaction`, which `Schema`, generated
  model methods, `execute_query!`/`dispatch_executor!` and
  `Orm::raw(sql).execute()` join. Since 13.0.0-alpha.3, while that body runs
  on the runner's task, `Orm::pool()`, `Orm::read_pool()`, their `try_` forms
  and `Orm::begin_transaction()` return `Error::Validation` naming the
  migration instead of a connection outside the transaction, so the run fails
  and the migration rolls back unrecorded. A pool obtained before the body
  ran, another crate's pool and tasks spawned from the body are not detected.
  PostgreSQL and SQLite roll the DDL back with the record; MySQL/MariaDB
  commit DDL implicitly.
* **Application Settings (v13):** `rullst::config::project_setting`
  reads one application setting from the process environment, then from
  `./.env`, which never overrides the process environment and is never loaded
  into it, neither by `Server` nor by Artisan commands. An unreadable or
  malformed `.env` is a `ConfigError` that never
  contains file content. Nexus `basic_from_env` reads its administrator
  credentials and generated billing code its `BILLING_*` settings through it;
  generated billing treats a production `RullstConfig::environment()` (or an
  invalid one) as production.

### 4.2. Server-Side Rendering (`rullst::html!`)
* **Macro:** `html!` expands supported HTML trees into ordinary Rust `String`
  construction at compile time and returns it as `rullst::html::Markup`
  (since 13.0.0-alpha.2; earlier versions returned `String`).
* **`Markup`:** a newtype over a `String` of already-escaped HTML. It
  implements `Display`, `AsRef<str>`, `Deref<Target = str>` (read-only),
  `PartialEq` with `str`, `&str` and `String` in both directions, `Default`,
  `Clone`, `Hash`, `From<Markup> for String` and for the axum body, and
  `IntoResponse` with `content-type: text/html; charset=utf-8`;
  `into_string()` and `as_str()` return the HTML. There is no mutable access
  to the text and no conversion from `String`: only the explicit
  `Markup::from_trusted(impl Into<String>)` and `From<RawHtml>` trust their
  input. `render_page`/`render_page_with_lang` take `impl Into<Markup>`.
* **Caller bindings:** Generated output-buffer locals use hygienic identifiers;
  interpolated expressions retain caller name resolution, including `s` in
  fragments, attributes, nested elements and closures. Each expression keeps
  its existing evaluation order and escaping behavior.
* **XSS Protection:** Dynamic display values in the supported `{expr}` syntax
  are HTML-escaped by the generated code.
* **URL attributes:** Dynamic values of `href`, `src`, `action`, `formaction`,
  `poster`, `data`, `cite`, `background`, `codebase`, `icon`, `longdesc`,
  `manifest`, `usemap` and (since 13.0.0-alpha.5) SVG's `xlink:href` (names
  matched case-insensitively) are also checked
  at runtime. A `javascript:` or `vbscript:` scheme, or `data:` outside `img`,
  `audio`, `video`, `source`, `track` and `image`, renders as `#`. Leading C0
  controls or spaces and embedded tab/LF/CR are ignored while reading the
  scheme, as browsers do. Static attribute strings are author-owned and not
  checked; entity references inside an explicit `RawHtml` value are not
  decoded before the check. Since 13.1.0 a dynamic `to`, `from` or `values` on
  SVG's `<set>` and `<animate>`, which can write a link's `href`, also renders
  as `#` when the value or an item of its `;` list has a `javascript:` or
  `vbscript:` scheme.
* **Event-handler attributes:** A dynamic value for an `on*` attribute or
  htmx's `hx-on`/`hx-on-*` (also `data-` prefixed) is a compile-time error,
  because the browser runs it as JavaScript and escaping cannot make
  interpolated data safe there. Since 13.0.0-alpha.5 the same holds for
  htmx's `hx-on:*` and for Alpine.js directives, which Alpine evaluates as
  JavaScript: `x-*` and the `@*` and `:*` shorthands. Static handler strings remain allowed; attach
  data-driven listeners from a nonce'd script and pass values in `data-*`.
* **Trusted-only `style`:** Dynamic `style` values are only HTML-escaped.
  They cannot leave the attribute and supported browsers do not run script
  from CSS, but untrusted CSS can restyle or overlay the page and load remote
  resources, so pass only trusted or validated values.
* **Other trusted-only contexts:** `html!` escapes the same way in every
  element and attribute, which is not enough in raw-text elements, `srcdoc`, or
  htmx JSON attributes with a JavaScript prefix. Since 13.1.0, `html!` enforces
  three guards beside the URL and event-handler rules:
  - Dynamic and conditional `hx-vals`, `hx-headers` and `hx-request` values
    (also `data-` prefixed) are checked at runtime after escaping: any `js:`
    or `javascript:` prefix is replaced by `{}`, while JSON values such as
    `{"X-CSRF-Token": "…"}` pass unchanged. Before the prefix the check skips
    C0 controls, spaces and every other character JavaScript's `trim()`
    removes (U+00A0, U+1680, U+2000 to U+200A, U+2028, U+2029, U+202F,
    U+205F, U+3000, U+FEFF), because htmx 2.0.11 trims the value before it
    looks for the prefix; inside the prefix it ignores tab, LF and CR.
  - `hx-vars` is for trusted values only: htmx evaluates its whole value as
    JavaScript, with or without a prefix, so no replacement could keep a
    dynamic value working, and `html!` writes it as given (escaped). Pass
    request data with `hx-vals` (JSON) instead. Trigger filters in
    `hx-trigger` (`click[expr]`) are evaluated too and are trusted-only in
    the same way.
  - Dynamic and conditional `srcdoc` attributes raise a compile-time
    `deprecated` warning at the expression unless the value is a
    `rullst::html::Markup` (or `Option<Markup>`), because browsers decode HTML
    entities in `srcdoc` and parse the result as HTML.
  - Dynamic interpolations inside `<script>` and `<style>` bodies (including
    nested `@if`/`@for`/`@match` blocks) raise a compile-time `deprecated`
    warning unless wrapped in explicit `rullst::html::RawHtml` or
    `rullst::html::Markup` (static string literals stay warning-free). Pass
    application data to scripts through `data-*` attributes or a JSON response
    instead.
* **Composition:** An interpolated `Markup` (or `&Markup`) is inserted as it
  is, so a fragment built by another `html!` call nests without a wrapper,
  while `String`, `&str`, numbers and other values are escaped. `Option<T>`
  renders nothing for `None` and `T` for `Some`; an iterator of `Markup`
  collects into one `Markup` (`FromIterator`, `Extend`). Collecting `Markup`
  into a `String` deliberately does not compile. In an attribute value
  (`name={value}`) a `Markup` is escaped like text
  (`HtmlEscape::escape_attribute`), because HTML there could end the
  attribute; `RawHtml` stays verbatim in both contexts.
* **Raw Unescaped HTML:** `rullst::html::RawHtml(String)` (or
  `Markup::from_trusted`) is the explicit escape hatch for trusted HTML
  produced outside `html!`, such as a sanitizer's or renderer's output. It
  is never needed for `html!` output and must never wrap request data.
* **Attributes:** `name="text"` is author-owned source and written as it
  is, except that since 13.0.0-alpha.5 a `"` in it (a Rust `\"`) is written
  `&quot;`, so `content="{\"a\":1}"` no longer ends the attribute at the
  second quote; character references the author wrote (`&amp;`) are kept.
  `name={value}` is always written with the value escaped: a `bool` as
  `"true"`/`"false"` (what `aria-*` and `data-*` expect) and `None` as an
  empty value. Since 13.0.0-alpha.5 an `Option` (or `&Option`) value in that
  form is deprecated: the output is unchanged, but the expansion raises a
  `deprecated` warning at the value, because `name=""` still turns a boolean
  attribute such as `disabled` or `selected` on. `name?={value}` leaves the
  attribute out for `None`; `value.unwrap_or_default()` keeps the empty
  value. The check resolves by autoref on the value's type at compile time,
  costs nothing at run time and does not apply to `{option}` text. Since 13.0.0-alpha.2 a bare `name` (`<input required
  disabled>`) is written without a value, and a conditional `name?={value}`
  is decided at runtime through `rullst::html::OptionalAttribute`: a `bool`
  writes the bare name or nothing, and an `Option<T>` writes `name="value"`,
  escaped exactly like `name={value}` (URL attributes keep the scheme check
  above), or nothing for `None`. Any other value type is a compile-time
  error at the expression. HTML boolean attributes mean presence, so
  `disabled="false"` still disables a control: use `disabled?={flag}`. The
  quoted forms keep compiling. Attribute names are Rust identifiers (keywords
  included) joined by `-`, so no quote, `=`, `>` or whitespace can reach the
  output through a name. Since 13.0.0-alpha.5 a name may also start with `@`
  or `:`, join its segments with `:`, `::` or `.`, and have segments that
  start with a digit (`500ms`), as Alpine.js and htmx write them:
  `@click.prevent`, `:class`, `x-on:click`, `x-bind:disabled`,
  `hx-on::after-request`, `x-transition:enter.duration.500ms`, `xlink:href`.
  A `:` continues a name only when it is written directly after it (or when
  the tokens carry no source positions), so `required :value="v"` is two
  attributes. A conditional value on an event-handler attribute is rejected
  like a dynamic one, while a bare handler name is static.
* **Text:** A string literal (`<p>"Hello"</p>`) is author-owned source,
  written as it is, with every character and space. Since 13.0.0-alpha.5
  text may also be unquoted (`<p>Welcome back, {name}!</p>`), written as it
  is too (not escaped, so `&amp;` stays a character reference). The macro
  receives tokens, so it rebuilds the text from their source positions
  (the compiler's `proc_macro::Span::start` and `Span::end`, stabilized in
  Rust 1.88): tokens written together stay
  together and any whitespace or comment between them becomes one space;
  between unquoted text and a neighbouring element, `{…}`, string literal or
  `@` block, whitespace becomes one space and none stays none; whitespace at
  the start and end of an element's content, an `@` block body, parentheses
  and the whole input is dropped. `(…)` and `[…]` are text whose content
  follows the same rules and may hold `{…}` and elements (`Inbox ({count})`).
  Whitespace between two nodes that are not unquoted text is ignored, as
  before, so no earlier template changes output. Unquoted text consists of
  identifiers (keywords and non-ASCII words included), integer and float
  literals and punctuation other than `<`, `>` and `@`; it stops at `<`
  (a tag), `{` (interpolation), `@` (control flow) and a string literal.
  `>`, character and byte literals, a URL whose `//` the compiler dropped as
  a comment (`http:`/`https:`/`ftp:`/`ws:`/`wss:` followed by a gap), a
  `///` or `//!` doc comment and `if`/`for`/`match` followed by
  `{ <tag> … }` without `@` are compile-time errors that name the fix, as is
  a string literal written directly before a word (`"quoted"text`, in text
  or an attribute value), which Rust reads as a literal suffix that earlier
  releases dropped silently; an
  `else` followed by `{` or `if` remains the `@else` error. Text that
  contains quotes or apostrophes (Rust reserves `it's`), `//` or `/*`, `#`
  right after a word (`C#`), characters that are not Rust tokens (emoji,
  `€`, `—`) or needs exact whitespace (`<pre>`, `<textarea>`) is written as a
  string literal. Tokens without distinct source positions (an `html!` that
  another macro generated with one span) are separated by single spaces.
* **Control flow:** Since 13.0.0-alpha.2, `@if condition { … }` (also
  `@if let PATTERN = value`), `@else if …`, `@else { … }` and
  `@for PATTERN in iterable { … }` take `html!` nodes in their braces; the
  heads are parsed like Rust's own `if`/`for` heads and keep caller name
  resolution. Since 13.0.0-alpha.3, `@match value { PATTERN => { … } … }`
  does the same for `match`: each arm is a Rust pattern (`|` alternatives
  and `name @` bindings included) with an optional `if` guard, its body is
  in braces, and commas between arms are optional. The arms expand to a
  Rust `match`, so exhaustiveness and pattern errors are reported by the
  compiler at the caller's tokens, and bodies follow the same escaping and
  `Markup` rules as every other node. An arm body without braces is a
  compile-time error that shows the braced form. No other node can start
  with `@`, so the forms are unambiguous. A plain `else` after an `@if` body
  and any other `@` form (`@let`, `@while`, `@loop`) are compile-time
  errors: other control flow stays a Rust expression that returns `Markup`
  inside `{…}`.
* **Element names and the doctype:** Element names (opening and closing) may
  be Rust keywords, such as SVG's `<use>`. A leading `<!DOCTYPE html>` (any
  letter case) is emitted as written; it must precede every other node
  (comments, which produce no output, may come first), and other declarations
  are compile-time errors.
* **Memoize keys:** `#[memoize]` keys its process-local cache entries by the
  annotated function itself plus the serialized arguments, so same-named
  functions in different modules, crates or `impl`
  blocks never share results. Since 13.1.0-rc.2 the key also identifies the
  instance of a generic function, or of a function in a generic `impl` or a
  trait (its type and const parameters), and the function keeps its attributes,
  `where` clause, generic and destructured parameters and `async`; no lock is
  held while the body runs or awaits, and calls that miss at the same time each
  run it. A method that uses `self` is a compile error, because the result can
  depend on a value outside the key. Parts the function does not use (`async`
  without an `await`, `const`, an ABI with its exported name, `self`, generic
  or unnamed parameters, `target_feature` on a safe function, attribute
  arguments) are left out without a warning, as in earlier versions, so that
  callers keep compiling. The key is the arguments' JSON: values that differ
  only in a `#[serde(skip)]` field share an entry, and so do maps that differ
  only in the order of their keys (unless `serde_json`'s `preserve_order` is on)
  or in an earlier value of a repeated key. `#[memoize]` remains tenant-
  and invalidation-unaware.
  The process-wide store is bounded: at most 4,096 entries and 32 MiB of key
  plus value bytes, each entry at most 256 KiB and one hour old. Oversized
  entries run uncached; otherwise expired and then the oldest entries are
  evicted. Arguments that `serde_json` cannot represent (a failing `Serialize`
  impl, or a `u128`/`i128` outside the 64-bit range) also run uncached instead
  of panicking, as do arguments whose JSON would equal another value's (NaN or
  infinite floats, `Some(())`, `Some(None)`); such results are never cached.
  Since 13.1.0-rc.2 every other float in a cached result is bit for bit the
  computed one. A memoized function may return `Markup`; its HTML is cached and read back as the same `Markup`.
* **Example:**
  ```rust
  use rullst::html;

  let username = "<script>alert('xss')</script>";
  let rendered = html! {
      <div class="user-badge">
          <span>"User: "{username}</span>
      </div>
  };
  // Automatically escapes to: &lt;script&gt;alert('xss')&lt;/script&gt;

  // `rendered` is Markup: another html! inserts it without escaping it again.
  let card = html! { <section>{rendered}</section> };
  assert!(card.starts_with("<section><div class=\"user-badge\">"));

  // Bare and conditional attributes, `@if`, `@for` and `@match`.
  let tasks = [("Write tests", true), ("<Ship>", false)];
  let list = html! {
      <ul>
          @for (title, done) in tasks {
              <li><input type="checkbox" disabled checked?={done} />{title}</li>
          }
      </ul>
      @if tasks.is_empty() { <p>"Nothing to do"</p> }
      @match tasks.iter().filter(|(_, done)| !done).count() {
          0 => { <p>"All done"</p> }
          1 => { <p>"One task left"</p> }
          left => { <p>{left} " tasks left"</p> }
      }
  };
  assert_eq!(
      list,
      "<ul><li><input type=\"checkbox\" disabled checked />Write tests</li>\
       <li><input type=\"checkbox\" disabled />&lt;Ship&gt;</li></ul>\
       <p>One task left</p>"
  );
  ```

### 4.2.1. Translations and Locale Negotiation (`rullst::i18n`, since 13.0.0-alpha.2)
* **Placement:** the runtime is the Core module `rullst::i18n` (no Cargo
  feature, not built for `wasm32`); the catalog macro is
  `rullst_macros::i18n_catalog`, re-exported as `rullst::i18n::catalog!`.
  Guide: [Translations and Locales](i18n.md).
* **Catalogs:** `catalog!(default = "tag", dir = "path", order = ["tag", …])`
  (`order` since 13.0.0-alpha.5, optional; `dir` defaults to
  `locales`, relative to `CARGO_MANIFEST_DIR`; absolute paths are rejected)
  reads every `*.toml` file of the directory at compile time, at most 64
  files of at most 1 MiB. The file stem is the locale tag,
  `language[-Script][-REGION]` in canonical case. Nested tables form dotted
  keys of ASCII letters, digits, `_` and `-`. A table whose entries are all
  strings named after CLDR categories and that has `other` is a plural
  message; since 13.0.0-alpha.3 any of `zero`, `one`, `two`, `few`, `many`
  and `other` the locale's rule selects is accepted. Templates use `{name}`
  placeholders (Rust identifiers that are not keywords) and `{{`/`}}`.
* **Compile-time checks:** the build fails on a key missing from any locale,
  differing placeholder sets or plural/single shapes between locales, a
  malformed template, a plural message whose forms do not match the locale's
  rule, a non-canonical file tag, and a `default` without a file (at most 30
  catalog errors are listed). Each file is tracked with `include_bytes!`, so
  edits rebuild the crate. Stable Rust gives a macro no way to watch a
  directory, so the documented setup adds a `build.rs` printing
  `cargo::rerun-if-changed=<dir>`: Cargo then rescans the directory and
  rebuilds the crate when a locale file is added or removed
  (`rullst-macros/tests/locale_rebuild.rs` builds a probe crate with and
  without it).
* **Generated items:** in the invoking module, `pub static LOCALES:
  rullst::i18n::Locales` (tags sorted, or in the given `order`, which must
  list every catalog tag exactly once; default index) and `macro_rules! t`
  re-exported with `pub(crate) use t;`. Since 13.0.0-alpha.5 `t!` forwards
  the catalog's directory, tag order and default, not its messages, to the
  hidden `__translate!`, which reads the same files, prepares the catalog
  once per compilation process for identical file contents and expands only
  the called key: a call's compile cost no longer grows with the catalog
  (`.github/i18n-compile-bench.py` measures it). `t!(locale, "key", name = expr, …)`
  takes a `Locale` or `&Locale` and a string-literal key; an unknown key (with
  a near-miss suggestion), a missing, unexpected or repeated argument, and a
  plural message without `count` are compile errors at the caller's tokens.
  Arguments are evaluated once, in call order. After a catalog error the
  macro still defines both items so that only the catalog error is reported.
* **Output and escaping:** `t!` returns `Cow<'static, str>` plain text
  (borrowed when the message has no placeholders) that `html!` escapes in
  text and attributes; arguments use `Display`. A key ending in `_html`
  returns `Markup`: its catalog template is trusted and its arguments are
  HTML-escaped.
* **Plural rules:** Since 13.0.0-alpha.3 forms are selected with CLDR's
  cardinal rules (checked against CLDR 48's sample numbers) for `ar`, `cs`,
  `de`, `en`, `es`, `fr`, `he`, `it`, `ja`, `ko`, `nl`, `pl`, `pt` (`pt`,
  `pt-BR`), `pt-PT`, `ro`, `ru`, `tr`, `uk` and `zh`, any region or script.
  A plural message must define exactly the categories its locale's rule
  selects: `other` only in `ja`, `ko` and `zh`; `one`/`other` in `de`, `en`,
  `nl` and `tr`; `one`/`few`/`many`/`other` in `cs`, `pl`, `ru` and `uk`;
  `one`/`few`/`other` in `ro`; `one`/`two`/`other` in `he`; all six in `ar`.
  `es`, `fr`, `it`, `pt` and `pt-PT` need `one`/`other` and may add `many`,
  which CLDR selects for exact millions (`other` is used when it is left
  out). A missing category is a compile error naming it; a category the rule
  never selects is one too. A plural message in another language, or a
  Portuguese region other than Brazil and Portugal, is a compile error.
  `count` accepts any integer and `rullst::i18n::Decimal` through
  `PluralCount` (the absolute value; integers beyond `u64` saturate). A
  `Decimal` keeps its visible fraction digits, which CLDR's operands read
  (`1.0` is English `other`, `1.5` is French `one`); compact exponents are
  not modelled. `Locale::plural_category(count)` returns the
  `PluralCategory` (`#[non_exhaustive]`), or `None` for a language without a
  rule.
* **Message selection:** a call selects the catalog locale with the
  `Locale`'s tag, else one with the same language (the catalog default
  first), else the catalog default, so a `Locale` from another crate's list
  still renders.
* **`Locale` and `Locales`:** `Locale` is `Copy` and exposes `tag()` and
  `Display`; it is obtained from `Locales::get` (ignoring ASCII case),
  `iter`, `default_locale`, `negotiate`, `cookie_locale`, `accept_language`
  or the extractor. `Locales::new(&'static [&'static str], default)` validates
  1–64 canonical, distinct tags and a listed default, returning
  `LocaleError` (`Empty`, `TooMany`, `InvalidTag`, `DuplicateTag`,
  `UnknownDefault`; non-exhaustive).
* **Negotiation:** `Locales::negotiate(&HeaderMap)` returns the first
  supported tag in a `rullst_locale` cookie (`LOCALE_COOKIE`, across all
  `Cookie` headers), else the best match of the first `Accept-Language`
  header, else the default. An `Accept-Language` value over 4,096 bytes is
  ignored; only its first 32 ranges are read, and ranges over 35 bytes, with
  `q=0` or with a weight outside RFC 9110's `0[.ddd]`/`1[.000]` are skipped.
  Ranges are ordered by weight with header order kept on ties; each matches a
  supported tag exactly (ignoring case), else by primary language (the
  default first, then list order), and `*` matches the default.
* **Layer and extractor:** `Locales::layer(&'static self)` returns
  `LocaleLayer`, whose service inserts the negotiated `Locale` into the
  request extensions. `Locale` implements `FromRequestParts`; without the
  layer it rejects with `MissingLocale`, a `500` naming the layer.
* **Switch route:** `Locales::switch_route(&'static self)` is a `POST`
  `MethodRouter` reading a URL-encoded body of at most 4,096 bytes (`413`
  above) with `locale` and optional `next`. A malformed form or an
  unsupported locale is `400` without a cookie. Otherwise it sets
  `rullst_locale=<tag>; Path=/; Max-Age=31536000; SameSite=Lax; HttpOnly`,
  with `; Secure` when the request's `Environment` extension (else the
  detected environment, else secure) requires secure defaults, and answers
  `303 See Other` to `next` if it is at most 2,048 bytes of printable ASCII
  starting with one `/` and containing no `\`, else to `/`. With
  `HX-Request: true` it answers `204` with `HX-Redirect` instead of
  `Location`. CSRF protection comes from the application's
  `csrf_middleware`/security baseline; the route does not exempt itself.
* **Page language:** handlers pass `locale.tag()` to
  `render_page_with_lang` for `<html lang>`.
* **Formatting:** Since 13.0.0-alpha.3 `Locale::format_number(impl
  Into<Decimal>)`, `format_percent(ratio)`, `format_currency(minor_units:
  i64, Currency)`, `format_date(impl Into<jiff::civil::Date>, DateStyle)`,
  `format_time(impl Into<jiff::civil::Time>, TimeStyle)` and
  `format_datetime(impl Into<jiff::civil::DateTime>, DateStyle, TimeStyle)`
  (since 13.0.0-alpha.6; they took `&impl chrono::Datelike`/`Timelike`
  before, and an instant is passed as `&jiff::ZonedDateTime`)
  return `String`s with CLDR 48 conventions compiled in (generated from ICU
  78 and CLDR's date patterns by `.github/generate-i18n-format-data.py`; no
  runtime data or network). Data exist for `ar`, `cs`, `de`, `en`, `en-GB`,
  `es`, `fr`, `he`, `it`, `ja`, `ko`, `nl`, `pl`, `pt`, `pt-PT`, `ro`, `ru`,
  `tr`, `uk` and `zh`, and since 13.0.0-alpha.6 for `es-419`, `es-AR`,
  `es-CL`, `es-CO`, `es-MX`, `es-PE` and `es-UY`; another tag uses its
  `language-REGION` entry, else its language's, else `en`'s
  (`Locale::format_data_tag`; CLDR's parent locales are not followed, so
  `es-VE` uses `es`). Numbers use the
  locale's decimal and grouping separators, minimum grouping digits (`es`,
  `it`, `pl`, `pt-PT` write `1234`), minus sign and Latin digits, and show
  every fraction digit of the `Decimal` (`Decimal::round_half_even` and
  `round_half_up` round explicitly). Percentages multiply the ratio by 100.
  `Currency` (`BRL`, `USD`, `EUR`, `GBP`, `JPY` constants, and since
  13.0.0-alpha.6 `ARS`, `MXN`, `CLP`, `COP`, `PEN`, `UYU`, `CAD`, `AUD`,
  `CHF`, `CNY`, with localized symbols and ISO 4217 minor digits;
  `Currency::new(code, minor_digits)` for other ISO codes, written as the
  code; `CurrencyError::{InvalidCode, TooManyDigits}`) takes amounts in
  integer minor units, so no floating-point rounding occurs.
  `Locale::currency_name(Currency)` (13.0.0-alpha.6) returns the CLDR
  display name of a currency with a constant in the locale's data, else
  `None`. `DateStyle`
  is `Short`, `Medium`, `Long`, `Full` (CLDR's date formats) or `Numeric`
  (CLDR's `yMd` skeleton); `TimeStyle` is `Short` or `Medium` (no zone
  names); both are `#[non_exhaustive]`. Date and time are joined with CLDR's
  date-time format for the date style (ICU's `atTime` variant for `Long` and
  `Full`; `Numeric` joins like `Short`). Values are formatted in their own
  offset; years before 1 are written as ISO numbers. Outputs keep CLDR's
  U+202F and U+00A0 spaces. Tests compare every locale with ICU output.
* **Out of scope:** runtime-loaded catalogs, ordinal plural rules,
  script-aware matching, compact and spelled-out numbers, time zone names,
  non-Gregorian calendars and non-Latin digits. `rullst-mail`'s
  `MailLocale` remains separate (`MailLocale::from_preference(locale.tag())`).

### 4.3. Durable Queue Timing and Completion History
* SQLite and Redis persist `dispatch_at` for at most 366 days and never claim a
  job before its stored millisecond due time. Execution remains poll-dependent
  and at-least-once.
* The v13 opt-in `Queue::dispatch_deferred` places a job by a
  deadline and up to 24 daily fixed-offset windows: the start of the next
  allowed window (immediately inside an open one), never after the deadline,
  and the deadline when no window opens before it. `dispatch_deferred_with`
  places it at the lowest-value slot of an application-provided
  `CarbonIntensitySource` inside those windows, falling back to the window rule
  when the source fails or exceeds its timeout. Placement goes through
  `dispatch_at`, so stored rows and keys are unchanged; Core ships no network
  source and makes no emissions claim. `Scheduler::deferrable_task` applies the
  window rule to each tick within a maximum delay.
* A waiting scheduler reads the wall clock again at least every 30 seconds
  (since 13.1), so after a forward clock step or a suspended host a due run
  starts within 30 seconds; it used to be late by the whole step or pause.
  After a backward step a task waits for the clock to reach its next tick and
  repeats none that ran.
* `Scheduler::task` matches POSIX five-field cron against UTC. Since
  13.0.0-alpha.6 Core evaluates the fields itself instead of with the `cron`
  crate (Messaging's recurring definitions created since then use the same
  evaluator): the same syntax
  (numbers, `*`, lists, ranges, steps, month and weekday names, `?` as `*` in
  the day fields, weekdays 0-7), the same day-of-month or day-of-week rule and
  whole-minute occurrences from 1970 through 2100, except that each field must
  be valid on its own (the crate joined a field that starts or ends with `,`,
  `-` or `/` with its neighbour). The v13 opt-in
  `scheduler-tz` Core/facade feature adds
  `Scheduler::task_in_tz(expression, zone, handler)`, which matches the same
  fields, day fields included, against the wall clock of an IANA time zone.
  An unknown zone is rejected at registration with
  `SchedulerError::InvalidTimeZone { zone, message }`. A wall time that a
  daylight-saving gap skips runs at the first instant after the gap (several
  skipped matches run once there); a wall time that a fold repeats runs once,
  at its first occurrence, and no match in the repeated hour runs a second
  time. Zone rules come from the system zoneinfo database when it has the
  zone, otherwise from the database bundled with the `jiff` dependency. Fixed
  instants in tests cover São Paulo, New York's gap and fold, and UTC
  equivalence with `Scheduler::task`. The 13.0.0-alpha.3
  `Scheduler::deferrable_task_in_tz(expression, zone, deferral, handler)`
  matches the ticks as `task_in_tz` does and reads the deferral's windows as
  wall times of the same zone, with the same rule for their boundaries (a
  skipped boundary moves to the end of the gap, a repeated one is its first
  occurrence; a window a gap skips entirely does not open that day);
  `max_delay` stays elapsed time, and a window that sets a UTC offset is
  rejected with `InvalidConfiguration`. Fixed instants around New York's
  spring and autumn changes cover it.
* SQLite claims pending jobs in order of their due time, and an immediately
  dispatched job is due at its enqueue time. A scheduled job, or one handed
  back for lack of a handler, that became due earlier is therefore claimed
  before later immediate jobs instead of waiting for the backlog to drain.
* Successful SQLite jobs are deleted by default. The explicit
  `Queue::sqlite_with_completed_history` constructor validates a 1–100,000 row
  limit, changes a processing row to `completed`, and prunes excess history in
  the same transaction.
* `Queue::purge_completed_history` removes those opt-in retained successes.
  Rows contain the original payload, so Studio access, data minimization and
  retention policy remain host responsibilities. Redis/custom drivers expose
  inspection or history only when their capability implements it.
* Redis stalled-lease recovery measures each lease's age with Redis server
  time, the clock that scored the claim, so a worker host's clock skew cannot
  recover a running job early or postpone recovery of a crashed one.
* The Redis queue waits up to 10 seconds for each command's reply (the cache
  keeps the 500 ms redis-rs default). Redis still applies a script whose reply
  times out, so a claim lost that way is returned only by stalled-lease
  recovery; the longer deadline keeps ordinary latency spikes from causing it.
* SQLite never recovers a lease early. A claim with a lease stalls once its
  millisecond expiry has passed; a claim made without one (`pop`) records only
  whole seconds, so it is recovered between `stalled_after` and about two
  seconds later.
* A worker without a handler for a claimed job's name hands it back with a
  five-second delay until the claim's 720th attempt, then fails it with
  `HandlerNotFound`, so a job whose name no worker registers reaches the
  failed state instead of cycling forever. `Queue::dispatch` and
  `dispatch_at` reject empty job names and names longer than 256 bytes.

### Local object replacement

`LocalDriver::put`, and `Storage::local`/`TenantStorage` over it, never
truncates an existing object. It writes a uniquely named temporary file in the
validated destination directory (`create_new`), flushes it with `sync_all` and
renames it over the destination. A failure removes the temporary file and
leaves the previous version. Readers and concurrent writers observe exactly one
complete version; the last rename wins. The replacement is a new file with
default permissions, so permissions or hard links of the previous file are not
carried over. The directory is not fsynced, so a power loss can roll a
completed put back to the previous version. On Windows a replacement fails
while another process holds the object open without delete sharing.
Like the cloud backends, local `exists`, `get`, `metadata` and `delete` treat
a key that names a directory, or that continues below a regular file, as a
missing object rather than an I/O failure.

### Public object URLs

`Storage::url` and `LocalDriver::url` percent-encode every byte of each key
segment except the unreserved `A-Z a-z 0-9 - . _ ~`, so `#`, `?`, `%`, spaces
and non-ASCII characters stay part of the object key. Local storage returns the
root-relative `/storage/<key>` path whatever its base directory, so the
filesystem path is never disclosed; the application must serve that directory
at `/storage` (Rullst does not mount it). An unconfigured S3 driver returns the
provider's unsigned object URL, following the cloud client's endpoint rules
(`amazonaws.com.cn` for `cn-*` regions, path style for dotted bucket names). An
R2 driver returns `StorageError::Unsupported`: R2's S3 API endpoint never serves
anonymous reads, and its public `r2.dev` or custom domain is application-owned
Cloudflare configuration. A configured private backend rejects `url()` and
requires a signed download.

---

### 4.4. Private S3-compatible storage (v13, source admitted)

The opt-in `storage-s3` Core/facade feature extends the existing `Storage` and
`TenantStorage` APIs with explicit AWS S3 or Cloudflare R2 credentials. It must
not add cloud dependencies to bare Core or infer credentials from the ambient
environment. The provider constructors alone remain unconfigured until a
validated cloud configuration is attached.

The supported journey is bounded object upload, download, metadata, deletion
and short-lived signed GET URLs. Use the maintained AWS SigV4 signer, explicit
provider endpoint/region rules, HTTPS, no redirects or ambient proxies, bounded
request/body budgets and redacted errors. A separate development configuration
may target a literal loopback endpoint for disposable protocol acceptance; it
must not pass a production-configuration check. Request paths are the SigV4
canonical URI: the bucket and each key segment are `UriEncode`d once, leaving
only unreserved `A-Z a-z 0-9 - . _ ~` and `/` separators literal. Empty or `mock_*` credentials
select a deterministic bounded in-memory fallback, also rejected by that check.
No mock URL may impersonate a signed provider URL.

Tenant wrappers bind all five operations to the authenticated namespace. The
application still authorizes the current account and object before every
operation or grant; namespacing alone is not authorization. Private access URLs
are bearer secrets, remain usable until expiry/provider invalidation, and must
not appear in Debug/errors. They are not single-use or individually revocable.
Direct presigned uploads, bucket/IAM provisioning, image processing and arbitrary
S3 operations are outside this increment. Existing file quarantine/admission
remains an explicit application step before cloud persistence or sharing.

Acceptance requires feature-off/on and MSRV checks, an extracted-package
consumer, a tenant-bound application journey, independent signature/protocol
fixtures, bounded failure/expiry tests and a real disposable S3-compatible
service. Those tests do not establish interoperability with owner accounts,
provider configuration or regional legal compliance. Source/package admission
passed in PR #236.

#### Resumable multipart candidate (source admitted, v13 prerelease)

The separate opt-in `storage-multipart` extends this adapter with server-mediated
initiation, exact-size SHA-256-checked parts, bounded remote reconciliation,
completion and abort. A server-owned `MultipartKey` seals resumable checkpoints
with AES-256-GCM under a versioned purpose and exact endpoint/bucket/region/mock
profile/object binding (including the ephemeral instance in mock mode). Each
operation reopens the checkpoint and checks policy;
tenant wrappers derive that object only from the authenticated namespace. The
application must still authorize the current subject/object and serialize or CAS
checkpoint updates. A checkpoint is sensitive recovery state, never identity,
membership, malware clearance or permission to publish an object.

The initial scope fixes total length, part size (5–64 MiB), at most 256 parts
and a lifetime of one minute through seven days. Part bytes match a caller-supplied
SHA-256 before signing the exact payload with SigV4. ETags are opaque provider
receipts, not content hashes. Checkpoints retain receipts; resume lists provider
parts and reports missing/mismatched receipts for explicit re-upload. Completion
requires every consecutive receipt and rejects an embedded XML error even under
HTTP 200. A provider marker and exact length support explicit reconciliation of
lost completion responses, without guessing from object existence alone.

Only one part is buffered per call; applications bound concurrent calls. Responses
are byte/node bounded, prohibit DTDs and validate exact root/resource identity.
No public ACL, direct browser upload or ambient endpoint is introduced. Existing
ordinary-object download limits still apply to large completed objects. New
objects may replace a same-name object as with `put`; applications must allocate
fresh private/quarantine names and withhold reads until scanning and authorization.

Abort remains available for expired, authentic checkpoints and checks provider
absence; concurrent in-flight writes can require another abort. Retain cleanup
records durably and provision provider lifecycle expiration for abandoned uploads,
including initiation whose response was lost before an upload ID was obtained.
No application database, global sweeper, bucket provisioning or durable revocation
of checkpoints is implied. The offline backend has explicit bounded in-memory
state; native disposable S3, process/service restart, forged checkpoints, tenant
isolation, response failures and extracted consumers are required evidence.

#### SQLite backup snapshots (13.1)

`rullst_core::db::backup::SqliteBackupManager` (feature `orm`; cloud
destinations need `storage-s3`) takes snapshots with `VACUUM INTO`, which
copies the database inside one read transaction: a snapshot holds every
transaction committed before the copy started and none committed after,
whatever the application writes meanwhile (in WAL mode writers keep
committing; in rollback-journal mode they wait). The copy is staged in a
private per-run directory, then streamed: hashed with SHA-256 and uploaded in
fixed buffers (64 KiB), never held whole in memory. Local storage writes a
temporary file in the destination directory, checks that its length and
SHA-256 still match, syncs it and renames it into place. S3, R2 and Bunny
Storage receive one `PUT` whose body is read from the file; S3 and R2 requests
are signed with the SHA-256 computed beforehand (the provider rejects a
different body), and the body fails before its last chunk if the file no
longer matches that digest. Above 5 GiB, S3 and R2 receive the snapshot in
equal parts of at least 64 MiB (at most 10,000), each signed with its own
precomputed SHA-256, with the `storage-multipart` feature; without it the
backup fails with `StorageError::Unsupported` before uploading. A failed
upload in parts is aborted; one whose future is dropped is aborted by a task
spawned on the current runtime. No abort is sent when the runtime is shutting
down, or when the future is dropped during the abort that follows a failed
part; the parts then stay in the bucket until a lifecycle rule for incomplete
multipart uploads (`AbortIncompleteMultipartUpload`, see the VM deployment
guide) removes them. A streamed request's deadline is the cloud
client's deadline or one second per MiB, whichever is longer. The offline
mock keeps objects in memory (64 MiB in all) and takes them whole.

The `<key>.meta.json` record (key, SHA-256, size, creation time, source
journal mode) is written, and `<prefix>/index.json` lists the snapshot, only
after the storage answered that the object was stored. A restore with
`require_checksum` (the default) refuses an object without a record. Local
storage never puts a partial object in place (its temporary file is
removed). S3 and R2 check the signed SHA-256 of a request's body before they
answer, so a request whose body is cut short stores nothing, and an upload in
parts that is not completed is not an object. A server that answers success
before the whole body arrived (not S3 or R2 behaviour; Bunny Storage is tested
against a loopback fixture only) can leave a record and an index entry for a
truncated object: a default restore refuses it because its size or SHA-256
differs from the record, and retention counts it as a backup.

`max_backup_bytes` (64 MiB by default, `RULLST_BACKUP_MAX_MIB`) has no
ceiling of its own since snapshots are streamed (13.1.0-rc.1 limited it to
256 MiB and held the snapshot in memory). A backup compares the database's
pages in use (`(page_count - freelist_count) * page_size`) with it before
`VACUUM INTO`, and the copy's size before uploading. A restore reads the
expected size from the record (or the storage metadata when the digest is
pinned) and refuses an oversized snapshot before downloading. The cloud
client's object limit (`CloudStorageConfig::with_limits`) applies only to
buffered `put`/`get`, which the record and index use. Before writing, a
backup checks that the staging directory's filesystem has the pages in use
available, local storage that the destination has the snapshot's size, and a
restore that the target's directory has the snapshot's size plus, when it
keeps a copy, the size of the replaced database and its `-wal`, `-shm` and
`-journal` files (13.1.0-rc.2 and earlier counted only the database file); a
shortfall is
`SqliteBackupError::InsufficientSpace` (Unix `statvfs`, Windows
`GetDiskFreeSpaceExW`; other platforms are not checked, and the check does not
reserve the space).

A restore downloads into a new owner-only `.rullst-restore-<id>.tmp` beside
the target on the blocking thread pool, hashing as it writes (a cloud
download queues at most four received chunks for that thread); it then compares length and SHA-256 with the
record or `expected_sha256`, runs `PRAGMA integrity_check`, restores WAL mode
when the source used it, and installs the file as described in
[Back up the database volume](vm-deployment.md#8-back-up-the-database-volume).
Every blocking step checks a cancellation flag between chunks; dropping a
backup or restore stops it there and removes its temporary file, and leaves
the target untouched unless the final rename had started, which completes.
`PRAGMA integrity_check` and the WAL switch run in a task of their own that
owns the temporary file's cleanup: a restore dropped during them lets them
finish and close their SQLite connections before the file is removed, because
Windows cannot delete a file SQLite holds open. If the runtime shuts down
during those checks, the task is dropped with them and the temporary file can
remain on Windows (a leftover `.rullst-restore-<id>.tmp` can be deleted).
A restore that fails leaves the files of a database SQLite cannot read as they
were, `-wal` included: it copies a file without a SQLite header before SQLite
opens it, opens an empty file that has sidecar files only under a second name
(a hard link; on Windows it asks for exclusive access instead), and turns off
SQLite's own checkpoint and `-wal` deletion on the connection that checks the
database. Without a safety copy (`--no-previous-backup`) only a missing or
damaged header and an empty file with sidecar files are recognised: a database
whose header is intact and whose later pages are damaged is closed like a
healthy one, and SQLite merges its `-wal` into it and deletes it. Files that
change while they are copied belong to a running application, and the restore
is refused as for any database in use. On a file system without hard links an
application holding an empty file is not noticed. A safety copy that fails removes what it wrote. When no database
existed, a restore renames leftover sidecar files aside only while an empty
directory holds the database's name, so it never moves the `-wal` of a
database an application creates meanwhile, and never puts a leftover beside
one.
Records keep their 13.1.0-rc.1 fields, unknown fields are ignored on read, and
the snapshot is a plain SQLite file: rc.1 snapshots restore with this code,
and snapshots taken now restore with rc.1 within rc.1's own size limits (it
does not restore WAL mode).

## 🗄️ 5. Active Record ORM & Schema Engine (`rullst-orm`)

### 5.1. Model Definition & CRUD
```rust,no_run
use rullst_orm::{Orm, RowSnapshot};

#[derive(Debug, Clone, Orm)]
#[orm(table = "users")]
pub struct User {
    pub id: i32,
    pub name: String,
    pub email: String,
    #[orm(encrypted)]
    pub secret_token: Option<String>,
    // `save()` of a loaded user writes only the columns it changed.
    #[sqlx(skip)]
    pub snapshot: RowSnapshot,
}

async fn use_users() -> Result<(), rullst_orm::Error> {
// Queries (after `Orm::init(...)` and schema migration at startup).
let all_users: Vec<User> = User::all().await?;
let user: Option<User> = User::find(1).await?;

// Mutations
let mut new_user = User { id: 0, name: "Alice".into(), email: "alice@example.com".into(), secret_token: None, snapshot: RowSnapshot::default() };
new_user.save().await?; // Auto-executes parameterized INSERT or UPDATE
new_user.delete().await?;
let _ = (all_users, user);
Ok(())
}
```

**Save mode (required since 13.0.0-alpha.6).** Every `#[derive(Orm)]` and
`#[derive(TursoModel)]` model declares what `save()` of a persisted record
writes, and the derive rejects a model with neither or both choices with an
error that shows the two one-line fixes:

| Choice | `save()` of a persisted record |
| :--- | :--- |
| a `#[sqlx(skip)]` field of type `RowSnapshot` | `UPDATE` of the columns whose value changed since the handle was read or last saved (dirty tracking, below); concurrent edits of other columns persist |
| `#[orm(full_row_save)]` on the struct | `UPDATE` of every persisted column except the soft-delete marker and `#[orm(db_default)]` fields |

A full-row save is last-writer-wins and loses updates: when two requests read
the same row and change different columns, the later `save()` writes the
earlier request's column back with the value it read (a profile edit erases
an XP award saved meanwhile). The CLI's SQLx models, its starters and the
repository's examples use the field; `full_row_save` is the documented opt-out
for code that relies on overwriting the whole row. Turso-primary models
(`#[orm(backend = "turso")]`, `#[derive(TursoModel)]`) always write every
column: they require `#[orm(full_row_save)]`, and a `RowSnapshot` field on them
fails compilation. The check runs after the grammar checks below, so other
errors in the model are reported first. Until 13.0.0-alpha.5 a model without
the field silently got full-row saves.

`save()` of a persisted model with `#[orm(full_row_save)]` is a full-row
`UPDATE` of every persisted column except the soft-delete marker, so the last
writer wins: a column another writer changed after the handle was loaded is
overwritten with the handle's value. An
`INSERT` likewise binds every persisted field, so database column defaults
do not apply to them, except to fields marked `#[orm(db_default)]` (v13): the
generated `INSERT` omits them, so the column `DEFAULT` applies, and no
`UPDATE` of `save()` writes them, so the stored value stays; without dirty
tracking the handle keeps its own value until the row is read again,
`update_partial()` has no setter for them and `#[derive(Nexus)]` shows them
read-only. The option is
rejected on `id`, the tenant column, relations, skipped and encrypted fields,
and by Turso-primary models. The generated `save()` rustdoc and the ORM guide name
the two supported alternatives: `update_partial()` (§5.4.1), which merges
selected fields into the freshly read and, on PostgreSQL and MySQL/MariaDB,
locked row, and one atomic raw statement such as
`UPDATE ... SET xp = xp + ? WHERE id = ?` for counters, which bypasses the
model lifecycle (tenant scope, policy, hooks, audit, cache). The driver
contract runs that counter and the stale-handle overwrite on SQLite,
PostgreSQL, MySQL and MariaDB.

**Dirty tracking (v13).** A SQLx model chooses it with exactly one field of type
`RowSnapshot` (`rullst_orm::RowSnapshot`, matched by its last path segment)
marked `#[sqlx(skip)]`; a `RowSnapshot` field without `#[sqlx(skip)]`, or a
second one, fails compilation. The tracked columns are the columns of the
`UPDATE`: every persisted field except `id`, `#[orm(db_default)]` fields and
the soft-delete marker. Rows decoded by the generated reads (`get` and the
methods built on it, relations, streams, query-cache hits and the row
`update_partial()` locks) record, after decryption and before `after_fetch`,
one keyed 64-bit SipHash per tracked column of its `serde_json`
serialization (`SecretString` contributes its plaintext; `#[sqlx(json)]`,
`Json<T>` and `serde_json::Value` columns their document with object keys
sorted at every level; a value that cannot be serialized never matches). The
snapshot is 16 bytes plus 8 per column and stores no value. `save()` of a
persisted record runs the `before_save` hook and `saving` observers, then
compares: with no difference it returns `Ok` and runs nothing else (no
`updating`/`updated`/`saved` observer, `after_save` hook, audit entry or
post-commit effect); otherwise it runs the `updating` observers, recomputes
the difference and issues `UPDATE <table> SET <changed columns> WHERE id = ?`
(plus the tenant predicate). No row is `RecordNotFound` (the tenant-scope
`Validation` error on tenant models). When that statement leaves a tracked
column unwritten, or the model has an `#[orm(db_default)]` column or a
soft-delete marker, the save reads the stored row back, with `RETURNING *` on
PostgreSQL and SQLite or with `SELECT * ... WHERE id = ?` in the same
transaction on MySQL/MariaDB: the handle's unwritten tracked columns,
`#[orm(db_default)]` columns and soft-delete marker take the stored values,
so observers, the audit diff, events and the Scout document see the stored
row. Only the `#[orm(encrypted)]` columns the handle takes from that row are
decrypted, all before any value is taken (since 13.1; before, the encrypted
columns the save wrote were decrypted too and the result discarded, so a
stored value that no longer decrypted failed the save). An `UPDATE` that writes every tracked column of a model without such
columns reads nothing back, because the handle already holds every value it
wrote (since 13.1; before, every tracked update read the row back, so a
stored value the model could not decode failed even such a save). The
snapshot is then recaptured. An insert records the snapshot of the inserted
values. Without a `before_save` hook, policy or registered observer,
an unchanged `save()`/`save_with_tx()` returns before opening a transaction
or savepoint (it still applies and checks the tenant context). A failed save
restores the previous snapshot, so its changes stay pending; a rollback of a
caller-owned transaction after a successful save is not visible to the
handle. A record built in code, one from a Redis hash, or after
`mark_all_dirty()` is untracked and writes every tracked column. Tracked
models also get `dirty_columns()` and `is_dirty()`. `RowSnapshot` is
bookkeeping: any two compare equal, hash alike and order equal; `Debug` shows
only whether it is tracked; it implements no Serde trait. Turso-primary
models do not track. Models with `#[orm(full_row_save)]` keep the full-row
`UPDATE`. Partial saves are covered on every SQL backend: the SQLite
integration tests record, with `UPDATE OF <column>` triggers, exactly which
columns each statement wrote and run two concurrent saves of different fields
of one row; the driver contract runs the tracked save on SQLite, PostgreSQL,
MySQL and MariaDB; and the `ORM differential databases` CI job runs the same
dirty-tracking scenario (two handles that change different columns, an
unchanged save, `mark_all_dirty()`, `update_partial()`, refreshed
database-managed timestamps, a deleted row) on PostgreSQL 15, MySQL 8.4 and
MariaDB 11.4 and compares each transcript with SQLite's.
Since 13.0.0-alpha.3 every SQLx model the CLI writes (`make:model`,
`generate:models`, `auth`, `make:billing`, `make:chat-session` and the
`cargo rullst new` starters) declares `#[sqlx(skip)] pub snapshot: RowSnapshot`
and builds new records with `RowSnapshot::default()`; `generate:models` adds
`#[serde(skip)]` and, since 13.0.0-alpha.6, names the field `row_snapshot` for a
table with a `snapshot` column (and declares `full_row_save` when the table
also has a `row_snapshot` column). The CLI's Turso models declare
`#[orm(full_row_save)]`.

`From<sqlx::Error> for rullst_orm::Error` maps `RowNotFound` to
`RecordNotFound`, a unique or primary-key violation to
`UniqueViolation { constraint }` and a foreign-key violation to
`ForeignKeyViolation { constraint }` (both v13, `#[non_exhaustive]` variants);
every other database error stays `DatabaseError(String)`. `constraint` is the
name PostgreSQL reports and `None` on SQLite and MySQL/MariaDB. Their `Display`
names only the constraint, never the database message, which can quote the
rejected value. Generated model writes and builders reach the caller through
this conversion, and `Orm::raw` uses it too.

`Orm::transaction` returns `Result<R, E>` for a closure error type
`E: From<rullst_orm::Error> + Display`. After the rollback, the closure's
`Err` reaches the caller unchanged, so a violation keeps its variant and an
application error its type. Failures of the transaction itself (begin,
savepoint, release, commit, post-commit effects) are `rullst_orm::Error`s
converted with `E::from`; a commit rejected by a deferred constraint is a
typed violation too. Only a rollback that fails after a failed closure returns
`E::from(DatabaseError(..))`, naming both errors. 13.0.0-alpha.2 returned
`Result<R, rullst_orm::Error>` and reported a failed closure as
`DatabaseError("Transaction failed: ...")`.

The `Orm` derive grammar is fail-closed. Model and field attributes are parsed
as structured nested metadata; unknown or duplicate options are compile
errors. Every SQLx model requires a persisted named `id` field; a model
whose only persisted field is `id` inserts the column defaults (`DEFAULT
VALUES`, or `() VALUES ()` on MySQL/MariaDB). Explicit
table/column/relation identifiers use the 1–64 byte portable ASCII identifier
grammar; the derived `<struct>s` default table name must match it only when
no explicit `table` replaces it (for example for a non-ASCII struct name), and
declared hook, scope, policy, relation-model, tenant, soft-delete,
and embedding references are validated before code generation. A relation
field accepts exactly one relation declaration; options that do not apply to
that relation fail compilation. `belongs_to_many` requires `pivot_table` and
defaults omitted owner/related pivot keys from the two model names.

Generated SQL emits table and column identifiers unquoted, so the grammar
check does not make a name portable: a word the target database reserves
(for example `order`, `group`, `desc` or `user` on PostgreSQL, or `groups` and
`rows` on MySQL 8, including a derived default such as `groups` for a `Group`
struct) passes compilation and fails, or on PostgreSQL may even resolve to a
built-in such as `current_user`, at runtime. The derive does not check
reserved words; rename such a column or choose a non-reserved
`#[orm(table = "...")]`. Because PostgreSQL folds those unquoted names to
lower case, `Schema::create` and `Schema::drop_if_exists` quote the table name
lower-cased on PostgreSQL, so `Schema::create("UserProfiles", ...)` creates the
`userprofiles` relation that a model with `#[orm(table = "UserProfiles")]`
queries. MySQL/MariaDB and SQLite keep the name as written.

Only `skip`, `default`, `json`, and `json(nullable)` from SQLx field metadata
are compatible with generated ORM persistence in v12 and v13. Since
13.0.0-alpha.4 `#[derive(Orm)]` implements `sqlx::FromRow` for the model
itself, so applications build without SQLx's `macros`/`derive` features and
the `sqlx-macros` crate, and a model must not also derive `FromRow` (E0119).
The generated impl is generic over the row type like SQLx's derive and gives
these options SQLx's meaning: `skip` fills the field with `Default::default()`
without reading the row, `default` does so when the row has no such column,
`json`/`json(nullable)` decode through SQLx `Json`, and a struct-level
`#[sqlx(default)]` takes a missing column from `Self::default()`. Relation
fields are never read and start from `Default::default()`. A model that needs
its own `FromRow` (written by hand, or SQLx's derive with SQLx's `derive`
feature enabled by the application) declares `#[orm(custom_from_row)]`. Two
field options keep a field out of generated writes, with different meanings:

| Option | The column | Generated reads (`FromRow`) | `INSERT` / `save()` / `update_partial()` | WHERE / ORDER BY / GROUP BY / `select` |
| --- | --- | --- | --- | --- |
| `#[orm(skip)]` | is not a database column for the ORM | the model's `FromRow` still reads it unless `#[sqlx(skip)]` | never written | rejected at run time with `Validation` |
| `#[orm(db_default)]` | exists and is managed by the database (a default, a trigger or explicit SQL) | read | never written (the `INSERT` takes the column `DEFAULT`) | allowed |

`#[orm(skip)]` removes a field from generated SQL (writes, filters and
projections) but not from the model's `FromRow`, which still reads
the column from `SELECT *`. A field without a table column therefore needs
`#[sqlx(skip)]` (alone or together with `#[orm(skip)]`, which are distinct
options) or `#[sqlx(default)]`. A column the table has that generated writes
must not touch is declared `#[orm(db_default)]`, which keeps it filterable;
the builder's error for a skipped column names that option. Until
13.0.0-alpha.2 the SaaS, LMS and `cargo rullst auth` `User` models declared
`is_admin` and `session_epoch` `#[orm(skip)]`; from alpha.3 they use
`#[orm(db_default)]`, and `cargo rullst upgrade` reports the old declaration
(`V13-ORM-SKIP-MANAGED-COLUMNS`). `FromRow` decodes a `json` or
`json(nullable)` field through SQLx `Json`, and generated INSERT/UPDATE
statements (including `update_partial()`) encode it the same way: the value is
bound as `sqlx::types::Json(value)`, and a `json(nullable)` `None` as SQL
`NULL`. The field type therefore needs Serde `Serialize`/`Deserialize`, not
an SQLx `Encode`, and the column the driver's JSON type (`JSONB`/`JSON` on
PostgreSQL, `JSON` on MySQL, text on SQLite). SQLx implements `Json` only for
the concrete drivers, so such models require a strict driver feature; the
dynamic `Any` pool cannot decode them. `rename`, `try_from`,
`flatten`, and unknown SQLx options fail compilation instead of letting the
decoded shape drift from generated SQL. The same applies to struct-level
SQLx metadata, which `FromRow` also reads: only `#[sqlx(default)]` is accepted
on the model, and `rename_all` or any other container option fails
compilation. Soft-delete sentinel expressions are
bounded compile-time SQL fragments, not parameterized runtime values: they are
capped at 128 bytes and reject statement separators, NUL, and SQL comments,
while portability and semantic review remain the model author's responsibility.

### 5.2. Parameterized Queries & Privacy
* Values accepted by non-raw query APIs use SQLx parameterization. Structural
  identifiers use the bounded ASCII grammar. pgvector helpers bind canonical
  vector/distance strings after rejecting empty/non-finite vectors and invalid
  distances; they do not interpolate those runtime values. Methods explicitly
  suffixed/named `raw` remain caller-owned escape hatches rather than an
  injection-safety claim.
* Schema DDL cannot bind values. `ColumnDefault::Text` and `Blueprint::enum_col`
  variants are emitted as single-quoted literals with doubled single quotes,
  and building the schema rejects such text when it contains a backslash
  (an escape character in MySQL/MariaDB's default SQL mode) or a control
  character. The `CHECK` of an `enum_col` ends its column definition, after
  `NOT NULL`, `DEFAULT` and `UNIQUE`: MariaDB accepts no attribute after it.
* Generated builders assemble bindings by emitted clause position (CTE,
  SELECT, JOIN, WHERE/HAVING, ORDER BY), not by the order in which fluent
  methods were called. Nested typed subqueries export that ordered binding
  sequence. Caller-owned raw CTE and select fragments supply their own values
  through `with_raw_bindings`, `with_recursive_raw_bindings` and
  `select_raw_bindings` (v13); a marker/binding count mismatch fails closed,
  and `$n` markers are rewritten like typed subqueries. Pluck and count replace
  the select list and therefore omit its values. `with_raw`,
  `with_recursive_raw` and `select_raw` fail with `Validation` when their SQL
  contains a bind marker, because `bind()` appends WHERE values and a marker
  before FROM would take the tenant or model-wide scope binding.
* Generated builders start with the global row cap from
  `Orm::set_max_query_limit` (1,000 by default; `0` disables it). `limit()`
  clamps to it and `unsafe_unlimited()` removes it for one query. An
  `offset()` without a limit is emitted after `LIMIT -1` on SQLite and
  `LIMIT 18446744073709551615` on MySQL/MariaDB, which accept `OFFSET` only
  after `LIMIT`; PostgreSQL receives `OFFSET` alone.
  `paginate(page, per_page)` clamps `per_page` to the same cap and reports the
  effective value in `PaginationResult::per_page` and `last_page`.
* `count()` and the `paginate()` total count the rows `get()` would return
  without its limit and offset. With `distinct()` or `group_by()` they count
  that row query as a derived table (`SELECT COUNT(*) FROM (...) AS
  __rullst_count`, keeping a DISTINCT select list); otherwise they count the
  filtered rows directly.
* `where_exists`, `or_where_exists`, `with_cte` and `with_recursive` embed a
  subquery with portable `?` markers, even when its own `to_sql()` rendered
  PostgreSQL `$n` markers. The outermost statement (including `delete_all`) is
  numbered once, so `$n` follows textual order and the mandatory tenant or
  model-wide scope binding can never shift onto a nested or caller value. A
  custom subquery whose `$n` markers are mixed with `?`, reference a missing
  binding or leave a binding unused fails closed with a `Validation` error.
* `delete_all()` renders only the WHERE and soft-delete predicates. A builder
  with an explicit `limit()` (the implicit global cap does not count),
  `offset()`, `order_by()`, joins, `group_by()`/HAVING or CTEs fails with
  `Validation` instead of silently deleting every matching row. On a
  soft-delete model, `with_trashed()` and `only_trashed()` fail the same way:
  the soft-delete `UPDATE` matches only live rows, like the instance
  `delete()`, so a trashed row keeps its deletion time. Purge trashed rows
  with `force_delete()`.
* Only PostgreSQL statements are renumbered. `delete_all()`, including the
  soft-delete `UPDATE` that `cascade_soft_delete` issues for child rows, keeps
  `?` markers on MySQL/MariaDB and SQLite; the SQLite test and the live
  PostgreSQL, MySQL and MariaDB matrices execute filtered, tenant-scoped and
  cascading bulk deletes. Instance `restore()` and `force_delete()` statements,
  including their tenant predicate, are numbered the same way and run in those
  matrices too.
* The PostgreSQL renumbering skips quoted text using PostgreSQL's default
  `standard_conforming_strings = on` rules: a backslash escapes the next
  character only inside `E'...'` strings, so a raw fragment such as
  `ESCAPE '\'` does not hide the markers after it. A server configured with
  `standard_conforming_strings = off` is outside this contract.
* Generated magic filters bind supported primitive fields to their Rust type at
  compile time (`String`, `i32`, `f64`, and `bool`), and generated column enums
  make unknown columns unrepresentable on typed paths. String-column builders,
  custom `RullstValue` conversions and raw SQL are explicit runtime-checked or
  caller-owned alternatives, not compile-time schema verification.
* `RullstValue`, `#[non_exhaustive]` since v13, carries `String`, `Int`
  (`i32`), `Float`, `Bool`, `I64` and `Null`. `i64` and `u32` convert to `I64`
  and `Option<T>` to `T`'s value or `Null`; an integer literal stays `Int`.
  Generated builders and `Orm::raw` bind every value through one hidden
  `BindRullstValue` helper: `I64` as `i64` and `Null` as a text-typed SQL
  `NULL`, which PostgreSQL accepts in a non-text column only through a cast.
  The value-taking filters (`where_eq`, `where_not_eq`, `where_gt`,
  `where_lt`, `where_like`, `where_not_like`, `where_in`, `where_not_in`,
  `where_between`, `where_not_between`, `where_col`, their `or_where`
  variants and the per-column helpers) write `Null` as the SQL `NULL` literal
  instead, which takes the column's type, so a comparison with `Null` matches
  no row on every backend (since 13.0.0-alpha.5; PostgreSQL rejected it against a
  non-text column before) and `where_null` expresses that filter. Tenant IDs take the
  same values: an `I64` tenant gets its own audit (`i64:`) and cache keys but
  does not convert to an `i32` tenant field (generated queries fail with
  `Validation`, §5.4), and a `Null` tenant fails the audit lookup with
  `Validation`.
* A per-column helper (`where_{column}`, `or_where_{column}`,
  `where_not_{column}`, `order_by_{column}`, `order_by_{column}_desc`) is not
  generated when its name equals a fixed builder method (for example
  `where_raw`, `where_exists`, `where_column`, `where_col`, `where_similar` or
  `order_by_desc` for columns `raw`, `exists`, `column`, `col`, `similar` or
  `desc`) or when two columns would produce the same name (`x` and `not_x`
  both yield `where_not_x`). Those columns remain available through the
  string-column methods. The `update_partial()` builder keeps its model
  reference under the reserved `__rullst_` prefix and emits no setter for a
  column named `save` or `save_with_tx`.
* `String` and `Option<String>` fields annotated with `#[orm(encrypted)]` are encrypted before generated ORM writes and decrypted after generated model reads using AES-256-GCM. Randomized ciphertext cannot be filtered, ordered, grouped, or explicitly selected by generated query-builder methods; use a separately reviewed blind index when equality lookup is required. Raw SQL remains an explicit, non-transparent escape hatch.
  The builder's encrypted, `SecretString` and skipped-column guards compare
  the (unqualified) column name ignoring ASCII case, like unquoted SQL
  identifiers, and `pluck_string` decrypts with the declared column name.
* Generated secondary projections never carry `#[orm(encrypted)]` or
  `#[orm(masked)]` plaintext. `to_json()` (used for audit rows and committed
  `ModelCommittedEvent`/Redis `orm:events:*` payloads) omits `#[orm(hidden)]`
  fields and replaces encrypted and masked values with the fixed `"***"`
  marker. An update that changes only such a field still writes an audit row
  that records the field as `"***"` on both sides, and that revision cannot be
  restored. Scout documents omit hidden, encrypted and masked fields entirely.
  `save_to_redis` stores encrypted fields as the same table/column-bound
  envelope as the SQL column and `get_from_redis` decrypts them; hashes written
  by earlier versions with plaintext in those fields fail closed on read and
  must be rewritten. Masked and hidden values keep their database
  representation in Redis hashes and the query cache, like the SQL column.
  Audit rows, search documents and events written by earlier versions are not
  rewritten; purge or reindex them if they may contain plaintext.
* `SecretString` never serializes its plaintext. Its SQLx codec encrypts and
  decrypts the column. `Serialize` emits an authenticated `RULLST:v2` envelope
  under the configured key, bound to a serde-specific context (a SQL-column
  envelope is not accepted), and fails when no key is configured;
  `Deserialize` decrypts such an envelope through the current key or keyring
  and still accepts any other string as plaintext input. The envelope binds
  only the key, not a model, field or owner, so that `Deserialize` is for
  trusted stores: given client input, it would turn an envelope exposed for
  one record into another record's secret. Fields filled from requests use
  `#[serde(deserialize_with = "rullst_orm::privacy::deserialize_plaintext_secret")]`
  (or `deserialize_optional_plaintext_secret`; v13 API), which
  reject any `RULLST:` value without decrypting it. Generated `to_json()`
  and search projections serialize it (also when nested) as `"***"`, and
  `SecretString`/`Option<SecretString>` model fields are audited, excluded and
  change-tracked like `#[orm(masked)]` fields. A plain `#[derive(Serialize)]`
  on a model therefore emits the envelope; call `reveal_audited()` for
  deliberate exposure. Each write encrypts a `SecretString` column with a
  fresh nonce, so generated builder filters, ordering and grouping on it
  (including `where_<column>` helpers) fail with `Validation` instead of never
  matching, and `pluck_string`/`pluck_i32` reject it rather than return
  envelopes. An explicit `select` of the column remains available because the
  codec decrypts it while decoding the model.

### 5.3. Generated Relationship Contract

* An omitted `foreign_key` defaults to a lowercased model name plus `_id`:
  `belongs_to` reads `<related model>_id` from the declaring model (`post_id`
  for `belongs_to = "Post"`), while `has_one`/`has_many` and the owner side of
  `belongs_to_many` match `<declaring model>_id` on the other table. Models
  whose names are not single words usually need an explicit `foreign_key`.
  `local_key` (this model's matched key, default `id`) applies to `has_one`,
  `has_many`, `morph_one`, `morph_many` and `belongs_to_many`; `related_key`
  (the related model's key) applies to `belongs_to`, `belongs_to_many` and
  `morph_to`. Either option on another relation fails compilation instead of
  being ignored.
* A relation key may be nullable (`Option<T>`, such as a nullable foreign
  key) on either model; generated loaders compare its inner value. A `None`
  key matches no row, like SQL `NULL`: the lazy loader returns `None` or an
  empty list without a query, an eager load assigns `None` (or `Some(vec![])`
  for a to-many relation) to such a parent, and a related row whose key is
  `None` belongs to no parent. The `morph_to` id field stays non-optional.
* SQLx models may declare `morph_many`, `morph_one`, and one or more explicit
  typed `morph_to` targets. A polymorphic relation requires
  `morph_name = "..."` (`name` remains a legacy alias).
* `morph_to` fails macro expansion unless the source has a persisted bindable
  `<morph_name>_id` field and a persisted `String` discriminator named
  `<morph_name>_type`. `foreign_key` may override the ID field and
  `related_key` may override the target key.
* The discriminator stores the Rust target model name. Lazy loading returns
  `None` for a different target; eager loading batches each declared target and
  never guesses an undeclared runtime type. Target models used in eager inverse
  loading must implement `Clone`.
* Each eager load (`has_many`, `has_one`, `belongs_to`, `morph_many`,
  `morph_one`, `morph_to` and the related query of `belongs_to_many`) issues
  one query for the whole parent batch. When that query still carries the
  global row cap, it fetches one row beyond the cap and fails with a
  `Validation` error if the cap would truncate it, so no parent silently
  receives an empty or partial relation. A constrained eager load that sets an
  explicit smaller `limit(n)` (applied to the whole batch) or
  `unsafe_unlimited()` is honored as written. A to-many eager load
  (`has_many`, `morph_many`, `belongs_to_many`) assigns `Some(vec![])` to a
  parent without related rows, so `None` always means "not loaded".
* An eager `belongs_to_many` load hands each parent its related rows in the
  order of the related query, so the `order_by` of
  `with_<relation>_constrained` applies as it does to the lazy
  `<relation>_constrained` loader; a related row linked by several pivot rows
  appears once per pivot row. Without an `order_by` the order is unspecified.
* Every parent receives the related rows it shares with other parents (one
  `belongs_to` parent of many children, a non-unique `local_key`, or duplicated
  parent rows). The shared value is cloned for every such parent but the last;
  when the related model does not implement `Clone`, a shared row fails the
  load with a `Validation` error instead of leaving a parent empty.
* The relation's ownership predicate (foreign key, morph id/type pair or
  pivot key) forms its own `AND` group before a lazy `<relation>_constrained`
  or eager `with_<relation>_constrained` modifier runs, like the tenant and
  model-wide scopes, so an `or_where` in the modifier cannot return another
  parent's rows.

### 5.4. Tenant Scope Contract

* A SQLx model declaring `#[orm(tenant_column = "tenant_id")]` must have a
  persisted `String`, `i32`, `f64`, or `bool` tenant field. The derive rejects a
  missing or unsupported field type.
* Generated queries fail closed when called outside `with_tenant(...)` and bind
  the active tenant inside the scope, converted to the tenant field's type; a
  context of another type fails with `Validation` for reads and bulk deletes
  exactly as for mutations, instead of reaching a predicate that MySQL would
  compare numerically across tenants. Generated full/partial updates and
  instance delete/restore paths reject a model from another tenant.
* The generated tenant predicate, the soft-delete filter and the
  `chunk_by_id` keyset name their column with the model's table
  (`<table>.<column>`), so a join with a table that has the same columns, such
  as a tenant-scoped or soft-deletable `belongs_to_many` pivot, cannot make
  them ambiguous. A model-wide `global_scope` is application code and
  qualifies its own columns.
* `Model::unscoped()` is the explicit global escape hatch. Deciding who may use
  it, deriving tenant identity from authenticated state, and database-level RLS
  remain host responsibilities.
* SQLx builders keep offset-based `chunk(...)` for compatibility and expose
  fallible `chunk_by_id(...)`/`chunk_by_id_with_tx(...)` for stable ascending
  keyset traversal over the generated `i32` primary key. This prevents deletes
  of processed rows from shifting later rows behind an offset; it is not a
  database-server cursor or a universal cross-shard snapshot. Without an
  `order_by`, `chunk(...)`/`chunk_with_tx(...)` order their pages by
  `<table>.id`, because SQL gives consecutive offset queries no stable order
  (a PostgreSQL synchronized scan, for example, can start mid-table). An
  explicit `limit(n)` caps the rows every traversal hands to its handler in
  total (the implicit global row cap does not), and an explicit `offset(k)`
  is where `chunk(...)` starts and how many rows `chunk_by_id(...)` skips
  before its first page.
* A model delete with marked `cascade_soft_delete` has-one/has-many relations
  runs parent and direct-child mutations in one transaction. An existing
  explicit or task-scoped transaction is reused; otherwise `delete()` opens,
  commits, or rolls back its own transaction. The children are selected with
  the related model's tenant scope but without its `global_scope`, so a
  child hidden by that model-wide filter is trashed with its parent too.
  Recursive descendant/cycle traversal remains a separate contract. The related model must itself use
  soft deletes (a `deleted_at` field or `#[orm(soft_delete)]`): a cascade into
  a model without them fails to compile (no method
  `__rullst_cascade_soft_delete_with_tx`, reported at the relation field)
  instead of permanently deleting the children of a restorable parent. A
  policy-protected child cannot be authorized in bulk, so its cascade fails
  closed with `Error::Validation` and rolls the parent delete back; delete
  such children individually first.
* Generated `#[orm(auditable)]` instance `save()`/`delete()` operations (and
  `restore()`/`force_delete()`, recorded as `restored`/`force_deleted`) write
  their bounded audit entry through the same explicit, implicit, or task-scoped
  transaction as the model mutation. Audit write errors fail the mutation and
  roll its transaction or savepoint back; direct `log_audit` calls also honor a task-scoped
  transaction. Every recorded mutation requires an `AuditContext` naming a
  validated user, service, or system principal; the record also carries the
  optional correlation identifier and derives its typed tenant key from the
  active `with_tenant(...)` scope. The host remains responsible for deriving
  both contexts from authenticated authority rather than client assertions.
  An auditable `save()` reads the pre-image of its diff inside its transaction
  or savepoint with `FOR UPDATE` on PostgreSQL and MySQL/MariaDB, so a concurrent writer
  cannot change the row between that read and the `UPDATE`. The
  old side of a `deleted`, `force_deleted` or `restored` entry is likewise
  the persisted row read the same way just before the statement, not the
  caller's possibly edited or stale handle. These reads, the
  revision-restore lookup, the row `restore()` re-reads and the
  `belongs_to_many` pivot query run within `Orm::set_query_timeout`, like the
  other generated statements.
* `create_audit_table` creates the v2 schema and adds its columns to a legacy
  table without presenting legacy rows as v2 evidence. On MySQL/MariaDB a new
  table (or a newly added `restore_patch` column) stores `old_values`,
  `new_values` and `restore_patch` as `LONGTEXT`, because `TEXT` (64 KiB)
  cannot hold the bounded 5 MiB payloads. An existing table is never altered
  implicitly; while those columns are still `TEXT`, the call logs a warning
  naming the reviewed `ALTER TABLE ... MODIFY ... LONGTEXT` migration. JSON payloads are
  bounded and recursively mask sensitive names for create, update, and delete.
  The reverse patch records only the presence of a sensitive key, including a
  nested JSON key that an update adds or removes, and such an operation is not
  restorable. A reverse patch that would exceed its depth (64), operation
  (4,096) or 5 MiB size bound is omitted: the update and its audit diff are
  still recorded, and that revision cannot be restored. Audit/debug output does
  not expose principal, tenant, correlation, reason, or payload values.
* An auditable model exposes `restore_revision(audit_id, reason)` and its
  caller-owned transaction variant. Only a bounded v2 update patch for the
  exact model, ID, and active tenant is eligible. The current row must still
  match the revision's recorded post-state; PostgreSQL and MySQL/MariaDB also
  lock that row during restoration. A successful restore is a compensating
  audited update referencing the restored audit ID and reason. Legacy,
  create/delete, oversized, stale, malformed, cross-tenant, or redacted-field
  revisions fail closed. Bulk builders still do not synthesize per-row history,
  and durable external export remains an explicit outbox/application contract.

### 5.4.1. Transactional partial-update candidate (source admitted)

* `update_partial().save()` and its new explicit `save_with_tx(...)` variant
  merge selected typed values into the current persisted row: a direct call in
  its own transaction, `save_with_tx` and a call joining a task-scoped
  transaction in one savepoint of that transaction.
  PostgreSQL and MySQL lock that row with `FOR UPDATE`; SQLite retains its
  transaction/locking semantics and can reject contended read-to-write upgrades.
  Missing rows and cross-tenant model handles fail before mutation.
* The merged model uses the normal generated save lifecycle, including policy,
  hooks, observers, encrypted fields, atomic audit entries and post-commit
  cache/Scout/observer effects. This is a logical partial change implemented
  through `save()`: a full-row `UPDATE`, or, for a model with a `RowSnapshot`
  field, an `UPDATE` of the patched columns whose value differs from the
  locked row (none: no `UPDATE`). Existing
  model hooks can transform that candidate under the normal save contract:
  the loaded row runs `after_fetch` before the patch is merged, as `find()`
  would return it, and `restore_revision` runs it on the restored row before
  saving. Both run inside the borrowed transaction, where reentrant ORM access
  fails closed.
* The caller's object is replaced with the fresh merged model only after the
  operation succeeds. A direct save waits for its transaction commit; an
  explicit or task-scoped save reflects the transaction's tentative state, so
  the caller must discard/reload it if the enclosing transaction rolls back.
  A `PostCommit` failure does not undo a durable direct save. An ambiguous
  database commit error requires reconciliation rather than blind replay.
* An empty builder remains a no-op. A failed policy, hook, SQL write or audit
  rolls back the operation's transaction or savepoint and discards its pending
  effects; if
  that rollback fails too, the returned `DatabaseError` names both errors. This
  allows a managed outer transaction to catch that failure and continue.
  Strict post-commit timing requires `Orm::transaction` or the owned direct
  path; a raw SQLx transaction retains the documented observation limitation.
* Unselected persisted values and relation fields in the caller's object are
  refreshed from the database representation. Unsubmitted edits on that object
  do not become an implicit patch. This is not an expected-version comparison:
  callers needing conflict rejection must still supply their domain revision
  contract. Local SQLite/PostgreSQL/MySQL, cancellation, cache/Scout and
  extracted-facade journeys pass. Full hosted workspace/platform/package
  source admission passed in PR #236.

### 5.5. Process-Local Post-Commit Contract

* A nested `Orm::transaction` (called while another managed or task-scoped
  transaction is active on the same task) does not open a second pooled
  transaction. It opens a SQLx-tracked savepoint on the active transaction and
  passes the same shared handle to its closure. An `Err` rolls back only to
  that savepoint and is returned unchanged; a success releases it, so the
  nested work commits or rolls back with the outer transaction. Its
  `after_commit` callbacks are promoted to the outer commit boundary only on
  success. Dropping an unfinished nested future rolls its savepoint back.
  The returned future is `Send` for `Send` results and errors, so it can be
  nested in a transaction closure or spawned. Holding the shared handle's lock
  across a nested call deadlocks, as it does for generated model methods.
* Savepoints on one connection close in LIFO order. Sibling nested
  transactions started concurrently on one task take turns: each holds its
  level's turn from `SAVEPOINT` until its release or rollback, while a
  transaction nested inside it uses its own level and never waits for it.
  Plain statements from a sibling future are not serialized and run inside
  whichever savepoint is open. A savepoint left open (a deeper level still
  open at release, a failed release/rollback, or a nested future cancelled
  while the connection was busy) never commits partial work: the enclosing
  savepoint rolls back instead of releasing, a managed transaction rolls back
  and returns an error instead of committing, and the ORM pool closes a
  connection returned while SQLx still reports an open transaction.
* A managed transaction belongs to the task that runs its closure. Work
  started with `tokio::spawn` or on another thread does not inherit it: its
  statements commit on their own, also when the transaction rolls back.
  Concurrent work of one transaction uses `tokio::join!`. Since 13.1.0-rc.2
  `Orm::ensure_in_transaction` returns `Validation` when no managed
  transaction is active on the current task and sends no statement, so code
  that must be atomic with its caller can require one.
* The database can end the whole transaction because one statement failed.
  MySQL/MariaDB roll back a deadlock victim (error 1213) and MariaDB 11.6.2
  and later a snapshot conflict (1020); a lock wait timeout (1205) undoes only
  its statement unless `innodb_rollback_on_timeout` is on. SQLite does it for
  `ON CONFLICT ROLLBACK`, a full disk or an I/O error. Since 13.1.0-rc.2 a
  closure that ignores such an error cannot go on: the next ORM call fails
  with `DatabaseError` instead of committing on its own, and
  `Orm::transaction` returns that error instead of `Ok` and discards its
  `after_commit` callbacks. A deadlock is recognized by its error number: a
  trigger that signals SQLSTATE 40001 leaves the transaction open.
* Once the server has already ended the transaction, whether it rolled it back
  or committed it (MySQL/MariaDB do for DDL), every application gets the
  error, because later statements would be stored on their own; where the
  database stores nothing of the transaction, 13.0's `Ok` stays unless
  transactions are strict.
* PostgreSQL refuses every statement after any error and answers `COMMIT` with
  a rollback. Later saves, deletes, restores and nested transactions in the
  closure fail before they are sent. Each would open a savepoint in the
  closure's transaction, and when a `SAVEPOINT` fails, SQLx also rolls back
  the transaction around it, so later statements would commit on their own.
  `Orm::raw`, `execute_query!` and `dispatch_executor!` still send
  their statement, which PostgreSQL refuses unless it is a
  `ROLLBACK TO SAVEPOINT`, which repairs the transaction, or ends it. With
  strict transactions `Orm::raw` refuses the latter.
  A transaction that SQLx rolled back for a savepoint opened on the shared
  handle fails for every application too. A closure that ignores the error and
  returns `Ok` gets `Ok`, as in 13.0, and since 13.1.0-rc.2 a warning. With strict transactions
  (`[app] behavior = "13.1"`, `OrmConfig::with_strict_transactions(true)` or
  `Orm::set_strict_transactions(true)`; off by default) it gets
  `DatabaseError`, which names the constraint or SQLSTATE and the ways to go
  on after an expected error: a nested `Orm::transaction` or `ON CONFLICT`.
  An error rolled back with a savepoint (a nested `Orm::transaction`) leaves
  the transaction usable on every database.
* Strict transactions also make `Orm::raw` return `Validation` for `COMMIT`,
  `ROLLBACK`, `END`, `ABORT`, PostgreSQL's `PREPARE TRANSACTION` and, on
  MySQL/MariaDB, `BEGIN` and `START TRANSACTION` inside a managed transaction,
  before sending them; that transaction then refuses later ORM calls and rolls
  back even if the closure returns `Ok`. The statement is found behind
  comments (nested on PostgreSQL, `#` and `/*! */` on MySQL/MariaDB) and in
  each statement of a SQLite text. Savepoint statements and MariaDB's
  `BEGIN NOT ATOMIC` stay available. Without the switch such a statement runs
  as in 13.0, with one warning for each transaction, whose later statements
  are no longer checked.
* A transaction is checked only after one of its statements failed, at two
  round trips on MySQL/MariaDB (for `HY000` errors and SQLSTATE class 40; a
  deadlock needs none) and one on SQLite and PostgreSQL, where an aborted
  transaction is asked again before each later call that the ORM refuses
  itself. The `#[rullst_orm::test]` sandbox has the same checks.
* `execute_query!` and `dispatch_executor!` receive an SQLx query, whose text
  SQLx does not let them read, so they send transaction control even when
  transactions are strict. A strict transaction whose closure used one of them
  therefore asks the database once more before its commit whether the
  transaction is still open (two round trips on MySQL/MariaDB, one elsewhere).
  If a `COMMIT`, a `ROLLBACK` or, on MySQL/MariaDB, DDL has ended it, the call
  returns `DatabaseError` instead of `Ok`; later statements may already be
  stored on their own. The ORM's own calls and transactions that are not
  strict have no such cost.
* On MySQL/MariaDB the DDL of a migration with `within_transaction()` commits
  the runner's transaction, which looks the same as a lost one. Such a
  migration is therefore exempt from that question, and an error its `up()`
  or `down()` ignores counts only if it is a deadlock (1213) or a snapshot
  conflict (1020). A `COMMIT` or `ROLLBACK` it sends through the two macros is
  not reported there, even if work before it was lost. A migration without
  `within_transaction()` that opens its own `Orm::transaction` is not exempt:
  with strict transactions, DDL through a macro in it returns the error.
* Not detected, with strict transactions either: transaction control sent with
  SQLx on the shared handle, and `COMMIT AND CHAIN` or `ROLLBACK AND CHAIN`
  through the two macros, which leave a new transaction open; an error of
  a statement run with SQLx on the shared handle that is never converted to
  `rullst_orm::Error`; a lock wait timeout on MariaDB with
  `innodb_rollback_on_timeout` on (MariaDB still reports an open transaction);
  and, until a later statement fails, statements that commit implicitly or
  from inside, such as DDL through `Schema` or `Orm::raw` and
  `SET autocommit = 1` on MySQL/MariaDB, a compound statement or a `CALL`.
  After a deadlock, a statement run with SQLx on the shared handle still
  commits on its own, also when `Orm::transaction` then returns the error.
  Transactions from `Orm::begin_transaction`, which the caller ends, are not
  checked; use `Orm::transaction` for these guarantees.
* Dropping `Orm::begin_transaction`, `Orm::transaction` or a generated
  `save()`/`delete()` while its `BEGIN` waits for the server (a disconnected
  client, a timeout layer, a `select!`) never returns the connection to the
  pool inside a transaction. On PostgreSQL and MySQL/MariaDB the `BEGIN`
  round trip runs in its own Tokio task, which finishes it and rolls back the
  transaction nobody received; acquiring the connection stays cancellable.
  SQLite's driver already rolls back an unacknowledged `BEGIN`. The release
  hook still reads only SQLx's transaction depth: SQLx does not expose the
  server's transaction status, and querying it would add a round trip to
  every release. Rullst requires SQLx 0.9.1, whose PostgreSQL driver counts
  the transaction before sending `BEGIN`, so a direct `Pool::begin` on
  PostgreSQL is covered too. SQLx's MySQL driver does not yet, so on
  MySQL/MariaDB the transactions Rullst opens itself begin the same way, in
  their own task: the entry points above, Nexus record create, update,
  delete, batch actions and webhook retries, Studio's data-browser row
  edits, Capital's `SqlQuotaStore`, `SqlWebhookReplayStore` and
  `SqlStripeEventInbox`, Connect's MySQL `SqlChallengeStore`, Auth's MySQL
  session registry and AI's `SqlChatMemory`. Application code that calls
  `Pool::begin` or `begin_with` on a MySQL pool itself remains exposed; use
  `Orm::begin_transaction` or `Orm::transaction` there, and
  `SqlQuotaStore::begin` or `SqlWebhookReplayStore::begin` on the pool of a
  Capital store. A second limit of
  SQLx's MySQL driver (0.9.1): a statement dropped inside a transaction while
  the server answers its first preparation on that connection leaves the
  driver unable to read the answers it still owes, and SQLx's release ping
  waits for them with no time limit. In a measurement on MySQL 8.4.13 the
  pool had not freed its slot after 30 s; the slot is expected to be freed
  when the server or a proxy closes the connection (for the server,
  `wait_timeout`), which was not measured. A pool created by `Orm::init*`
  bounds this: on MySQL/MariaDB its release hook first reads the answers
  still owed to a returning connection and closes the connection when the
  server has sent nothing for 5 s while answers are still owed (the server
  rolls back the transaction of a closed connection); the pool opens a new
  one when it is needed. A connection with nothing owed reads nothing, so the
  hook adds no round trip. Answers that keep arriving are read to the end as
  before, so the rest of a large result that a dropped stream left unread is
  still read and the connection reused (in a measurement, 12.3 s for a
  9-million-row result). A connection whose server stays quiet for 5 s (a
  statement still running, a long rollback) is closed instead of reused: a
  statement the application cancelled that is still running after 5 s then
  has its connection closed, so the server may abort it; the application
  never saw its result either way. Since 13.1.0 the pools that Capital's
  `SqlQuotaStore::connect` and `SqlWebhookReplayStore::connect` and AI's
  `SqlChatMemory::connect` open have the same hook. A MySQL pool the
  application creates itself, also one passed to a store's `from_pool`,
  Connect's `SqlChallengeStore::open` or Auth's session registry, keeps SQLx's
  unbounded wait unless it is given such a hook. A statement still in the
  connection's statement cache is not affected.
* A generated `stream()` running on a managed or task-scoped transaction keeps
  that transaction locked between rows until it is consumed or dropped. While
  it is open, every other generated ORM call, `Orm::transaction` and
  `Outbox::enqueue` on that transaction fails with `Validation` instead of
  waiting for the lock (the query timeout does not cover that wait).
* `Orm::transaction` and direct generated model `save()`/`delete()`/
  `restore()`/`force_delete()` operations own a post-commit callback scope. `after_commit` callbacks registered within
  it run only after SQLx confirms commit and are discarded on rollback. When no
  managed transaction is active, `after_commit` executes immediately for an
  already committed/autocommit operation. `#[rullst_orm::test]` runs its body
  in such a scope too and never commits it, so the observers, cache, Redis
  and Scout effects of sandboxed writes are discarded with the rollback.
* Generated observers retain synchronous lifecycle callbacks such as
  `creating`, `created`, and `saved` for mutation validation. The separate
  `committed(ModelCommittedEvent)` callback receives an owned snapshot after
  the managed commit; it omits hidden fields and carries `"***"` for encrypted
  and masked fields. Generated Redis invalidation/pub-sub
  and Scout projections use this same post-commit boundary.
* Builders add `with_trashed()` (include trashed rows) and `only_trashed()`
  (only trashed rows). A model without soft deletes has no trashed rows, so
  its `only_trashed()` fails reads, counts, plucks and `delete_all()` with
  `Validation` instead of treating every live row as trashed; a directly set
  `only_trashed` field matches no row. `with_trashed()` changes nothing there.
* Only `delete()`, `restore()` and `force_delete()` change the soft-delete
  marker of an existing row. Generated `save()` leaves that column out of its
  `UPDATE` (an `INSERT` still writes it), so a handle loaded before `delete()`
  cannot undelete the row and bypass `can_restore`, the `restored` audit and
  the restore observers. An auditable save copies the stored marker into the
  handle before recording its diff, and `update_partial()` rejects a
  soft-delete value with `Validation`.
* `force_delete()` and `restore()` check the tenant and their policy
  (`can_force_delete`/`can_restore`) before the transaction, then run in a
  savepoint of a task-scoped transaction, or in a transaction of their own. `force_delete()` runs the `before_delete`/`after_delete` hooks,
  the `deleting`/`deleted` observers and the same post-commit cache
  invalidation, Redis `deleted` event, `committed(Deleted)` and Scout removal
  as `delete()`; it does not cascade to `cascade_soft_delete` relations.
  `restore()` re-reads the restored row, runs the `updated`/`saved` observers
  with it and registers the update effects of `save()` (cache invalidation,
  Redis `updated`/`saved` events, `committed(Updated)`, Scout re-index). It
  runs no save hooks or `saving`/`updating` observers because it writes only
  the soft-delete column. Its `UPDATE` matches only a trashed row, so
  restoring a missing or live row is a no-op; likewise the soft-delete
  `UPDATE` of `delete()` matches only a live row, so deleting a trashed row
  again keeps its deletion time and fails like a missing row.
* A `save()` update, `delete()` or `force_delete()` whose by-ID statement
  matches no row (for example a row deleted since its handle was loaded)
  fails with `RecordNotFound`, or with the tenant-scope `Validation` error on
  a tenant model, instead of reporting success; it rolls its transaction or
  savepoint back,
  so no post-mutation observer, hook, audit entry or post-commit effect runs.
  `restore()` of a missing row remains a no-op, also on tenant models. When
  the COMMIT of a direct `save()` (or the savepoint release of `save_with_tx`)
  fails, the handle's `id` is restored like on any other failure, so a retry
  inserts again; an ambiguous commit error still needs reconciliation.
* Savepoint-scoped generated saves/deletes and revision restores collect their
  callbacks in a nested scope. The callbacks are promoted to the enclosing
  commit boundary only after that savepoint succeeds, so catching a failed
  mutation cannot leak a later `committed` effect.
* Every `save_with_tx` (and a `save()` joining a task-scoped transaction), not
  only an auditable one, runs in a savepoint of the caller's transaction. A
  failed policy, hook, observer or SQL write rolls that savepoint back and
  restores the model's `id`, so a caller that catches the error and commits
  does not persist the failed write. A direct `save()` owns its transaction
  and needs no savepoint.
* Likewise a direct `delete()`, `force_delete()`, `restore()`,
  `update_partial().save()`, `restore_revision()` and auditable `save()` owns
  its transaction, which a failure rolls back as a whole, and opens no
  savepoint (since 13.1.0-rc.2; before, each also opened one inside that
  transaction: two more round trips per call, four for `update_partial()` and
  `restore_revision()`). Joining a caller's transaction, each opens one
  savepoint; the save inside `update_partial()` and `restore_revision()`
  writes in it without a second one. Results, rollback and errors are
  unchanged, except that when both the operation and its rollback fail, the
  message names the transaction rollback instead of a savepoint rollback.
* Since 13.1 a direct `save()` that sends one statement can run it without
  `BEGIN`/`COMMIT`, so the statement commits on its own and the save records
  no `rullst.orm.transaction.begin` span. That needs the application's opt-in
  (`Orm::set_single_statement_save(true)`, `OrmConfig::with_single_statement_save`
  or `[database] single_statement_save = true`, off by default; since
  13.1.0-rc.2, as 13.1.0-rc.1 took the query timeout alone as the switch, so
  a 13.0 application that turned the timeout off keeps its transactions;
  `[app] behavior = "13.1"` does not turn it on), a model that is not auditable and declares no `before_save`/`after_save` hook
  and no policy, no registered observer, the query timeout off
  (`Orm::set_query_timeout(0)`;
  it is 30 seconds by default, and a statement that times out keeps running
  on the server, where only a transaction undoes it), and an insert, a
  full-row update, or a tracked update that writes every tracked column of a
  model without `#[orm(db_default)]` or soft-delete columns; a tracked update
  that reads the row back keeps its transaction. A rejected statement
  persists nothing and restores `id` and the snapshot as a rollback does,
  with the same error, and post-commit callbacks run after the statement
  under the same `PostCommit` contract. That includes a statement rejected
  only when it commits, after an insert returned its `id` (a deferred
  constraint; on a SQLite rollback journal, a reader that outlasts the busy
  timeout): the insert is read to its end before the `id` is used. Two
  outcomes differ from a transaction: an insert decodes its `id` from the
  statement's result, so a table whose `id` column contradicts the model's
  `i32` key (another type, `NULL`, or a value past `i32::MAX` on SQLite)
  keeps the inserted row when `save()` returns the decode error; and a save
  whose future is dropped after its statement was sent may still persist, as
  a dropped `COMMIT` may.
* Every queued callback is attempted. A failure is returned as `PostCommit`,
  whose contract explicitly means the database mutation is already durable.
  Applications must not retry the database mutation blindly from this error.
* A caller-owned raw SQLx transaction passed to `save_with_tx` or
  `delete_with_tx` does not expose its later commit/rollback decision to the
  ORM. Use `Orm::transaction` for the strict process-local boundary.
* These callbacks do not survive process failure and provide no retry,
  idempotency or cross-node delivery. Use the explicit durable outbox below
  for an irreversible or externally delivered effect; it is not enabled
  automatically by a generated observer.

### 5.6. Durable Transactional Outbox Contract

* `Outbox::enqueue` accepts only a currently managed `Orm::transaction` and
  writes `rullst_outbox` through that same transaction (for a nested call,
  through the outer transaction's savepoint). A domain rollback also
  removes the event. `enqueue_with_tx` provides the equivalent explicit path
  for a caller-owned SQLx transaction. No implicit independent commit is
  permitted.
* `(stream, event_key)` is the database uniqueness boundary. Replaying the same
  key, exact event kind and JSON-equal payload (object key order is not
  content) returns the existing `i64` identifier,
  including a key committed by a concurrent enqueue after the caller's read
  snapshot (MySQL/MariaDB read it back with a locking `FOR UPDATE` read, as
  InnoDB's default `REPEATABLE READ` would hide it from a plain `SELECT`);
  reusing the key with different content fails closed with an error that
  does not echo the stream or key. `stream`, event key,
  event kind and worker identifiers use a bounded ASCII grammar, and serialized
  payloads are limited to one MiB. Streams, event keys and claim tokens compare
  case-sensitively on every backend; MySQL/MariaDB declare those columns
  `CHARACTER SET ascii COLLATE ascii_bin`, and `Outbox::install` converts an
  existing MySQL/MariaDB table whose key columns use another collation.
* PostgreSQL, MySQL/MariaDB and SQLite share the outbox state machine. A claim
  increments attempts and receives a random token plus a bounded lease. Only
  that token may acknowledge or fail the event; expiration permits another
  worker to reclaim it. Failure schedules a bounded retry or moves the event to
  `dead_letter` at the configured attempt limit, including a worker that dies
  while holding its final lease. `claim_next`, `acknowledge` and `fail` are
  independent lease operations that commit on their own connection; inside an
  active `Orm::transaction` they return `Validation` instead of committing
  before, and regardless of, the handler's work. Acknowledge after that work
  has committed.
* A claim takes the lowest eligible id of its stream: a pending row available
  now or a processing row whose lease expired, below the attempt limit. First
  it moves every row of the stream at the attempt limit to `dead_letter`
  (pending rows not yet available included). Each of its statements fixes the
  stream and one status, so with the claim indexes `rullst_outbox_claim_idx`
  `(stream, status, id)` and `rullst_outbox_attempts_idx`
  `(stream, status, attempts)` it does not read the stream's delivered or
  dead-lettered rows. `Outbox::install` creates them since 13.1.0, on an
  existing table too; a table without them (installed by 13.0, before
  `Outbox::install` runs again) gives the same claims more slowly. On
  PostgreSQL and MySQL/MariaDB a claim skips rows locked by a concurrent
  claim; when it finds a lease-expired row and then claims a pending row
  with a lower id, it keeps the expired row locked until it commits, so a
  concurrent claim passes over that row in that moment. MySQL honours the
  index hint of the claim statements from 8.0.20; on 8.0.13 to 8.0.19 claims
  are the same but may read the delivered history, as before 13.1.0.
* On MySQL/MariaDB, a claim since 13.1.0 finds its rows with a plain read
  outside a transaction and locks rows only by primary key, checking them
  again under the lock. It takes no range lock, the claim itself waits for
  no row, and the move to `dead_letter` waits for rows in id order, so
  workers of the same version do not deadlock. That move commits before the
  claim, at most 500 rows at a time; PostgreSQL and SQLite do both in one
  transaction. A claim looks at no more than 512 of the lowest eligible rows
  of each status: when other transactions hold all of them, it returns `None`
  although a free row may follow, and a later claim finds it.
* The lease a claim returns starts when the row is claimed, after exhausted
  rows were moved to `dead_letter`.
* On MySQL/MariaDB, InnoDB can still choose a claim, acknowledgement or
  failure as a deadlock victim (error 1213, SQLSTATE `40001`) and roll it
  back, for example beside a worker of an earlier version or an application
  transaction that locks outbox rows. Since 13.1.0 `claim_next`, `acknowledge`
  and `fail` run it again up to three times, after a random pause of 5 to 50
  ms that doubles for each retry, and return the error after the third retry;
  the rolled-back attempt changed nothing. Other errors, and every error on
  PostgreSQL and SQLite, are returned at once.
* Delivery is **at least once**, not exactly once. A worker may perform its
  external effect and crash before acknowledgement, so consumers must use the
  stable stream/event key as their own idempotency key. Ordering across retries
  or concurrent workers is not guaranteed.
* `Outbox::install` is an explicit setup/test convenience and never runs at
  startup. `OutboxMigration` puts the same schema under the built-in reviewed
  migration lifecycle. The ORM does not infer tenant authorization from
  `stream`, automatically serialize model observers, dispatch HTTP webhooks,
  purge delivered rows or promise cross-database transactions.

### 5.7. Generated Redis Query Cache Contract

* The optional `redis` feature enables `.remember(seconds)` for generated SQLx
  reads. `Orm::init_redis_with_namespace(url, application_namespace)` is the
  recommended initializer when a Redis database is shared; the compatibility
  `init_redis(url)` initializer uses the literal namespace `default`.
* Versioned SHA-256 cache keys bind the validated application namespace, a
  partition, table, generated SQL, and typed bindings. A model with a
  `tenant_column` partitions its entries by an opaque digest of the active
  tenant scope (`global` outside `with_tenant`); any other model keeps one
  `global` copy whatever tenant scope its reads run in. Raw tenant
  identifiers are not emitted in keys.
* Generated reads always bypass Redis inside explicit and task-scoped database
  transactions, so cached state cannot replace the transaction's own view.
  `remember(0)` is invalid. Outside transactions, explicitly requesting cache
  without initializing Redis fails closed as a configuration error; transport
  failures and corrupt cached values fail open to the authoritative database,
  whose result replaces the entry. Only a JSON array whose rows all decode and
  decrypt is a hit: `null`, an object or a row whose encrypted or
  `SecretString` field no longer decrypts (for example after key retirement)
  is a miss, not an empty result or an error.
* Cache writes occur only after a successful database read and retain encrypted
  model fields as ciphertext; `SecretString` fields are cached as serde
  envelopes and decrypted on a cache hit, and a result that cannot be
  serialized (for example without an encryption key) is not cached. Each
  generated cache write also records its key in a per-namespace/tenant/table
  Redis sorted set, scored by the entry's expiry time on the Redis server
  clock, in the same `EVAL` script; that script first prunes members whose
  entries already expired and extends the set's TTL to the longest entry TTL,
  so the index holds only entries stored within the last TTL window.
  Generated model `save()`/`delete()`/`restore()`/`force_delete()` operations
  invalidate the table's `global` partition and, for a
  tenant-scoped model, the partition of the tenant active at the write, only
  after commit (the tenant is captured when the callback is registered, so a
  `with_tenant` scope that ended inside the transaction closure still has its
  keys removed). An `unscoped()` read of a tenant-scoped model inside another
  tenant's `with_tenant` scope is cached in that scope's partition and is not
  refreshed by other tenants' writes before its TTL. Invalidation prunes
  expired members without counting them, then removes each index's live
  members in batches of 500 and `UNLINK`s their keys (at most 10,000 per
  write); they never `SCAN` the Redis keyspace, so their cost does not grow
  with unrelated keys in a shared database. Beyond the cap the write reports
  `PostCommit`, the remaining keys stay indexed for the next write, and the
  generated `orm:events:*` publication still happens. Keys are versioned
  (`rullst:orm:cache:v4:`); entries written by earlier versions are never
  read again and expire through their TTL, and during a rolling upgrade a
  write from an instance on the other version does not invalidate this
  version's entries before their TTL. A transaction rollback preserves
  existing entries. The scripts address keys they were not passed
  and are therefore outside Redis Cluster, like the rest of this contract.
  Raw SQL, bulk builders, caller-owned raw transactions and writes from other
  processes cannot be inferred. Callers must retain a defensive TTL and treat
  Redis cluster/failover and durable invalidation delivery as separate
  application contracts.
* Generated `save_to_redis`/`get_from_redis`/`increment_redis_field` model
  hashes use `rullst:orm:hash:v1:<namespace>:<scope>:table-<digest>:<id>`
  keys, binding the application namespace, an opaque digest of the model's
  tenant (or `global`) and of the table. For a tenant model all three require
  `with_tenant(...)` with the tenant field's type, `save_to_redis` rejects a
  handle from another tenant, `get_from_redis` rejects a decoded hash whose
  tenant differs and the tenant column cannot be incremented; another tenant
  simply misses. 12.0 and 12.1 stored every hash under the shared key
  `orm:<table>:<id>`. For a model without a tenant scope, `get_from_redis`
  reads that key when the namespaced hash is missing, and the next
  `save_to_redis`/`increment_redis_field` atomically moves it to the namespaced
  key (an existing namespaced hash wins and the stale legacy hash is removed),
  so data migrates lazily. A tenant model never reads, moves or deletes the
  legacy key, which every tenant shared; its hashes are migrated explicitly
  (see the Redis guide). The `orm:events:*` pub/sub channel
  names are unchanged and not namespaced, so subscribers keep working; use a
  dedicated Redis database when applications must not observe each other's
  events.

### 5.8. Polyglot Persistence Boundary

* Optional persistence adapters are disabled by default and selected one at a
  time with `turso` or `surrealdb`; the umbrella crate exposes
  matching `orm-*` features. 13.0 removed the `polyglot` and `orm-polyglot`
  aggregates, which enabled every adapter at once. 13.0.0-alpha.5 removed the
  MongoDB, DuckDB and Qdrant adapters (`mongodb`, `duckdb`, `qdrant`,
  `orm-mongodb`, `orm-duckdb`, `orm-qdrant`): Rullst keeps an integration where it adds verification,
  bounds, typed errors or an offline mode, and documents a thin wrapper over an
  official SDK as an application [recipe](recipes/index.md) instead.
* Only the SQLx backends (SQLite, PostgreSQL, MySQL/MariaDB) integrate with the
  `#[derive(Orm)]` query builder, `Schema`, `artisan!`/`db:*`,
  `Server::with_db`, Nexus and Studio's database pages, and every
  `cargo rullst new` starter accepts them. Turso/libSQL is the primary database
  of the Blank starter only: `#[orm(backend = "turso")]` derives the separate
  `TursoModel` API, migrations are SQL `TursoMigration`s, the starter answers
  `db:migrate`/`db:rollback`/`db:status` itself and `TursoStore::transaction`
  runs atomic statement batches; it integrates with none of the SQLx parts
  above. SurrealDB and Redis data structures are side stores with
  their own APIs and no transactions. `cargo rullst new` states
  these limits next to the Turso and side-store choices in the wizard, in
  `--help` and on the review/dry-run screen. Live CI contracts are
  `matrix_postgres`, `matrix_mysql`, `matrix_mariadb`, `matrix_turso`,
  `matrix_surrealdb`, `matrix_document_recovery` (SurrealDB) and
  `matrix_redis_data`; SQLite runs in-process. The
  [Database Support](database-support.md) table is the user-facing statement
  of this boundary and must change with it.
* `DocumentRepository<T>` provides create, find, replace, delete, and
  deterministic bounded listing. Collection names, document IDs, offsets and
  limits are validated before reaching a driver.
* `DocumentInventory<T>` is the separate identifier-preserving extension used
  by recovery tooling. Its stable ascending pages avoid breaking existing
  third-party `DocumentRepository` implementations; an application's own store
  (such as the MongoDB recipe's) can implement both traits.
* `export_document_snapshot` performs two matching bounded observations before
  sealing a versioned payload with AES-256-GCM. The authentication data binds
  the key-rotation ID, trusted application namespace and exact collection;
  decoding is capped at 64 MiB and 100,000 documents. Restoration accepts only
  an empty destination or an exact matching subset, never replaces or deletes,
  tolerates only an exact raced duplicate and verifies the complete final
  inventory. Applications must quiesce source/destination writers and durably
  store, rotate and protect keys/snapshots. Required destination schema must be
  provisioned first; driver/schema errors never become an implicit empty
  collection. The API is crash-resumable, not a cross-store transaction or
  managed backup service.
* `TursoStore` speaks the official Hrana HTTP v3 protocol directly for remote
  edge SQL. It uses positional typed parameters, conditional atomic batches,
  a 30-second request deadline, no redirects, a 16-MiB response bound, bounded
  row materialization, and ordered checksummed migrations. This avoids an
  unnecessary embedded/native SDK dependency while retaining conformance
  against the official libSQL server. Empty or `mock_*` endpoints use a
  one-connection SQLite fallback that exercises real SQL without pretending to
  be a remote replica. HTTPS/`libsql://` is required outside explicitly enabled
  loopback development.
* `SurrealDbStore<T>` uses the documented `/key`, `/sql`, `/rpc` and `/gql`
  HTTP endpoints with namespace/database headers (`replace` is a non-creating
  `UPDATE` through `/rpc`, and document IDs are always string keys), no redirects, bounded streaming
  responses, HTTPS by default, and redacted authentication configuration.
  `GraphQuery::read_only` accepts only an allowlisted read grammar (`MATCH`
  paths of nodes and edges, optional `WHERE` comparisons and `IS [NOT] NULL`
  tests joined with `AND`/`OR`/`NOT`, `RETURN` items with `AS` aliases and
  optional `ORDER BY`), refuses every other clause, call, comment, parameter
  and caller-supplied limit, then appends a bounded limit.
* This boundary does not turn every backend into SQL Active Record, perform
  cross-database transactions, provide an online-consistent snapshot,
  synchronize records between engines, or prove a third-party deployment. See
  the [Polyglot Persistence guide](polyglot-persistence.md).

### 5.9. Scout Search Projection Contract

* Without a configured engine, `Model::search(query)` falls back to
  `CAST(column AS TEXT) LIKE ? ESCAPE '!'` over the persisted columns except
  `#[orm(hidden)]`, `#[orm(encrypted)]`, `#[orm(masked)]` and `SecretString`
  ones, so it cannot become a substring oracle for them. `%`, `_` and `!` in
  the query match literally, and the query uses the provider bounds (1,024
  bytes, no control characters).
* `#[orm(searchable)]` projects generated save/delete operations only after a
  managed relational commit. The table name is the Scout index, so a
  searchable model whose (explicit or default) table name does not start with
  a lowercase ASCII letter followed by lowercase letters, digits or
  underscores fails compilation instead of failing every projection. The indexed document omits `#[orm(hidden)]`,
  `#[orm(encrypted)]` and `#[orm(masked)]` fields. Search adapter failures remain visible; a failed
  query is not silently treated as an empty result, and `PostCommit` means a
  projection failed after the database mutation became durable.
* `MockSearchEngine` is deterministic and always available. The optional
  `scout-http` feature adds Meilisearch, Elasticsearch and Algolia. Empty or
  `mock_*` credentials select the mock; keyless live constructors accept only
  loopback HTTP, while remote/custom origins require HTTPS without URL
  credentials, redirects, paths, queries or fragments.
* A provider answers one shared per-table index and returns at most
  `scout::MAX_SEARCH_HITS` (1,000) IDs before tenant, model-wide and
  soft-delete scopes filter them. For a model with any of those scopes, an
  answer of that size is treated as truncated: `search()` answers from the SQL
  fallback instead, so one tenant's hits can never push another tenant's
  matches out of the result. Below the cap the scoped provider IDs are used;
  engine-side tenant filtering is not provided.
* Provider matches keep the provider's ranking: `search()` orders them with an
  `ORDER BY CASE <table>.id WHEN ? THEN 0 ...` over the bound IDs, so `get()`,
  `first()`, `paginate()` and `pluck_*` follow relevance. An explicit
  `order_by` replaces that order, DISTINCT and GROUP BY statements omit it,
  and `delete_all()` does not treat it as a rejected `order_by()`. The SQL
  fallback has no relevance order.
* Index names, positive IDs, object payloads, queries, response bytes and hit
  counts are bounded. Provider response bodies and credentials are not copied
  into transport errors.
* By default an `update` or `delete` returns only once the write is
  searchable, so a generated save waits for indexing (inside a transaction,
  each searchable save is indexed in turn at commit). Meilisearch/Algolia
  tasks use bounded polling: since 13.1 the delays between status polls are
  10, 20 and 40 ms, then 50 ms, and 100 ms once 1 second of delay is spent,
  until 10 seconds of delay are spent (13.0 polled every 100 ms for 100
  polls), so at most 112 polls per task; a task
  still pending then fails the call. Elasticsearch requests use `refresh=wait_for`.
* `without_indexing_wait()` (13.1, opt-in, on each HTTP engine) returns once
  the engine has accepted the write. Until the engine has indexed it, a search
  may miss it: for Meilisearch/Algolia until the task finishes, for
  Elasticsearch until the next refresh (the request omits `refresh`). Errors
  of the request itself are still returned. Meilisearch/Algolia tasks are
  then polled by a background task, at most 64 per engine at a time (beyond
  that the call waits as by default); a failed, unknown or still-pending task
  is logged at `warn` level through `tracing` with the provider, index and
  task ID, and is not retried. Tasks still watched when the process or the
  Tokio runtime stops are dropped without a log line; the engine has already
  accepted the write, so only the warning about a failed task is lost, and
  guaranteed handling needs the `Outbox`. `waits_for_indexing()` reports the mode.
* The repository proves a real Meilisearch lifecycle in a digest-pinned
  container. Elasticsearch and Algolia protocol fixtures prove the documented
  HTTP shape and bounds, not hosted service operation, version-wide
  compatibility, ranking quality or cluster failover.
* The generated hook remains process-local. Guaranteed crash recovery requires
  an application-versioned event in the transactional `Outbox` and an
  idempotent worker; the ORM cannot infer a safe event key or external retry
  policy from an arbitrary model save.

### 5.10. PostgreSQL pgvector Contract

* The optional `pgvector` feature re-exports the SQLx-compatible `Vector` type.
  The supported execution profile combines it with `strict-postgres`; other
  SQLx backends do not pretend to implement PostgreSQL vector operators.
* `where_similar`, L2, cosine and inner-product ordering validate column names,
  reject empty/non-finite vectors and invalid distances, and bind vector and
  distance values. ORDER BY bindings are assembled after WHERE bindings
  regardless of builder call order. `where_similar` is only a condition: a
  vector index applies to `order_by_*_distance`/`order_by_inner_product` with a
  `limit()`, for the operator class of that ordering.
* A digest-pinned PostgreSQL + pgvector container installs the extension, uses
  a typed vector model and proves L2 threshold/cosine ordering queries. The
  application still owns reviewed migrations, vector dimensions, embedding
  model compatibility, HNSW/IVFFlat index selection/tuning, tenant policy,
  context budgets, citations, ingestion/deletion and RAG evaluation.

### 5.11. Redis Specialized Store Contract

* 13.0.0-alpha.5 removed the Qdrant adapter (`QdrantStore`, `QdrantConfig`,
  `VectorRepository` and the `Vector*` types, the `qdrant` and `orm-qdrant`
  features, `Backend::Qdrant`, `Capability::Vectors` and `cargo rullst new
  --qdrant`). It wrapped a small subset of Qdrant's REST API; an application
  uses the official `qdrant-client` crate as the
  [Qdrant recipe](recipes/qdrant.md) shows, and vectors next to their rows stay
  in PostgreSQL with `pgvector`.
* The optional `redis` feature exposes `RedisDataStore` for explicitly
  namespaced Hash, Set and Sorted Set operations in addition to the generated
  query cache. Keys, fields, UTF-8 values/members, finite scores and scan/range
  materialization are bounded. Remote endpoints require `rediss://`; URL
  credentials are rejected, ACL credentials are redacted, operations have
  connection/response deadlines, and empty/`mock_*` credentials select a
  deterministic in-process fallback.
* The digest-pinned Redis matrix proves its live lifecycle, including
  namespace/structure separation. They do not prove
  hosted-provider availability, backups, cluster failover, tenant
  authorization, eviction policy, ANN quality, or cross-store transactions.

### ORM Driver Selection

* `Orm::driver()` reports the SQL dialect from the connected DSN scheme,
  case-insensitively: `postgres`/`postgresql` select PostgreSQL and
  `mysql`/`mariadb` select MySQL/MariaDB, so dialect-gated SQL such as
  `FOR UPDATE` row locks, quoting and outbox/migration DDL follows the server.
  Any other scheme keeps the SQLite dialect (an unknown scheme fails to
  connect under SQLx `Any`).
* A DSN that still contains a bracketed template placeholder such as
  `[your-database-id]` or `[YOUR-PASSWORD]` fails `Orm::init`,
  `init_with_options` and `init_with_replicas` (primary or any replica) with
  `Error::Internal` before connecting. A bracketed IPv6 literal host
  (`postgres://app@[2001:db8::10]:5432/app`, optionally with a `%25` zone
  identifier) is not a placeholder and is accepted by every entrypoint.
* An in-memory SQLite DSN (`sqlite::memory:` or `mode=memory`) exists only
  while one of its connections is open, so its pool keeps one connection and
  never closes it for idleness or age (the Turso offline in-memory fallback
  does the same). With the `sqlx::Any` pool, `sqlite::memory:` gives every
  pooled connection a database of its own, because `sqlx-sqlite` names the
  database anew for each connection; a `strict-sqlite` pool names it once. A
  `file:` URI name in shared-cache mode
  (`sqlite:file:<name>?mode=memory&cache=shared`) is one database for every
  connection of either pool; an in-memory name that is not a `file:` URI
  (`sqlite://<name>?mode=memory`), or a private cache, is a database of each
  connection's own.
* **SQLite journal mode** (since 13.0.0-alpha.6): `Orm::init` sets none, so a
  SQLite file keeps the mode recorded in it (the rollback journal, `DELETE`,
  for a new file). `Orm::init_with_config(url, OrmConfig::default()
  .with_sqlite_journal_mode(SqliteJournalMode::Wal))` sets the write-ahead log
  (or `Delete`) on the first connection and checks the mode SQLite reports;
  SQLite records WAL in the file, so later connections and other processes use
  it. A read-only connection, a VFS or filesystem without shared memory, or a
  mode SQLite does not take fails initialization with `Error::DatabaseError`.
  PostgreSQL/MySQL URLs and in-memory SQLite ignore the setting. `synchronous`
  stays SQLite's `FULL` and the busy timeout SQLx's 5 seconds, so durability
  is unchanged. `Server` and Artisan read it from `[database]
  sqlite_journal_mode = "wal" | "delete"` in `Rullst.toml` (an unknown value
  is a configuration parse error); projects generated since 13.0.0-alpha.6 set
  `"wal"`. WAL keeps `<file>-wal` and `<file>-shm` next to the database, needs
  every process on one host and a local filesystem (not NFS, SMB or Azure
  Files), and makes the database file alone an incomplete backup: back up with
  `sqlite3 <file> ".backup <copy>"` or `VACUUM INTO`.
* **Pool size, query timeout and single-statement save** (since
  13.1.0-rc.2): without a choice the pool of `Orm::init`/`init_with_config`
  holds at most SQLx's 10 connections, the query timeout is 30 seconds and
  the single-statement save is off. `OrmConfig::with_max_connections(n)` (at
  least 1, with no upper bound of Rullst's own; the database server's
  connection limit, shared by every process that connects, still applies)
  sizes the primary pool. `OrmConfig::with_query_timeout_seconds(s)` (0 turns it
  off, at most 86,400) and `OrmConfig::with_single_statement_save(b)` set the
  timeout and the switch as `Orm::set_query_timeout` and
  `Orm::set_single_statement_save` do, only after the pool is initialized; a
  value out of range fails `init_with_config` with `Error::Validation` before
  connecting and sets neither. `Server` and Artisan read them from
  `[database] max_connections`, `query_timeout_seconds` and
  `single_statement_save` in `Rullst.toml`. Precedence, the same for all
  three keys: a key applies where Core starts the pool, and only when it is
  present (without the keys nothing changes); there it replaces what a
  setter call made earlier chose. An application that started its own pool
  before `Server` gets none of them (nor the journal mode), and a setter call
  after the pool started (`Orm::set_query_timeout`,
  `Orm::set_single_statement_save`) replaces the key's value. The pool size
  has no setter and is fixed once the pool exists.
* A SQLite file DSN without a `mode` parameter, or with `mode=rwc`, has its
  missing database file (and directory) created before connecting, at the
  percent-decoded path SQLx opens (`John%20Doe` is `John Doe`). An explicit
  `mode=ro` or `mode=rw` never creates one, so a wrong or unmounted path fails
  to open instead of becoming a new empty database.
* Since 13.0.0-alpha.3 neither `rullst-orm` nor the `rullst` facade has a
  default feature (they were `drivers-all`, and `orm`, `drivers-all` and
  `queue-sqlite`), so a database-free application compiles no SQLx driver. A
  consumer selects `strict-postgres`, `strict-mysql` or `strict-sqlite`, each
  enabling only its own SQLx backend, or the `drivers-all` convenience feature
  for all three. On the `Any` pool, `Orm::init`, `init_with_options` and
  `init_with_replicas` turn SQLx's `no driver found for URL scheme` error for a
  `postgres`/`postgresql`, `mysql`/`mariadb` or `sqlite` URL into
  `Error::Validation` naming the `strict-*` feature (or `drivers-all`) that
  adds the driver; other connection errors are unchanged. The strict pool's existing precedence when multiple
  strict features are unified remains PostgreSQL, then MySQL, then SQLite.
* Features are additive. Another dependency enabling ORM defaults, a SQLite
  queue, Turso's offline SQLite transport or another SQLx driver can broaden the
  final graph. Core, Studio, Nexus and the facade propagate an explicitly
  selected backend when defaults are disabled. Studio's SQLite queue is now
  explicitly optional; Studio's defaults retain `drivers-all` and
  `queue-sqlite`, and Nexus's `drivers-all`.
  Fifteen standalone normal/build graphs cover ORM/Core/Studio/Nexus/facade
  across all three SQLx backends. Capital/other optional capabilities may
  intentionally broaden those graphs. Turso enables SQLite for its offline
  contract.
* A standalone consumer check must compile generated model/query/transaction
  code and inspect its normal/build graph for unrelated SQLx driver packages.
  Workspace all-feature or all-target checks cannot prove driver isolation.
  Applications previously disabling defaults without selecting a driver must
  choose a strict backend or explicitly restore `drivers-all`.
* Native enum codecs follow the ORM's selected drivers, not identically named
  features in the consuming application. ORM 12.1 opts its paired macro crate
  into `runtime-driver-codecs` and exports hidden, driver-gated codec helpers.
  The macro crate's default expansion remains compatible with the all-driver
  12.0 runtime; the opt-in helper expansion requires the matching 12.1 runtime.
  Standalone isolation checks include enum encoding/decoding as well as CRUD.
* Optional generated APIs likewise follow the ORM's features, never features
  of the consuming application. With `rullst-orm/redis`, models get
  `.remember(...)`, commit-time query-cache invalidation, the `orm:events:*`
  publications and the Redis hash helpers; with `rullst-orm/ai` (which implies
  `pgvector`), `embedding_for` models get `save_with_embedding`. ORM 13 opts
  its macro crate into `runtime-feature-gates` and forwards both features, so
  the choice is made at expansion time. Without that opt-in (an older runtime
  resolving a newer macro crate) the legacy output keeps its
  application-evaluated `#[cfg(feature = ...)]` attributes.

### 5.12. ORM Telemetry Contract

* Generated model/query entrypoints, transaction-aware variants, raw ORM
  queries and generated streams emit `rullst.orm.query` spans with only a
  static model, validated table and bounded operation name. SQL text, bindings,
  model values, DSNs and error strings are not fields of these Rullst-owned
  spans. The explicit debug query logger remains a separate opt-in surface.
* Managed transactions emit begin and lifecycle spans. Their final outcome is
  one of the bounded commit/rollback states; transaction errors are returned to
  the caller rather than copied into telemetry. Generated stream spans are
  entered only while the stream is polled, so a tracing guard is never held
  across suspension.
* Every pool constructed through `Orm::init*` emits SQLx pool-acquire timing at
  info level and promotes acquisitions slower than 500 ms to warnings. Primary
  and replica pools share this configuration. Direct pools constructed by the
  application are outside the contract.
* These standard `tracing` spans/events are exported when the host enables the
  umbrella `telemetry` feature and initializes Core's OpenTelemetry subscriber.
  The host still owns OTLP endpoint security, filters, sampling, retention and
  collector availability. SQLx or application logging configured separately
  may have its own statement-data policy.

---

## 💳 6. Billing & Payments (`rullst-capital`)

`rullst-capital` exposes provider-neutral billing contracts and supported
Stripe and InfinitePay adapters. Applications integrate any
other gateway by implementing the same traits in their own code; see
[Writing your own payment provider](capital-custom-provider.md). The opt-in
`conformance` feature (13.0.0-alpha.5) runs the provider contract as a test
kit, `conformance::check_billing_provider`, against such an adapter without a
network; Stripe and InfinitePay pass it
([Provider conformance kits](provider-conformance.md)).

Every reviewed live adapter uses the same fail-closed outbound HTTP boundary:
redirects and ambient proxy environment variables are disabled, connection and
whole-request timeouts are finite, and a successful provider response is read
only up to one MiB before JSON decoding. Failures expose a redacted typed
`ProviderFailure` contract with permanent, transient, and rate-limited classes;
only a bounded numeric `Retry-After` delta is retained. Raw response bodies,
request URLs, credentials, and transport diagnostics are not included in the
public error. Rullst deliberately does not retry billing mutations: callers may
retry a transient or rate-limited result only when that exact operation has a
persisted provider-forwarded idempotency key and a reconciliation policy.
Returned checkout locations are accepted only as bounded, absolute,
credential-free HTTPS URLs. Offline legacy checkout and portal fixtures use
reserved `mock.<provider>.invalid` hosts and omit the customer email and
return URL. Stripe's documented opaque hosted-URL fragment is
preserved; other adapters reject fragments. Provider/account sandbox acceptance
remains external evidence. Application-owned adapters reuse the same boundary
through `providers::ProviderRequest` (`get`, `post_json`, `post_form`, `header`,
`bearer_auth`, `send`, `send_json`): its URL must be credential-free HTTPS, or
HTTP on a loopback host for local fixtures, its body is at most one MiB, and no
`reqwest` type appears in its API.

### 6.1. Provider Architecture
Billing adapters implement `BillingProvider`; metered usage adapters implement
`MeteredBillingProvider` with a provider-specific request type. Rullst ships two
adapters: Stripe, the supported provider used by the generated billing flow, and
InfinitePay, supported since 13.0.0-alpha.5 for one-off payments (one real
Pix payment validated; section 6.2.2). The trait
default for webhook verification mode fails closed, so a custom adapter must
declare its verification mode before Rullst's webhook middleware accepts it.
Individual billing operations may still return `Unsupported` when a provider
adapter has no reviewed implementation:
```rust,no_run
use rullst_capital::providers::stripe::StripeProvider;
use rullst_capital::providers::BillingProvider;

async fn create_checkout() -> Result<(), rullst_capital::CapitalError> {
let provider = StripeProvider::new("mock_api_key", "mock_webhook_secret");
let session = provider
    .create_checkout_session(
        "customer@example.com",
        "price_monthly",
        "https://example.com/billing/complete",
    )
    .await?;
let _ = session;
Ok(())
}
```

`#[derive(rullst::Billable)]` is the umbrella convenience for named structs with
an `email: String` field. It preserves generics; optional
`subscription_id: Option<String>` and `tier: Option<String>` fields expose the
corresponding helpers. An all-or-none
`grace_period_starts_at: Option<i64>`/`grace_period_ends_at: Option<i64>` pair
exposes a validated half-open window of at most 366 days. A provider-bound
`SubscriptionHandle<P>` delegates cancellation and pausing; the explicit
`subscription_with` path keeps static dispatch. These values do not infer or
persist ownership, team membership, entitlement, currency, payment methods,
usage or provider scheduling. Shared quota accounting is a separate explicit
boundary described below.

The same derive inherits the bounded `charge_with`/`charge` helpers for an
immediate off-session charge. A charge requires a positive integer amount in
currency minor units (maximum eight digits), a three-letter currency, explicit
provider customer and tokenized payment-method IDs, the model e-mail and an
application-owned idempotency key of at most 255 bytes. `BillingProvider::charge`
defaults to `UnsupportedOperation`; the reviewed live implementation is Stripe
Payment Intents, which forwards the idempotency key, confirms off-session and
fails closed on an amount/currency mismatch or a status other than `succeeded`
or `processing`. Empty/`mock_*` Stripe credentials return a deterministic local
receipt with the distinct non-success `Mock` status for exact retries. Rullst
does not model raw payment credentials, prove that a stored method has a valid
mandate, persist idempotency, grant an entitlement, reconcile webhooks or imply
direct-charge parity across adapters.

#### Customer-bound Stripe Subscription Checkout

`StripeCustomerRequest` and `StripeProvider::create_customer` supply the
preceding provider-customer operation. The immutable input binds an opaque
local owner reference, a persisted retry key and optional bounded contact
email. The response must be an undeleted customer with matching metadata,
valid ID/time and the credential's test/live mode when that mode is known.
Mock receipts are separate from provider creation. Requests carry a versioned
digest, explicit idempotency header and the pinned checkout API version.
The host must persist provisioning intent before HTTP, bind the result to the
authorized account/owner before checkout, and reconcile unknown outcomes;
provider idempotency retention is not durable application state. Email is not
used to find or establish ownership of an existing provider customer.

The additive `StripeCheckoutRequest` binds an existing provider customer, one
server-owned recurring price, an opaque local owner reference, explicit HTTPS
success/cancel URLs and an application-persisted idempotency key. The dedicated
Stripe method sends that key and reference with the customer ID; it does not
create or discover a customer by email. A bounded response must match the
customer, owner reference, requested price/quantity, subscription mode and
redirects before a checkout session is returned. Request/receipt debug output
omits identifiers, URLs and keys. Empty/`mock_*` credentials produce an explicit
deterministic mock, never payment evidence.

The application must commit customer/tenant ownership and an immutable attempt
with its request digest before dispatch, retain account/test-live namespaces,
and reconcile unknown outcomes. Provider idempotency has a finite retention
window; repeating an expired key is not a durable deduplication guarantee.
Session creation and return navigation never grant paid access. The legacy
email-based trait method remains source-compatible; new generated Stripe flows
use the dedicated customer-bound contract and durable persistence below.

`StripeSubscriptionLookup` and `StripeProvider::retrieve_subscription` provide
an explicit read for reconciliation. The request binds subscription, persisted
customer/local reference, expected price and test/live mode; the pinned-version
response must match every binding and the bounded single-item state contract.
`StripeSubscriptionSnapshot` preserves the exact provider status and separates
retrieved state from deterministic non-entitled mocks. A retrieved snapshot is
neither an event claim nor invoice-settlement evidence. Hosts must serialize
reconciliation with their database update so a delayed earlier read cannot
overwrite a newer state; fetching before an unrelated transaction does not
establish event order. Account credential custody and durable intent remain
application responsibilities.

#### Provider-Specific Metered Usage

`MeteredBillingProvider` deliberately uses an associated request type rather
than pretending provider identities and retry semantics are interchangeable.
`StripeMeterEvent` targets the current `/v1/billing/meter_events` API with the
default `stripe_customer_id` and `value` payload mapping. It validates positive
integer usage, the meter event name, customer, timestamp window and a forwarded
identifier; the Stripe adapter sends that identifier as both event identity and
HTTP idempotency key.

The adapter limits response JSON to one MiB, binds identity/quantity fields
before returning `UsageStatus::Accepted`, redacts request/receipt identities
from `Debug`, and returns deterministic `Mock` receipts for empty or `mock_*`
API keys. Stripe documents only a rolling provider deduplication window. A
custom adapter whose provider has no equivalent event-key field reports
`UsageDeduplication::ApplicationOutboxRequired`; the application must then
claim `event_key` durably before submission. Provider-account acceptance,
durable outbox storage, retries, reconciliation and entitlement/quota policy
remain application/release evidence. The legacy uniform
`BillingProvider::report_usage` is compatibility-only and fails closed for live
Stripe rather than guessing the required provider-specific identity.

#### Coupons and Relative Trial Extensions

`CouponCode` accepts at most 256 ASCII identifier bytes and redacts its value
from `Debug`. The Stripe adapter uses `discounts[0][coupon]`, requests expanded
discount evidence and accepts only a response bound to both the subscription
and requested coupon. InfinitePay (which has no subscriptions) and every
adapter without a reviewed live contract return `UnsupportedOperation` rather
than a false success. Empty
or `mock_*` credentials retain the deterministic offline no-op required for
local applications and tests.

`TrialExtension` resolves 1 to 730 whole days against a trusted clock.
`Billable` and `SubscriptionHandle` expose the historical ergonomic
`extend_trial(15)` meaning plus `extend_trial_days_at` for a stable persisted
command clock and `set_trial_end` for explicit reconciliation. Stripe sends
`trial_end`, caps the provider response and binds the returned subscription and
expiration.
The host must authorize the subscription owner, persist a stable command time
before retry, serialize conflicting changes, reconcile signed webhooks and
evaluate provider-specific billing-cycle effects. Live-account acceptance is
release evidence, not inferred from protocol fixtures.

#### Server-side Plan Entitlements (v13)

The candidate `rullst-capital::entitlements` module supplies a read-time gate,
separate from usage quotas. `EntitlementScope` binds an authenticated tenant to
an existing `BillingSubject`; `EntitlementPolicy` binds one server-selected
feature to at most 64 exact plan IDs, an explicit live/sandbox mode and a
1–300 second maximum reconciliation age. Only active subscriptions qualify;
trial, past-due, canceled, unknown and mock states deny access. Validity has an
exclusive end, and both future observations and clock rollback during a read
are rejected. No serialized snapshot or browser field is an authorization token.

`EntitlementStore` is a static-dispatch trusted adapter contract. Every gate
call reads it again and checks the returned tenant/subject binding, provenance,
plan, status, expiration and trusted clock before and after the read. Store
failures deny access. Hosts must supply authoritative current state and serialize
reconciliation/revocation; this read gate does not make subsequent domain writes
atomic or revoke an operation already authorized. Custom adapters and database
backup/restore remain explicit application obligations.

The generated SaaS candidate consumes this gate at an authenticated billing
report route. Its single-tenant scope is the configured Stripe account/mode
inside the application's database, never a request header or submitted owner.
The existing durable billing intent and revision fence precede an actual
ownership-bound provider refresh; the state is committed before authorization.
It performs this refresh on every report, with a bounded deadline and no cached
grant. The exact report-plan allowlist is separately configured on the server.
Production requires live state; local sandbox state requires the explicit test
profile, and offline credentials produce deterministic denial. Mutable CMS
subscription projections, checkout redirects and unverified events cannot grant
report access. Other providers need reviewed reconciliation adapters before this
consumer can enable them. Existing profile/rights exports remain independent.

The local implementation and generated HTTP/database contracts exercise current
state, account/owner isolation, revocation races, expiry, provider/store failures,
mock denial and cancellation at the request deadline. Hosted source admission
passed in PR #221; protocol fixtures do not establish live provider-account
acceptance.

#### Shared Team and Workspace Quotas

`BillingSubject` identifies one authoritative user, team, workspace or trusted
tenant as the owner of both the subscription and its shared counters.
`Billable::quota_request` derives the limit from that owner's tier policy instead
of accepting it from an HTTP payload. A `QuotaStore` then performs an atomic,
idempotent reservation before the application creates the resource.

`InMemoryQuotaStore` is the deterministic offline/process-local contract. The
opt-in `quota-sql` feature supplies `SqlQuotaStore` for SQLite, PostgreSQL,
MySQL and MariaDB. Its conditional counter update and unique event claim prevent
concurrent members from exceeding the same limit. Exact retries return a replay
grant without consuming or executing again; a key reused with different units
or limit fails closed. Subjects, features and event keys are case-sensitive on
every backend: MySQL/MariaDB key columns use `ascii_bin`, and the store refuses
a legacy table whose key columns fold case until its documented migration runs.
A replay proves only that the key is claimed, not that
the guarded work finished: the claim may belong to an in-flight call that later
fails and releases it, or to an abandoned call. `QuotaGate::execute` blocks the callback before an
over-limit creation and compensates an ordinary callback error.

The convenience gate cannot make two unrelated storage systems atomic. A
relational application that needs exact quota/resource atomicity must open a
transaction with `SqlQuotaStore::begin` (since 13.1.0), call
`reserve_with_transaction`, perform the domain insert through that transaction
and commit once. `begin` returns a `Transaction<'static, Any>` on the store's
pool or `QuotaError::StorageUnavailable`; unlike `pool().begin()` on
MySQL/MariaDB, dropping it at any wait never returns the connection to the pool
inside a transaction. MySQL and MariaDB can refuse one of several
concurrent transactions on a subject, to end a deadlock (error 1213) or, on
MariaDB since 11.6.2, because a row changed since the transaction's snapshot
(error 1020). Since 13.1.0 `reserve` and `release` repeat the refused
transaction, which changed nothing, at most nine times, at `READ COMMITTED` or,
where `binlog_format=STATEMENT` does not allow that, at the server's own
isolation level; after that, and for any other failure, they return
`StorageUnavailable`. MariaDB can answer an UPDATE or DELETE that `KILL QUERY`
or `max_statement_time` stopped with zero rows and no error. Both calls return
`StorageUnavailable` then, not "limit reached" or "already released". A commit that fails is not repeated, and neither is a
caller's own transaction: roll it back and run it again from its first
statement. Trusted middleware
must establish membership and active tenant before constructing the subject.
Plan/webhook reconciliation, migrations and custom/non-relational stores remain
explicit application work.

### 6.2. Invoice Rendering

Since 13.0.0-alpha.5 `Invoice` and `InvoiceItem` are `#[non_exhaustive]` and
hold integer amounts in the currency's smallest unit, like `ChargeReceipt`:
`Invoice::new(invoice_id, customer_email, date, currency)` (since
13.0.0-alpha.6 `date` is any `impl Into<jiff::Timestamp>`, an ORM `Timestamp`
included, stored in `Invoice.date: jiff::Timestamp`; `chrono::DateTime<Utc>`
before) plus
`with_item(description, amount_minor)`. There is no stored total:
`total_minor()` is the sum of the items. `Invoice::generate_html` renders
without validation; trusted paths use `validate`/`try_generate_html`, which
accept 1 to 128 items of 1 to 99,999,999 minor units each, a total within the
same bound, a three-letter currency and bounded text. HTML and PDF print the
amounts with the currency's ISO 4217 decimals (none for JPY, three for KWD, two
by default) and the currency code in capitals.

The printed words come from the public `labels: InvoiceLabels` field
(`language`, `title`, `billed_to`, `date`, `description`, `amount`, `total`;
1 to 64 characters each, validated before rendering, English by default).
`InvoiceLocale` (`#[non_exhaustive]`: `En`, `PtBr`, `Es`) provides built-in
labels; Portuguese and Spanish use "Recibo" because Capital issues no tax
invoice. `InvoiceLocale::from_tag` maps any `pt*`, `es*` or `en*` tag. The HTML
document carries `lang` from the labels.

The opt-in `invoice-pdf` feature adds bounded paginated A4 rendering. Its
embedded Helvetica subset supports WinAnsi text; other scripts require a
caller-supplied TTF/OTF of at most eight MiB containing every used glyph. PDF
output is capped at sixteen MiB. `Invoice::bind_succeeded_charge` creates an
immutable `PaidInvoice` only when a final, non-mock receipt exactly matches the
recipient, minor-unit amount and currency. It derives a stable non-secret key
from the invoice and provider evidence for use by an application outbox.

The downstream `rullst-mail/capital-invoice` feature converts that value into a
pipeline-validated HTML message with the PDF attached (subject `<title> <id>`,
file `<title>-<key>.pdf`, replaceable with `subject` and `filename`, the latter
ending in `.pdf`) and exposes one-call
facade, tenant-aware or static-driver delivery. It does not infer a webhook
event, atomically claim the delivery key, guarantee provider acceptance or
promise exactly-once delivery. Applications processing retries or multiple
instances must persist/claim the key and reconcile payment state durably before
sending.

### 6.2.1. One-off Checkout Confirmed at the Source

`OneOffCheckoutRequest` (13.0.0-alpha.5, `#[non_exhaustive]`) is one purchase
priced on the server: an opaque reference (1 to 200 ASCII letters, digits, `-`,
`_`), a unit amount of 1 to 99,999,999 minor units, a three-letter currency
stored in lowercase, a description of 1 to 250 characters, a quantity of 1 to
10,000 (`with_quantity`, total within the same amount bound), success and cancel
URLs and an optional e-mail (`with_customer_email`). Redirects are bounded,
credential-free and fragment-free; HTTPS is required, except `http://` on
`localhost`, `127.0.0.1` or `[::1]` for `mock_*` keys, and a live dispatch
refuses those with `ConfigurationError` before any request. The same rule
applies to `StripeCheckoutRequest` and `StripePaymentCheckoutRequest`.

`BillingProvider` gains `create_one_off_checkout`, `parse_payment_notification`
and `confirm_one_off_payment`, each defaulting to `UnsupportedOperation`.
`OneOffCheckout` (URL, optional session ID, mock flag, request digest) never
proves payment. `PaymentNotification` names the payment without a status.
`OneOffPayment::paid` fails with `InvalidCharge` unless the provider's charged
amount equals the request's total, the currency matches and the paid amount is
not lower (it may be higher when the buyer pays instalment fees);
`OneOffPaymentState::Mock` never counts as paid. Since 13.0.0-alpha.6 a
payment also carries, when the provider reports them, how the buyer paid
(`payment_method()`: `PaymentMethod::Pix`, `CreditCard` or `Other` with the
provider's name of 1 to 64 ASCII letters, digits, `_` or `-`, stored in
lowercase; the enum is `#[non_exhaustive]`) and the number of instalments
(`installments()`, 1 to 255); both are informational and never change
`is_paid()`. `OneOffCheckoutRequest::with_notification_url` (13.0.0-alpha.6)
names a per-checkout notification URL instead of the provider's default:
HTTPS, no credentials or fragment, at most 2048 bytes, query allowed. It is
hashed into the request digest after the other fields, so a request without
one keeps its 13.0.0-alpha.5 digest. A provider that cannot notify a
per-checkout URL refuses the request with `UnsupportedOperation`; an adapter
that sends it calls `OneOffCheckout::with_notification_url_sent`, and
`OneOffCheckout::notification_url()` reports it. Stripe creates a card-only
`mode=payment` Checkout Session with inline `price_data`, the request's
quantity, disabled discounts, adaptive pricing and automatic tax, and an
Idempotency-Key derived from the request digest; it confirms by reading the
session back (`complete` and `paid`, bound reference, total and currency).
Stripe notifies the account's configured webhook endpoints, so it refuses a
request with a notification URL (also with a `mock_*` key), and its session
reports the offered payment methods, not the one used, so its payments have
no `payment_method()` or `installments()`.

### 6.2.2. InfinitePay Adapter

`InfinitePayProvider::checkout(handle)` (13.0.0-alpha.5) targets InfinitePay's
public Checkout API. `with_api_key` adds an `inchk_` key (`X-Api-Key`, which
enables `options.single_payment`) and `with_webhook_url` the per-link
notification URL. `create_one_off_checkout` requires BRL and at least 100 cents
per unit and sends `POST /links` (`handle`, one item with `quantity`, `price`
and `description`, `order_nsu` = reference, `redirect_url` = success URL,
`webhook_url`: the request's notification URL, else the provider's; optional
`customer.email`); only an HTTPS `infinitepay.io` link
is accepted. `parse_payment_notification` reads `order_nsu`, `transaction_nsu`
and `invoice_slug` (or `slug`) from a body of at most 64 KiB and ignores its
amounts and status. `confirm_one_off_payment` sends `POST /payment_check`
(`handle`, `order_nsu`, `transaction_nsu`, `slug`) and is paid only for
`success` and `paid` with `amount` equal to the request's total; a paid answer
maps `capture_method` (`pix`, `credit_card`) to `payment_method()` and
`installments` to `installments()`, leaving out a value it cannot read. Since
13.1.0 a transaction confirmed paid for one order fails with `InvalidCharge`
when it is confirmed for another order, whatever `payment_check` answers. The
handle and the transaction are compared without letter case; the record is
process-wide, holds at most 65,536 paid transactions (when full, the handle
holding the most forgets its oldest) and is lost on restart, so the
application stores `transaction_id()` under a case-insensitive unique
constraint. Plan checkout,
portal, subscriptions, usage, coupons and trials return `UnsupportedOperation`.
An empty or `mock_*` handle runs offline fixtures. `InfinitePayProvider::new`
remains for its offline fixtures and has no handle for live operations.

### 6.3. Webhook Signature Verification
* `WebhookVerificationMode::ConfirmedAtSource` (13.0.0-alpha.5) declares an
  unauthenticated notification that only names a payment. For such a provider
  the middleware calls `parse_payment_notification`, inserts the resulting
  `PaymentNotification` (reference, transaction ID, invoice ID; no status)
  into the request extensions and records no replay proof; it never calls
  `handle_webhook` and never inserts a `WebhookEvent`, and the internal
  signed-event path refuses the mode. Only `confirm_one_off_payment`, which
  queries the provider and binds its answer to the server-side request, can
  report a payment. InfinitePay's webhook works this way (section 6.2.2); the
  legacy `InfinitePayProvider::new` fixture with a `mock_*` secret keeps its
  mock-signed `Mock` mode.
* The additive `StripeProvider::verify_subscription_event` returns an immutable
  `StripeSubscriptionEvent` after the existing signature/freshness check and
  bounded subscription normalization. It retains event ID/type/API version,
  creation time, matching event/subscription test-live mode, optional connected
  account and opaque local owner reference, plus the original provider status.
  A versioned mutation digest excludes contact email, delivery signature and
  unrelated JSON fields; a separate digest binds the exact raw payload.
  Neither digest is encryption or a persisted replay claim. Mock verification
  is explicit in the result and `require_real` rejects it. The host must bind
  the endpoint's provider account, mode, customer and owner, and atomically
  commit the event claim with domain writes. Event creation time is not a
  complete ordering/reconciliation protocol. The legacy `WebhookEvent` and
  `BillingProvider` contracts are unchanged.
* Stripe subscription normalization requires an explicit supported lifecycle
  event and subscription object with bounded subscription/customer/price IDs.
  Its single-price v12 contract rejects multiple or truncated item lists and
  statuses outside Stripe's subscription vocabulary. `incomplete` and
  `incomplete_expired` map to the legacy non-entitled `Unpaid` status; they must
  not be interpreted as proof of an unpaid invoice. Billing-period end is read
  from the single item for Basil payloads, or from the subscription on older
  payloads; conflicting period values are rejected. Email remains optional
  contact data. Event identity, ordering and atomic inbox processing remain
  separate requirements; an active subscription is not settlement evidence.
* The Axum and opt-in Actix middleware adapters call one canonical bounded
  verifier before dispatch. Built-in provider adapters that accept live
  deliveries use provider-appropriate cryptographic verification; legacy
  parsers without a reviewed live contract fail closed. Equality checks for
  derived signatures are constant-time where applicable.
* Timestamped protocols enforce a bounded freshness window. The default replay
  store is bounded and process-local and fails closed instead of evicting an
  unexpired proof when full. It holds at most 10,000 proofs for 24 hours each,
  so the default middleware answers 503 after about 10,000 verified deliveries
  per rolling day in one process; `verify_webhook_with_state` accepts a sized
  or shared store.
* A custom adapter for a provider that signs only the body checks no delivery
  timestamp (provider retries can span hours or days). An exact captured body
  therefore verifies again after its replay claim expires (24 hours by default,
  at most 30 days), with the process-local store after a restart, and, since
  13.1.0 with `WebhookMiddlewareState::with_retry_after_server_error()`, after
  each server-error answer of the handler (a timestamped protocol re-admits it
  only within its freshness window). Hosts must
  record the provider's event or subscription state durably and reject stale or
  repeated transitions instead of relying on the replay window alone.
* The opt-in `webhook-sql` store shares bounded payload-digest or semantic-event
  claims across processes on SQLite, PostgreSQL, MySQL, and MariaDB. Its schema
  profile is immutable, claims serialize through one configuration lock, expiry
  uses the database transaction clock, and storage/configuration/capacity
  failures reject the request. MySQL/MariaDB claims use a plain `INSERT` whose
  duplicate-key error is a replay, so a caller-owned REPEATABLE READ transaction
  whose snapshot predates a concurrently committed claim cannot re-claim it.
  Since 13.1.0 the store repeats its own claim, and the release of a claim, when
  MySQL or MariaDB refuses them because of a concurrent transaction, as
  `SqlQuotaStore` does; a claim in a caller-owned transaction is never repeated.
  A release that fails after a server error keeps the claim and is logged with
  `tracing` at error level, without the payload, key or customer.
* SQL-backed middleware admission claims a payload before handler dispatch; it
  is replay protection, not an exactly-once delivery protocol. When billing
  correctness requires atomic domain mutation, the application must verify the
  provider payload, select the provider's stable event ID, open a transaction
  with `SqlWebhookReplayStore::begin` (since 13.1.0; the same guarantee as
  `SqlQuotaStore::begin`, failing with `WebhookReplayStoreUnavailable`), and
  call `check_and_record_event_key_with_transaction` through the same
  transaction as the mutation. Cross-system effects still require an outbox,
  idempotent consumers, and reconciliation.
* The additive `SqlStripeEventInbox` under `webhook-sql` owns the relational
  transaction for a verified subscription event and its caller-supplied SQL
  mutation. An immutable scope binds application namespace, configured Stripe
  account, endpoint kind and test/live mode. Mock or mismatched events fail
  before database access. A per-scope configuration lock serializes admission;
  the stable event ID and versioned mutation digest distinguish an exact retry
  from conflicting content. A committed retry returns the retained outcome
  without invoking the mutation again. Domain errors and cancellation before
  commit roll back both changes; uncertain commit requires replaying the same
  event to discover the retained outcome. Capacity is immutable and bounded;
  records are never automatically evicted. The host owns schema migration,
  retention/reconciliation, account credential custody, authorized customer
  binding, ordering and an outbox for external effects. No SQL transaction can
  undo HTTP or other external effects performed by the callback. This API does
  not migrate the generated handler or grant access from subscription status.
* Generated SQLx billing persists an opaque authenticated-owner binding,
  immutable customer/checkout intents and session IDs before redirect. Account
  identity is checked through Stripe and test/live namespaces are separate.
  Customer email never discovers or authorizes ownership. Stripe is the only
  generated provider: `BILLING_PROVIDER` accepts only `stripe`, and any other
  value is a configuration error before I/O. Real Stripe credentials require an
  explicit account, HTTPS return URL, webhook secret and price allowlist; mixed
  credentials remain unavailable.
  Customer and session creation reuse persisted keys for at most 23 hours. Older
  unknown outcomes use bounded read-only recovery; absence never permits another
  mutation. Completed and expired Checkout notifications and subscription lifecycle
  events trigger ownership-bound provider reads. A random database revision is
  committed before reading and compared atomically when committing the resulting
  subscription projection and durable event receipt. Concurrent newer reads fence
  earlier work; failed/uncertain commits remain retryable. An open checkout is
  retrieved and reused, and rejected/repeated requests do not consume a newly
  created-session quota. Existing subscriptions use an ID-bound customer portal.
  Provider-portal price changes must remain in the application's allowed catalog.
  The application owns entitlement/settlement policy, inbox retention and capacity
  operations; a subscription state is not invoice settlement evidence.
  Existing application-owned code requires merging the generated modules and an
  additive migration; updating the package does not rewrite deployed controllers.
* Hosted checkout forms require an explicit provider-specific CSP `form-action`
  origin on the document that submits the form, including its HTTP 303 handoff.
  The SaaS starter selects Stripe and adds only `https://checkout.stripe.com`
  to its generated policy; Core's default remains `form-action 'self'`.
  Replacing Stripe with an application-owned adapter requires reviewing that
  exact checkout origin, including any merchant/custom domain. `make:billing` advises this integration without
  overwriting an existing application's policy. This is a browser policy
  boundary, not provider URL authentication: real flows must independently
  validate HTTPS, exact host/port, absence of credentials and durable session,
  customer, tenant, product and test/live bindings before emitting a redirect.
  A real-browser POST/303 positive and disallowed-origin negative are required;
  HTTP-client status checks alone cannot establish this behavior.
* Before the future generated live flow creates a checkout, resolve the
  authenticated owner's persisted attempt. Resume only a provider-retrieved
  open session with all the bindings above; completed, expired and uncertain
  attempts need distinct handling. A business new-session quota applies only
  to new attempts, with a useful `Retry-After` on rejection; a separate request
  abuse limit may still protect retrieval. Concurrent clicks must converge on
  one durable intent/idempotency key. A disabled submit button is only feedback,
  never the duplicate-payment or ownership boundary.

### 6.4. Removed in v13
v13 narrows Capital to its provider-neutral base, Stripe and the InfinitePay
adapter. The Paddle, Lemon Squeezy, Polar, Razorpay, Mercado Pago,
Alipay, Coinbase Commerce and PicPay adapters, the Wise payout adapter and the
payout contracts (`PayoutProvider`, `PayoutStatus`, `PayoutEvent` and the global
payout registry) were removed, together with the Lemon Squeezy usage types and
the generated Paddle billing candidate. The NFS-e Nacional preparation pipeline
(the `fiscal` module, the `nfse` and facade `capital-nfse` features,
`Invoice::to_dps` and `CapitalError::FiscalError`) was also removed: it was never
validated with a real municipality, and it may return as a separate product
outside Rullst. The code remains in Git history. Applications implement other
gateways with the traits above ([Writing your own payment
provider](capital-custom-provider.md)); the
[migration guide](migration-v13.md) lists the affected APIs, and
`cargo rullst upgrade` reports them as `V13-CAPITAL-REMOVED`.

---

## 🛡️ 7. Enterprise Security, RASP & Vault (`rullst-security`)

### 7.1. Rullst Vault (Authenticated Field Encryption)
* **Algorithm:** AES-256-GCM with authenticated 96-bit random nonces and 128-bit authentication tags.
* **Envelope Format:** `RULLST:v2:<key_id>:<base64_nonce>:<base64_ciphertext_and_tag>`.
* **Key Rotation:** Built-in keyring support (`decrypt_with_keyring`) can read
  prior keys while new writes use the active key. Deployment coordination,
  re-encryption, key custody and retirement remain operator responsibilities.
* **ORM Configuration:** `RULLST_ENCRYPTION_KEY`, `RULLST_ENCRYPTION_KEY_ID`, and `RULLST_ENCRYPTION_KEYRING` select the current and still-readable prior keys. Each is read from the process environment first and then from `./.env` (v13), the precedence of `APP_KEY` and `rullst::config::project_setting`; the file never overrides or enters the process environment, and a malformed or unreadable `.env` fails the lookup with an error that names at most the entry number. Every encryption and decryption looks the settings up again, so a changed variable and an edited, created or deleted `.env` take effect on the next call. Since 13.1 the work that depends only on the values is reused per thread: the parsed `.env` while one `metadata` call finds the file's size, modification time, change time (creation time outside Unix) and identity unchanged and the process variables its `$NAME`/`${NAME}` substitutions read keep their values, and the decoded key, AES key schedule and parsed keyring per exact setting value. A `.env` changed less than two seconds before it was read is read again on the next lookup, so a same-size edit within a file system's timestamp granularity is seen. A thread can keep the copy it read until the file changes again in these cases: outside Unix, a same-size replacement whose modification time matches (NTFS file tunneling gives a file that takes the name of one deleted or renamed in the last 15 seconds the old file's creation time, so only the modification time has to match; on Unix no write preserves the change time); and a same-size edit in one of the file system's timestamp ticks on a file system whose clock runs more than two seconds behind. On NFS and FUSE mounts with attribute caching, the `metadata` call of a cached lookup may be answered from the client's attribute cache, so an edit made on another host can be seen up to the attribute-cache timeout late (60 seconds by default on NFS); before 13.1 every lookup opened the file, which revalidates it. Versioned envelopes name their key ID; pre-v12 `SecretString` ciphertext names none, so it is tried with the current key and then every keyring key (`default` first), and AES-GCM authentication accepts only the key that wrote it. Rullst does not provide key custody or automatic retirement.

### 7.2. Runtime Application Self-Protection (RASP)
* **Bounded Heuristic Inspector:** ASCII case-insensitive signature matching covers selected SQL injection, traversal, SSRF, shell/JNDI patterns across URI, non-secret headers, and supported bounded textual/JSON bodies. Header values are decoded lossily in RASP and Core's WAF, so an obs-text byte (0x80-0xFF) that hyper accepts cannot hide the rest of a value. Core's WAF and this inspector classify body media types case-insensitively, including `+json`/`+xml` suffixes and every `application/x-www-form-urlencoded`-prefixed type, so a body that axum's `Json` or `Form` extractor accepts is inspected. In `User-Agent` only, a complete PowerShell product token (`PowerShell/<version>` or `WindowsPowerShell/<version>`, delimited by whitespace) does not match the `powershell` keyword, so stock PowerShell HTTP clients are served; other occurrences and every other signature still match. The `| sh` signature matches only when `sh` ends at a word boundary and `; cat` only when a path-like argument follows, so "| shopping" and "dogs; cat food" pass. Percent decoding and body/JSON inspection allocate; this control does not replace typed parsing, SQL binds, validation, authorization, or SSRF allowlists.
* **Login Guard Tarpit:** `record_login_failure` returns progressive delay
  decisions and `record_login_failure_and_wait` applies them asynchronously;
  both share bounded, temporary in-memory jails keyed by a hashed identity.
  At `max_identities`, a new identity evicts the least recently failed counter
  and a new offender evicts the soonest-expiring jail; expired state is pruned
  in time order on every call, and jail telemetry is emitted only for a jail
  that was actually created.
* **Honeypot bans:** `HoneypotLayer` refuses every request for an exact trap
  path. Under `Server` with a `static/` directory it sees unmatched paths only
  when the application sets its own `.fallback(...)` before the layer; since
  13.1.0, when `static/` exists, `Server` asks its router at start-up for each
  trap path of the `HoneypotLayer`s in use, without running the application,
  and logs a warning that names the first one neither a route nor a fallback
  of the application takes, or that lies under `/static/`
  (`server/unmatched.rs`); there is no warning when none is missed. It does
  not know which routes a layer wraps, so it does not notice a fallback or a
  route added after the layer, and it can name a trap of a layer that guards
  another router of the process. A direct hit bans the socket peer in this process (15 minutes and at
  most 100,000 bans by default); a load a page initiated, or a navigation the
  person at the browser started, is refused but not banned. Since
  13.1.0-rc.2 (security fix) a ban covers the peer's IPv4 address, also when
  it arrives IPv4-mapped (`::ffff:192.0.2.10`), IPv4-translated
  (`::ffff:0:192.0.2.10`) or under the well-known NAT64 prefix
  (`64:ff9b::/96`), or else its whole IPv6 /64, the prefix the rate limiters
  key IPv6 peers by; 13.0 banned the exact address, so rotating addresses
  inside a /64 avoided the ban, and one /64's hits could evict other
  clients' bans from a full ban list. Clients that share a /64, including proxies
  or load balancer nodes numbered from one /64 whose addresses the
  application sees, share its ban; the telemetry ban record's `reason` and
  the `warn` line name the covered range (`2001:db8:1:2::/64` or the IPv4
  address). `HoneypotState::unban_ip` (13.1.0-rc.2) lifts the ban that covers
  an address, in this process and in every clone of the state, and removes its
  records from the telemetry store (`SecurityStore::forget_ban`) unless another
  state in the process still bans the peer. Telemetry
  keeps the exact address. A trap hit sweeps expired records out of the telemetry
  store's ban table (at most 10,000) at most once per second instead of on
  every hit; `active_bans`, `active_banned_count` and `snapshot` still sweep
  on every read.

### 7.3. MFA and Security Evidence Boundaries
* **TOTP enrollment:** Secrets contain 160 bits derived from the OS RNG,
  verification accepts exactly six ASCII digits with constant-time comparison,
  and enrollment can emit an `otpauth://` URI or bounded SVG QR. Secret custody,
  recovery workflow and durable rate limiting belong to the application.
  `verify_totp_code` is stateless and accepts steps -1/0/+1, so it does not
  reject a replayed code. `verify_totp_step_after` implements RFC 6238
  section 5.2 by accepting only a step newer than the caller-supplied last
  accepted step; the application must persist the returned step per secret
  atomically before admitting the login. None of these functions limits
  attempts; the application must, per account and before verifying.
* **`cargo rullst make:mfa` (13.0.0-alpha.5):** generates server-side
  enrollment pages (the `build_mfa_qr_svg` QR code labelled with the account
  e-mail, the manual key, confirmation and removal with a current code) and a
  second sign-in step. After the first factor (the password, or a
  `make:oauth` provider) an enrolled account gets no session: the browser
  holds a random 160-bit id in a `Path=/login/mfa`, five-minute, `HttpOnly`,
  `SameSite=Lax` cookie, and `mfa_challenges` keeps its SHA-256 with the
  account, a same-site target, an attempt counter, the expiry and the account's
  session epoch. One live challenge per account keeps its attempts across new
  sign-ins, each of which gives it a new id and renews its expiry without ever
  moving it back; five codes are counted
  atomically before verification, a valid code deletes the challenge before the
  session is issued, and turning the factor on advances the account's session
  epoch so every other session ends. Since 13.1.0-rc.2 a new sign-in changes
  the live challenge with one conditional `UPDATE` that never writes the
  attempts, so parallel sign-ins cannot reset the count on any supported SQL server;
  turning the factor off, and `verify_step_up` for the application's own
  sensitive actions, count their codes against the same five (a valid code
  gives its own attempt back, since 13.1.0 only to the challenge that counted
  it). Since 13.1.0 they are refused, before the code
  is read, once the account has two attempts (`STEP_UP_ATTEMPTS`), so at least
  three of the five remain for the sign-in and a session alone cannot use them
  up. Someone with the first factor can still delay the owner's sign-in, by
  spending the five codes or by signing in again and so replacing the
  challenge: the limit of guesses takes precedence. A challenge started before
  the account's session epoch advanced (a password change or reset, "sign out everywhere")
  issues no session. The epoch is the one of the account row that passed the
  first factor: the generated sign-ins hand it to `second_step_at(id, epoch,
  target)`. `second_step(id, target)` reads the current epoch; it stays for
  the hooks earlier CLIs wrote and for the authentication contract, which has
  no session epoch and so does not get this last check, unless the application
  adds one to `ContractAccount` and to the `Account` of
  `src/controllers/mfa/account.rs`, which since 13.1.0 compares it: the
  application commits the new number before it ends the sessions. A statement
  that the
  database undid to end a deadlock or a serialization conflict (SQLSTATE
  `40001` or `40P01`) runs once more, and no other failure is repeated, so an
  attempt is counted once.
  `admin:mfa-reset <email>`, run by the application binary before
  `rullst::artisan!`, removes the factor and ends the sessions. Removing the
  factor, by that command or by turning it off, deletes the account's challenge
  in the same transaction (since 13.1.0), so a new factor starts with five
  codes. The generated
  code reaches accounts through the `cargo rullst auth`/SaaS model or the
  application's authentication contract (`src/auth_contract.rs`). Recovery
  codes, secret encryption at rest and durable per-account lockout beyond the
  challenge window remain application work.
* **Security CLI:** CycloneDX generation, MSRV/tool diagnostics, unsafe/IDOR
  source heuristics, network observations and compliance evidence are bounded
  checks. They do not certify a deployment, prove absence of vulnerabilities or
  replace provider/CI evidence tied to an immutable SHA.

### 7.4. Bounded JSON Schema Enforcement
* `JsonSchemaPolicy::from_schema` compiles an application-supplied JSON Schema
  2020-12 document once; `from_openapi_component` selects one explicit
  `components.schemas` entry from OpenAPI 3.1. OpenAPI 3.0 is rejected because
  it is not the same schema dialect.
* Construction caps serialized bytes, node count and depth, rejects non-local
  `$ref`/`$dynamicRef`, disables network/filesystem retrieval and selects the
  linear-time regex engine. The route-scoped Axum middleware first enforces the
  existing media-type, syntax, duplicate-key, payload-size and depth boundary,
  then returns `422` for schema mismatch without echoing values. A JSON media
  type is recognized in every spelling axum's `Json` extractor accepts (any
  ASCII case, parameters, a `json` subtype or `+json` suffix).
* The policy validates JSON bodies only. Authentication, authorization,
  ownership, business invariants and query/header/form parameters remain
  separate application boundaries.

### 7.5. Deterministic Threat Sentinel and Proof of Work
* `ThreatClassifier` assesses a bounded aggregate window supplied by the host
  against transparent thresholds for credential stuffing, API scraping and
  distributed automation. It does not collect traffic, infer identity, use a
  model or attribute a botnet.
* `ProofOfWorkGate` issues OS-random, HMAC-authenticated challenges bound to one
  canonical application subject. Tokens have bounded difficulty, TTL and
  cardinality; successful verification atomically consumes local state so only
  one concurrent verifier succeeds in the process.
* Classification is evidence, not authorization. The host chooses whether and
  where to challenge, provides an accessible fallback, rate-limits issuance and
  owns trusted proxy/device policy. Replay state is process-local; distributed
  enforcement, durable telemetry and cross-process one-shot consumption require
  an application adapter.

### 7.6. Authenticated Local SIEM Journal
* `AuthenticatedSiemSpool` is the opt-in authenticated counterpart to the
  compatible unsigned `DurableSiemSpool`. It normalizes each local v1 event,
  writes it synchronously under 16 MiB/4,096-record ceilings and authenticates
  sequence, key identifier, predecessor tag, payload length and exact payload
  with a domain-separated HMAC-SHA256 chain.
* `SiemKeyRing` accepts one active write key and at most seven historical
  verification keys. Key identifiers are bounded, key material is consumed
  into zeroizing storage, and secret-bearing `Debug` output is redacted. A
  rotation reopens the spool with the new active key plus every still-needed
  historical key; silently missing or wrong keys fail closed.
* This journal detects forged records, interior deletion/reordering and
  external length changes. Removal of a complete valid tail is indistinguishable
  from an earlier valid file unless the operator retains a trusted external
  checkpoint. Path/key custody, permissions, single-writer enforcement,
  rotation retirement, compaction, retention, backup, transport, retry,
  acknowledgement and dead-letter handling remain operator/application work.

### 7.7. Cryptography Providers (since 13.0.0-alpha.4)
* **TLS:** `aws-lc-rs` is the rustls crypto provider of every TLS connection
  a Rullst crate makes (reqwest, SQLx, Redis, SMTP, OTLP). No Rullst
  crate enables rustls' `ring` feature or a ring TLS feature of SQLx,
  lettre or testcontainers.
* **Primitives:** `rullst-core` and `rullst-capital` hash and sign with the
  pure-Rust RustCrypto `sha2` and `hmac` crates (since 13.0.0-alpha.5), and
  since 13.0.0-alpha.6 Core encrypts the recovery records of its
  `storage-multipart` feature with RustCrypto `aes-gcm` in the same `mp1.`
  format, so `rullst-core` no longer depends on `ring` with any feature. In
  the other crates `ring` stays a direct
  dependency for HMAC, digests, randomness and signatures, because it builds
  for wasm and edge targets. The exception is ES256 passkeys in `rullst-auth`
  (since 13.0.0-alpha.6): the credential public key (an uncompressed SEC1
  point, checked at registration and in the passkey stores) and the assertion
  signature are checked with `aws-lc-rs` instead of `p256` and `ring`, only
  with `rullst-auth`'s `passkeys` feature (`auth-passkeys` in the facade;
  `sqlite` and `passkey-postgres` include it), so an application without
  passkeys does not compile aws-lc-rs for them. `rullst-auth` is native-only
  in the facade.
* **Process default:** `Server` start-up (Core `tls`, which every feature
  that makes TLS connections enables), the OTLP exporter, Redis TLS
  connections and the standalone `rullst-studio` binary install aws-lc-rs as
  the rustls process default only when none is installed; an application's
  provider installed first is kept. Installation never panics. Since
  13.0.0-alpha.6 SQLite-only and database-free feature selections compile no
  TLS stack, and Studio's revenue dashboard needs its `capital` feature (the
  facade's `capital`). See
  [cryptography providers](security-architecture.md#cryptography-providers).

### 7.8. Per-Peer Rate Limit and IPv6 /48 Ceiling
* **Limits:** `rate_limit_middleware` and `peer_rate_limit_middleware` (with
  an explicit `PeerRateLimiter`) keep fixed one-minute windows, without
  burst: 120 requests per IPv4 address or IPv6 /64 of the verified socket
  peer (IPv4-mapped IPv6 keyed as IPv4), and a ceiling on the requests that
  all IPv6 clients of one /48 make together. An IPv6 request is refused at
  the ceiling before its /64 takes a key in the per-client table, and is
  counted against the /48 only after its /64 admitted it. Each table holds
  at most 16,384 keys and refuses new keys while full.
* **`Retry-After` (since 13.1.0):** the `429` of a used-up budget says when
  that window ends, in whole seconds rounded up; at the /48 ceiling it is the
  later of the /48 window's end and that of the client's own /64, when that
  is used up too. A client can still be refused then if others use up a
  shared budget first. The `429` of a full table has no `Retry-After`,
  because it ends with another client's window. Core's `Server::rate_limit`
  and `rullst::rate_limit_middleware` compute it from the refused key's
  bucket and the refill rate: the seconds until it holds a whole token, at
  least 1, and no header when it never will (no refill, or a capacity below
  one token). `RateLimiter::check`, `check_and_consume` and `is_rate_limited`
  still return only a `bool`; `RedisRateLimiter::check` returns `retry_after`
  for the application's own response.
* **Ceiling (configurable since 13.1.0-rc.2):** 480 by default, so an
  application that sets nothing keeps the 13.1.0-rc.1 behaviour. `[security]`
  `rate_limit_ipv6_48_per_minute` in `Rullst.toml` (Core's
  `SecurityConfig::rate_limit_ipv6_48_per_minute`) or
  `PeerRateLimiter::try_with_ipv6_48_per_minute` accepts 120 to 4,096.
  Below 120 one client of a /48 would be refused before its own limit; above
  4,096 one /48, which can hold keys of two consecutive windows, could take
  more than about half of the per-client table. `SecurityConfig::validate`,
  and therefore `Server` startup, refuses a value outside the range with
  `ConfigError::InvalidSecurityConfiguration` naming the setting; the
  builder and `PeerRateLimiter::from_security_config` return
  `RateLimitError::Ipv6PrefixCeilingOutOfRange`. A TOML value that is not a
  non-negative integer is a parse error with its line and column, like
  every other setting. The ceiling cannot be turned off; the per-client 120
  is not configurable.
* **Where the setting is read:** `rate_limit_middleware` reads
  `RullstConfig::global()` once per process, at the first request it handles.
  A `Server` publishes its validated configuration before accepting
  requests; without one, the application publishes it with
  `RullstConfig::set_global` first, or the defaults apply. A published
  value outside the range (only possible without validation) makes the
  middleware log an error naming the setting and answer `500` to every
  request. Core's `RateLimiter` and `rullst::rate_limit_middleware` do not
  read the setting and have no /48 ceiling.

### 7.9. Public Form Guard (since 13.1.0-rc.2)
* **Contract:** `FormGuard::try_new(key, form)` builds an opt-in, stateless
  check for one named public form. A key under 32 bytes, or a form name that
  is empty, over 128 bytes or has control characters, is
  `SecurityError::General`. No `Server` setting, default or generated project
  uses it.
* **Token:** `issue` returns the Unix time in milliseconds as 16 letters,
  followed by the 64 of HMAC-SHA256 over the form name, a NUL byte and those
  16 letters. A letter is four bits, `a` (0) to `p` (15), most significant
  first, and only this spelling is accepted. A token has no digits, so Core's
  PII masking cannot take part of it for a card number. The key is HMAC-SHA256 of `rullst.form-guard.v1` under the
  given key, which is not retained. `check` requires exactly 80 bytes and
  compares the tag in constant time before it parses the time.
* **Result:** `check(token, honeypot)` returns, in this order, `Invalid`
  (missing, altered, another form or key), `Expired` (older than the maximum
  age), `Suspicious(HoneypotFilled | IssuedInFuture | TooFast)` or
  `Accepted`. The limits are 3 seconds and 2 hours, both inclusive;
  `try_with_times` replaces them and refuses a minimum that is not below the
  maximum. The guard only reports; the application stores a suspicious
  message marked as such and shows the form again after `Expired` or
  `Invalid`.
* **Limits:** a token can be reused until it expires, and a program that waits
  or a person passes; the route also needs a rate limit.
* **Links:** `contains_link` reports `scheme://`, `www.` and a domain with a
  path that ends in `.com`, `.net`, `.org` or two lowercase letters other than
  `js` and `ts`, in time linear in the text. What it recognises may change
  between versions. `FormGuard` never calls it.

---

## 📡 8. IoT, Firmware Security & Protocol Frames (`rullst-iot`)

### 8.1. Ed25519 OTA Firmware Gate
* **Firmware Verification:** Strict Ed25519 signature validation over a cryptographic manifest `[target, version, rollback_counter, firmware_len, firmware_sha256]`. Since 13.0.0-alpha.5 `OtaManager::begin_update` checks the target, the counter and the signature before any image byte and returns an `OtaImageVerifier` that hashes the image chunk by chunk and checks its length and digest in `finish`; `verify_update` runs the same checks on one slice. A device builds the manifest from received fields (`OtaManifest::new`) or parses the canonical signing bytes (`OtaManifest::from_signing_bytes`), so it hashes the image once and never needs it as one slice.
* **Anti-Rollback Protection:** Verification rejects any counter lower than or equal to the state loaded into the manager. The recommended `RollbackCounterStore` path additionally performs an exact compare-and-set and may report success only after a strictly increasing value is durably committed across reset. A retry of the same verified manifest after an ambiguous store failure completes only when the store reports, and a fresh load confirms, exactly that manifest's counter; an equal stored counter without such an earlier attempt remains a conflict, and so does a retry when the store recorded another manifest with that counter (13.1). Since 13.1, a store that also records the committed manifest's SHA-256 in the same transition (`compare_and_set_with_manifest`, `load_committed_manifest`; the defaults record nothing) lets `OtaManager::resume_committed_update` finish, after a power loss before the bootloader switch, exactly that manifest: target, strict signature, counter and image are checked again, and the commit moves no counter. Atomicity, integrity, wear-leveling and power-loss behavior are obligations of the caller's platform adapter and require hardware-specific evidence.
* **Commit Invariant:** In-memory partition selection and store-backed counter commit are blocked until full cryptographic verification succeeds. `verified_target_partition` exposes the inactive bank (opposite `current_partition`) for platform flash/read-back before commit. The v13 `new_with_running_partition` constructor takes the bank the bootloader started, while the older constructors assume `PartitionA` and require platform code to call `with_running_partition` (13.0.0-alpha.5), which also discards an update verified for the other bank; since 13.0.0-alpha.5 `current_partition()`, `status()` and `firmware_version()` read the manager's state, whose fields are private. A commit selects the other bank for the next boot but does not change `current_partition()`, so an update verified again before reboot never targets the running bank. The compatibility `commit_verified_update` path is process-local and does not claim persistence, flash or bootloader control.

### 8.2. Embedded Sensor Frames (`#![no_std]`)
* `rullst-iot` core models compile under bare-metal `#![no_std]` targets with
  `alloc` and an application `#[global_allocator]`. CI links a Cortex-M4
  (`thumbv7em-none-eabihf`) firmware that ran the suite on a micro:bit V2;
  other targets are not built in CI. The Ed25519 check in
  `OtaManager::begin_update` and `verify_update` needs about 8 KiB of stack.
* `cargo rullst make:iot <DeviceName>` generates and registers a local telemetry
  module, enables the umbrella `iot` feature and refuses unsafe names or
  collisions. It does not install firmware, a HAL, MQTT or CoAP.
* `IotDashboard` renders an escaped HTML snapshot as `IotHtml` (13.0.0-alpha.5),
  the reading with at most two decimals. It does not infer online
  state or provide a live device connection.
* `MqttPublish` encodes one bounded MQTT 5 PUBLISH packet with validated topic,
  minimal Remaining Length, QoS/packet-identifier invariants and an empty
  property section. `CoapRequest` encodes bounded RFC 7252 base requests with
  a token, ordered URI-Path (1-255 bytes per segment, never `.` or
  `..`)/Content-Format options and a non-empty payload marker. Both compile under `no_std`; neither opens a socket or owns protocol
  session state. Both allocate their output fallibly: a refused allocation is
  `AllocationFailed` (both error enums are `#[non_exhaustive]` since
  13.0.0-alpha.5), never an abort.
* 🔵 **`[Roadmap]` MQTT/CoAP Transport:** Async connections, TLS/DTLS, broker
  negotiation, acknowledgements, retransmission/congestion control, block-wise
  transfer and interoperability matrices remain separate integration work.

### 8.3. Device telemetry ingestion (`rullst::iot_ingest`, facade feature `iot-ingest`)
* 🟢 **`[Implemented / Bounded]`, Extension (13.0.0-alpha.5):**
  `TelemetryReceiver<D: DeviceDirectory>` accepts one `SensorTelemetry` JSON
  object or an array over `POST`, from devices authenticated one by one, and
  publishes each accepted request to a `BroadcastManager` channel (default
  `iot.telemetry`, event `telemetry`) as a JSON `TelemetryBatch`.
* **Authentication:** each device has a bearer token (`DeviceToken`: `rdt1_`
  plus 32 CSPRNG alphanumerics, `Debug` redacted); a `DeviceDirectory` stores
  and looks up only its SHA-256 (`TokenHash`) and reads current state on every
  request, so a revocation applies to the next one.
  `TelemetryReceiver::machine_endpoint` registers the route with
  `MachineEndpoint::verified_bearer`: one `Authorization: Bearer` header, no
  `Cookie`, `Origin` or `Sec-Fetch-Site`, and the CSRF exemption only after
  verification. The verifier attaches `AuthenticatedDevice`; the handler
  answers `401` without it, so a route mounted without its machine endpoint
  accepts nothing. A directory failure fails closed (`401` from the verifier,
  `503` when recording the delivery).
* **Bounds:** body (16 KiB, 256 B–1 MiB), readings per request (64,
  1–1,024), each reading's `device_id` equal to the token's device (`403`),
  metric 1–64 bytes of `[A-Za-z0-9._-]`, finite value, timestamp at most
  5 minutes ahead and 24 hours old (both configurable), per-device fixed-window
  rate (120/min; `429` with `Retry-After`) with state for at most 10,000
  devices per window (since 13.1 1–100,000 with `with_max_tracked_devices`; a
  further device gets `429` until a window ends), and an optional `X-Rullst-Firmware` header (1–64 printable ASCII).
  Every refusal is an `IngestError` with a stable code, a JSON body and
  `Cache-Control: no-store`.
* **Directories:** `MemoryDeviceDirectory` (process memory, for tests and
  fixed lists). A persistent registry is application code over the
  `DeviceDirectory` trait; `examples/iot-gateway` keeps it in an ORM model,
  so no table schema is part of the framework's contract. `validate_device`
  checks ids (1–64 bytes of `[A-Za-z0-9._-]`) and names.
* 🔵 **`[Roadmap]`:** MQTT/CoAP ingestion, device certificates (mTLS),
  per-device scopes, durable delivery and cross-instance fan-out.

---

## 🤖 9. AI Agent & LLM Orchestration (`rullst-ai`)

### 9.1. Guarded AI Client
* `AiClient::auto()` and Nexus share `AutoAiConfig`. Resolution uses one
  snapshot in OpenAI/custom, Anthropic, Gemini, DeepSeek, Groq, Ollama order.
  Empty environment values are absent; explicit mocks remain offline. With no
  provider, development and test get the offline fixture, while staging and
  production return `AiError::ConfigError` from `AiClient::auto()` (a client
  from `AutoAiConfig::into_client()` has no provider, so requests fail).
  Provider variables come from the process environment; staging and
  production are resolved as `Server` resolves them, from the process
  `RULLST_ENV` and `APP_ENV`, then `.env`, then `[app] env`. Groq
  requires `GROQ_API_KEY` plus `GROQ_MODEL`; a custom `OPENAI_BASE_URL` requires
  `OPENAI_API_KEY` plus `OPENAI_MODEL` and uses the HTTPS chat-only compatible
  adapter. Configuration indicators do not attest network/account health.
* Provider-agnostic interface for **Google Gemini, OpenAI, Anthropic Claude,
  DeepSeek, Ollama, and explicit OpenAI-compatible endpoints**. The compatible
  adapter is chat-only by default; applications declare optional request shapes
  for one exact model. Loopback may be unauthenticated, cloud requires
  HTTPS/Bearer, and unrelated protocols implement the public `AiProvider`
  boundary rather than passing through arbitrary HTTP.
* **DeepSeek and Ollama presets (13.0.0-alpha.5):** both services implement the
  OpenAI shapes, so they are named constructors of the compatible adapter, not
  separate providers. `OpenAiCompatibleProvider::deepseek(api_key)` targets
  `https://api.deepseek.com` (model `deepseek-flash`, `try_with_model` for
  another) with chat, JSON mode and streaming with usage; its JSON Schema
  output alone uses DeepSeek's `/responses`, because DeepSeek's Chat
  Completions accepts no `json_schema` format, and it is enabled only for the
  models DeepSeek documents there. `OpenAiCompatibleProvider::ollama(host,
  model)` reads the host like `OLLAMA_HOST`, targets its `/v1` API without a
  credential (plain HTTP to any host, since nothing secret is sent) and adds
  embeddings (`nomic-embed-text` by default), image input and JSON Schema. The
  presets keep the provider names `DeepSeek` and `Ollama` in errors and the
  offline `mock_*` behaviour of the former `DeepSeekProvider` and
  `OllamaProvider`.
* **Prompt Injection Firewall:** Real-time token heuristics intercepting prompt exfiltration, instruction overrides (`DAN mode`), and delimiter injection attacks.
  `AiGuardrails` refuses as `data_exfiltration` an image that a renderer or
  a browser could load from a remote address, wherever it stands (code
  included). Markdown images are read by `pulldown-cmark` (plain, GFM and
  all extensions) and by a bracket reader; since 13.1.0-rc.2 the reader
  refuses an image beside a remote link reference definition only when its
  label, or the label after it, could name that definition (labels compared
  by their ASCII letters and digits; a non-ASCII label, one with a
  backslash, `&`, `%` or bracket, and a definition that does not open its
  line match everything). Since 13.1.0-rc.2 an image, with or without its own local
  destination, is also refused when a later `]` that could end its label
  is followed, after white space, line breaks or block quote markers, by a
  destination that is not certainly local or a label that could name a
  remote definition. Such a `]` is one that closes no bracket opened after
  the image (paired with and without backslash escapes, and with and
  without code spans, `<…>` tags and `$…$` hiding brackets), the `]` of a
  label right after the image's own, and every `]` after the image in the
  same paragraph (up to a blank line), however brackets pair and whatever
  spans stand between; for this last reading the white space before a
  target does not cross a blank line, `>` counts only where it opens a
  line, and an image inside a code span counts unless, from the start of
  the text, every backtick run has the same length and pairs on its line
  (U+2028 and U+2029 end a line) and no `[`, `<` or `\` stands outside the
  spans before it. White space includes U+0002, U+0003 and U+001C to U+001F, and the image
  readers read the text both with the removed format characters removed
  and as written. The bracket reader also reads the text without each line
  that starts like a link reference definition (with a destination or
  title line after it and the blank lines after them), with those lines
  kept and only the blank lines after them removed, without the blank
  lines between the items of a list holding a line that starts with `>`
  or a nested list and after it, and with the definition expressions of
  several renderers applied as written to the text in its written case
  (each definition holding a `!` both removed and kept, a title after
  blank lines left as text, the removal repeated until none is left,
  definitions removed inside list items at any indentation), naming labels
  by the definitions of the whole text. Where setting `<code>` elements
  and blocks aside first, as one renderer does, makes a definition, the
  text is read that way too. A text for which these readings cannot be
  made within their bounds (more than three definitions holding a `!` or
  following a block on its last line, a `<code>` element holding the edge
  of a block in a text with definitions, a removal repeated too often, or
  readings that with the text hold more than 256 KiB, which a definition
  plus a quoted list can reach from about 50 KiB) is refused. U+2424 counts as white space
  between an image's label and its target. The image readers
  also read it without its C0 control characters other than tab and line
  feed. A nested `]` followed by white space and `(` makes a label
  unclear, and white space between the slashes of a leading `//` counts as
  an address. Since 13.1.0-rc.2 raw HTML `img`, `image`,
  `source`, `input`, `video` and `audio` start tags, which run to where the
  HTML tokenizer ends them (or to the end of the text), are refused when a
  `name=value` pair in them, quoted or not and also inside another value,
  whose name ends in `src`, `srcset`, `href` or `poster` holds a value with
  a `:` or a `//` or backslash authority, as written or after HTML
  character references (percent-encoding is not decoded); the tags are also
  looked for with decimal references and backslash escapes decoded in the
  whole text, as one renderer writes them. Since 13.1.0-rc.2 an attribute
  is refused near a construct whose text a renderer could write into an
  HTML attribute: after the first `[` of a paragraph that holds a label
  with a destination, reference or definition, after an address with a
  code span directly behind it, in braces, and on a line that opens a
  code fence, table or directive. It is refused when it is `src`,
  `srcset`, `imagesrcset`, `background`, `poster` or, in braces, `href`
  with a value that is not certainly local, a `style` value with a function that can
  take an address, an event handler, `srcdoc`, or a name that starts with
  `hx-`, `data-hx-`, `sse-`, `ws-`, `x-`, `v-`, `ng-`, `data-ng-`, `@` or
  `:` (or a
  quoted `_`), which a script library on the page reads. A fenced block
  that three or more backticks open at the left margin, outside an HTML
  block or a formula, with a language name or nothing else behind them, and a code span
  on one line outside brackets, a target, braces and tags are not judged
  for these attributes; an indented block (a list item's), one that names
  more than the language, one after a mark that renderers may read
  differently, and a code span after a backtick whose pair renderers may
  not agree on are. A renderer that knows no code fences
  reads attribute lists, and quotes that end an attribute early, in a
  fenced block too, and front matter, template comments and some formulas
  that need an optional extension are not taken into account. When the value of any
  attribute near a construct could stay open where the construct ends, one
  of these attributes anywhere in the text, code included, is refused. An
  `image` tag that
  holds a link or a web address is refused as well, because an SVG image
  loads the `href` of a link written into it. Image and figure
  directives, and a construct one renderer writes as an embedded frame,
  are refused with a source that is not certainly local. This also
  refuses text about HTML beside a link and code that builds HTML (4 of
  19,837 Markdown sections from npm packages, none of 48,678 Markdown
  sections and 24 of 5,500 `.rs` files from crates.io).
  More than 64 such pairs in a tag, a value over 4 KiB and more than 64
  such tags in a
  text are refused. Since 13.1.0-rc.2 the image readers read texts of at
  most 64 KiB, so the check's time stays bounded (about 0.15 s in a
  release build for the slowest of 1,812 generated 64 KiB shapes): a
  longer text that holds
  a `![` or such a tag in any of the readings is refused unread, and one
  that holds neither is not refused for its length; the rule for
  attributes reads a text of any length. Other elements
  and `<meta>` refresh are not inspected, and CSS and event handlers in tags the text
  itself holds only near a construct as above. Invisible controls are refused
  as `invisible_unicode`, except the characters ordinary text uses (removed
  before phrase matching), flag emoji whose tag characters spell an
  ISO 3166-2 subdivision code of the built-in table, and one ideographic
  variation selector directly after a CJK unified ideograph (13.1.0-rc.2).
  `rullst-security`'s `LlmFirewall` shares the invisible-character rule.
* **Large texts leave the async worker (13.1.0):** the async calls of
  `rullst-ai` (the clients, the built-in providers, the fallback chain, the
  default methods of `AiProvider`, `StatefulChat`, `RagPipeline` and
  `AdaptiveAiEvaluator`) read a text over 2 KiB on a thread of its own, not on
  Tokio's blocking pool, where a caller in `Handle::block_on` could wait for
  the thread it holds. The verdicts are those of the synchronous check. The
  messages of a request count together and are read in one hand-over for each
  pass; a built-in provider's own pass is a second one. At most one reading
  per available CPU runs at a time in a process. A text that waits is due
  some time after it arrives, longer for a longer text up to a maximum, and
  what is due first is read first: a short text goes before a longer one that
  arrived shortly before it, and no text waits for one that arrives later than
  the maximum after it. The 2 KiB, the delay (now 150 microseconds per byte)
  and its maximum (now ten seconds) are current values, not promises. A call
  that waits owns no place, also when its program does not poll it. The wait
  has no limit of its own: dropping the call, or cancelling a stream (`StreamingAiClient` and the built-in
  providers' `stream_chat`) or an evaluation, ends it. Each call that waits
  holds a second copy of its text, and nothing limits how many wait: that is
  the application's request limit. A reading whose caller is gone stops before
  the next message. A reading that does not finish (it panicked) fails the
  call with an `AiError`, whose variant can change, and nothing is sent.
  Without a Tokio runtime the text is read in place. When a thread cannot be
  started, the call works in place: it reads what is due next, texts of other
  calls too, until its own was taken and another thread is there for the rest.
  Where there is only one place (one available CPU), or no other thread, it
  goes on until no text waits. The queues of the mail attachment scan and of
  password hashing do the same.
  `AiGuardrails::inspect` and `prepare` are synchronous and read on the thread
  that calls them, whatever the size. The service of
  `make:chat-session` checks a message before it saves it, with these
  functions on Tokio's blocking pool, without a limit of its own. The text a
  stream delivers is not read by the guardrail.
  `rullst-security`'s `ai_firewall_middleware` parses and inspects a body
  over 64 KiB on Tokio's blocking pool, as `RaspSecurityLayer` does: at most
  one per available CPU at a time (at least two) for both layers together,
  the others waiting in arrival order without a time limit. A place that
  frees belongs to the next request until that request is polled, so an
  application that calls its own router must keep polling its large requests;
  the server always does. A body whose inspection does not finish is refused
  with `503`.
* **Automated PII Masking:** Scrubs check-digit-valid CPF/CNPJ numbers (canonical formatted or unformatted), card-like digit runs (Core's `mask_pii`, which since 13.1.0 leaves the digits of UUIDs, hexadecimal tokens and SVG shapes alone) and email usernames prior to outbound LLM dispatch. Alphanumeric CNPJs and other identifiers are not recognized.

* **Token usage (v13):** `chat_with_usage`/`send_with_usage` return a
  `ChatCompletion` with optional `TokenUsage` parsed only from documented
  provider fields (OpenAI/DeepSeek `usage`, Anthropic `usage`, Gemini
  `usageMetadata`, compatible servers' `usage`, Ollama's included). Streams
  report it through `AiStreamSink::usage` and `StreamSummary::usage()`;
  compatible configurations request it only with `with_stream_usage()`.
  Missing counts are `None`, never estimated.
* **Provider HTTP errors (13.0.0-alpha.5):** an unsuccessful status from any
  provider or stream is `AiError::HttpStatus(AiHttpError)`: the status code as
  a number, the `Retry-After` delta in seconds (or Gemini's `RetryInfo`
  delay), and the provider's error code and message from at most 16 KiB of
  JSON body, one redacted line of at most 300 characters. Its text keeps the
  `<Provider> returned HTTP <code> <reason>` prefix. Transport and JSON
  failures carry `AiRequestError` and `AiJsonError`, which keep the library
  error private and in the `source()` chain.

### 9.2. Bounded Streaming and Cancellation
* `StreamingAiClient<P>` preserves static dispatch, reapplies the mandatory
  input guardrails and enforces at most 65,536 non-empty chunks (4,096 before
  13.1), 64 KiB per chunk and 2 MiB aggregate output independently of the
  provider. The built-in SSE transports read at most 64 MiB of raw response
  (13.1; 2 MiB before), 1 KiB for each of the 65,536 chunks, and buffer one
  pending event of at most 128 KiB. OpenAI-compatible servers send about one
  token per chunk inside 220 to 340 bytes of repeated fields, so 2 MiB ended
  such a stream after about 6,000 to 9,000 events; a reply at both limits is
  about 23 MiB on the wire. Under smaller `StreamLimits` the raw limit is
  1 KiB for each allowed chunk plus the allowed text, never below 2 MiB.
  Non-streaming responses keep their 2 MiB limit.
* An OpenAI-compatible configuration may explicitly declare SSE streaming. The
  transport requires `text/event-stream`, bounded raw bytes, supported chat
  deltas and `[DONE]`; malformed, truncated or oversized streams fail closed.
* Anthropic (Messages SSE, requiring `message_stop`) and Gemini
  (`streamGenerateContent?alt=sse`, requiring a final `finishReason`) stream
  natively (v13) under the same bounds and guardrails; unknown Anthropic events
  are ignored and error events expose only their type. Truncated or withheld
  replies (Anthropic `max_tokens`/`model_context_window_exceeded`/`refusal`,
  Gemini `MAX_TOKENS` or safety-class reasons) fail in streaming and
  non-streaming paths alike. So does an OpenAI-compatible `finish_reason` of
  `length` or `content_filter` (the non-streaming path since 13.1.0), as on
  the native OpenAI transport, and since 13.1.0 a DeepSeek `/responses`
  answer whose `status` is `incomplete`. Since 13.1, Anthropic and
  OpenAI-compatible providers built with `with_truncated_replies()` return a
  reply cut at the output token limit (`max_tokens`, `length`) from
  `chat_with_usage` as partial text marked by `ChatCompletion::is_truncated()`;
  plain-text methods and streams still fail, and so do the other reasons. The
  offline mocks cut an opted-in reply to the output token limit in words.
* `AiCancellation` races the initial request and every streamed body read. It
  drops local transport work but does not prove upstream cancellation or stop
  provider billing. Non-compatible protocols and ordinary non-streaming calls
  retain deadline/drop semantics.
* **Stream timeouts (13.1):** the Anthropic, Gemini and OpenAI-compatible
  streams are not bounded by the whole-request deadline. The response headers
  must arrive within the request timeout (`with_request_timeout`, 30 seconds by
  default), each body read within the stream idle timeout
  (`with_stream_idle_timeout`, the request timeout by default) and the whole
  reply within the stream total timeout (`with_stream_total_timeout`, 10
  minutes by default, or the request timeout when that is longer). Passing a
  bound is `AiError::RequestError` with `is_timeout()`, also after partial
  output; an error status whose body misses the idle timeout keeps its status
  without the provider message. Non-streaming requests keep the request
  timeout from start to end.

### 9.3. Bounded Tenant-Aware RAG
* `RagPipeline::answer` requires a trusted Core `TenantContext` and composes
  guarded embedding, a static-dispatch application `RagRetriever`, bounded
  context selection, guarded generation, source metadata, and one required
  terminal `RagAuditSink` event.
* Retrieved documents carry the trusted tenant tag. The pipeline rejects
  mismatches, over-return, injection heuristics, empty context, non-finite
  embeddings, and unavailable mandatory audit evidence rather than silently
  generating an ungrounded response. A guardrail block of the assembled prompt
  is audited as `ContextRejected` before any provider call. Since 13.1.0-rc.2
  each document is masked whole, cut to its budget and then checked, so only
  the part that is sent can reject the query. An assembled prompt over the
  image check's 64 KiB bound that holds an image in any passage is refused
  (`ContextRejected`); keep the prompt within it (the default 32,768-character
  context does for one-byte text, not for CJK) or store documents without
  images.
* Context limits count Unicode scalar values per document and in total. The
  audit event omits raw question, context, embeddings, provider bodies, and
  answer; its SHA-256 query digest is correlation metadata, not encryption.
* `InMemoryRagRetriever` and `InMemoryRagAuditTrail` are bounded process-local
  development/test implementations. The retriever scores every document of the
  tenant and copies only those it returns (since 13.1). `DurableRagAuditTrail` and
  `DurableToolAuditTrail` add bounded, synchronously persisted, versioned local
  evidence with restart validation and fail-closed corruption/quota handling.
  An append returns only after a `sync_data` that covers its record, and
  appends that run at the same time share one flush (since 13.1).
  `RagPipeline::answer` records through `RagAuditSink::record_async`, whose
  default calls the synchronous `record` and which `DurableRagAuditTrail`
  overrides to write and flush on Tokio's blocking pool, so concurrent answers
  do not hold runtime workers during the flush. `ToolRegistry::execute` and the
  trails' `entries` stay synchronous. A trail whose last append was cut short
  by a crash fails to open until the host calls the trail's `discard_torn_tail`
  (since 13.1), which removes at most one unfinished record, puts back a
  missing newline after an intact last record, refuses any other defect, and
  returns which of these it did (`DurableAuditRepair`).
  An open trail holds a shared file lock (on Windows, the file's sharing mode)
  that makes the repair fail with `DurableAuditError::InUse`; trails of 13.0
  and 13.1.0-rc.1 take no lock.
  They are single-process writers; their SHA-256 frames detect corruption but
  do not authenticate events. Production hosts own authoritative tenant and
  ownership predicates, durable/external vector adapters, ingestion/deletion,
  model/vector compatibility, output policy, directory permissions,
  rotation/retention/backup, external audit delivery, tuning, evaluation and
  recovery.

### 9.4. Bounded Conversational Memory
* `StatefulChat<M>` uses static dispatch over `ChatMemory`, requires a trusted
  `TenantContext` and validated `ConversationId`, loads only the configured even
  number of recent messages, applies the guarded `AiClient`, and persists the
  user/assistant exchange only after generation succeeds. A new message or a
  response that the guardrail refuses, or a response that is empty or larger
  than 64 KiB, is rejected as a generation failure and not persisted.
* Replayed history (since 13.1.0-rc.2): the guardrail judges each message of a
  request on its own. A refused `user` or `assistant` message marked with
  `Message::stored()` that stands before the last `user` message is replaced in the request by the fixed
  text `[This earlier message is not available.]` with the same role; every
  other refused message fails the request with `AiError::BlockedByFirewall`,
  marked or not: a `system` message always, since the model must not answer
  without an instruction, and every message of a request without a `user`
  message. The marked history is judged after the rest of the request. The
  client, the streaming client and the built-in providers apply this rule. The stored
  text is neither changed nor sent. An `info` event of target
  `rullst_ai::guardrail` carries `reason` (the threat code) and `replaced` (a
  count), and no text. `ChatMemoryEntry::message()` returns marked messages;
  `ChatBuilder::message` adds a message with its mark; the mark is not part of
  equality or of the serialized form. The service of `make:chat-session`
  checks the user's text before saving it, as written and with personal data
  masked, and marks its history: the newest 100 rows, with the newest 10
  `system` rows before them when those are older, both read through the
  index on `(session_id, id)` that its migration creates. It judges the `system` rows it sends the
  same way before it saves anything, so a refused one fails every turn. It does not judge replies; the page that shows
  them must not load remote content. `StatefulChat` of the crate does judge
  them, because the application would render them.
* `InMemoryChatMemory` is deterministic, tenant-partitioned, cardinality-bound,
  and intended for tests/local use. The opt-in `sql-memory` adapter supports
  SQLite, PostgreSQL, MySQL, and MariaDB through a dedicated SQLx Any pool.
* The SQL adapter advances an even conversation revision and inserts both
  messages in the same transaction. A compare-and-swap predicate rejects stale
  cross-process writers; Rullst deliberately does not retry the provider call.
  History reads bind the tenant/conversation and never include rows newer than
  the revision observed by that read. Tenant and conversation IDs compare
  case-sensitively on every backend: MySQL/MariaDB tables declare the key
  columns `CHARACTER SET ascii COLLATE ascii_bin`, and each tenant-scoped
  MySQL/MariaDB statement also compares the key byte-exactly. `prepare_schema`
  never alters an existing table; a legacy case-insensitive table fails closed
  for IDs that differ only by case (`InvalidConfiguration` on
  `ensure_conversation`) until the operator applies the documented migration.
* Message text is not encrypted by this adapter. Authenticated conversation
  ownership within a tenant, retention/erasure, provider audit, backups,
  migration governance, and user-facing conflict retry remain host policy. The
  generated Turso/custom-model scaffold is a separate application-owned path.

### 9.5. Authenticated Audit Export
* `AuditDeliveryClient` exports an application-minimized serializable event in
  a versioned JSON envelope of at most 16 KiB. Cloud endpoints require HTTPS;
  local HTTP(S) requires a literal loopback IP. Redirects and ambient proxies
  are disabled.
* HMAC-SHA256 covers a domain separator, key ID, Unix-millisecond timestamp and
  the exact body. A caller-supplied event ID remains unchanged across one to
  five attempts. Only transport/deadline errors, HTTP 429 and HTTP 5xx are
  retryable, and a closed acknowledgement of at most 8 KiB must bind that ID.
  `AiCancellation` races request, body and retry waits. Empty or `mock_*` keys
  select deterministic offline behavior.
* A timeout may follow remote acceptance. The receiver therefore owns
  signature and freshness verification, event-ID deduplication, authorization,
  persistence, retention, key distribution/rotation and operational
  availability. The client does not minimize arbitrary event values or provide
  a durable outbox/SIEM service.

### 9.6. Bounded Adaptive Evaluation
* `AdaptiveAiEvaluator<P>` keeps static provider dispatch and reapplies the
  mandatory prompt guardrail on every strategy-generated prompt. A scenario
  is capped at 32 turns, 16 KiB per prompt and 2 MiB per response, with an
  independent per-turn deadline and `AiCancellation` raced against each call.
* `AiEvaluationStrategy` temporarily receives the bounded response or a
  low-cardinality guardrail/provider/deadline outcome and explicitly chooses
  pass, fail, inconclusive or a next prompt. The synchronous strategy is
  application code and must not persist/log model text without policy.
* The version-1 JSON report records caller-supplied suite and exact
  model/configuration subject labels, provider name, terminal code and only
  per-turn byte counts/outcomes. It retains no prompt, response or provider
  error. Subject labels are assertions, not automatic model discovery.
* Deterministic repository fixtures prove bounds, feedback, redaction,
  cancellation and status semantics. Operators still version domain corpora,
  run them against every exact live model/configuration and review results; a
  pass is not universal safety, groundedness or jailbreak-resistance evidence.

---

## 📊 10. Control Center & Admin Interfaces (`rullst-studio` & `rullst-nexus`)

### 10.1. Rullst Studio (`http://127.0.0.1:5555`)
* Local-first developer dashboard with a server-rendered dark interface; browser
  assets and final page policy remain deployment concerns.
* Process observations sourced from `RadarSnapshot::collect()` and explicitly
  supplied local collectors; unsupported values remain unavailable.
* Generated applications start the standalone Studio only in debug builds and
  bind it to loopback. Since 13.1.0 `run_studio` prints its address once it
  listens there, and the starters print none themselves. Its local capability
  verifies the direct loopback peer,
  accepts only a local `Host` authority, requires same-origin `Origin` on unsafe
  methods, and rejects missing origins on mutations. Responses carry
  `Referrer-Policy: same-origin` so that browser form posts keep the real
  origin; `Origin: null` is accepted only with `Sec-Fetch-Site: same-origin`,
  never alone or from a same-site document. Since 13.0.0-rc.1 it refuses
  requests with a forwarding header (`Forwarded`, `X-Forwarded-For`,
  `X-Forwarded-Host`, `X-Forwarded-Proto`, `X-Forwarded-Server`, `X-Real-IP`,
  `Via`, `CF-Connecting-IP`, `True-Client-IP`; other names such as
  `X-Forwarded-Port` or `X-Client-IP` are not checked) or over HTTP/1.0,
  and requests whose `Server` resolved staging or production, and the
  capability fails to build when the process `RULLST_ENV`/`APP_ENV` is staging,
  production or invalid. A same-host proxy or tunnel that adds no forwarding
  header and speaks HTTP/1.1 or newer is indistinguishable from a local
  browser. This is a local DNS-rebinding/CSRF boundary, not production
  authentication. Core's smaller UI behind `cargo rullst studio` applies the
  same request check since 13.1.0 (`403` otherwise) and does not start when
  the project resolves to staging, production or an invalid environment; it
  does start in a release build.
* Queue, revenue, security and telemetry pages report only values supplied by
  their configured process-local source. The queue page labels its status
  counts as covering only its 50 most recent records; the pending count and
  purges cover the whole queue. Its previews are cut to 256 payload and 512
  error characters. The listing uses `QueueDriver::list_job_previews` with a
  2 KiB budget per payload and error, which SQLite and Redis apply in the
  store; a custom driver without its own implementation still loads complete
  records through the `list_all_jobs` projection. Unsupported driver
  operations and disconnected integrations remain errors or `Unavailable`. The standalone
  migration surface provides CLI guidance and returns `501` from legacy
  mutation handlers because no migration/seeder registry is installed.
* Studio's database views use the application's ORM pool or, when none
  exists, the shared `Server`/Artisan database URL resolver (section 4.1). There
  is no implicit SQLite fallback; resolution errors never echo configuration
  content.
* `/studio/sql` (13.1) runs an approved statement read-only (guide:
  `crates/studio.md`, "What `/studio/sql` enforces"). On SQLite it uses a
  connection of its own, never a pooled one, opened with
  `SQLITE_OPEN_READONLY`, `PRAGMA query_only` and, since 13.1.0-rc.2, a commit
  hook that rolls back every commit of that connection; the statement runs in
  a transaction that is rolled back, at most 201 rows are read and a progress
  handler stops it after 5 seconds. That covers an in-memory database the
  pool's connections share (`sqlite::memory:` with `strict-sqlite`, or a
  `file:` URI name in shared-cache mode, `sqlite:file:<name>?mode=memory&cache=shared`,
  with any pool), where SQLite does not apply `SQLITE_OPEN_READONLY` and the
  other switches keep the statement from writing. Since 13.1.0-rc.2 an
  in-memory database that may be private to each connection
  (`sqlite::memory:` with the `sqlx::Any` pool, a name that is not a `file:`
  URI, a private cache with the `sqlx::Any` pool, or a spelling whose
  sharing Studio cannot tell) answers `501` with a text that says how to name it. While a Studio
  statement runs on a shared in-memory database, SQLite's table locks can
  make an application write wait or fail with "database is deadlocked"; a
  database Studio's connection opens first stays read-only for as long as it
  lives.
* The database browser accepts a deliberately narrow ASCII SQL-identifier
  boundary. Reads are bounded: a page loads at most 25 rows, ordered by the
  complete primary key (otherwise by every selected column) so that pages
  neither repeat nor skip rows, the database cuts
  each cell's text to 256 characters (key columns keep up to 16 KiB so that
  rows remain addressable; a longer key makes the row read-only) and search
  terms are limited to 256 bytes. Search matches the displayed columns (at most
  256), and the record count uses the same predicate. Writes require the crate-private proof inserted
  by the verified local middleware, database-inspected table/column/complete-PK
  metadata, a 64 KiB request limit, primitive typed binds and exactly one
  affected row. A row offers only the actions whose form (for Edit, with a
  maximum-size value) fits that limit, and an empty text key is addressable. A primary-key column outside the identifier boundary or the
  256-column cap makes the table read-only instead of shortening the key, as
  does a floating-point key column, whose rendered text is rounded. Rows whose
  key is `NULL`, is not decodable as text or contains a line break or NUL
  (which browsers rewrite in form values) offer no actions. Each write runs in a
  transaction that commits only for exactly one affected row; zero or several
  rows are rolled back and reported as `404`/`409` (engines without
  transactions, such as MySQL MyISAM, cannot roll back). Primary
  keys/backend-specific values (including MySQL/MariaDB unsigned or zero-filled
  integers) are read-only, while delete requires
  `DELETE <table>`. SQLite, PostgreSQL, MySQL and MariaDB run
  separate mutation contracts; PostgreSQL runs under both the default
  `sqlx::Any` build, where Studio renumbers bind markers and casts
  information-schema identifiers to `VARCHAR`, and `strict-postgres`. On
  PostgreSQL Studio browses the `public` schema and names it in every data
  statement, so `search_path` cannot resolve a table to a same-named table in
  another schema. This is not application authorization, tenant
  scoping, audit, rollback or shared-production administration. The ER diagram
  inspects the same relational backends with bound lookup values and strict
  normalized Mermaid identifiers, lists each column once and pairs composite
  foreign-key columns by key position. The read-only API reference requires an
  application-supplied OpenAPI document: any `serde::Serialize` value (the
  `OpenApi` of any utoipa version, or a `serde_json::Value`, since
  13.0.0-alpha.6), whose OpenAPI 3.1 or 3.2 operations it lists.
* Request SSE records method, URI, status, and latency without bodies or headers.
  Environment values are redacted by default; an allowlisted value is also
  redacted when it carries URL user information, a bearer token or a
  secret-named assignment. The typed config projection
  never renders connection URLs, filesystem paths, cookies, tokens, or
  credentials. A successful Studio database-flag mutation invalidates warm
  `DbFeatureDriver` caches in the same process; direct writers and other
  processes remain subject to TTL unless the host distributes invalidation.
  The driver also caches missing flags and failed or two-second-timed-out
  lookups for its TTL, serves the last value read after a failed refresh and
  bounds its cache to 4,096 flag names.
  SQLite removes completed jobs by default. An explicit 1–100,000-row history
  policy retains and atomically prunes real completion records for Studio, with
  a separate purge; retained payload access and lifecycle belong to the host.
  Redis lists at most 1,000 failed, dead-letter, processing, pending and
  scheduled jobs, retries failed jobs and purges failures; custom queue
  inspection remains capability-specific. Queue retry/purge and feature-flag
  toggles require the same crate-private verified-local marker as database
  writes, so their raw routers return `403` outside the local boundary. Safe
  `GET` views perform no schema or data writes; the feature-flag page reports
  a missing `rullst_feature_flags` table instead of creating it; other query
  failures (connection, permission, column types) are reported without
  migration guidance.
* `Studio::with_cache` is an explicit metadata-only diagnostic capability. The
  memory and Redis cache drivers return at most 200 sorted entries containing
  logical key, UTF-8 value byte length and remaining TTL; custom drivers return
  `InspectionUnsupported` by default. Studio displays at most 100 keyed opaque
  identifiers and never cache values or exact logical keys. Individual
  invalidation requires its unforgeable verified-local marker and a fresh
  process-bound HMAC token. The page has no bulk flush operation.
* Distributed trace producers use separately mounted, push-only routers; each
  endpoint binds one exact producer name to one key and multiple producers use
  separate endpoints/keys over the same shared store. A v1
  batch is at most 128 KiB and 128 spans, carries W3C-compatible IDs, a bounded
  source/operation/kind/timing/status set, and accepts no attributes, SQL,
  bindings, headers, bodies or error strings. HMAC-SHA256 authenticates the
  exact body and source/timestamp/nonce headers; a 60-second window and bounded
  atomic nonce cache reject replay, while the shared in-process store is
  capacity-bound and idempotent by trace/span ID. The local viewer reports a
  fixed 100 ms slow-query signal and a three-equal-label possible-N+1
  heuristic. This is not an OTLP collector, durable backend, secret manager,
  remote viewer/login, or proof that a repeated operation is defective. TLS,
  network policy, key distribution/rotation, clock synchronization, producer
  label redaction, retention and availability belong to the deployment.
* Exposing Studio beyond the developer machine requires an explicit
  authenticated network boundary owned by the application; no environment
  variable silently converts the local server into a production admin surface.

### 10.1.1. Production monitoring endpoint (v13, 13.0.0-alpha.3)

Phase 1 of the Studio production monitor: a read-only machine contract served
by the application, which a later Studio "remote projects" mode reads. Guide:
[production monitoring](production-monitoring.md); threat model `TM-STUDIO-2`.

* **Mounting.** `Server::with_monitor(rullst_core::monitor::Monitor)` mounts
  `GET /_rullst/monitor/v1` (Core's reserved `/_rullst/*` namespace, schema
  major version in the path) and a recording layer outside the framework
  layers, so their refusals are counted. At start-up the server adds the
  comma-separated tokens of `RULLST_MONITOR_TOKENS` (process environment, then
  `.env`) to `Monitor::with_token` values. With no token and no
  `MonitorAuthorizer`, nothing is mounted (`404`) and request handling is
  unchanged. Invalid tokens (fewer than 43 base64/base64url or 64 hexadecimal
  characters, other characters, more than 512 characters, fewer than ten
  distinct characters, placeholder words, more than eight tokens), invalid
  application labels (1–128 bytes, no control characters) and invalid queue
  names (1–64 of `[A-Za-z0-9._-]`, unique, at most 16) stop start-up with
  `ServerError::Configuration`, whose message names a position, never a
  token. The hot-reload development server does not mount it. Since
  13.0.0-alpha.3 the `src/main.rs` of the Blank (web and JSON API) and SaaS
  starters (and of the LMS example) carries the `with_monitor` call commented out, and their
  `.env`/`.env.example` list `# RULLST_MONITOR_TOKENS=` commented out with a
  generation hint; nothing is enabled by default.
* **Admission.** In order: a request with `Origin`, or `Sec-Fetch-Site`
  `cross-site`/`same-site`, gets `403`; in staging and production a request
  without TLS evidence gets `426` (evidence: `https` reported by a trusted proxy
  with `trust_forwarded_proto`, the application-inserted
  `MonitorVerifiedTls` marker, or, with `Monitor::allow_loopback_plaintext`, a
  direct loopback peer with a loopback `Host` and no forwarding header); a
  per-client budget of 30 requests refilled at one per second, then a lockout
  after 10 presented invalid `Bearer` values refilled at one per 90 seconds,
  both `429` with `Retry-After` and keyed per IPv4 address or IPv6 /64 after
  trusted-proxy resolution. A locked client's credentials are not evaluated.
  Then `Authorization: Bearer` is compared with every token's SHA-256 digest
  in constant time; otherwise the `MonitorAuthorizer` answers `Allow` (`200`),
  `SignIn` (`401`), `Deny` (`403`) or an error (`503`, reason logged).
  Missing and invalid credentials get one empty `401` with
  `WWW-Authenticate: Bearer realm="rullst-monitor"`. Every response of the
  route carries `Cache-Control: no-store` and `X-Content-Type-Options:
  nosniff`; other methods get `405`.
* **Document (`rullst.monitor.v1`).** `schema`, `generated_at`, `application`
  (`name`, `version` or `null`), `framework`, `uptime_seconds`, `process`
  (radar), `http` (`window_seconds`, `route_limit`, `routes_overflowed`,
  `requests_total`, `status_total`, `bytes_total`, `window`, `routes`; each
  route and window also carries its response bytes since 13.0.0-alpha.5),
  `database`
  (`observed` with `queries_total` and `n_plus_one`, or `unavailable` with a
  fixed reason) and `queues`. A test pins this exact field set. Route keys are
  the matched route pattern (Axum's nested tail shown as `{*rest}`, control
  characters replaced, at most 256 bytes) or `(unmatched)`, and a method from
  the standard set or `OTHER`; at most 256 pairs, then one `*`/`(other)`
  bucket. Windows are five one-minute slots with a 17-bucket latency
  histogram (0.1 ms to 10 s and an open bucket); a percentile is its bucket's
  upper bound capped at the window maximum. Response bytes are the body as
  sent (after any compression the application applies, without headers or
  TLS), counted in the same fixed totals and slots: a body of known length
  when the response is recorded, a streamed one when it ends or the client
  goes away, none for `HEAD`. N+1 findings use the
  `rullst_core::query_patterns` rule on ORM label fingerprints attributed to a
  request scope, at most 64 entries. Queue `pending` comes from the store
  within 250 ms per queue (`timeout`/`driver_error` otherwise); in-flight,
  completed, failed, retried and stalled-recovered counts cover this process's
  workers. Raw paths, query strings, headers, cookies, addresses, user
  identifiers, bodies, SQL text or values, error messages, environment and
  configuration values are never recorded.
* **Document (`rullst.monitor.v2`, 13.0.0-alpha.6).** `GET /_rullst/monitor/v2`
  is mounted with version 1, with the same admission, limits and headers, and
  neither path is counted in the statistics. It carries every version 1 field
  plus `traces` (`sample_limit`, `sampled_total`, `requests` and `spans`) and
  `security` (`events_total`, `active_bans`, `counters`, `events`); a test pins
  the field set. `requests` are at most 50 summaries, newest first, of
  sampled requests: Unix time, the statistics' method and route labels,
  status, duration in milliseconds rounded to thousandths, outermost ORM
  operations and whether one repeated at the N+1 threshold. At most one
  ordinary request per 100 ms and one outlier (`5xx` or at least 1 s) per
  10 ms is kept, through one atomic gate each. `spans` totals the global
  `SpanCollector` per kind (`http`, `sql`, `ai`, `job`, else `other`: count,
  total and longest microseconds, latest time) and never sends span names.
  `security` reads `SecurityStore::global()`: every `TelemetrySnapshot`
  counter, the active honeypot ban count, the events recorded since start and
  the type and Unix time of each kept event (at most 50); event details,
  client addresses, banned addresses and honeypot paths are never sent.
  Version 1 is unchanged.
* **Cost and scope.** State is process-local and resets with the process. The
  passive ORM query layer is part of the framework subscriber in every build
  and attributes operations only inside a recording scope. A release-build
  measurement adds about 0.6 µs per request (guide, "Overhead").

### 10.1.2. Studio remote projects (v13, 13.0.0-alpha.3)

Phase 2 of the production monitor; threat model `TM-STUDIO-3`; guide:
[production monitoring](production-monitoring.md#watch-your-projects-from-studio).

* **Process.** `rullst_studio::remote::run_remote_studio` (the `rullst-studio`
  binary, also started by `cargo rullst studio --remote`) exists only with the
  non-default `remote` feature of `rullst-studio` (which adds `reqwest`,
  `ring` and SQLx's SQLite driver), so applications that mount Studio in
  development build none of it. It listens on
  `127.0.0.1` only (default port 5556) and needs no application process. Its
  router applies Studio's loopback boundary (loopback peer and `Host`,
  same-origin `Origin` on unsafe methods, crate-private marker) in release
  builds too, and mounts only `/studio` (projects), `/studio/radar`,
  `/studio/routes`, `/studio/queues`, `/studio/queries`, `/studio/traces`
  and `/studio/security` (13.0.0-alpha.6), the history, alerts and settings
  pages and the assets; local
  surfaces (data browser, `.env`, AI, API, migrations, jobs, cache,
  features, requests) answer `404`. Add and remove forms also require a
  random per-process form token compared in constant time. Since
  13.0.0-rc.1 every request also needs this start's launch key, because other
  accounts of the machine can connect to `127.0.0.1` too: the process prints
  `http://127.0.0.1:<port>/studio?key=<64 hex digits>`, a `GET` carrying the
  key receives an `HttpOnly`, `SameSite=Strict` cookie named
  `rullst_studio_<port>` and a redirect to `/studio`, and anything else
  without that cookie answers `403`. Anyone who can read the printed address
  can use Studio until it restarts. The cookie carries the key, and browsers
  do not keep cookies apart by port, so the browser also sends it to every
  other server on `127.0.0.1` it visits, including one another account runs;
  a value derived from the key would grant the same access.
* **Storage.** `projects.json` in `$XDG_CONFIG_HOME`/`~/.config`/`%APPDATA%`
  under `rullst/studio`, and `projects.key` (32 random bytes) under the data
  directory (`$XDG_DATA_HOME`/`~/.local/share`/`%LOCALAPPDATA%`). Files are
  written atomically, owner-only (`0600` in `0700` directories on Unix), read
  with a size bound (256 KiB), never through a symlink. Since 13.0.0-alpha.6
  the format is forward compatible: `version` (1) changes only with an
  incompatible format, which only a major release may introduce, and a file
  with a higher version is refused unchanged with a message naming the
  oldest Studio that reads it (its `min_studio_version`); fields this Studio
  does not know are kept and written back unchanged, at most 32 per object,
  with names of at most 64 bytes and 16 KiB of JSON per object; known fields
  keep their types and bounds (names, base URLs, alert thresholds,
  notification settings), while the proxy setting is checked when used and
  one this Studio cannot apply (an unknown mode, a SOCKS URL) blocks every
  request. New settings are written only when they differ from their
  defaults, so a Studio before 13.0.0-alpha.6, which refuses unknown fields,
  reads the file until one is set. At
  most 32 projects; names are 1–48 of `[A-Za-z0-9._-]` starting with a letter
  or digit. Tokens are sealed with AES-256-GCM (random 96-bit nonce) with
  the project name and normalized base URL as associated data; a token that
  does not decrypt is reported and never sent.
* **Requests.** Base URLs are `https://`, or `http://` to a loopback host,
  without user information, query or fragment. Studio sends
  `GET <base>_rullst/monitor/v2` with `Authorization: Bearer` and, when that
  answers `404`, `GET <base>_rullst/monitor/v1`, remembering for ten minutes
  (at most 64 URLs) that the project serves version 1 only; any other version
  2 failure is reported, not downgraded. It follows no redirect, validates
  certificates, and bounds each read to 1 MiB, 5 s total and 3 s to connect.
  Since 13.0.0-alpha.6 the Settings page's proxy choice (`settings.proxy` in
  the project list: `direct` by default, `environment` for the variables by
  target scheme, `HTTPS_PROXY` else `ALL_PROXY` for `https` and `HTTP_PROXY`
  else `ALL_PROXY` for `http`, each upper case before lower case, with
  `NO_PROXY`/`no_proxy`, or `explicit` with an `http`/`https` URL without
  user information, path, query or fragment and a `NO_PROXY`-syntax
  exception list of at most 4,096 characters) applies to project reads and
  webhooks through reqwest's own proxy support. A scheme-less value means
  `http://`. Loopback hosts and the exceptions are always direct, and Studio
  sends `http` only to loopback, so only `https` requests go through the
  proxy, as a `CONNECT` tunnel. SOCKS is not supported: a `socks*://` value,
  like a malformed one or over-long exceptions, makes every request fail with
  a fixed status, and the Settings page names the variable or setting,
  instead of connecting directly. Saving rebuilds
  both HTTP clients.
  It accepts only `200`, a JSON content type and the schema of the path read
  (`rullst.monitor.v2` needs its `traces` and `security` sections) with
  bounded lists (512 routes, 128 findings, 32 queues; 64 request summaries,
  8 span kinds, 64 counters, 64 events) and labels (512 characters); unknown
  fields are ignored. Failures are fixed statuses; every remote value is
  HTML-escaped.
* **History and alerts (phase 3).** Projects marked *watched* are read every
  60 s (clamped to 15 s–1 h) while the process runs. Each read stores one row
  of aggregates (reachable, requests per second, window requests, 5xx rate,
  p95, total pending and failed queue jobs) in `history.sqlite` in the data
  directory (created `0600`, directory `0700`); every write deletes rows older
  than 7 days and beyond 10,080 per project, and keeps the newest 500 alerts.
  Rules per project (unreachable; 5xx rate, needing 20 window requests; p95;
  pending jobs; failures between two polls, ignoring counter resets) fire at
  most once per cool-down (15 minutes, 1–1,440) for each rule, with messages
  built from fixed wording, the project name and numbers. `/studio/history`
  charts the samples as inline SVG; `/studio/alerts` lists alerts, sets each
  project's watch flag, rules and webhook (same form token) and acknowledges
  alerts. A webhook URL must be `https://` without user information or
  fragment, is sealed like a token and is never displayed; each alert is
  posted once as JSON (`source`, `project`, `rule`, `message`, `at`) without
  redirects within 5 s (through the proxy setting since 13.0.0-alpha.6),
  and the fixed outcome is stored on the
  alert. Since 13.0.0-alpha.6 the samples also keep p99 latency and the
  version 2 `security.events_total` (new nullable columns added to an older
  database when it opens), with matching rules (p99; security events between
  two polls, ignoring counter resets), stored only when set.
* **Desktop notifications (13.0.0-alpha.6).** `/studio/settings` (same
  form token) enables them and sets a quiet period (10 minutes, 1–1,440),
  stored in the project list's `settings` object, which is written only when
  it differs from the defaults. Each recorded alert is offered to a
  per-process notifier with the poll's clock: a project gets at most one
  notification per quiet period, alerts in between are counted into its next
  notification or, at the end of the period, a summary. At most 32
  notifications are queued in memory with increasing ids. Every page loads
  the same-origin `/studio/assets/notifications.js`, which polls
  `GET /studio/notifications?session=…&after=…` (loopback boundary; JSON with
  `enabled`, a random per-process `session`, `cursor` and the newer
  notifications; another session or none starts at the cursor) every 15 s
  and, once the browser's permission is granted, shows each with the
  Notifications API under a unique tag.

### 10.2. Rullst Nexus (`/nexus`)
* Auto-generated CMS with dynamic CRUD operations and AI Admin Assistant.
* The AI assistant (`/nexus/chat`, `/nexus/chat/query`) is the `ai` feature of `rullst-nexus` (default for the crate) and the `nexus-ai` feature of the `rullst` facade, whose `nexus` feature no longer enables it (13.0.0-alpha.4); `cargo rullst new` enables `nexus-ai` when the SaaS starter is created with AI. Without the feature Nexus does not depend on `rullst-ai`, shows no assistant link, and the same two routes answer `404` with a notice that names the feature; the public handlers keep their signatures and render that notice. With it, routes and behaviour are unchanged.
* **Security Default:** Fail-closed by design; requires explicit authentication middleware and RBAC role validation (`admin`) on all mutating endpoints.
* Generated applications may use `NexusAuthPolicy::local_development_or_basic_from_env()`: debug builds accept only a peer address verified as loopback through `ConnectInfo` (IPv4-mapped peers are canonicalized), a local `Host` and, for unsafe methods, a same-origin `Origin` or `Origin: null` with `Sec-Fetch-Site: same-origin` (local responses default to `Referrer-Policy: same-origin`), while release builds, and since 13.0.0-rc.1 debug builds whose environment is staging, production or invalid (resolved at build time as `Server` resolves it since 13.0.0-rc.2: the process `RULLST_ENV`, then `APP_ENV`, then either one from `./.env`, then `[app] env`, with `config::project_environment`; rc.1 read the process variables only), require validated Basic Auth credentials from the process environment, then `./.env` (`config::project_setting`; an unreadable or malformed `.env` is `NexusBuildError::InvalidDotenv`). Missing peer metadata is denied, and an environment mode flag cannot enable unauthenticated release access. Like Studio's, the loopback policy refuses requests with a forwarding header or over HTTP/1.0 and requests whose `Server` resolved staging or production, and building it in such a process fails with `LocalAccessRequiresDevelopmentEnvironment` (since 13.1.0; `LocalAccessRequiresDebugBuild` before, which now means a release build).
* `NexusAuthPolicy::application(authorizer)` (v13) lets the application's own sign-in decide: Nexus calls the application's `NexusAuthorizer` with the request's method, URI, headers and extensions on every request, before any data is read or rendered, so a revoked session or permission takes effect on the next request. `NexusAccess::Allow { actor_id }` admits the request under that audit actor (1 to 255 bytes, unpadded, without control characters; any other value answers `503`); `SignIn` redirects a page request (`GET`/`HEAD` without `HX-Request`) to the login page with `303` and answers fragments and other methods `401` with `HX-Redirect`, which htmx and `nexus.js` follow; `Deny` answers `403`; an authorizer error answers `503`. The login page is `/login` or `NexusApplicationAuth::with_login_path`, which must be a local path of at most 512 visible ASCII characters starting with a single `/` and without `\` (`NexusBuildError::InvalidLoginPath` otherwise). The policy needs no TLS evidence; CSRF, the administrator role layer, tenant scope and the audit apply unchanged. `local_development_or_application` selects the debug loopback policy instead in debug builds outside staging and production.
* The SaaS starter and the LMS example use `local_development_or_application` with a generated `NexusAdmins` authorizer (`src/middlewares/nexus_access.rs`) that admits the user of the epoch-checked session cookie whose `users.is_admin` column is true (default false, skipped by ORM writes, editable in Nexus; `cargo rullst auth` users have it too). The Blog, Portfolio and ERP examples (the former starters) keep `local_development_or_basic_from_env()`; when `NEXUS_ADMIN_*` are missing in a release build the Portfolio and ERP start without Nexus (the ERP also without its back office) and print one line naming the variables, and the Blog does not start; a weak, placeholder or unreadable credential stops startup in all three.
* Basic Auth counts only presented Basic credentials that fail, per client bucket (IPv4 address or IPv6 /64 of the `ConnectInfo` peer); a credential-less `401` challenge is not a failure. A locked bucket receives `429` without credential evaluation, except for a browser holding the per-process `rullst_nexus_known_client` cookie issued on a previous success. Behind a shared reverse proxy, Core's `TrustedProxyLayer` (`Server::trusted_proxies`) configured with only the proxy's networks supplies the resolved client as `ConnectInfo`, isolating clients.
* Basic Auth requires TLS evidence: the application-inserted `NexusVerifiedTls` marker, or a `ClientAddr` whose `forwarded_proto()` is HTTPS, which only the trusted-proxy layer can produce and only with `trust_forwarded_proto(true)`. A request URI or forwarding header alone is never TLS evidence.
* A model may explicitly declare one text `tenant` column. Nexus then obtains the scope only from a trusted Core `TenantContext`, injects it on create, includes it in every built-in read/mutation/batch predicate, and denies a missing context. Models without that metadata remain global administrator models. Authentication and tenant-membership resolution remain host contracts.
* Updates write only submitted fields, and the edit form (`data-nexus-mode="edit"`) submits only controls the administrator changed. NULL, unregistered enum values, offset or sub-millisecond date-times and undecodable values render without a widget default that could overwrite them. An emptied number/relation/date/date-time/enum/JSON value is NULL (omitted on create), never `''`; the semantic validator rejects `''` for those kinds. A `FieldKind::Integer { min, max }` value must be a whole number in range and is stored canonically; `Number` accepts any finite number. Date and time kinds are parsed per kind and bound as typed values: `Date` (`YYYY-MM-DD`, year 0001 to 9999) as a date, `Time` (`HH:MM[:SS[.fraction]]`, v13) as a time, a local `DateTime` (`T` or space separator) as a date-time without a zone, and `DateTimeUtc` (v13) as a UTC instant, where a value without an offset is a wall time in the panel's time zone and one with `Z`, `±HH:MM` or `±HH` is converted. The zone is UTC unless `Nexus::with_time_zone` selects a `NexusTimeZone` (v13, 13.0.0-alpha.3): a fixed offset, or with the `tz` feature (`nexus-tz` in the facade) an IANA zone whose rules come from `jiff` (system zoneinfo, bundled fallback). A wall time that a daylight-saving gap skips is a `422` naming the zone; one that a fold repeats is read as its earlier instant. A text column stores them as `YYYY-MM-DD`, `HH:MM:SS[.fraction]`, `YYYY-MM-DD HH:MM:SS[.fraction]` (the text form of `CURRENT_TIMESTAMP`, so text comparison and ordering agree with application-written rows) and RFC 3339 respectively; a `DateTime` value with an offset is bound as text, as entered, which only a text column accepts. A malformed value is a `422` validation error. `Time` fields use a `time` input and `DateTimeUtc` fields a `datetime-local` input labelled with the zone's name (`UTC`, `UTC±HH:MM` or the IANA name) that shows the stored instant as a wall time in that zone; the later occurrence of a repeated wall time is shown as its UTC value (`Z`) in a text input so saving the form unchanged keeps it, and a value either picker cannot hold exactly (finer than milliseconds) is shown in a text input.
* When Core masks the response (`[security] enable_pii_masking`, seen as the request extension `security::PiiMasking` that `pii_masking_middleware` adds; since 13.1.0-rc.2), an update reads the record within its tenant if a submitted value holds an asterisk, before validation. A value equal to the stored one as the masker renders it (line breaks normalized) is dropped, so its column is not written; if nothing else was submitted the answer is `200` without a write or an audit row. A value that otherwise holds masked text (asterisks directly before the `@` of an address, or at least nine asterisks and four digits) that `PiiMasking::review` cannot attribute to the stored value is a `422`, and so is, except in textarea and JSON fields and for a registered enum option, a value with more asterisks than the stored one when that is masked. A masked enum option is kept only when no other registered option has the same masked text, otherwise it is a `422`. A create refuses masked text in every field except passwords, keys included. The edit form shows a number that will be masked in a text input. A record address or batch selection that holds masked text is a `422` and reaches no record, even one with that literal key. The state is set by the router of `Nexus::try_build`; the public handlers mounted elsewhere behave as without the extension. Without the extension asterisks are ordinary text and no query is added.
* Record keys follow the registered primary-key kind: a `number`, `integer` or relation key must be a canonical integer (`+1`, `01` and `1e3` name no record, so the audit key is the changed key); other kinds are compared as text. A model may declare a composite key (`NexusModel::nexus_pk_columns`, v13; at most 8 distinct registered columns, none of them the tenant column): a record is then addressed by its values in key order, each percent-encoded (`urlencoding::encode`) and joined by `,`; only that canonical spelling with the right number of values names a record, each value typed by its column, and every key column is bound in list, edit, update, delete, batch and create predicates, read-only on edit and a sort tie-breaker. The UI addresses records under `/table/{table}/record/{key}` so keys such as `new`, `search` or `batch` never meet an action route. Other form values are bound as text; on PostgreSQL, numbers and integers are written through `NUMERIC`, canonical-integer relations through `BIGINT`, Booleans as untyped `'0'`/`'1'` literals and dates and times (including NULL) through `DATE`, `TIME`, `TIMESTAMP` or `TIMESTAMPTZ` casts, so native columns accept them, while other kinds need text columns. MySQL/MariaDB receive a UTC instant as its UTC wall time. Search matches the typed text literally and case-insensitively (`ILIKE` on PostgreSQL) in visible text, textarea, e-mail and URL fields; a model without one shows no search box and a search query lists no rows. The tenant predicate compares binary strings on MySQL/MariaDB.
* `Password` fields are never rendered: list cells show a fixed mask (the column is not selected or sortable; neither is a hidden field, so a `sort_by` naming either orders by the key) and edit forms an empty input; an empty submission keeps the stored value. Non-empty values are written verbatim; Nexus neither hashes them nor runs ORM hooks, so credential-hash columns must be read-only in Nexus and changed by an application flow that hashes.
* `#[derive(Nexus)]` follows ORM field semantics: `#[orm(skip)]`/`#[sqlx(skip)]` fields are not columns; `#[orm(encrypted)]`, `SecretString` and `#[orm(hidden)]` fields become hidden, read-only `Password` fields that are never listed, searched, sorted, rendered or written (only `#[nexus(kind = "password")]` turns an `#[orm(hidden)]` field into a write-only field, and any other widget override on these fields fails compilation); `#[orm(masked)]` fields default to `Password` unless an explicit `#[nexus(kind)]` shows them. The record key is the struct-level `primary_key` (one column, or up to 8 distinct columns separated by commas), else every `#[nexus(primary_key)]` field in declaration order, else `id`; annotations must match a struct-level list. A single integer key is hidden and read-only as database-generated, while another key, and every column of a composite key, is entered on create and read-only on edit. The ORM's `Date`, `Time`, `DateTime` and `Timestamp` fields (`rullst::orm::*`, optional or not) become `Date`, `Time`, `DateTime` and `DateTimeUtc`; they are recognized by type (through `rullst_orm::__field_kind`, at compile time) rather than by spelling, so any path, import or alias works and an application type named `Date` or `Timestamp` stays `Text`. Rust integer fields (also under `Option`, and under an explicit `kind = "number"`) become `FieldKind::Integer` bounded by their type (`isize`/`usize` as 64-bit, `u64`/`usize` capped at `i64::MAX`); `f32`/`f64` stay `Number`.
* The panel loads only same-origin assets under `/nexus/assets/` (stylesheet, behaviour script and a vendored, unmodified htmx 2.0.4 with eval, script tags, injected indicator styles and its `localStorage` history cache disabled). Nexus markup contains no inline script/style blocks, event-handler, `hx-on` or `style` attributes, so the default production nonce CSP applies unchanged; the application-wide `security.csp` must not be relaxed for Nexus. Since 13.0.0-alpha.5 `Nexus::with_stylesheet(path)` links up to eight application stylesheets after `nexus.css` on every page; `try_build` accepts only same-origin paths (a single leading `/`, at most 512 visible ASCII characters without quotes, `<`, `>`, `` ` `` or `\`) and otherwise fails with `NexusBuildError::InvalidStylesheet`, so `style-src 'self'` still covers the panel. The links reach the shell through a task-local value set by a layer of the Nexus router, so `render_shell` called outside a Nexus request links none. AI assistant replies are sanitized to an explicit text-formatting allowlist without any element that loads a resource by itself (no `img`), and links get `rel="noopener noreferrer"`.
* `with_required_audit` requires the fixed `rullst_nexus_audits` schema and appends one minimized committed-mutation row in the same transaction. Audit unavailability rolls the data change back. This is not append-only, tamper-evident, denied-attempt, retention, backup, replication or external-SIEM evidence; those properties remain host responsibilities.

---

## 🛡️ 11. Architectural Guidelines for Backward Compatibility

1. **`#[non_exhaustive]` on Public Structs:** All configuration structs and enums must use `#[non_exhaustive]` to ensure minor versions can add fields without breaking downstream code.
2. **Deprecation Policy (`#[deprecated]`):** Public APIs will never be removed without at least one minor release cycle marked with `#[deprecated]`.
3. **Ergonomic String Constructors:** Public constructors accept `impl Into<String>` to support both `&str` literals and owned `String` parameters without boilerplate.
4. **Zero-Panic Invariant:** Production paths must never call `panic!()`, `unwrap()`, or `expect()`; domain errors must return typed `Result<T, AppError>`.
5. **Rullst-Owned Errors and One Path per Item (13.0.0-alpha.5):** public error variants and `From` conversions name no third-party error type (a private library error stays reachable through `source()`), every public item has one path, and `#[doc(hidden)]` items stay `pub` only when a Rullst macro expansion or another Rullst crate needs them, with a `// Used by …` comment naming it; other internals are crate-private.

---

### 11.1. Generated Project Context (v13)

`generate:ai-context` retains its existing helper signature but replaces raw
source/configuration embedding with the `rullst.project-context.v1` inventory.
It writes a readable `.llms.txt` and machine-readable `.rullst/context-map.json`,
and creates a project `AGENTS.md` only when no user instructions already exist.
New project generation installs the same instructions and inventory. Existing
`AGENTS.md` files are never rewritten by regeneration or automatic scaffold hooks.

The map contains bounded project/dependency/feature names, validated dependency
version requirements, configuration key
names, source paths and roles, file sizes and one deterministic input fingerprint.
It contains no source bodies, configuration values, dependency URLs or absolute
workstation paths. Only bounded `Cargo.toml`, optional `Rullst.toml` and
`.env.example`, and regular `.rs` files beneath `src` are inspected. Secrets,
databases, VCS metadata, build output, dependency directories, hidden descendants
and symlinks are excluded or rejected explicitly. Directory depth, entries,
individual files, aggregate reads and output size all have hard limits; errors
must not echo configuration values. Generated instructions identify the map as
an inventory, not evidence that a feature, deployment or test has passed.
The dotenv inventory accepts single-line declarations and rejects multiline
values before they can be mistaken for key names; it performs no interpolation.
The selected root's `src` is explicit: external workspace members are not scanned.

`--check` recomputes and compares the generated inventory without writing files;
stale, missing or altered output fails. Normal regeneration uses preflighted
atomic replacement/rollback, refuses links and unrecognized output, and retains
the legacy generated `.llms.txt` migration boundary explicitly. The fingerprint
detects changed Rust source and inventoried metadata, excluding configuration
values and dependency URLs; it is not a signature or an authorization claim. The
workspace directory is trusted against concurrent adversarial filesystem edits.

Local unit and real CLI/new-project contracts passed for the bounded inventory.
Hosted and installed-archive source acceptance passed in PR #221, as recorded
in the [delivery plan](v13-delivery-plan.md).

### 11.2. Schema-First API Profile (v13)

`generate:api --schema <file> --output <directory>` is an opt-in generator with
one explicit OpenAPI 3.1 JSON source. It must reject unsupported keywords and
shapes, external/cyclic references, duplicate keys, ambiguous names/routes and
unbounded input before writing anything. The existing route-scanning generators
remain discovery aids; their placeholder schemas do not enter this typed profile.

The initial profile admits closed named objects, bounded strings/arrays,
booleans, JavaScript-safe integers, required nullable scalar/array fields and
optional non-nullable fields. Optional nullable fields, arbitrary maps,
polymorphism, floating-point/64-bit numeric wire values, formats and recursive
schemas remain unsupported. References are local named object components.
Parameters are explicit path strings and scalar query values; request and
response bodies are named JSON objects with explicit status codes. Bearer
authentication is described explicitly, while identity, ownership, CSRF and
authorization remain host application responsibilities.

Generated Rust DTOs use Serde, and explicit operation codecs reuse Security's
bounded duplicate-key inspection and offline JSON Schema policies. They validate
input before deserialization and output before serialization. Generated
TypeScript uses strict types, runtime validation and typed status/body unions;
its HTTP client bounds response bytes/time, encodes parameters, refuses redirects
and never includes tokens or rejected payloads in errors. No route is silently
mounted and no schema declaration constitutes authorization.

Generation preserves unrelated files, preflights recognized outputs and exposes
a read-only freshness check. Hard budgets apply to source/output bytes, schemas,
operations, properties, parameters and reference depth. The trusted project
directory is not an adversarial concurrent filesystem boundary. Acceptance
requires compiled generated Rust and strict TypeScript, plus a real HTTP consumer
journey covering Unicode, missing versus null, bounds, typed errors and denied
cross-owner access. Local generation, compiled Rust/strict TypeScript and HTTP
consumer contracts passed, including read-only APIs, exact safe-integer bounds,
nullable nested arrays, duplicate queries/JSON keys and cancellation. The initial
implementation passed hosted and installed-archive source acceptance in PR #221. See the
[supported profile](typed-api.md) for exact limits and application wiring.

### 11.3. Terminal AI Assistant (removed in 13.0.0-alpha.4)

`cargo rullst ai`, the terminal assistant of the earlier 13.0 prereleases
(with `connect`, `status`, `disconnect`, `upgrade`, `fix` and `review`), is not
part of 13.0. Its code remains in git history only and no package ships it.
`cargo rullst ai …` is a hidden command that prints that it was removed, what
replaces it and the migration guide link, and exits with status 1. Developers
use their editor's or terminal's assistant with the project's `AGENTS.md` and
`.llms.txt` (`cargo rullst generate:ai-context`) and the published framework
index (`llms.txt`). The `rullst-ai` crate is unaffected. The development error
page's "Ask your AI assistant" panel replaces `cargo rullst ai fix <error-id>`:
a read-only prompt quoting only what the page shows (message, location, the
first project stack frames, request method and path) and, when `Server`
records the error, the path of its loopback-only JSON context
(`/_rullst/errors/{id}`). The retired `POST /_rullst/autofix` points there.

The development error page shows details only for a request that the
development telemetry rule treats as local: a direct loopback peer that names a
loopback `Host` (and `Origin`, when sent) without proxy forwarding headers or
HTTP/1.0 (`server::dev_telemetry::is_local`). `GET /_rullst/errors/{id}` applies
the same rule and answers `404` otherwise. Any other request (another machine,
a custom local host name such as `myapp.test`, a spoofed `Host`, a request
through a proxy) receives a short `500` page with the error ID only, and the
panic is still recorded. A developer who browses through a custom local host
name opens `http://localhost:<port>/_rullst/errors/<id>` with the ID from that
page to read the details. Where `Server` does not record errors (hot reload),
such a request receives a plain `500`. In-process dispatch without peer
information (`TestApp`) renders details, and so does a router an application
serves itself without connect information (`axum::serve(listener, router)`
rather than `Server`), which cannot tell a local request from a remote one;
serve it with `into_make_service_with_connect_info::<SocketAddr>()` to apply
the rule. Production, Staging and Test never
mount the console; their behaviour is unchanged.

### 11.4. Formatting and Checks of Generated Projects (13.1.0)

* `auth`, `generate:models` and the `make:*` commands leave the Rust they wrote
  under `src/`, `tests/` and an `--output` directory as `rustfmt` prints it.
  A new or empty file is formatted. An existing file is formatted only when it
  was formatted before the command; its line ending is kept when every line
  ended with CRLF. The `pub mod` lines of the migrations and
  `get_migrations()` in `src/migrations/mod.rs` are generated and formatted
  again while both are as generated.
* In an edited `src/migrations/mod.rs`, commands only append, and only a
  migration that the file names nowhere, to a `get_migrations()` that is a
  single `vec![...]` or `Ok(vec![...])`. Any other body leaves the file
  unchanged, and a command whose new migration is then not registered ends with
  an error that says what to add and where. Entries and `pub mod` lines of
  deleted migrations are reported, not removed. A `mod.rs` that does not parse
  stops a command that writes a migration before its first write.
* The `make:migration` of `rullst_orm::schema::run_artisan_with_args` replaces
  only a `mod.rs` that is as it wrote it; otherwise it writes the migration and
  returns an error with the lines to add.
* Without `rustfmt`, or when it fails, prints nothing or runs for more than 10
  seconds, the files stay as rendered, the command says so once and succeeds.
  `make:privacy` and `make:age-gate` format before they write, so there the
  same problem is an error and nothing is written.
* `cargo rullst doctor` reports unset `NEXUS_ADMIN_USERNAME` and
  `NEXUS_ADMIN_PASSWORD` as a note when both are unset and the project's
  environment is explicitly development or test, and as a warning otherwise.

---

## 🔄 12. Assisted Framework Upgrade Contract

`cargo rullst upgrade` is the canonical application-upgrade boundary. It is an
assistant, not a claim that compilation proves production compatibility.

* 🟢 **`[Implemented / Bounded]` Planning:** `--dry-run` enumerates only Cargo
  workspace manifests, preserves TOML comments/order, understands normal,
  inline-table, workspace, target-specific and renamed Rullst dependencies, and
  reports path/git dependencies that have no version instead of guessing.
  `--dry-run --json` emits the versioned `rullst.upgrade-plan.v1` envelope.
* 🟢 **`[Implemented / Bounded]` Versioned Rules:** source findings are selected
  from a versioned rule catalog using detected source majors and the exact
  target major. Every future major release must extend that catalog, migration
  documentation, negative tests and process-level fixtures for its supported
  upgrade paths. The v13 catalog `rullst-upgrade-rules-v4` parses Rust sources
  with `syn` (comments, doc comments and strings never match an API rule; macro
  bodies are read as tokens), Cargo manifests and generated project files read
  without following symlinks. Each finding has a stable `V13-*` code, a kind
  (`must-change` for a compile-breaking or API-shape change, `review` for
  changed behaviour of an API, feature or configuration in use), `file:line`, a
  one-line message and the first-column title of its row in
  `migration-v13.md`; the assisted-upgrade tutorial classifies every row.
  Each rule records the release that introduced its change (13.0.0-alpha.1
  for the 12.x to 13 changes, a later prerelease for rules added or reworded
  since). The plan takes the project's Rullst version to be the oldest version
  a Rullst requirement admits or `Cargo.lock` holds and, for a project already
  on v13, applies only the rules introduced after it, reporting how many
  rules it skipped and how many findings they would have added; `--all-rules`
  applies every rule, and project preparations always do. `--from <VERSION>`
  applies the rules introduced after that exact version, no newer than the
  project's, and a project already on the target version gets a warning that
  the target's rules did not run (since the 13.0.0-rc.1 CLI).
  `rullst.upgrade-plan.v1` is extended additively (`kind`, `introduced_in`,
  `migration_row`, `migration_url`, `finding_counts`, `unscanned_sources`,
  `migration_guide`, `rule_selection`).
  Must-change findings stop `cargo rullst upgrade` before its first write
  unless `--keep-on-failure` asks it to apply the versions and keep the
  edited files for repair; review findings never stop it. Project
  preparations with must-change findings are refused at verification, review
  and application.
* 🟢 **`[Implemented / Bounded]` Transaction:** the default target is the exact
  installed `cargo-rullst` version; `--to` accepts only the same major train as
  that CLI. Before writes, the command snapshots workspace manifests, the root
  lockfile, Rust sources and the workflows it edits under `rullst-upgrades`
  in Cargo's target directory (`cargo metadata`'s `target_directory`, else
  `target`); each backup records its project's root and restores only into
  that project, and on Unix an upgrades directory outside the project must
  be private to the current user. It applies only dependency edits, `RULLST_CLI_VERSION` pins in
  `.github/workflows` that name exactly the project's previous version, and
  compiler-provided `cargo fix` changes, then requires
  `cargo check --workspace --all-targets --locked` to pass. Managed version
  requirements are exact `=VERSION` pins, so an explicitly selected release
  cannot silently resolve a later patch/minor release. `cargo fix` resolves
  the candidate lockfile; the final check must use that same resolution.
  A failed gate restores the
  snapshot by default; `--keep-on-failure` is explicit, and `--restore` can
  recover a persisted, path-validated snapshot after an interruption.
  Process fixtures upgrade v12 origins, reject retired pre-v12 origins, prove
  restoration across multiple workspace members, preserve a failed edit
  only when explicitly requested, restore that persisted review state, and
  reject symlinked Rust sources before starting the transaction.
  **12.1.0 recovery hardening:** automatic and persisted restores validate
  the complete bounded index and every snapshot/target before staging all file
  replacements. Limits are 8 MiB/index, 100,000 entries, 64 MiB/file and
  512 MiB/restore. Symlinks/reparse points, malformed or duplicate entries and
  non-regular files are rejected. Per-file replacement does not truncate a
  hardlinked destination. A later apply error may leave earlier files restored;
  it reports progress and retains the backup. Stop other writers first: this is
  neither an all-files atomic commit nor protection from hostile concurrent
  filesystem changes. Platform acceptance is scoped to the
  [published release evidence](v12.md#1210-published-maintenance-release).
* 🟠 **`[Manual Application Boundary]`** the command never installs a CLI,
  changes secrets, executes database migrations, invents authorization or
  tenant policy, exposes Nexus/Studio, validates providers, or declares an
  application production-ready. Database restore/migration/rollback, the full
  test suite, authorization negatives and deployment smoke tests remain
  mandatory human-owned gates.

  **Update notice (13.0.0-alpha.4):** the CLI never downloads, verifies or
  replaces its own binary; a newer one is installed with
  `cargo install cargo-rullst --version =X --locked`. At most once a day, in
  an interactive terminal (every standard stream a terminal, not `CI`,
  `RULLST_DISABLE_UPDATE_CHECK` or `CARGO_NET_OFFLINE`), the CLI prints that
  exact command when crates.io has a newer non-yanked release of its major: a
  stable release, or for a prerelease CLI also a newer prerelease; never build
  metadata or another major. The notice reads only the private catalog cache
  and is shown on the home screen or on standard error after a command. A
  background thread refreshes that cache at most once a day with one fixed
  HTTPS request (no redirects, 256 KiB cap, one four-second deadline); a
  failure is silent. Daily stamps in the user cache (`rullst-ui-v1/`) record
  the last notice and the last request. The cache keeps the 12.1.0 Unix and
  Windows private-directory checks (caller-owned `0700` directory or protected
  DACL, single-link private files, no-follow bounded reads, non-blocking
  staged replacement) and reuses a catalog for at most 24 hours. It grants no
  installation, project or deployment authority.

  **Native CLI artifact preparation:** the candidate pipeline builds both CLI
  entry points on the four targets in `.github/cli-artifact-targets.json` and
  runs each executable's version check on its native host. A bounded
  `rullst.cli-artifacts.v1` inventory binds file names, sizes and SHA-256 digests
  to version, target, build runner, repository and source commit. Ordinary CI
  inventories have no release tag and cannot be promoted to release artifacts.
  These checks establish file integrity, not publisher authenticity. Trusted
  tag-workflow provenance, client verification, staged installation, recovery
  and application acceptance remain separate required boundaries; no build or
  discovery command installs these files automatically.
  The tag-only release pipeline now calls the same native builder after exact
  protected-main admission. A separate job with signing authority checks the
  downloaded checksums and attests executables, manifests and inventory files
  without checking out source or executing downloaded binaries. GitHub release
  assets include those files only after crate publication and attestation pass.
  The development release workflow also retains the original Sigstore bundle and
  its signed in-toto envelope as release assets and verifies every artifact against it
  with exact repository/workflow/tag/commit identity before release creation.
  Releases from 12.1.2 on, including the 13.0.0 prereleases, carry
  `rullst-release.sigstore.json` and `rullst-release.intoto.jsonl`; earlier
  release assets remain unchanged. See the
  [OpenSSF evidence plan](openssf-scorecard.md).
  Client-side verification must pin the publisher, tag workflow, source tag and
  commit and then compare the expected platform/version/file digest; metadata
  and matching checksums by themselves remain insufficient authority.

  **Self-updater removed (13.0.0-alpha.4):** `update check`, `update verify`,
  `update stage` and `update install review|apply|recover` (12.1.0 to
  13.0.0-alpha.3) were removed with their download, provenance, installation
  receipt, rollback and pruning machinery. The native CLI executables and
  their `rullst.cli-artifacts.v1` manifests remain attested GitHub release
  assets that users verify by hand (see SECURITY.md, "Verifying a release").

  **Guided update composition:** `update guided --to EXACT_VERSION` is an
  opt-in interactive composition of the project commands (prepare, verify,
  review, apply). It reuses the selected version, directories and review
  digest. Show each complete review before a default-no approval; distinguish
  trusted project execution/network access and original-file application. No
  blanket approval or noninteractive implicit yes is accepted. Declining stops
  before the next operation, preserving any already completed step and its
  recovery evidence. The current CLI's versioned migration rules remain
  authoritative, so `--to` must be in its major; since 13.0.0-alpha.4 the flow
  installs no CLI (`--scope`, `--root`, `--allow-major` and `--prerelease`
  were removed).
  Existing structured commands remain the automation interface. Report elapsed
  time per executed stage, excluding user input; do not promise instant upgrades.

  **Isolated project preparation (working source):** the opt-in
  `update project prepare` command snapshots tracked and non-ignored untracked
  files from the selected Git working directory into private caller-owned
  storage, preserving uncommitted source contents and deletions. Links,
  special files, unsupported paths and oversized inputs fail before migration.
  The copy is bounded to 100,000 entries, 64 MiB per file and 512 MiB total.
  Cargo metadata and dependency planning run only inside that copy, with
  Cargo network access and Rustup auto-installation disabled. The existing exact-version manifest editor and
  the versioned catalog records its review report; preparation executes no
  build scripts, procedural macros or application tests and grants no apply
  authority. Ignored files, including typical secret files and build outputs,
  are not copied, except the root `Cargo.lock` (legacy generators ignored that
  reproducibility input). Version requirements and existing locked Rullst
  packages must not imply a downgrade; unsupported or ambiguous requirements
  require manual review. This is a
  source snapshot, not a filesystem sandbox: later
  verification must explicitly authorize trusted project execution. Bounded
  reviewed application/recovery have separate explicit consent and acceptance gates.

  **Candidate verification (12.1.0):**
  `update project verify` reloads the private preparation, validates its
  baseline/current source/candidate against bounded records and recomputed
  migration plans, rejects stale inputs, and takes an exclusive operation lock.
  `--dry-run` shows the selected commands without running builds/tests. Execution
  requires `--allow-project-code` and uses another fresh private copy. Cargo
  resolves the lockfile; every locked managed Rullst package must match the
  exact target before checking all workspace targets and running workspace
  tests with `--locked` and the selected feature policy. Default features are
  the default policy, with explicit all/custom/no-default selection. Cargo is
  offline unless separately authorized; an offline environment cannot be
  overridden. Rustup auto-installation remains disabled.
  Build outputs live outside the verified source tree. Each tool has a bounded
  deadline (900 seconds by default, at most 3,600) and at most 8 MiB per output
  stream. Execution reuses the supervised child/process-group cleanup and
  responds to cancellation. This is best-effort process-tree cleanup, not
  containment of hostile descendants. Private logs include Cargo/rustc version
  probes, commands and their output digests. Configured compiler wrappers or
  alternate toolchains still require operator review; probes are not toolchain
  attestations. Original/prepared/baseline changes, unresolved must-change
  migration findings (review findings are only reported), failed commands and
  unexpected source writes reject acceptance.
  Only the candidate root lockfile may change during verification.
  `rullst.project-verification.v1` records successful commands, feature policy
  and final file digests, grants no application/deployment authority, and is not
  a reusable apply token. Native acceptance and complete application/recovery
  remain release gates. Tests execute trusted project code with the caller's
  environment: the copy is not a sandbox, and external effects cannot be
  reversed through source-file recovery.

  **Explicit candidate review (working source):** `update project review`
  revalidates the private preparation, verified file inventory and bounded
  successful command logs under both operation locks, then shows the complete
  manifest/lockfile diff and a SHA-256 digest binding that review. Git external
  diff/text-conversion helpers and paging are disabled; the diff is bounded to
  8 MiB and no build/test or original-file edit occurs. The review digest grants
  no application authority. Native acceptance remains required.

  **Reviewed application/recovery (12.1.0):**
  `update project apply --verified PATH --approved-review SHA256` requires the
  exact review digest and fresh source validation under both preparation locks
  and a canonical-source lock in the configured private cache. Only the reviewed workspace
  manifests and root lockfile are eligible. Stage all replacements before
  changing originals, preserve original permissions and replace directory
  entries without truncating hardlinks. Unix mode/owner/group and Windows
  owner/group/DACL/integrity label enter the review digest, with a 1 MiB aggregate
  serialized access-policy limit. Unix extended ACLs/xattrs and special
  mode bits require manual updates, except the SELinux `security.selinux`
  label that the staged same-directory replacement receives anyway; Windows read-only/special attributes, alternate
  streams, resource/central-access policies and
  access policies that cannot be recreated exactly fail before source writes.
  Darwin extended ACLs are inspected through a narrowly scoped OS FFI module,
  since they are separate from xattr names. It owns and frees the returned ACL
  and never changes it; a native ACL regression and the exact unsafe-source
  allowlist govern this exception. The API follows Apple's
  [ACL entry contract](https://developer.apple.com/library/archive/documentation/System/Conceptual/ManPages_iPhoneOS/man3/acl_get_entry.3.html).
  Staging installs the access policy before writing candidate contents. Keep a
  durable bounded intent record
  and before/after digests for interruption recovery. Recovery must refuse
  divergent user edits and may restore only files from that intent; absent
  original root lockfiles may be removed. Per-file replacement is not a single
  atomic workspace commit. `update project recover` with the same approval
  accepts only the recorded before/after states and supports repeated recovery.
  Locks coordinate this CLI under the same cache configuration, not editors,
  other caches or filesystem aliases. Stop other writers first; hostile concurrent
  renames, external test effects and databases remain outside file recovery.
  Forced process termination during staging can leave disposable sibling temp
  files; the private before/verified trees and intent must be retained. Timestamp,
  Windows audit-policy preservation and power-loss fault
  acceptance remain outside this implementation. Published acceptance covers
  only the declared platform and fault scenarios. Local process tests cover a
  killed per-file commit with a persisted intent and subsequent engine recovery,
  plus real CLI staging terminated by Linux's file-size limit without changing
  originals. They do not establish power-loss durability.

---

## 📱 13. Installable Applications: Progressive Web App Contract

Since 13.0.0-alpha.3 an application is made installable as a Progressive Web
App. The canonical product stays the Rullst web application; the browser, or a
store package of the same site, only installs it.

* 🟢 **`[Implemented / Bounded]` `cargo rullst make:pwa`:** for an HTML
  starter it writes `static/manifest.webmanifest` (`id` and `scope` `/`,
  `display` `standalone`, `name`, `short_name`, `start_url`, `theme_color`,
  `background_color`, `lang`, PNG icons 192 and 512 plus a maskable 512),
  four placeholder icons pre-rendered from the Rullst logo (no image
  library), `static/pwa.js`, `src/pwa.rs`, the worker `src/pwa/sw.js` and
  `PWA.md`. Values come from validated flags or the Cargo package name. It
  mounts `crate::pwa::router()` after the crate root's single
  `.merge_axum(rullst::health::health_router())` (merges inside a `return`
  expression are fallback routers and are ignored), or, with `--router <file>`
  (13.0.0-alpha.5), in that file after its single health merge or inside its
  single `headers_middleware` layer, adds the head tags to
  every recognized layout in `src/` (an `html!` document, a document in a
  string literal, Core's `render_page_with_lang`, rewritten to
  `render_page_with_head`) and declares `mod pwa` in `src/lib.rs`, else
  `src/main.rs`. The complete plan is validated before the first write:
  identical files and wired places are skipped, so a repeated run changes
  nothing, and a generated file with other content (edited, or rendered from
  other flags) refuses the run. Projects without an HTML layout (the JSON API
  starter), without the health merge or with a source file that does not
  parse are refused.
* 🟢 **`[Implemented / Bounded]` Routes and headers:** `/sw.js` answers
  `text/javascript; charset=utf-8` with `Cache-Control: no-cache` from the site
  root, so the worker's scope is `/`; its cache is named after the package
  version. `/offline` is an `html!` page with `no-cache`. Both answer GET only
  and are mounted outside the CSRF layer. Static files keep Core's policy
  (`no-cache`, or a year-long `immutable` for content-hashed names) and the
  manifest Core's `application/manifest+json` type.
* 🟢 **`[Implemented / Bounded]` CSP compatibility:** the registration script
  is a same-origin file allowed by `script-src 'self'`, it styles the update
  prompt only through the DOM, the worker is allowed by `worker-src 'self'`,
  and the manifest by the `default-src 'self'` fallback. No inline script or
  style is added. A policy with `'strict-dynamic'` needs the request nonce on
  the script.
* 🟢 **`[Implemented / Bounded]` Worker storage rule:** it precaches
  `/offline` (required) and the PWA's own and the starter's static files (when
  present); navigations and unversioned static files are network-first with a
  stored-copy or offline fallback; content-hashed static files are cache-first;
  other requests pass through. It stores only same-origin `200` `basic`
  responses to GET requests whose `Cache-Control` has neither `no-store` nor
  `private` and whose `Vary` is not `*`; since Core answers `no-store` by
  default, authenticated pages are not kept. A waiting worker takes over only
  after the user accepts the page's reload prompt (`SKIP_WAITING`); the old
  version's cache is then deleted. `node
  cargo-rullst/src/generators/pwa/assets/pwa_tests.cjs` executes both scripts
  against in-memory browser APIs in CI, and a generated Blank application is
  compiled and checked for these headers.
* 🟢 **`[Implemented / Bounded]` Google Play (Trusted Web Activity):**
  `make:pwa --android --host <host> --package-id <id>` also writes the
  Bubblewrap `android/twa-manifest.json` from the same validated values
  (`packageId`, `host`, `name`, `launcherName`, `startUrl`, `iconUrl`,
  `maskableIconUrl`, `webManifestUrl`, `fullScopeUrl`, theme, navigation and
  background colours, `display`, `appVersion`/`appVersionCode` 1,
  `enableNotifications: false` and a placeholder `signingKey` outside the
  repository) and `PWA-ANDROID.md`. The host is a lowercase DNS name with an
  alphabetic top label; the package ID has lowercase segments and may not be
  `com.example.*`. `rullst::pwa::AssetLinks` serves
  `/.well-known/assetlinks.json` (`application/json`, `public, max-age=3600`)
  with one `delegate_permission/common.handle_all_urls` statement per
  `AndroidApp`; package names are Android application IDs and each
  fingerprint is 32 colon-separated hexadecimal bytes (normalized to upper
  case), validated at construction with the typed `AssetLinksError`.
  `AssetLinks::from_project` reads `RULLST_ANDROID_ASSET_LINKS` from the
  process environment, then `.env`, then `[[android.asset_links]]` in
  `Rullst.toml`; parse errors report only a line and column. With no app the
  router has no route. The generated `src/pwa.rs` mounts it and reports an
  invalid configuration at startup instead of serving it. Bubblewrap, the
  signing key, Play App Signing and store review remain application work.
* 🟢 **`[Implemented / Bounded]` `render_page_with_head`:** Core's
  `render_page_with_lang` with extra `Markup` at the end of `<head>`; an htmx
  request still receives only the content.
* 🟢 **`[Implemented / Bounded]` htmx history restores and boosted requests:**
  since 13.0.0-alpha.5, `render_page`, `render_page_with_lang` and
  `render_page_with_head` answer `HX-History-Restore-Request: true` (htmx
  1.9.12, and htmx 2 with its default `historyRestoreAsHxRequest`, send it
  with `HX-Request: true` after a history cache miss and replace the whole
  `<body>`) and `HX-Boosted: true` with the whole page;
  any other `HX-Request: true` request still receives only the content.
  Since 13.0.0-alpha.5 `HtmxRequest::is_history_restore()` and
  `HtmxRequest::is_boosted()` report the two headers (each `true` only for
  the exact value `true`), so a handler that builds its own response can
  answer them with the page too. Under `Server`, every
  `text/html` response of the application's routes carries
  `Vary: HX-Request` (added to an existing `Vary` unless it already names the
  header or is `*`), so a cache keeps a page and the fragment of one URL
  apart.
* 🟢 **`[Implemented / Bounded]` `cargo rullst ui add` (13.0.0-alpha.5):**
  copies UI components into the application as source it owns:
  `src/ui/<name>.rs` (`button`, `badge`, `alert`, `card`, `form`, `table`,
  `pagination`, `dialog`, `menu`, `tabs`, `toast`; `dialog` and `menu` add
  `button`), registered in `src/ui/mod.rs`, with `mod ui;` (or `pub mod ui;`
  in `src/lib.rs`) declared in the crate root, and for `dialog`, `menu`,
  `tabs` and `toast` a same-origin ES module `static/ui/<name>.js` that their
  markup loads with `rullst::assets::url`. Each component is a function
  returning `Markup` with an options struct, styled with complete Tailwind
  class names; none uses an inline script or style, `eval` or Alpine. The
  dialog is a native modal `<dialog>` opened by invoker commands
  (`commandfor`/`command`, polyfilled by its module), the menu a `popover`
  with the ARIA menu-button keyboard, the tabs the ARIA tabs pattern, the
  toasts an `aria-live` region fed by `HX-Trigger` events; form fields link
  help and errors with `aria-describedby` and `aria-invalid`, and the form
  writes the CSRF `_token` first. A repeated run changes nothing; a copy whose
  content differs stops the run before any write unless `--force`. Without
  Tailwind an interactive run offers `cargo rullst add tailwind`, others copy
  and print the command. CI renders every component in a fixture
  application in three browsers and both colour schemes (CSP, axe
  `serious`/`critical`, keyboard paths). `make:pwa`'s offline page and
  `make:resource`'s views use Tailwind classes only when the project uses
  Tailwind ([frontend guide](frontend.md#components)).
* 🟢 **`[Implemented / Bounded]` htmx indicators under the strict CSP:** since
  13.0.0-alpha.5, `render_page`, `render_page_with_lang` and
  `render_page_with_head` with a request CSP nonce (Rullst's security
  headers) send `<meta name="htmx-config"
  content='{"includeIndicatorStyles":false}'>` and the loaded htmx release's
  `.htmx-indicator`/`.htmx-request` rules (htmx 2.0.11's, or 1.9.12's for an
  application that still vendors it) in a `<style>` carrying the nonce,
  instead of letting htmx insert a nonce-less inline `<style>` that
  `style-src` blocks. Head markup containing its own `htmx-config` keeps
  control of it; without a nonce the page is unchanged.
* 🟠 **`[Application Boundary]`** icons, HTTPS, offline data and conflict
  handling belong to the application. Browser-side offline data follows the
  server-authoritative pattern of the PWA guide (an IndexedDB outbox replayed
  with idempotency keys); no sync engine is generated.
* 🟠 **`[Documented / External Tools]` Other stores:** the PWA guide
  documents packaging the same site as MSIX for the Microsoft Store with
  PWABuilder and a Partner Center reservation, as Microsoft documents it, and
  installation on iPhone and iPad from Safari. No Windows or App Store
  package is generated or verified by the framework; App Store Review
  Guideline 4.2 usually rejects an app that only wraps a website.

* ⚪ **`[Removed in 13.0.0-alpha.5]` Shared Wire Contract:** the versioned
  JSON client envelope and the typed browser RPC built on it were removed.
  They existed so Wasm islands could call the server; htmx uses ordinary
  routes, and a page that needs JSON fetches it from an ordinary route. An
  offline outbox still sends an `Idempotency-Key` header, which the server
  validates and stores itself (see the PWA guide). `cargo rullst upgrade`
  reports code that still uses them (`V13-SERVER-FUNCTIONS-REMOVED`); see the
  [migration guide](migration-v13.md).
* ⚪ **`[Removed in 13.0.0-alpha.3]` Omni:** `cargo rullst make:omni`,
  `cargo rullst omni` (including `omni android --release`), the Tauri shell
  templates, their three release workflows and the native-only `offline-sync`
  feature (`rullst::offline_sync`) were removed. The shells exposed no native
  API to the site, so an installed PWA gives the same result. `cargo rullst
  upgrade` reports an Omni shell or script (`V13-OMNI-REMOVED`) and a manifest
  that enables `offline-sync` (`V13-OFFLINE-SYNC-REMOVED`); see the
  [migration guide](migration-v13.md).
