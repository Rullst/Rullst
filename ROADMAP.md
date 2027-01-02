# Rullst Roadmap 🗺️

A planning document: intentions, not promises. `ROADMAP.md` is canonical
(`docs/src/roadmap.md` embeds it in the book); the
[capability ledger](docs/src/capability-ledger.md) holds the evidence and
limits of each capability, and [`CHANGELOG.md`](CHANGELOG.md) what shipped.

## In one minute

- **Where v13 is (26 December 2026):** `13.0.0-alpha.1` to `alpha.6`,
  `13.0.0-rc.1` and `13.0.0-rc.2` were published from 11 October to 1 December
  2026, and stable **`13.0.0`** was published on 4 December 2026 with the same
  Rust code as `13.0.0-rc.2` (evaluated across four applications and two
  repository examples). `13.1.0-rc.1`, the first release candidate for
  [13.1](#next-131), was published on 17 December 2026, and `13.1.0-rc.2`,
  which works on every known limitation of rc.1 and ran the remaining audit
  passes ([#934](https://github.com/Rullst/Rullst/issues/934#issuecomment-7770203047)), on 25 December 2026.
  Stable **`13.1.0`**, rc.2 with the fixes listed in
  [#1155](https://github.com/Rullst/Rullst/issues/1155), was published on 26 December 2026.
- **Next:** 13.1.1, a patch release with fixes and tool updates, prepared on
  3 January 2027 from [#1184](https://github.com/Rullst/Rullst/issues/1184); then 13.2, a compatible
  minor without a date, planned in
  [#1170](https://github.com/Rullst/Rullst/issues/1170). v12 reached end of life on 16 October 2026 (12.3.0).
- **Rule:** additive work in 13.x minors, breaking changes avoided, no v14 by
  choice ([release rule](#release-rule)).
- **Next twelve months (November 2026 – November 2027):** 13.0.0, 13.1, later
  minors ordered by user demand, and the [verification roadmap](#verification-roadmap).

## Release rule

- **The 13.0.0 release candidates take fixes and documentation,** and the changes the
  maintainer approves one by one after the freeze (listed under
  [Planned after 13.0.0-alpha.6](#planned-after-1300-alpha6)); a changed
  `.github/public-api/` listing must be one of them, named in the changelog
  and the migration guide.
- **Additive improvements go to 13.1 and later minors** (new opt-in features,
  new APIs beside the existing ones; [support window](docs/src/compatibility-policy.md#supported-release-window)).
- **Breaking changes are avoided.** The maintainer wants a long, stable 13.x
  and no v14 by choice. A major version happens only if the ecosystem forces
  it, for example a breaking Axum, SQLx or Tokio release that changes types
  Rullst exposes ([public dependencies](docs/src/compatibility-policy.md#public-dependencies)).
  A replaced API is deprecated and keeps working.

## Now: 13.0.0

### Path to 13.0.0

1. **13.0.0-alpha.6** was published on 20 November 2026: the 13.0 feature
   and public API freeze ([release lines](#published-and-planned-release-lines),
   [history](#delivered-in-1300-alpha6)).
2. **13.0.0-rc.1** was published on 26 November 2026. It fixes the defects
   found in alpha.6 (by its admission, the applications upgraded to it and the
   first-hour and deployment jobs), corrects documentation and carries the
   changes the maintainer approved after the freeze; it adds no feature.
3. **13.0.0-rc.2** was published on 1 December 2026. It fixes two defects
   found in rc.1, [#858](https://github.com/Rullst/Rullst/issues/858) and
   [#860](https://github.com/Rullst/Rullst/issues/860)
   ([Merged into `main` for rc.2](#merged-into-main-for-rc2)); the fix is not
   trivial and adds a public function, so it is a new release candidate
   rather than 13.0.0.
4. **13.0.0** was published on 4 December 2026 from tag `v13.0.0` at
   `e83c54f7` ([release run 47252913047](https://github.com/Rullst/Rullst/actions/runs/47252913047)),
   with no Rust code changes since `rc.2`, after four applications and two
   repository example blueprints upgraded to `rc.2` with no runtime defects.
   The [maturity tiers](docs/src/maturity.md) and the 13.x support window apply
   from publication. Performance work goes to [13.1](#next-131).

### Planned after 13.0.0-alpha.6

Merged into `main` for rc.1:

- **The Experimental tier removed** (decided 19 November 2026: the opt-in
  `s3` adapter of `rullst-media` and `#[memoize]` have the tier of their
  package, and the documentation states what each part is tested against;
  [maturity tiers](docs/src/maturity.md#no-experimental-tier-since-19-november-2026))
  and **"Reporting problems"** sections in every crate's documentation, with a
  bug-report issue form ([#775](https://github.com/Rullst/Rullst/pull/775)).
- **"Why not Leptos or Dioxus?"** on the [comparison page](https://rullst.win/compare/),
  and links to [Scope and limits](docs/src/scope-and-limits.md)
  ([#774](https://github.com/Rullst/Rullst/pull/774)).
- **A robotics and IoT classroom guide** for teaching with `rullst-iot`
  ([#776](https://github.com/Rullst/Rullst/pull/776)).
- **No Experimental names in public APIs** (approved after the freeze;
  breaking): `rullst-iot` drops the `experimental-simulators` feature and its
  SHA-256 fixtures, and `rullst-labs` renames
  `ExecutionProfile::LinuxExperimental` to `PinnedRunner` and
  `ResultEvidence::Experimental` to `SignedReceipt`, keeping their stored form
  ([#778](https://github.com/Rullst/Rullst/pull/778)).
- **Fewer pool round trips** (approved after the freeze): a PostgreSQL or
  MySQL pool created by `Orm` pings a connection before handing it out only
  after 500 ms idle, instead of on every acquisition
  ([#780](https://github.com/Rullst/Rullst/pull/780)).

Also merged: the fixes from the applications upgraded to alpha.6
([#781](https://github.com/Rullst/Rullst/pull/781)) and those from an
independent review of what the documentation claims
([#784](https://github.com/Rullst/Rullst/pull/784) to
[#787](https://github.com/Rullst/Rullst/pull/787)).

Planned on 21 November 2026 to close rc.1; anything else goes to 13.1:

- **No silent mock or local fallback in staging or production:** one audit
  of every provider and store, after three instances were found one by one
  (mail, the AI provider chain and Turso). The rule covers the code that reads
  settings (the `Mail` facade, `AiClient::auto()`, the generated Turso,
  billing and sign-in code): there, in staging and production, an empty or
  missing credential or URL is a configuration error, and only an explicit
  `mock_*` value selects the offline mock. Constructors that receive their
  values from the caller (`StripeProvider::new`, the Connect providers, Bunny,
  SurrealDB, Scout, Redis data) keep selecting the mock for an empty value in
  every environment, and the helpers that cannot see the environment
  (`TursoOrm::init_from_env`, `TursoStore::connect`, `S3Credentials::from_env`,
  Studio's database URL) stay documented exceptions; making those refuse waits
  for 13.1. `.github/check-fail-closed.py` keeps the inventory, and catches an
  unreviewed fallback only when it matches its known patterns.
- **SurrealDB graph queries:** the read-only check accepts known read forms
  instead of refusing known writing ones.
- **The legacy `oauth_state` session key** of `rullst-connect` keeps working
  through 13.x and logs a deprecation warning.
- **Documentation:** the README features image regenerated, a "How Rullst is
  verified" page and the compatibility rules for 13.x
  ([compatibility policy](docs/src/compatibility-policy.md#keeping-13x-compatible)).
  The comparison page takes the Benchmarks v3 results after their skeptic
  review; the website is published from `main`, so it does not hold rc.1.

#### Merged into `main` for rc.2

After rc.1 was published on 26 November 2026:

- **A configuration read before `Server` starts** no longer hides
  `Rullst.toml`: `Server` replaces the defaults that an early
  `RullstConfig::global()` read installed and logs a warning when what was
  handed out differs ([#858](https://github.com/Rullst/Rullst/issues/858)).
- **The build-time checks of the local Studio and a loopback Nexus** resolve
  the environment as `Server` does (the process, then `.env`, then
  `[app] env`), through the new `rullst::config::project_environment()`
  ([#860](https://github.com/Rullst/Rullst/issues/860)). Both are in
  [#874](https://github.com/Rullst/Rullst/pull/874). The maintainer chose an
  rc.2 with this fix on 27 November 2026, knowing that it adds
  `project_environment()` and `PartialEq` for the configuration structs to
  the public API listing of `rullst-core`.
- Also merged: the Nexus AI setup text
  ([#871](https://github.com/Rullst/Rullst/pull/871)), the wording fixes
  reported by the applications upgraded to rc.1
  ([#882](https://github.com/Rullst/Rullst/pull/882)), tests for the mutants
  the rc.1 campaigns left
  ([#872](https://github.com/Rullst/Rullst/pull/872),
  [#873](https://github.com/Rullst/Rullst/pull/873)), the
  [How Rullst is verified](docs/src/how-rullst-is-verified.md) page
  ([#881](https://github.com/Rullst/Rullst/pull/881)) and website updates.

## Next: 13.1

In this order (decided 21 November 2026), with no new crate:

1. **Performance measured by Benchmarks v3** (Phase 2 merged in
   [#883](https://github.com/Rullst/Rullst/pull/883),
   [#884](https://github.com/Rullst/Rullst/pull/884),
   [#887](https://github.com/Rullst/Rullst/pull/887),
   [#888](https://github.com/Rullst/Rullst/pull/888) and
   [#889](https://github.com/Rullst/Rullst/pull/889)), with before-and-after
   numbers and no public API change: `save()` without a transaction per row,
   the cost of the generated middleware stack, `html!` loops and the pools built
   outside `Orm`. Deep tests find the causes first (decided 19 November 2026;
   they start after 13.0.0-rc.1 is published, and their fixes ship in 13.1):
   - **Rullst only:** CPU flame graphs and allocation profiles of the
     benchmark endpoints; the database statements each request sends (ORM
     against plain SQLx); the generated middleware stack measured one layer
     at a time; Server-Sent Events and WebSocket load; and a workload recorded
     from a real application (Academy, capoeira or vene.win).
   - **Across frameworks,** from the Benchmarks data: database statements per
     request for each endpoint, build time and image size.
   - The results are published in the documentation with the before-and-after
     numbers, with no change made only for a benchmark and no security layer
     weakened.
2. **Fail closed where settings are read in `rullst-orm` and `rullst-media`**
   (merged in [#921](https://github.com/Rullst/Rullst/pull/921)):
   an API that takes the environment, so that `TursoOrm::init_from_env`,
   `TursoStore::connect` and `S3Credentials::from_env` refuse an empty value
   in staging and production as the other providers do since 13.0.0-rc.1
   (today the documentation asks the application to check).
3. **A design study, before any code, of Axum and SQLx at the public
   boundary** (completed in [#922](https://github.com/Rullst/Rullst/pull/922):
   [design study](docs/src/axum-sqlx-boundary-study.md)). Their types appear in
   Rullst's public API listings (172 Axum and 104 SQLx mentions), and both are
   before 1.0. Handlers and extractors are Axum by design, so the goal is not to
   hide Axum: applications should name `rullst::` paths, and a `cargo rullst upgrade`
   rule should carry an Axum or SQLx move, so that it can stay inside 13.x.
4. **A behavior version** (`[app] behavior = "13.1"`, in
   [#924](https://github.com/Rullst/Rullst/pull/924)): new
   projects get the newest safer defaults, existing projects keep theirs
   until they opt in, and `cargo rullst upgrade` shows what changes. A first
   use: refusing to start in a release build without `RULLST_ENV`.
5. **Full `13.1` feature, security, and tooling scope** (no new crate):
   - **Distributed `RedisLoginGuard`** (merged in
     [#923](https://github.com/Rullst/Rullst/pull/923)): atomic Redis failure
     window and login jail behind `redis-rate-limit` (`rullst/security-redis`),
     sharing `SharedConnection` with `RedisRateLimiter`.
   - **`qrcode 0.15.0`** update in `rullst-security` ([#865](https://github.com/Rullst/Rullst/pull/865)
     replacement, merged in [#951](https://github.com/Rullst/Rullst/pull/951)).
   - **Internal dependency hygiene** (merged in [#952](https://github.com/Rullst/Rullst/pull/952)):
     `jsonschema 0.65.0`, `printpdf 0.13.1`, `windows-sys 0.101.0`, CI action pins.
   - **`cargo rullst bug-report`** (merged in [#953](https://github.com/Rullst/Rullst/pull/953)):
     collects the Rullst version, enabled features and platform, and opens a
     prefilled issue without sending code.
   - **Axum & SQLx boundary Phase 1** (merged in [#954](https://github.com/Rullst/Rullst/pull/954),
     from [the design study](docs/src/axum-sqlx-boundary-study.md)): additive
     `rullst::` re-exports (`rullst::extract`, `rullst::middleware`, and ORM
     `Row`/`SqlxError`/`Transaction` aliases) without deprecating or breaking
     existing `13.0` paths.
   - **Automatic SQLite backup (M38, reframed)** (merged in [#955](https://github.com/Rullst/Rullst/pull/955)):
     scheduled online backup to S3, R2 or Bunny Storage, and a restore command,
     instead of read replicas; complements the manual `sqlite3 ".backup"` in the
     [VM guide](docs/src/vm-deployment.md#8-back-up-the-database-volume).
   - **ORM temporal comparison rationale** (merged in [#956](https://github.com/Rullst/Rullst/pull/956),
     closing [#839](https://github.com/Rullst/Rullst/issues/839)): documents why
     cross-type `PartialEq`/`PartialOrd` with `jiff` stays explicit in `13.x`.
   - **`html!` unsafe raw-context guards** (merged in [#957](https://github.com/Rullst/Rullst/pull/957),
     closing [#836](https://github.com/Rullst/Rullst/issues/836)): guards
     dynamic `hx-vals`/`hx-headers`/`data-hx-*` JSON attributes and emits
     deprecation probes on dynamic `srcdoc`, `<script>`, and `<style>` bodies.
   - **Shared `Arc<SecurityConfig>` under `behavior = "13.1"` & CSRF/nonce allocation cuts**
     (merged in [#958](https://github.com/Rullst/Rullst/pull/958), part of
     [#832](https://github.com/Rullst/Rullst/issues/832)): reduces per-request
     middleware heap allocations by 23–25 allocs/req (53.3% to 54.5% of the
     allocations the stack added over a router without layers, in
     `alloc_profile`: in process, without `Server`, the access log or a
     socket; figures from the pull request, not from a recorded
     `perf-profile.yml` run) while preserving `13.0` `Extension<SecurityConfig>`
     compatibility. Request throughput under `behavior = "13.1"` is not
     measured yet ([#966](https://github.com/Rullst/Rullst/issues/966)).
   - **Core WAF hardening & security-oracle fuzzing** (merged in [#960](https://github.com/Rullst/Rullst/pull/960);
     fuzzing oracles in [#968](https://github.com/Rullst/Rullst/pull/968), closing
     [#964](https://github.com/Rullst/Rullst/issues/964)):
     unwraps MySQL executable comments (`/*!50000 … */`), matches inline event
     handlers (`onload`/`onerror`/`onfocus`/`onmouseover`) with optional
     whitespace before `=`, detects `<svg` tags and ASCII numeric HTML entities
     when `&#` appears, runs a bounded second percent-decoding pass, and
     upgrades the `security_waf`, `fuzz_rasp`, `html_escape`, and
     `fuzz_sanitizer` libFuzzer targets from panic-only checks to bypass and
     escaping/idempotence oracles while keeping CSP + `html!` escaping as the
     primary XSS defense.
   - **Outgoing webhooks in Nexus** ([#959](https://github.com/Rullst/Rullst/pull/959)):
     live metadata-only delivery status of `rullst-messaging` `webhooks` at
     `/nexus/webhooks` and CSRF-protected one-click dead-letter retry behind
     `nexus-webhooks` (`rullst-nexus/webhooks`).
   - **Read-only natural-language-to-SQL in Studio (M36)** ([#961](https://github.com/Rullst/Rullst/pull/961)):
     `/studio/sql` with optional `studio-ai` (`rullst-studio/ai`) and
     `Studio::with_ai_client`, a single-statement read-only word scan, a
     10-minute process-bound HMAC approval token before execution, and
     read-only execution enforced by the database (at most 200 rows shown,
     5-second wait).
   - **`make:chat`** ([#962](https://github.com/Rullst/Rullst/pull/962)):
     person-to-person realtime chat generator on Core `TenantRealtime`,
     `TenantPresence`, and `RealtimeSse::subscribe_revalidated` plus ORM models,
     per-member `RateLimiter`, reporting, and moderation controls (distinct from
     `make:chat-session` AI conversation memory).

### Planned: 13.2+ (security ops, verification, DX, external hardware, or user demand)

Tracked in GitHub milestone `13.2` (strictly additive on `13.x`, no breaking changes):

- **Runtime security operations & incident reports** ([#963](https://github.com/Rullst/Rullst/issues/963)):
  opt-in durable `SecurityStore` sink (SQLite/PostgreSQL with row cap and
  retention), configurable WAF/RASP/honeypot strike-counter auto-ban with TTL
  and trusted-proxy/CIDR allowlist, rate-limited incident alerts via
  `rullst-messaging`/`rullst-mail`, and exportable JSON/CSV/HTML incident
  reports in `/nexus/security`.
- **Macro & CLI DX diagnostics audit** ([#965](https://github.com/Rullst/Rullst/issues/965)):
  tighten `trybuild` span/suggestion clarity across `html!`, `routes!`, and
  ORM derives, plus actionable `cargo rullst doctor` / `upgrade` guidance.
- **Benchmarks v3 full comparison under `behavior = "13.1"`** ([#966](https://github.com/Rullst/Rullst/issues/966),
  closing [#832](https://github.com/Rullst/Rullst/issues/832)): measure all
  `13.1` throughput and allocation gains together with full security enabled
  and publish updated numbers on `rullst.win/compare/`.
- **Nightly provider sandbox tests** against Stripe test mode and a Bunny
  Stream test library, with maintainer-owned GitHub secrets: they cover the 29
  Capital [mutants](docs/src/mutation-testing.md#campaign-status) that only a
  live Stripe response reaches, and Media, which has no live test today.
- **Async embedded IoT with Embassy (M25):** validated on physical ESP32-C3
  hardware ([#637](https://github.com/Rullst/Rullst/issues/637)).
- **Axum & SQLx boundary Phase 2** (from
  [the design study](docs/src/axum-sqlx-boundary-study.md)): automated
  `cargo rullst upgrade` rewrite rules off direct `axum::`/`sqlx::` imports
  plus additive Tier C crate-owned wrappers.
- **Lenient date text forms,** if users ask: a space before the offset and a
  `UTC` suffix, which no longer decode since the ORM
  [moved off `chrono`](docs/src/migration-v13.md#moving-off-chrono).

### 13.x minor candidates and decided non-goals

Recorded on 30 October 2026, unscheduled and ordered by user demand: **htmx 4
as an opt-in for new applications** once npm's `latest` is 4.x and its SSE
extension is stable; **`cargo rullst footprint` on FreeBSD**
([#640](https://github.com/Rullst/Rullst/issues/640)), which needs a FreeBSD
machine; **Turso/libSQL beyond the Blank and API starters**, on demand and at
low cost (`Schema` emitting Turso migrations, `#[derive(Orm)]` generating the
Turso model).

Decided non-goals: **full ORM parity for Turso/libSQL**, since a second client
path beside SQLx for every ORM feature would double the maintenance and test
matrix; **reading the CSRF `_token` from any multipart position**, which would
buffer uploads before the check (forms send `_token` first, and clients can
send `X-CSRF-Token`).

## Later (13.x, no date)

Compatible ideas; none is scheduled, and each needs a maintainer, focused
tests and an acceptance environment first.

- **AI-assisted maintenance:** blueprint-specific `AGENTS.md` and a versioned
  discovery schema ([AI maintainability](docs/src/ai-maintainability-roadmap.md)).
- **Security and identity:** WebAuthn/FIDO2 conformance before a stable
  passkey claim; key rotation and Cloud KMS; distributed rate limits, durable
  audit sinks and SIEM connectors; counsel-reviewed compliance building
  blocks ([legal compliance](docs/src/legal-compliance-roadmap.md)).
- **Data and integrations:** remote brokers (RabbitMQ, Kafka, NATS, SQS/SNS,
  GCP Pub/Sub, Pulsar) after provider fault evidence; presigned uploads and
  image resizing; explain-and-approve index advice (M8).
- **IoT and edge:** MQTT, CoAP and LoRaWAN transports; firmware download,
  flashing and rollback; hardware-in-the-loop CI; audited HSM adapters.
- **Safe updates:** compatible updates work today; cold and warm timings and
  power-loss and disk-full evidence remain open
  ([assisted upgrades](docs/src/tutorials/36-assisted-framework-upgrades.md)).
- **API documentation:** per-interface reference pages and one REST learning
  path ([API navigation index](docs/src/api-reference.md)); also the
  [resource efficiency](docs/src/resource-efficiency-roadmap.md) programme.
- **Compatible paths instead of a v14:**
  - the legacy cron syntax of messaging schedules stays deprecated but working
    ([migration guide](docs/src/migration-v13.md#messaging-schedules-and-posix-cron));
  - Rullst-owned types are added beside third-party public types, which are
    then deprecated, to shrink the 25 public dependencies over time;
  - the security stack is consolidated inside `rullst-security`, keeping
    every public path.

### Ideas recorded for after 13.0

Ideas, not commitments (8 October 2026; robotics on 19 November 2026):

- **Offline IoT/health example:** sensor readings in SQLite on a dashboard
  without internet; the health variant treats readings as sensitive data and
  is not a medical device.
- **Multiplayer quiz:** Core realtime and presence with `rullst-labs` grading
  for server-authoritative scoring.
- **Reverse proxy instead of a gateway:** extend the generated Caddy output
  and add nginx, on Core's readiness/drain and trusted-proxy contracts.
- **Robotics education** from the
  [classroom guide](docs/src/iot-classroom.md)
  ([#776](https://github.com/Rullst/Rullst/pull/776)): a classroom weather
  station, a robot web control panel, a competition scoreboard and signed
  firmware updates.

## If a major version is ever needed

None is scheduled, and the maintainer prefers a long 13.x. The rule is no
14.0 by choice, not never a 14.0: when one is needed, a planned major release
is better than bending 13.x to avoid it.

**When (decided 21 November 2026):** only for a reason that 13.x cannot
absorb compatibly, for example:

- an important security fix that exists only in a new major of a public
  dependency, such as Axum or SQLx;
- the ecosystem moving to such a major, so that the crates Rullst users need
  no longer support the one 13.x exposes;
- a design defect that cannot be fixed without breaking the public API.

**How:**

- **One batch.** Breaking changes needed meanwhile are recorded in this
  section and ship together, so that a major release stays rare.
- **Announced in 13.x first.** What 14.0 removes is deprecated in a 13.x
  minor, with its replacement available there.
- **Automatic upgrade.** Every change has a `cargo rullst upgrade` rule and a
  migration-guide entry, as for 13.0.
- **The same path as 13.0:** prereleases, the maintainer's applications
  upgraded to them, release candidates and full release admission.
- **13.x keeps security fixes** for the period in the
  [supported release window](docs/src/compatibility-policy.md#supported-release-window).

A 14.0 would also remove what 13.x deprecated:

- the legacy cron syntax of messaging schedules;
- the third-party public types that Rullst-owned types replaced.

It would also make the 13.x opt-ins the default (decided 16 December 2026):

- the defaults selected by `[app] behavior = "13.1"` (and by any later
  behavior version) apply without the setting, and its older values are
  removed;
- the opt-in APIs that 13.1 adds where a new default would break 13.0 code
  become the default behaviour; the 13.1 migration guide lists each one when
  it ships.

## Long-term vision (no date)

Kept as future planning, outside the 13.x promise:

- **Aerospace, autonomous vehicles, robotics and defence (M31):** separate
  programmes outside the web framework; flight and defence software needs
  certification (such as DO-178C), hard real time and export control.
- **Post-quantum (M13):** rustls 0.23.46 with the aws-lc-rs provider, used for
  every Rullst TLS connection, already supports the hybrid `X25519MLKEM768`
  key exchange. Post-quantum signatures, such as for OTA manifests (Ed25519
  today), wait for mature standards and audited crates. The `rullst-iot`
  post-quantum placeholder (SHA-256 test fixtures with no ML-KEM, key exchange
  or quantum safety) was removed for 13.0.0-rc.1
  ([#778](https://github.com/Rullst/Rullst/pull/778)).
- **Homologated NFS-e issuance:** a separate product outside the framework.

## Not planned, and why

| Milestone | Why |
| :--- | :--- |
| M8, automatic production index changes | DDL without review is not worth the risk; explain-and-approve advice stays ([Later](#later-13x-no-date)). |
| M20, an event-streaming and ledger engine | It overlaps `rullst-messaging` (durable delivery, consumer groups, dead letters) and the HMAC audit chain. |
| M16, Wasm islands (removed in 13.0.0-alpha.5) | The default CSP has no `'wasm-unsafe-eval'`, so browsers could not run them under the default headers. |
| M18, LiveView-style components (removed in 13.0.0-alpha.5) | htmx with `RealtimeSse` or WebSockets covers server push ([migration](docs/src/migration-v13.md#upgrading-an-alpha4-application-to-alpha5)). |
| M30, gRPC scaffolding (`make:grpc` removed in 13.0.0-alpha.4) | Use `tonic` through the Axum escape hatch (`rullst::web::axum`). |
| M39, a Rullst gateway (abandoned 8 October 2026, never built) | Established reverse proxies cover it; `cargo rullst deploy` writes a Caddyfile. |

## Milestone index

**Delivered (with scope)** means it works, is tested and its limits are
documented; **In progress** means part of it ships and is tested, and its link
says what is still open. A status moves up only on a commit that passes every
gate, with a benchmark for performance and a threat model for security claims.

| Area | Delivered (with scope) | In progress | Next (13.1) | Long-term, not planned or removed |
| :--- | :--- | :--- | :--- | :--- |
| Developer experience | [M4](docs/src/cli_reference.md) `make:resource` and error console; [M28](docs/src/tutorials/27-zero-cost-di.md) compile-time DI; [M32](docs/src/capability-ledger.md#architecture-and-framework-contract) Axum/Tower escape hatches | [M1](docs/src/capability-ledger.md#cli-generated-applications-and-release-engineering) `make:*` generators; [M2](docs/src/build-times.md) build tuning and hot reload; [M3](docs/src/capability-ledger.md#architecture-and-framework-contract) granular features and ejection; [M5](docs/src/capability-ledger.md#cli-generated-applications-and-release-engineering) OpenAPI and TypeScript generation; [M29](docs/src/api-reference.md) Scalar `/docs`; [M34](docs/src/capability-ledger.md#cli-generated-applications-and-release-engineering) SDK generator | | |
| ORM and data | | [M6](rullst-orm/ROADMAP.md) ORM and Turso/libSQL | [M38](#next-131) SQLite backup (reframed) | [M8](#not-planned-and-why) automatic index changes: not planned; [M20](#not-planned-and-why) ledger engine: not planned |
| Auth and security | | [M9](docs/src/capability-ledger.md#security-authentication-studio-and-nexus) auth, OAuth/OIDC and passkeys; [M10](docs/src/capability-ledger.md#security-authentication-studio-and-nexus) validation and rate limiting; [M12](rullst-security/ROADMAP.md) defence in depth (continuous) | | [M13](#long-term-vision-no-date) post-quantum: long-term vision |
| SaaS and admin | | [M11](docs/src/capability-ledger.md#capital-and-billing-vision) Nexus and billing; [M33](docs/src/capability-ledger.md#capital-and-billing-vision) declarative entitlements | | |
| Runtime and realtime | | [M7](docs/src/capability-ledger.md#connect-real-time-queues-storage-and-data) edge runtime and distributed data; [M15](docs/src/capability-ledger.md#connect-real-time-queues-storage-and-data) queues and messaging; [M17](docs/src/capability-ledger.md#connect-real-time-queues-storage-and-data) realtime, storage and media | | [M30](#not-planned-and-why) gRPC scaffolding: removed |
| Frontend | | [M14](docs/src/scope-and-limits.md) HTMX-first SSR; [M21](docs/src/capability-ledger.md#cli-generated-applications-and-release-engineering) PWAs and mobile bridge | | [M16](#not-planned-and-why) Wasm islands: removed; [M18](#not-planned-and-why) LiveView: removed |
| IoT and robotics | | [M24](rullst-iot/ROADMAP.md) `no_std` frames and signed OTA | [M25](#next-131) Embassy | [M31](#long-term-vision-no-date) aerospace, vehicles, robotics and defence: long-term vision |
| AI and observability | [M19](docs/src/capability-ledger.md#security-authentication-studio-and-nexus) Radar, spans and `/metrics` | [M22](docs/src/capability-ledger.md#ai-and-mail) agentic DevOps advice; [M23](docs/src/capability-ledger.md#ai-and-mail) auto-healing diagnostics; [M35](docs/src/distributed-tracing.md) trace waterfall; [M37](docs/src/capability-ledger.md#ai-and-mail) error-console fix | [M36](#next-131) natural-language SQL | |
| Operations and deploy | [M27](docs/src/tutorials/25-kubernetes-deployment.md) Kubernetes manifests and probes | [M26](docs/src/vm-deployment.md) guided VM deploy | | [M39](#not-planned-and-why) Rullst gateway: not planned |
| Learning (Labs, Supervision, Privacy) | | [M40](docs/src/labs-runner-contract.md) Labs contracts; [M41](docs/src/privacy-age-assurance-roadmap.md) privacy and age assurance | | |

`rullst-supervision` has no milestone; see its [README](rullst-supervision/README.md).

### Audit of the detailed crate roadmaps

The `rullst-*/ROADMAP.md` design backlogs are interpreted in the
[detailed crate roadmaps table](docs/src/capability-ledger.md#detailed-crate-roadmaps);
see also [capability status](docs/src/capability-status.md) and the
[investment proposal](docs/src/v13-priorities.md).

## Verification roadmap

Assurance experiments, not current guarantees; [WORKFLOWS.md](WORKFLOWS.md)
describes what runs today, and TLS on aws-lc-rs is a decided policy. Keep the
OpenSSF Silver badge current, extend mutation testing
([campaign status](docs/src/mutation-testing.md#campaign-status)) and prepare
an independent review ([audit kit](docs/src/external-audit-kit.md)).

| Experiment | Status and plan |
| :--- | :--- |
| Differential databases, browsers and accessibility, `cargo-careful` | **In CI since 13.0.0-alpha.5** ([WORKFLOWS.md](WORKFLOWS.md#required-local-and-release-baseline)); the browser job is a required release job since alpha.6, not a pull-request check or WCAG certification. |
| Live provider sandbox conformance | **Next (13.1):** Stripe and Bunny Stream nightly; Resend and OAuth providers later. |
| Verus proofs | **13.x: hosted acceptance** of the manual-only `AgePolicy::permits` pilot, outside release admission ([scope](docs/src/verus-roadmap.md)). |
| Shuttle (in place of Loom) | **Optional, no date** (31 October 2026): only the in-memory broker and the rate limiter; Loom does not model Tokio. |
| Chaos testing with `fail-rs` | **Not planned** (31 October 2026): global failpoints are implicit runtime behavior; injectable `Clock` traits and failing doubles instead. |
| `cargo-vet` | **Not planned with a sole maintainer** (31 October 2026): exemptions become a rubber stamp; `cargo-deny`, `cargo audit`, SBOMs and attested releases cover the supply chain. |
| Zero-allocation assertions, PGO/BOLT, AFL.rs, Cosign | **Deferred** until benchmarks, production profiles, healthy corpora for the 42 fuzz targets or separately distributed binaries exist. |
| Cross-platform CI acceleration | **Deferred.** Acceptable only with (1) distinct target roots for repository and generated-project builds; (2) cold and warm times, cache hits, test and doctest counts recorded on all three systems; (3) the all-feature, outbox and live-provider matrices preserved; (4) caches keyed by OS, compiler, lockfile and profile, bounded, never evidence, not writable by untrusted pull requests; (5) nextest only with equivalent semantics, separate doctests and `cargo test` as recovery; (6) repeated green cold and warm runs on every OS, a material gain, no new flakes or lost tests, and a rollback path. |
| Upstream OSS-Fuzz, independent security review | **Needs the maintainer:** `helper.py build_fuzzers` and `check_build` for every target before submission; repository automation cannot award review evidence to itself. |

## Published and planned release lines

The release process maintains this table and records each publication
after its tag.

| Version | Status | Honest scope |
| :--- | :---: | :--- |
| **v12.0.0** | `[x] Published stable` | Tag `v12.0.0` at `eb11f892` completed the protected release workflow and published all sixteen packages on September 15, 2026. |
| **v12.x** | `[x] End of life` | Ended on 16 October 2026 with 12.3.0 as the last release; the `v12` branch is frozen. New 12.x projects no longer resolve dependencies after crates.io yanked the `zip` releases its Studio needs; use v13. |
| **v12.1.0** | `[x] Published compatible minor` | All sixteen packages were published from `b62390b4` on 20 September 2026 UTC. Guided CLI/project updates, SaaS/Nexus fixes, account mail and the other bounded contracts are recorded with immutable source and registry evidence in the [publication record](docs/src/v12.md#1210-published-maintenance-release). |
| **v12.1.1** | `[x] Published patch` | All sixteen packages were published from `d27db26c` on 24 September 2026 UTC; see the [publication record](docs/src/v12.md#1211-published-maintenance-release). |
| **v12.1.2** | `[x] Published patch` | Tagged `v12.1.2` on 28 September 2026 UTC from the `v12` maintenance line; its publication evidence is kept in the [frozen v12 release record](https://github.com/Rullst/Rullst/blob/v12/docs/src/v12.md). |
| **v12.2.0** | `[x] Published compatible minor` | Tagged `v12.2.0` at `565e222a` on 3 October 2026 from the `v12` maintenance line; see the [frozen v12 release record](https://github.com/Rullst/Rullst/blob/v12/docs/src/v12.md). |
| **v12.3.0** | `[x] End of life` | Tagged `v12.3.0` at `67b2d0e5` and published on 9 October 2026: hickory 0.26.3, fewer WAF/RASP false positives and deprecations of the Capital and Mail APIs that 13.0 removes. It is the last 12.x release: the `v12` line reached end of life on 16 October 2026 and no further patch will be published. |
| **v13.0.0-alpha.1** | `[x] Published prerelease` | Tag `v13.0.0-alpha.1` at `fc44bf76`; all twenty packages were published on 11 October 2026 for evaluation. See the [delivery plan](docs/src/v13-delivery-plan.md). |
| **v13.0.0-alpha.2** | `[x] Published prerelease` | All twenty packages were published on 17 October 2026 from tag `v13.0.0-alpha.2` at `0daf4941` ([release run 39041726912](https://github.com/Rullst/Rullst/actions/runs/39041726912)): the fixes from the alpha.1 dogfooding report and the breaking `html!` → `Markup`, `Schema` date/time and Nexus changes. A first tag at `669befe6` failed release verification before publishing anything and was replaced. |
| **v13.0.0-alpha.3** | `[x] Published prerelease` | All twenty packages were published on 24 October 2026 from tag `v13.0.0-alpha.3` at `be336833` ([release run 40129821475](https://github.com/Rullst/Rullst/actions/runs/40129821475)) after all 25 required workflows passed on that commit. See the [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1300-alpha3---2026-10-23). |
| **v13.0.0-alpha.4** | `[x] Published prerelease` | All twenty packages were published on 31 October 2026 from tag `v13.0.0-alpha.4` at `2bd3c2ad` ([release run 41233925160](https://github.com/Rullst/Rullst/actions/runs/41233925160)). See the [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1300-alpha4---2026-10-31). |
| **v13.0.0-alpha.5** | `[x] Published prerelease` | All twenty packages were published on 14 November 2026 from tag `v13.0.0-alpha.5` at `5feda4ac` ([release run 43631881119](https://github.com/Rullst/Rullst/actions/runs/43631881119)) after all 23 required workflows passed on that commit. A first tag at `034df65e` stopped in release verification before publishing anything (`cargo rullst audit` lacked the governed advisory exceptions, #690) and was replaced with the maintainer's approval. The fixes and additions from the applications upgraded to alpha.4; planned as the 13.0 feature and public API freeze, which moved to alpha.6 the same day. See [Delivered in 13.0.0-alpha.5](#delivered-in-1300-alpha5) and the [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1300-alpha5---2026-11-14). |
| **v13.0.0-alpha.6** | `[x] Published prerelease` | All twenty packages were published on 20 November 2026 from tag `v13.0.0-alpha.6` at `58438b64` ([release run 44753380780](https://github.com/Rullst/Rullst/actions/runs/44753380780)) after all 23 required workflows passed on that commit. Admission of the first candidate, `ef28c0e0`, found two Miri scopes and the packaged distribution's email-login consumer failing; [#773](https://github.com/Rullst/Rullst/pull/773) fixed them before the tag. The 13.0 feature and public API freeze: every pending fix and improvement, the Rust 1.100 toolchain and current dependency majors, the removal of every API still deprecated (in 12.x or during the 13.0 prereleases), smaller dependency graphs and the `#[non_exhaustive]` public API audit. See [Delivered in 13.0.0-alpha.6](#delivered-in-1300-alpha6) and the [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1300-alpha6---2026-11-20). |
| **v13.0.0-rc.1** | `[x] Published release candidate` | All twenty packages were published on 26 November 2026 from tag `v13.0.0-rc.1` at `9ea50d98` ([release run 45837583222](https://github.com/Rullst/Rullst/actions/runs/45837583222)) after all 23 required workflows passed on that commit; its changelog section keeps the date it was prepared for, 24 November. Admission of the first candidate, `1be0033f`, found a stale threat-model source path and `RUSTSEC-2026-0592` (`url`), fixed by [#862](https://github.com/Rullst/Rullst/pull/862); the fuzzing run of the second, `7ecad3bc`, was cancelled on GitHub's side, and `RUSTSEC-2026-0594` (`cookie`) appeared meanwhile, fixed by [#867](https://github.com/Rullst/Rullst/pull/867). The first release candidate for 13.0.0: fixes, documentation and the changes the maintainer approved after the alpha.6 feature and API freeze. See [Planned after 13.0.0-alpha.6](#planned-after-1300-alpha6) and the [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1300-rc1---2026-11-24). |
| **v13.0.0-rc.2** | `[x] Published release candidate` | All twenty packages were published on 1 December 2026 from tag `v13.0.0-rc.2` at `77277a5a` ([release run 46725503968](https://github.com/Rullst/Rullst/actions/runs/46725503968)) after all 23 required workflows passed on that commit; its changelog section keeps the date it was prepared for, 29 November. It fixes [#858](https://github.com/Rullst/Rullst/issues/858) and [#860](https://github.com/Rullst/Rullst/issues/860), found in rc.1, three upgrade-tooling issues ([#894](https://github.com/Rullst/Rullst/issues/894)–[#896](https://github.com/Rullst/Rullst/issues/896)) and `RUSTSEC-2026-0620` (`curve25519-dalek` 5.1.0). See [Merged into `main` for rc.2](#merged-into-main-for-rc2) and the [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1300-rc2---2026-11-29). |
| **v13.0.0** | `[x] Published stable, replaced by 13.1.0` | All twenty packages were published on 4 December 2026 from tag `v13.0.0` at `e83c54f7` ([release run 47252913047](https://github.com/Rullst/Rullst/actions/runs/47252913047)) after all 23 required workflows passed on that commit; twenty packages, Rust code identical to `13.0.0-rc.2`. Admission of the first candidate, `47915058` ([#912](https://github.com/Rullst/Rullst/pull/912)), hit upstream yank of `pin-project-lite 0.2.17` in packaged offline resolution; [#913](https://github.com/Rullst/Rullst/pull/913) updated root `Cargo.lock` to `0.2.19` and reused the completed `fuzzing.yml` campaign. The [maturity tiers](docs/src/maturity.md) and 13.x support window apply from publication. See [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1300---2026-12-04). |
| **v13.1.0-rc.1** | `[x] Published release candidate` | All twenty packages were published on 17 December 2026 from tag `v13.1.0-rc.1` at `7d2e0d8f` ([release run 50124145633](https://github.com/Rullst/Rullst/actions/runs/50124145633)) after all 23 required workflows passed on that commit. Admission of the first candidate, `aa1f9c2f`, found a stale threat-model source path, a test that raced on a shared `Rullst.toml` and a `fuzz_sanitizer` oracle that compared line breaks the HTML parser moves; [#988](https://github.com/Rullst/Rullst/pull/988) fixed them. Ten security advisories for 13.0.0 and earlier, fixed in this release, were published the same day. The first release candidate for 13.1.0, a compatible minor: `[app] behavior = "13.1"`, the 13.1 features under [Next: 13.1](#next-131) and the fixes of the 13.1 audit ([#969](https://github.com/Rullst/Rullst/issues/969)). See the [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1310-rc1---2026-12-17). |
| **v13.1.0-rc.2** | `[x] Published release candidate` | All twenty packages were published on 25 December 2026 from tag `v13.1.0-rc.2` at `ac882187` ([release run 51707462967](https://github.com/Rullst/Rullst/actions/runs/51707462967)) after all 23 required workflows passed on that commit; its changelog section keeps the date it was prepared for, 26 December. Works on every known limitation of rc.1 (the plan is in [#934](https://github.com/Rullst/Rullst/issues/934#issuecomment-7770203047), tracked in [#990](https://github.com/Rullst/Rullst/issues/990)–[#999](https://github.com/Rullst/Rullst/issues/999) and [#966](https://github.com/Rullst/Rullst/issues/966)), ran audit passes C and E, and adds the two compatibility groups behind `[app] behavior = "13.1"` and opt-in APIs, which become the default in a future 14.0 ([If a major version is ever needed](#if-a-major-version-is-ever-needed)). |
| **v13.1.0** | `[x] Latest published stable` | All twenty packages were published on 26 December 2026 from tag `v13.1.0` at `080a5693` ([release run 51931805533](https://github.com/Rullst/Rullst/actions/runs/51931805533)) after all 23 required workflows passed on that commit; the `fuzz_message_serde` job, whose hosted runner lost contact, was run again in full. `13.1.0-rc.2` with the fixes listed in [#1155](https://github.com/Rullst/Rullst/issues/1155), most of them found by applications that run rc.2. See the [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1310---2026-12-26). |
| **v13.1.1** | `[ ] Release candidate` | Prepared on 3 January 2027 and not yet published; the tag, release run and publication are recorded here. Twenty packages; `13.1.0` with the fixes and tool updates of [#1184](https://github.com/Rullst/Rullst/issues/1184). See the [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1311---2027-01-03). |
| **v13.x** | `[ ] After 13.1.1` | Compatible minors after 13.0.0: the scope of 13.1 is under [Next: 13.1](#next-131) and later ideas under [Later](#later-13x-no-date); breaking changes are avoided ([release rule](#release-rule)). |

## History

Each release's changes are in [`CHANGELOG.md`](CHANGELOG.md), its evidence in
the [delivery plan](docs/src/v13-delivery-plan.md) and v12 in the
[v12 record](docs/src/v12.md).

### Delivered in 13.0.0-alpha.6

The 13.0 freeze: Rust 1.100, current dependency majors, no deprecated API,
smaller dependency graphs and the `#[non_exhaustive]` audit
([changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1300-alpha6---2026-11-20)).

### Delivered in 13.0.0-alpha.5

What the applications on alpha.4 asked for, and the removal of islands, Live
components and three ORM adapters
([changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md#1300-alpha5---2026-11-14)).

---

<div align="center">
  <p><i>"All glory and honor to God יהוה in the name of Yeshua the Messiah (Jesus Christ)."</i></p>
</div>
