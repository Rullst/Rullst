# AI Agents & Assistants Guidelines for Rullst Framework

Welcome! If you are an autonomous AI agent or coding assistant contributing to **Rullst**, this document is your primary directive manual. 

Rullst is designed from the ground up to be **AI-Native**, meaning its architecture explicitly avoids runtime "magic" reflection in favor of strong compile-time typing, macro-driven code generation, and explicit APIs. This makes the codebase easy to reason about, optimize, and safely refactor.

---

## 📜 1. Single Source of Truth (SST)
The document [`docs/src/spec.md`](docs/src/spec.md) is our absolute law. Always reference `docs/src/spec.md` before proposing or executing architectural changes, file scaffoldings, or API modifications.

How the repository is maintained day to day (workstation limits, packaging work, CI gates, fuzzing evidence, mutation campaigns, release admission and what needs the maintainer's approval) is described in [`MAINTAINING.md`](MAINTAINING.md).

---

## 🏛️ 2. Crate Architecture Overview

The Rullst framework is organized into decoupled, high-performance crates. The
**Tier** column records the v13 maturity decision in
[`docs/src/maturity.md`](docs/src/maturity.md): **Core** (every application)
or **Extension** (optional, supported). Since 19 November 2026 there is no
Experimental tier, and no package, adapter, feature, generator or public API
name is labelled experimental (13.0.0-rc.1 removed `rullst-iot`'s
`experimental-simulators` feature and renamed the two Labs variants). Write
facts instead: what a part is tested against,
what was validated in real use and what has never run against a live service
(for example, the `s3` adapter of `rullst-media` is tested offline only). A
`rullst` facade feature has the tier of the crate it re-exports. Update both
places when a tier changes.

| Crate | Tier | Responsibilities |
| :--- | :--- | :--- |
| **`rullst`** | Core | Umbrella facade: re-exports Core and, behind Cargo features, the ORM and domain crates (`rullst::orm`, `rullst::auth`, `rullst::mail`, …); it has no default feature (since 13.0.0-alpha.3): `orm` with `drivers-all` or a `strict-*` backend, and `queue-sqlite`, are opt-in. |
| **`rullst-core`** | Core | Runtime-only-by-default server, Tokio integration, `routes!`, queues, in-process realtime with SSE (`RealtimeSse`), `RadarSnapshot`, `SpanCollector`, and the process-local security telemetry store (`security::SecurityStore`, `LiveSecurityEvent`; since 13.0.0-alpha.6, so Studio and Nexus read it without depending on `rullst-security`); ORM/SQLite queue support is feature-gated. |
| **`rullst-orm`** | Core | Parameterized SQLx database pool, Active Record & Repository patterns, dynamic schema inspector, and transactional partial updates (`update_partial`); see the SST for full-row persistence and rollback semantics. Optional non-SQL adapters: Turso/libSQL, SurrealDB, Redis data structures, Scout HTTP search (Meilisearch) and pgvector. Since 13.0.0-alpha.5 MongoDB, DuckDB and Qdrant are application recipes (`docs/src/recipes/`), not adapters. |
| **`rullst-auth`** | Extension | Argon2 password hashing, encrypted session management, passkeys and an optional shared PostgreSQL ceremony store, RBAC helpers, and OAuth2/OIDC re-exports. |
| **`rullst-security`** | Core | RASP/WAF defense-in-depth, strict secure headers, Login Jail, DLP, honeypots, RBAC, and security telemetry recorded into Core's `SecurityStore` (re-exported here at its earlier paths). |
| **`rullst-ai`** | Extension | Provider-agnostic LLM client (Gemini, OpenAI, Claude and OpenAI-compatible endpoints; DeepSeek and Ollama are presets of the compatible adapter since 13.0.0-alpha.5: `OpenAiCompatibleProvider::deepseek`/`::ollama`), prompt injection filter, PII masking. |
| **`rullst-capital`** | Extension | Provider-neutral billing contracts, Stripe and InfinitePay adapters (InfinitePay, supported since 13.0.0-alpha.5: one-off links on its public Checkout API, unsigned webhooks confirmed with `payment_check`; validated with a real Pix payment in the 13.0.0-alpha.5 acceptance run and a real credit card payment in a test application), a provider-neutral one-off checkout confirmed at the source, webhook verification and replay protection, quotas, entitlements, minor-unit localized invoices and SaaS analytics. Other gateways are application-owned adapters on the provider traits (`providers::ProviderRequest` applies Capital's HTTP rules); v13 removed the other providers, payouts and NFS-e. |
| **`rullst-connect`** | Extension | OAuth2/OIDC and social-login providers; brokered messaging is deliberately outside this identity-focused crate. |
| **`rullst-messaging`** | Extension | Bounded broker-neutral envelopes, idempotent publication, consumer groups, leases, retry/DLQ, canonical wire/trace contracts, a deterministic process-local broker, opt-in durable local SQLite state with explicit encrypted content, and an opt-in ORM outbox relay, and a standalone Redis Streams adapter with Rullst-owned fenced delivery indexes, tested in CI against a disposable Redis server; other remote adapters remain outstanding. |
| **`rullst-iot`** | Extension | `no_std` telemetry/frame helpers, bounded MQTT 5 PUBLISH and CoAP request encoders, Ed25519-signed OTA manifest verification, and a caller-provided durable rollback-counter CAS contract; validated on a BBC micro:bit V2, with two Arduino Uno boards running an Arduino C++ sketch sending readings to host gateways that ran `rullst-iot` (Extension since 13.0.0-alpha.5, with the facade's `iot`/`iot-ingest` features and `make:iot`, `iot:keygen`, `iot:sign`). Concrete counter storage, network transports/session state, HSM, PQC, flashing, and bootloader integration are application-owned or roadmap work. |
| **`rullst-privacy`** *(v13 prerelease, first published in 13.0.0-alpha.1)* | Extension (since 13.0.0-alpha.5) | Optional proportional age policies, native declarations, authenticated challenge transport, signed threshold attestations and trusted-clock decisions. Replay storage supports shared-local SQLite or an authoritative PostgreSQL database; independent versioned optional consent/withdrawal has shared-local SQLite and PostgreSQL adapters. Opt-in CLI consumers (`make:age-gate`, `make:privacy`) compose SaaS authentication, optional processing and a bounded own-account profile export; `make:privacy` selects the PostgreSQL consent store for a PostgreSQL project (`--consent-store sqlite|postgres`). `ConsentChoice` is `#[non_exhaustive]` since 13.0.0-alpha.5. Live age providers, facial models, verified guardianship, deployment-specific failover and broader privacy workflows remain roadmap work. |
| **`rullst-mail`** | Extension | Templated transactional email engine (Resend, AWS SES, SendPulse, SMTP) with background delivery, opt-in attachment inspection, recipient suppression, and minimized delivery observations. Other providers are application-owned `MailDriver` transports, which the `conformance` feature's kit checks against the built-in drivers' contract; v13 removed SendGrid, Postmark, Mailjet, Mailtrap and Azure Communication Services. |
| **`rullst-studio`** | Extension | Developer Control Room (`http://127.0.0.1:5555`), clean routes (`/studio/*`), dark glassmorphic UI, non-mocked telemetry. |
| **`rullst-nexus`** | Extension | Auto-generated Admin CMS (`/nexus`), model CRUD interfaces, AI Admin Assistant (`/nexus/chat`; the crate's default `ai` feature, the facade's `nexus-ai`, since 13.0.0-alpha.4 not part of the facade's `nexus`), SOC Threat Radar. |
| **`rullst-macros`** | Core | Procedural macros (`html!`, `#[require_role]`, `#[memoize]`, `#[derive(Billable)]`); `#[rullst::runtime::main]` is Tokio's macro re-exported by Core. |
| **`rullst-orm-macros`** | Core | `#[derive(Orm)]` (which also implements `sqlx::FromRow` since 13.0.0-alpha.4, so models derive no `FromRow` and no Rullst crate enables SQLx macros), `Enum`, `Nexus` and `PersonalData` derives and the `#[rullst_orm::test]` sandbox attribute. |
| **`cargo-rullst`** | Core | Developer CLI: `new` wizard (generated page smoke tests and CI) and `make:*` generators, `add` (`tailwind`, `alpine`, `browser-tests`, …), `ui add` components, `dev`/`dash`, `doctor`, assisted `upgrade`, the `footprint` report (Core since 13.0.0-alpha.5), AST IDOR scanner and guided deployment helpers. |
| **`rullst-labs`** *(v13 prerelease, first published in 13.0.0-alpha.1)* | Extension (since 13.0.0-alpha.5) | Bring your own runner: trusted bounded exercise/authorization/grading contracts, optional encrypted shared-local SQLite jobs, fenced leases/cancellation/retention and pinned controller receipts. A runner that stops an attempt at the wall limit reports `ExecutionFailure::TimeLimit` (a `Failed` job, not `Cancelled`); the result and profile enums are `#[non_exhaustive]` since 13.0.0-alpha.5. It never executes learner code; an application-owned, separately deployed runner implements the documented controller contract (`docs/src/labs-runner-contract.md`, non-executing `byo_runner_controller` example). The `rullst-labs-runner` candidate was removed from the 13.0 workspace and remains in git history. Labs is in the 13.0 release inventory and was first published in 13.0.0-alpha.1. |
| **`rullst-media`** *(v13 prerelease, first published in 13.0.0-alpha.1)* | Extension (since 13.0.0-alpha.5) | Optional Bunny Stream lifecycle (full or upload-only credentials, library listing), scoped upload/playback grants, exact-body notifications, shared-local SQLite reconciliation, browser upload module and an opt-in S3/R2 adapter tested offline only (an offline mock and a loopback protocol fixture; no live S3, R2 or MinIO service). The `conformance` feature checks an application-owned `VideoProvider`, which builds its own grants with `UploadGrant::new`/`PlaybackGrant::new`. Bunny Stream is used by the maintainer's production applications, but no automated test runs against a live account or CDN (the manual `bunny_live_check` example passed against a real test library on 21 December 2026; webhooks and the MP4 fallback were not exercised); no blueprint/facade default is implied. |
| **`rullst-supervision`** *(v13 prerelease, first published in 13.0.0-alpha.1)* | Extension (since 13.0.0-alpha.5) | Optional exam/parental contracts, exact collection acknowledgement, typed browser/capture observations, bounded camera-presence/audio-activity adapter orchestration (since 13.0.0-alpha.5 also `camera_obscured` and statistics-only samples: `LuminanceStatistics` for a frame, `LoudnessStatistics` for microphone input) and shared-local SQLite authority/session/retention state. A parental `CoursePolicy` is one absolute UTC window of at most 30 days; recurring daily hours are the host's job. The host owns authenticated membership, capture permission, models, reviewer workflow and verified relationships. No media model, automatic grading or device-wide control is included. PR #226 is merged; hosted checks and retrospective installed-archive validation passed. |

---

## 🛡️ 3. Core Coding Directives & Invariants

### 3.1. Zero-Panic Policy in Production Code
- Never use `panic!()`, `unwrap()`, or `expect()` in non-test production paths.
- Always use typed error enums (`AppError`, `CapitalError`, `OrmError`, `QuotaError`, etc.) for graceful degradation and structured error responses.
- In `#[test]` modules, `unwrap()` and `expect()` are fully allowed and encouraged for concise assertions.

### 3.2. Static Dispatch & Constructor Ergonomics
- Prefer static dispatch (`impl Trait` or generic parameters) over `dyn Trait`.
- Public constructors (`new`) and helper methods taking string parameters should accept `impl Into<String>` (e.g. `pub fn new(api_key: impl Into<String>)`) to permit ergonomic passing of both string literals (`&str`) and owned `String` instances without manual conversion boilerplate.
- Explicit concrete types improve compile-time optimization, inline expansion, and AI context tracking.

### 3.3. HTML Macro Rules (`html!`)
- Boolean attributes inside `html!` are written bare (`<input required disabled>`) or, when they depend on state, as conditional attributes: `checked?={is_done}` writes `checked` or nothing, and `title?={maybe_title}` omits the attribute for `None`. Presence is the value, so never write `disabled="false"`; `name={flag}` writes the text `"true"`/`"false"` (right for `aria-*`). The older quoted forms (`required="true"`) still compile.
- Use `@if`/`@else if`/`@else`, `@for` and `@match` (arms `pattern if guard => { nodes }`) inside `html!` for conditional, repeated and matched nodes; use a `{…}` expression returning `Markup` only for other control flow.
- Text may be unquoted (`<p>Welcome back, {name}!</p>`): whitespace between words becomes one space, whitespace next to an element, `{…}` or `@` block becomes one space, and whitespace at the edges of an element or block is dropped. Use a string literal (`<p>"it's 9 > 8"</p>`) for text with `<`, `>`, `{`, `}`, `@`, quotes or apostrophes, `//` (URLs), `#` after a word, emoji or other non-token characters, or exact whitespace (`<pre>`). Quoted literals keep working and keep exact spacing.
- Attribute names may use Alpine.js and htmx forms (`@click.prevent`, `:class`, `x-on:click`, `hx-on::after-request`); their values must be static strings, because a dynamic value of `x-*`, `@*`, `:*`, `on*` or `hx-on*` does not compile.
- `html!` returns `rullst::html::Markup`: declare view helpers `-> Markup` and interpolate them directly (`{badge}`); `String` values are always escaped. Reserve `RawHtml`/`Markup::from_trusted` for trusted HTML produced outside `html!`.
- Prefer zero-bundle HTMX + Tailwind CSS server-side rendering over heavy client-side JS bundles.

### 3.4. Security & Cryptographic Invariants
- All dynamic SQL inputs must use SQLx parameterization (`sqlx::query(...)`) or strict alphanumeric sanitization (`sanitize_identifier`).
- CSRF middleware (`Double-Submit Cookie`), OWASP Secure Headers (`SecureHeadersLayer`), and WAF middleware are mandatory for production endpoints.
- Webhook signature verifications must enforce constant-time comparisons (`subtle::ConstantTimeEq` or cryptographic HMAC verification) to eliminate timing attacks.
- Parameterized data routes (`/:id`, `/{id}`) must enforce ownership validation via `RbacGuard::authorize_owner_or_role` or `UserContext`.
- Avoid introducing new `unsafe` blocks unless strictly necessary for OS FFI, and document safety invariants explicitly.

### 3.5. External Providers & Mock Fallbacks
- All external service integrations (Payment Gateways, OAuth2 providers, Email transports, LLM APIs, storage and database adapters) implement a deterministic offline mock, so test suites, local sandboxes, and developer tools run reliably offline without live third-party API credentials.
- An explicit `mock_*` value selects the mock in every environment; it is deliberate configuration.
- An empty or missing credential, endpoint or URL selects the mock only in development and test. In staging and production (`Environment::requires_secure_defaults()`, resolved with Core's environment helpers rather than a new parser) it is a configuration error naming the setting (`MailError::ConfigError`, `AiError::ConfigError`, …), returned at start-up or first use, because a mock in a deployment reports success for work that never reaches the real service.
- The rule applies where settings are read: facades, `from_env`/`from_settings` resolvers and generated project code. Constructors that receive the values from the caller (`StripeProvider::new`, `TursoStore::connect`) keep the empty-value convention. `rullst-orm` and `rullst-media` do not depend on Core and cannot see the environment, so their `from_env` helpers document that the application makes the check.
- `.github/check-fail-closed.py` (run by `workflow-lint.yml`) fails when a non-test site where a setting can select an offline mock or a local fallback is missing from the classified inventory `.github/fail-closed-sites.json`, when an entry there no longer matches a site, or when the file of a refusing site resolves the environment from the process variables alone (`Environment::detect(None)`, or `Environment::resolve` without `[app] env`).

### 3.6. Studio & Observability Directives
- Studio sub-routes must follow the clean URL standard without `/tools/` (e.g. `/studio/radar`, `/studio/capital`, `/studio/security`, `/studio/traces`).
- Studio visualizers must use real runtime telemetry (`RadarSnapshot::collect()`, `SpanCollector`, real DB queries). Never hardcode mock data in Studio or Nexus.
- All Studio pages must render using the unified dark glassmorphic `studio_layout` design system (`slate-950` palette, live status pulse badges).

### 3.7. Modular Code & File Size Standard (< 500 Lines Target)
- Keep source files focused, decoupled, and concise (target max 500 lines per file).
- Avoid monolithic single-file bloat by decomposing large modules into dedicated sub-module directories using Rust's `mod` system (e.g. `data_browser/` containing `db.rs`, `layout.rs`, `handlers.rs`, `mod.rs`).
- Smaller files improve compile times, IDE performance, and AI context tracking precision.

### 3.8. Cross-Platform Build Hygiene & Windows File Locks
- On Windows systems, procedural macro dynamic libraries (`.dll` files under `target/debug/build/`, or `target/debug/deps/` before Cargo 1.100) remain locked by running processes.
- Always ensure active background compiler or test processes are terminated before executing destructive workspace operations like `cargo clean`.

#### Local disk-space safety

- On a developer workstation, measure space **available to the current user**
  (for example, `df -h`), not total free blocks that include the filesystem's
  administrator reserve. Check the filesystems holding the workspace, Cargo
  target directory and temporary files before builds, tests or large downloads.
- Keep at least **12 GiB available** as an operational reserve. At **15 GiB**,
  intervene: do not start another disk-intensive job; stop/pause agent-owned
  builds if space is declining, review disposable artifacts and notify the user.
  Stop agent-owned disk-consuming jobs at 12 GiB; do not exhaust the reserve.
- A build may start only with at least 15 GiB available **and** enough additional
  headroom for its estimated peak while retaining the 12 GiB reserve. An unknown
  cold all-feature/native build is not a small job; prefer hosted CI when its
  peak cannot be bounded. Recheck during long-running jobs and after each batch.
- Prefer targeted, reusable builds over simultaneous local matrices. Clean only
  verified generated artifacts, after checking for active users of that target.
  Never delete source, user files, credentials or database state, and never
  reduce the OS filesystem reserve to make a build fit.
- These thresholds are an agent operating policy, not an OS disk quota or a
  guarantee against writes by other processes. Report that limitation honestly.

### 3.9. Official Inquiries & Vulnerability Disclosure
- Official Framework Email: `officialrullst@gmail.com`.
- Security vulnerabilities must be handled via coordinated private disclosure directly to the core team.

### 3.10. Git Governance & Anti-Fluff Directives
- **Conventional Commits Only**: All commit messages created by AI agents or human contributors must strictly follow the format: `<type>(<scope>): <summary>` (e.g. `feat(orm): add json filter support`, `fix(auth): offload password hashing to spawn_blocking`, `test(radar): add telemetry span assertions`).
- **No Marketing Fluff or Hallucinated Summaries**: Prohibit AI-generated multi-paragraph essays in commit bodies. Commit messages must be concise, purely technical, and match the exact diff.

---

## 🧪 4. Testing, Verification & Release Workflow

### 4.1. Pre-Flight Verification Standard
Before declaring any task or feature complete, agents must execute and verify the following trifecta:
1. **Full Test Suite**: `cargo test --workspace --all-features` (ensure 100% pass rate across unit, integration, and doc tests).
2. **Strict Linter**: `cargo clippy --workspace --all-features -- -D warnings` (zero warnings allowed).
3. **Format Integrity**: `cargo fmt --all` (enforce standard Rust formatting).

### 4.2. Crates.io Topological Release Order
When publishing or preparing multi-crate releases to crates.io, publish in strict topological dependency order (allowing brief indexing intervals between packages):
```bash
# Step 1: Base Procedural Macros
cargo publish -p rullst-macros
cargo publish -p rullst-orm-macros

# Step 2: ORM then Core (Core has an optional ORM dependency)
cargo publish -p rullst-orm
cargo publish -p rullst-core
cargo publish -p rullst-messaging

# Step 3: Domain & Service Crates
cargo publish -p rullst-connect
cargo publish -p rullst-iot
cargo publish -p rullst-security
cargo publish -p rullst-ai
cargo publish -p rullst-capital
cargo publish -p rullst-mail
cargo publish -p rullst-auth
cargo publish -p rullst-privacy
cargo publish -p rullst-supervision
cargo publish -p rullst-media
cargo publish -p rullst-labs

# Step 4: Visual Dashboards & Admin Interfaces
cargo publish -p rullst-nexus
cargo publish -p rullst-studio

# Step 5: Umbrella Metapackage & Developer CLI
cargo publish -p rullst
cargo publish -p cargo-rullst
```

The machine-readable source of truth is `.github/release-order.json`; the
release workflow validates it against `cargo metadata` before packaging.

### 4.3. CLI Scaffolding First
- Prefer CLI scaffolding generators (`cargo rullst make:*`) when adding new entities, controllers, or migrations to ensure architectural consistency.

### 4.4. Changelog Fragments
- Never add lines under `## [Unreleased]` in `CHANGELOG.md`. Describe each user-visible change in its own file, `changelog.d/<slug>.md` (lowercase letters, digits and hyphens): the first line is `### Added`, `### Changed`, `### Deprecated`, `### Removed`, `### Fixed` or `### Security`, followed by the bullet(s) written exactly as `CHANGELOG.md` entries. See [`changelog.d/README.md`](changelog.d/README.md).
- Validate with `python3 .github/assemble-changelog.py --check`. Only release preparation (`--release <version> --date <YYYY-MM-DD>`, on a `chore/v<major>-release-<version>` branch) merges fragments into `CHANGELOG.md`.
