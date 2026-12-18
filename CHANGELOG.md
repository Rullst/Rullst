# Changelog 📝

All notable changes to the **Rullst Framework** will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

Publication status is recorded in [the v12 release record](docs/src/v12.md).
A prepared version section does not establish that its tag or crates exist.

## [13.1.0-rc.1] - 2026-12-17

First release candidate for 13.1.0, for evaluation. 13.1 is a compatible
minor release of the v13 line: a 13.0 application keeps the 13.0 defaults
unless it opts in with `[app] behavior = "13.1"`, apart from the security
fixes that apply to every application; the
[upgrading a 13.0 application to 13.1](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-a-130-application-to-131)
section lists everything a 13.0 application can notice. Change the `rullst`
requirement to `=13.1.0-rc.1` before running the 13.1 CLI's generators. It
carries:

- **`[app] behavior = "13.1"`** (written by `cargo rullst new`): the Core WAF
  rules added in 13.1 and one shared `Arc<SecurityConfig>` per application
  instead of a copy per request.
- **New, opt-in features:** the read-only SQL assistant at `/studio/sql`, the
  Nexus outgoing-webhooks panel, `cargo rullst make:chat`, SQLite backups and
  restores (`db:backup`, `db:restore`), Bunny Storage, a Redis login guard,
  the release of a webhook's replay claim after a `5xx` answer, live-only AI
  provider constructors, `OpenAiCompatibleProvider::with_max_tokens`,
  `cargo rullst bug-report`, and `html!` guards for dynamic htmx JSON,
  `srcdoc`, `<script>` and `<style>` values.
- **The fixes of an audit of the 13.1 source**
  ([#969](https://github.com/Rullst/Rullst/issues/969)): machine endpoints,
  the Core WAF and the cost of its body screening, SQLite queue and challenge
  commits, Redis reconnection, rate limiters and the login guard, the prompt
  filters and the AI guardrail, AI streams, sessions and keys, mail, media,
  labs and supervision, the CLI's generators and upgrade rules, and the
  documentation.
- **Dependencies:** `lettre` 0.11.26 (RUSTSEC-2026-0665 to 0669), `notify` 9,
  `walkdir` 3, `jsonschema`, `printpdf` and `windows-sys`.

### Known limitations

What Rullst does not do by design, and what depends on external services,
hardware or upstream releases, is on the
[Scope and limits](https://github.com/Rullst/Rullst/blob/main/docs/src/scope-and-limits.md)
page; the limitations listed for 13.0.0 still apply. The items below are
specific to this release.

- The Core WAF runs before the rate limiter, so a request that the limiter
  would refuse still has its body inspected. A crafted 1 MiB body costs about
  30 ms of CPU under the 13.0 rules and about 95 ms under
  `behavior = "13.1"` (measured on a laptop CPU). Bodies over 64 KiB are
  screened at most one per CPU (at least two) at a time, and the others wait
  for a free slot with no deadline.
  Limit request rate and body size at the reverse proxy.
- `rullst_security::rate_limit_middleware`: every IPv6 client inside one /48
  shares 480 requests per minute, and the number is not configurable (a
  configurable ceiling is planned for rc.2). Core's
  `rullst::rate_limit_middleware` has no /48 ceiling.
- `OpenAiCompatibleProvider` and `AnthropicProvider`: a reply that reaches the
  output token limit fails with `AiError::ApiError` instead of returning the
  partial text. Without `OpenAiCompatibleProvider::with_max_tokens` the
  server's default limit applies; set it to a value that fits the expected
  reply.
- The AI guardrail fails closed: a remote Markdown image anywhere in the
  text, code included, is refused, and so is any image when the text holds a
  link reference definition with a remote destination (for example a
  citation list). Some legitimate text is still refused (ideographic
  variation selectors, and subdivision flags other than those of England,
  Scotland and Wales). Raw HTML `<img>` elements are not inspected: an
  application that renders model replies as HTML must sanitize them.
- `/studio/sql`: there is no server-side time limit on MySQL or MariaDB;
  functions called by a statement are not vetted; a column or function named
  like a refused keyword (`replace`, `release`, `set`) is refused unless
  quoted; an in-memory SQLite database answers `501`.
- SQLite backups: snapshots are limited to 256 MiB; a restore hashes and
  writes the file on a runtime thread; an idle connection in rollback-journal
  mode is not detected by the in-use check.
- The Nexus webhooks panel is not scoped to a tenant, and a dead letter past
  its delivery window still shows a Retry button.
- A 13.1 CLI generates code for 13.1 (for example `rullst::extract` and
  `rullst::middleware` paths that 13.0.0 does not have). Change the project's
  `rullst` requirement before running `make:*`; `cargo rullst doctor` warns
  while the requirement still admits 13.0.
- Media: Bunny Stream has no automated test against a live account, and the
  20-second bound on one operation can be shorter than one slow metadata
  update.
- The allocation figures for the shared security configuration (23 to 25
  fewer heap allocations per request) come from
  [#958](https://github.com/Rullst/Rullst/pull/958), measured in process
  without `Server`; no `perf-profile.yml` run has recorded them on this
  candidate, and request throughput under `behavior = "13.1"` is not measured
  ([#966](https://github.com/Rullst/Rullst/issues/966)).
- Two passes of the 13.1 audit have not run; they are planned for 13.1.0-rc.2,
  and the findings deferred to rc.2 are listed in
  [#969](https://github.com/Rullst/Rullst/issues/969).

### Added

- `WebhookMiddlewareState::with_retry_after_server_error()`: with it,
  `verify_webhook_with_state` and `verify_webhook_actix_with_state` remove a
  delivery's replay claim when the handler answers with a server error (5xx),
  so the provider's retry of the same payload reaches the handler again
  instead of getting `409 Conflict` for the replay TTL (24 hours by default)
  and the event being lost. It works with the in-memory and the SQL replay
  store; the SQL store removes the claim in a task of its own. It is off by
  default: while the handler keeps failing, anyone holding a captured signed
  body can deliver it again, and each delivery runs the handler, so enable it
  only when a 5xx answer means nothing was applied. The claim is still kept
  after a `2xx` or `4xx` answer, when its removal fails, and when the request
  is dropped before the handler answers; `verify_webhook`,
  `verify_webhook_mock_local` and their Actix equivalents never remove it
  ([#837](https://github.com/Rullst/Rullst/issues/837)).
- `rullst-ai` now exposes `is_mock_key` and live-only provider constructors
  (`OpenAiProvider::try_live`, `GeminiProvider::try_live`,
  `AnthropicProvider::try_live`, `OpenAiCompatibleProvider::deepseek_live`,
  `OpenAiCompatibleProvider::ollama_live`,
  `OpenAiCompatibleProvider::try_cloud_live`, and
  `OpenAiCompatibleProvider::try_local_with_bearer_live`) that return
  `AiError::ConfigError` on empty or `mock_*` values, allowing applications that
  accept end-user credentials to reject offline mock keys.
- `OpenAiCompatibleProvider::with_max_tokens` (also for the DeepSeek and Ollama
  presets) sets the most output tokens one reply may use: it is sent as
  `max_tokens` on every Chat Completions request, streaming or not, and as
  `max_output_tokens` on DeepSeek's JSON Schema request to `/responses`. Zero is
  raised to one. Without it no limit is sent, as in 13.0, so a reply that now
  fails at the server's default limit can be given more room.
- `with_stream_idle_timeout` and `with_stream_total_timeout` on
  `AnthropicProvider`, `GeminiProvider` and `OpenAiCompatibleProvider` set the
  stream idle timeout (how long one read of a streamed body may wait; the
  request timeout by default) and the stream total timeout (how long a whole
  streamed reply may take; 10 minutes by default, or the request timeout when
  that is longer).
- **core, cli**: Add `[app] behavior` (`config::BehaviorVersion::V13_0` / `V13_1`), defaulting to `"13.0"` when omitted so existing applications keep their defaults. New projects generated by `cargo rullst new` set `behavior = "13.1"`, under which release builds refuse to start unless `RULLST_ENV`, `APP_ENV`, or `[app].env` explicitly selects the environment, `deploy:doctor` accepts the new key, and `cargo rullst upgrade` reports available opt-in behavior defaults: the start-up refusal above, that a handler or middleware extracting `Extension<SecurityConfig>` must extract `Extension<Arc<SecurityConfig>>` (otherwise its route answers `500`), and the WAF rules the setting adds in staging and production, which also refuse ordinary content such as an inline SVG icon (run in development first and read the `rullst::security::waf` warnings).
- `rullst-auth`: `SessionRegistry::with_accounts_table(table, column)` (via `SessionRegistryBuilder::create_table` and `::open`) creates `rullst_auth_sessions.user_id` with `REFERENCES <table>(<column>) ON DELETE CASCADE` across SQLite, PostgreSQL, and MySQL/MariaDB after validating SQL identifiers (`#830`).
  An existing `rullst_auth_sessions` is kept, so the builder then reads the
  database's catalog and fails with the new
  `SessionRegistryError::MissingForeignKey` when the table has no such key
  (for example a table that `SessionRegistry::open` created), instead of
  returning a registry whose rows outlive a deleted account; add the key in
  a migration first; the table is then left as it was, indexes included.
  On SQLite, `REFERENCES <table>` without a column is accepted for the
  table's single-column primary key. The referenced column must be
  `INTEGER` (`INT` on MySQL/MariaDB).
- `rullst-auth`: `DeviceSummary::describe(&self, locale: &str)` localizes browser/platform summaries for `en`, `pt-BR`, and `es` tags with deterministic English fallback (`#831`).
- **core, orm**: Add canonical facade re-exports `rullst::extract` (`State`, `Path`, `Query`, `Json`, `Form`, `Extension`, `ConnectInfo`, `WebSocketUpgrade`, `Request`, `FromRequest`, `FromRequestParts`), `rullst::middleware` (`Next`, `from_fn`, `from_fn_with_state`), and root `rullst::orm` aliases (`Row`, `SqlxError`, `Transaction`) so application code can import HTTP and ORM primitives through `rullst::` paths while keeping all existing `13.0` paths intact.
- **cli**: Add `cargo rullst bug-report` (`--no-open`, `--json`) to collect installed Rullst versions from `Cargo.lock`, enabled Rullst crate features from `Cargo.toml`, and OS/Rust platform details into a prefilled GitHub bug-report URL without sending source code, secrets, or local paths. Only the packages Rullst publishes (the list of `.github/release-order.json`, carried in the CLI) are named; a package that merely starts with `rullst-`, such as an application called `rullst-<customer>`, is left out. Without `--no-open` or `--json` the command opens the browser on the URL at once; the command is described in the CLI reference.
- `cargo rullst doctor` warns (`project.rullst_version`) when the project's
  `rullst` requirement is on the CLI's major but admits an older minor
  (`13.0.0` or `13` with the 13.1 CLI): code that `make:*` generates uses items
  added in the CLI's minor, such as `rullst::extract` and `rullst::middleware`,
  so the fix asks to update the pins (`rullst = "13.1"`) first. Exit status is
  unchanged; a warning does not fail `doctor`.
- `cargo-rullst`: added `cargo rullst make:chat` to scaffold tenant-isolated person-to-person realtime chat rooms (`src/models/realtime_chat.rs`, `src/controllers/realtime_chat.rs`, and a reversible migration) on Core `TenantRealtime`, `TenantPresence`, and `RealtimeSse::subscribe_revalidated` with per-member `RateLimiter`, CSRF-protected forms, message reporting, and moderator controls (`hide_message`, `mute_member`, `ban_member`). It needs the SQLx database layer (SQLite, PostgreSQL, MySQL or MariaDB) and refuses a Turso-primary project before writing anything. The migration keys room slugs per tenant, memberships per member and room and reports per member and message, indexes the room history and the report queue, and deletes a room's members, messages and reports with it; a member holds at most four live streams at once (`429 Too Many Requests` beyond that), files at most 10 reports a minute, and a second report of the same message answers `409 Conflict`. Every member route checks the caller's own membership row with `RbacGuard::authorize_owner_or_role`, and moderation needs the room role `moderator` or the `admin` role (`RbacGuard::authorize`). `GET /chat/rooms/{id}` renders a page through `render_page_with_head` that loads htmx and `/static/htmx-ext-sse-2.2.4.js` with the CSP nonce; a hidden message is removed from open pages by an out-of-band delete sent on the stream; a user id that presence cannot hold (such as an e-mail address) streams without being counted online instead of getting `400`. `ChatHub::shutdown_signal()` (Ctrl+C or `SIGTERM`, then `RealtimeSse::shutdown`) and `ChatHub::end_streams_after(signal)` end the open streams when the server drains; serve with `Server::run_with_shutdown(port, hub.shutdown_signal())`, since with `Server::run` alone an open stream holds the drain up to its 30-minute `max_lifetime`. The command prints these steps; rooms and memberships are created by the application. A materialized contract builds the output in a generated SQLite project, applies and rolls back the migration and checks tenant isolation, membership, moderation, the out-of-band delete and the end of the streams at shutdown; the PostgreSQL, MySQL and MariaDB generated profiles compile it.
- `rullst-core`: add `rullst::security::apply_security_baseline_shared` and `BehaviorVersion::shares_security_config_extension()` so `[app] behavior = "13.1"` shares `Extension<Arc<SecurityConfig>>` across requests without cloning `SecurityConfig` on every request (23 to 25 fewer heap allocations per request to `/text`, `/json` and `/html` than the same stack before the change, 53.3 % to 54.5 % of the allocations it added over a router without layers; measured with `alloc_profile`, which drives the router in process with 2,000 requests per stack, without `Server`, the access log or a socket, as reported in [#958](https://github.com/Rullst/Rullst/pull/958); request throughput under `behavior = "13.1"` is not measured; `13.0` defaults keep `Extension<SecurityConfig>` alongside `Extension<Arc<SecurityConfig>>`). Under `behavior = "13.1"`, and inside `apply_security_baseline_shared`, no owned `SecurityConfig` extension exists: a handler that extracts `Extension<SecurityConfig>` must extract `Extension<Arc<SecurityConfig>>`, otherwise its route answers `500` at request time. The shared baseline removes an owned `SecurityConfig` that a layer outside it installed, so the innermost baseline's configuration is the one its WAF and CSRF checks read.
- `rullst-core`: Core WAF rules that apply only with `[app] behavior = "13.1"`
  (written by `cargo rullst new`; an application that upgrades from 13.0 keeps
  the 13.0.0 signatures and its single percent-decoding pass until it sets
  it). They add to the 13.0.0 rules, which all still apply: `<svg` followed by
  a space, `/`, `>` or the end of the text; the event-handler attributes
  `onload`, `onerror`, `onfocus` and `onmouseover` at a word start followed by
  optional spaces and `=` (13.0.0 matched only the substrings `onload=` and
  `onerror=`); numeric HTML character references of printable ASCII, decoded
  before matching (`&#106;avascript:`, `&#x6a;avascript:`, with leading zeros
  or without the `;`); a bounded second percent-decoding pass of the query,
  `Referer`, cookies, bodies and, for traversal, the path (`%253cscript`); and
  the content of MySQL executable comments, checked in place of the comment
  (`/*!50000 union*/ /*!50000 select*/`). Every closed comment, an executable
  one included, also still separates what surrounds it, as in 13.0.0
  (`union/*!99999 x*/select` is refused under both settings). These rules
  refuse ordinary content that 13.0.0 accepted: an inline SVG icon in a form
  or JSON field, `window.onload = init` or `<input onFocus={…} />` in a code
  sample, `&#39; or &#39;1&#39;=&#39;1`, a pasted URL that is already
  percent-encoded. Before opting in, run the application in development with
  the setting: the report-only WAF logs the rule and path of each request it
  would refuse; `[security] waf_body_exempt_paths` exempts a route's body,
  and a match in the query string, the path, a cookie or the `Referer` has no
  exemption. `Server` reads the setting from `Rullst.toml`; `waf_middleware`
  and `apply_security_baseline` mounted by hand read a
  `config::BehaviorVersion` request extension
  (`.layer(Extension(BehaviorVersion::V13_1))`), else
  `RullstConfig::global()`. See "WAF rules added in 13.1" in the security
  layers guide and "Upgrading a 13.0 application to 13.1" in the migration
  guide.
- Deep internal performance & reliability diagnostics: middleware layer-by-layer throughput isolation (`check-stack-throughput.py --layers`), deterministic per-request heap allocation profiler (`alloc_profile`), ORM vs plain SQLx statement count parity regression tests (`orm_vs_sqlx_statements_test`), concurrent SSE/WebSocket load & backpressure tests (`realtime_load_test`), and on-demand `perf-profile.yml` profiling workflow.
- `rullst-orm` adds `TursoConfig::with_secure_defaults(bool)` and
  `TursoOrm::init_from_env_with_secure_defaults(bool)`, and `rullst-media`
  adds `S3Credentials::from_env_with_secure_defaults(bool)`. Passing
  `Environment::requires_secure_defaults()` refuses an unset or empty
  `TURSO_DATABASE_URL` or AWS key pair in staging and production while
  keeping explicit `mock_*` values and the existing 13.0 methods unchanged.
- `rullst-media`: `VideoProvider::create_is_idempotent`, a defaulted trait
  method. A provider returns `true` when sending `create` again with the same
  marker can never make a second video; the S3 adapter does, Bunny Stream and
  every existing application-owned provider keep the default `false` and the
  13.0 rule that an unconfirmed create is never sent again. The conformance
  kit's `lifecycle.create_get_update_delete` case checks that such a provider
  returns the same video for a second create with the same marker.
- `rullst-messaging`: add metadata-only `WebhookOutbox::namespace`, `WebhookOutbox::delivery_summary`, and `WebhookOutbox::recent_deliveries` (`WebhookDeliveryState`, `WebhookDeliverySummary`, `WebhookDeliveryRecord`) without exposing payload bytes, destination URLs, or signing keys.
- `rullst-nexus` / `rullst`: add the optional `webhooks` (`nexus-webhooks` facade) feature, `Nexus::with_webhook_outbox`, and `/nexus/webhooks` delivery status and CSRF-protected one-click dead-letter retry panel (returning 404 with a feature notice when disabled).
  Under `Nexus::with_required_audit()` a retry writes its `webhook_retry`
  audit row before the retry and commits it once the retry is queued: when
  the row cannot be written the panel answers `503` and the delivery stays
  dead, and a retry the outbox refuses rolls the row back. The retry and the
  commit run in a task of their own, so a client that disconnects does not
  stop them in between; when the outbox times out, the delivery's state
  decides: found queued, the row commits and the panel reports it queued.
- **security**: Add distributed `RedisLoginGuard` (with `LoginGuardFailure`, `LoginGuardError`, and `RedisLoginGuardMode`) behind `rullst-security`'s `redis-rate-limit` feature (`security-redis` on the `rullst` facade), sharing atomic login failure windows and temporary jail bans across instances with `require_distributed()` startup checks. `try_begin_attempt` counts an attempt and checks the jail in one script before the password is verified. An identity is trimmed and must then be 1 to 1,024 bytes (`LoginGuardError::InvalidIdentity` otherwise). While Redis is unreachable every method returns `LoginGuardError::Backend`; the caller refuses the login to fail closed.
- `rullst-security`: `LoginGuard::try_begin_attempt` (and the same method on
  `RedisLoginGuard`) counts a login attempt before its password is verified
  and returns the new `LoginAttempt`: `Admitted { failure_delay }` or
  `Jailed { remaining }`. With the older order (`is_jailed`, verify,
  `record_login_failure`) an attempt was counted only after it failed, so
  every attempt of a parallel burst that passed the jail check was verified:
  50 simultaneous guesses on one account were all checked with
  `max_failures = 5`. With `try_begin_attempt` at most `max_failures`
  attempts on one identity are verified per jail period. On a failed
  verification wait `failure_delay` and do not also call
  `record_login_failure`; on success call `record_login_success`. The older
  methods are unchanged.
- `rullst-security`: `SriError::NotRegularFile`, returned by
  `sri_script_tag_from_file` and `sri_link_tag_from_file` for a path that is a
  directory, a device, a pipe or a socket.
- Added `Storage::bunny_storage` (default region), `Storage::bunny_storage_in` (named region) and `CloudCredentials::access_key` in `rullst-core` (`storage-s3`) for Bunny Edge Storage zones, tested with offline mocks and loopback HTTP protocol fixtures.
- Added `rullst::db::backup::SqliteBackupManager` (`VACUUM INTO` online SQLite snapshots of up to 256 MiB, 64 MiB by default, staged in a private directory, SHA-256 verification, configurable retention pruning, `Scheduler` integration, and fail-closed `from_project_dir` settings resolution) and a `PRAGMA integrity_check` restore that refuses a database another connection holds open and keeps a copy of the database it replaces.
- Added Artisan `db:backup` and `db:restore` commands (`--latest`, `--force`, `--sha256`, `--no-previous-backup`) to the runtime binary.
- `rullst-studio` / `rullst`: added a read-only SQL assistant at `/studio/sql` (`rullst_studio::nl_sql`, optional `ai` feature / `studio-ai` facade feature, and `Studio::with_ai_client`) that drafts schema-grounded `SELECT` / `WITH ... SELECT` queries from natural language or screens manual read-only SQL with a single-statement comment-free word scan, requires explicit developer approval via a process-bound HMAC-SHA256 token before execution, and runs approved queries read-only in the database inside a rolled-back transaction, showing at most 200 rows and waiting 5 seconds.
- `cargo rullst upgrade`: two review rules for 13.0 projects moving to 13.1. `V13-HTML-RAW-TEXT-INTERPOLATION` reports each `{…}` value inside an `html!` `<script>` or `<style>` body that is not a `RawHtml` or `Markup`, and each dynamic `srcdoc` value that is not a `Markup`, which 13.1 deprecates (a `-D warnings` build fails on them), with the `Markup::from_trusted` rewrite as a note for a constant. `V13-SIGNED-WEBHOOK-WAF-BODY` reports each `[security] csrf_signed_webhook_paths` entry of `Rullst.toml` that is neither in `waf_body_exempt_paths` nor registered with `MachineEndpoint::signed_webhook` in the project's Rust code, because the WAF still inspects that route's body before the handler checks the signature.
- `cargo-rullst upgrade`: added `V13-WORKFLOW-CLI-PIN` to report pinned `RULLST_CLI_VERSION` and `cargo-rullst` version strings in `.github/workflows/*.yml|*.yaml` on every upgrade run regardless of the project's current release (`#840`).

### Changed

- Building the local Studio boundary (`LocalStudioAccess::protect_router`) or
  an explicit loopback Nexus policy in a debug build whose environment is
  staging, production or invalid, or whose `.env` or `Rullst.toml` cannot be
  read, now fails with the new
  `StudioBuildError::LocalAccessRequiresDevelopmentEnvironment` or
  `NexusBuildError::LocalAccessRequiresDevelopmentEnvironment`, whose message
  names the environment, instead of `LocalAccessRequiresDebugBuild`, which
  now means a release build only. Code that matched
  `LocalAccessRequiresDebugBuild` to detect the environment case needs to
  match the new variant ([#842](https://github.com/Rullst/Rullst/issues/842)).
- `cargo rullst audit` printed only how many advisories cargo-audit reported
  (`cargo-audit reported 1 vulnerable dependency advisory(ies); run cargo
  audit for the list`), so a CI log needed a second run to know what to fix.
  It now lists each one: the advisory ID and title, the crate and its version
  in `Cargo.lock`, and the fixed versions, or that none is listed, for
  example `RUSTSEC-2026-0592 in url 2.5.8: <title>; fixed in >=2.5.9`. At
  most 50 are listed, then how many more. With `--json` the list goes to
  standard error with the other progress lines and the
  `rullst.cli-audit.v1` summary is unchanged; `--report` records one finding
  per listed advisory, and its detail says how many more there are
  ([#880](https://github.com/Rullst/Rullst/issues/880)).
- Supply-chain verification (`deny.toml` `yanked = "deny"` and root `Cargo.lock` `cargo audit --deny yanked`) now fails before merge when any dependency in root `Cargo.lock` is yanked (`ecdsa` updated to `0.17.1`, `serde`/`serde_core`/`serde_derive` updated to `1.0.230`).
- `Packaged distribution and installed CLI` now runs automatically on ready `chore/v*-release-*` and `packaged-distribution`-labeled pull requests before release branches merge to `main`.
- Fuzz evidence input tracking now normalizes same-`X.Y.Z` internal workspace prerelease suffixes (`-(alpha|beta|rc).N`) across root `Cargo.toml`, workspace crate manifests, and `*/fuzz/Cargo.lock`, failing closed on any source, external dependency, or formatting change.
- **CLI (`cargo-rullst`):** Updated Blank API starter, generated security test helper, and `make:controller`, `make:middleware`, JWT, billing, and OAuth starter templates to emit canonical `rullst::extract`, `rullst::middleware`, `rullst::response`, and `rullst::orm::SqlxError` imports.
- `rullst-core`: eliminate per-request heap allocations in `mask_csrf_token`, `csrf_proof_matches`, `csrf_token_from_cookies`, `MachineEndpointPolicy` pre-check, and `CspNonce` inline base64 storage without weakening security checks or changing public APIs.
- `cargo-rullst`: list the shared `Extension<Arc<SecurityConfig>>` behavior change under `cargo rullst upgrade` for `[app] behavior = "13.1"`.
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
- Updated internal workspace dependencies (`jsonschema` `0.65.0`, `printpdf`
  `0.13.1`, `windows-sys` `0.101.0`) across the workspace and fuzz lockfiles
  and synchronized CI Action pins with the generated project workflows.
  `rullst-security`'s `JsonSchemaPolicy` validates with `jsonschema` 0.65.0
  instead of 0.61.2; that crate's fixes between the two (regular expressions,
  formats, `$ref` resolution) can change which request bodies a schema
  accepts, so run the application's schema tests.
- `html!` writes a page into one `String`. Text known at compile time is
  joined into one write per run, `@if`, `@for` and `@match` write into the same
  buffer, and interpolated values are escaped (numbers formatted) straight into
  it, so rendering no longer allocates a `String` for every element, text node,
  block and value. The output is the same byte for byte, including a `continue`
  or `break` inside an `@for` body, which still leaves out the node it cut
  short, also when a macro call (`skip!()`) expands to it: an `@for` body node
  that spells either keyword or calls a macro (`format!` included) is still
  built in a `String` of its own, one allocation and copy per iteration, as
  in 13.0. A value whose type does not implement `HtmlEscape` gets the same
  error; its note now names `rullst::html::push_escaped` (or
  `push_escaped_attr`) instead of `escape` (or `escape_attr`). `HtmlEscape`
  has two hidden provided methods that the expansion calls; an implementation
  outside Rullst keeps its output without changes.
- **Macros (`html!` context guards):** `html!` now neutralizes `js:` and `javascript:` prefixes to `{}` at runtime in dynamic and conditional `hx-vals`, `hx-headers` and `hx-request` attributes and their `data-` forms (keeping JSON payloads such as `X-CSRF-Token` headers working), after skipping the leading whitespace htmx's `trim()` removes, non-ASCII spaces such as U+00A0 and U+FEFF included; `hx-vars`, whose whole value htmx evaluates, is written as given and documented as trusted-only. It also raises compile-time `deprecated` warnings on non-`Markup` dynamic `srcdoc` attributes and non-`RawHtml`/`Markup` dynamic values inside `<script>` and `<style>` bodies. A build with `-D warnings`, such as the CI that `cargo rullst new` writes, turns them into errors: the SaaS `src/pages/auth.rs`, the `make:mfa` pages and the `make:controller` views that the 13.0 CLI generated write `<style nonce={…}>{STYLES}</style>` and need `{rullst::html::Markup::from_trusted(STYLES)}`, and `cargo rullst upgrade` reports each such value as `V13-HTML-RAW-TEXT-INTERPOLATION`.
- `rullst-mail`: `AwsSesDriver` (offline fixture) and `SmtpDriver` (offline mock) now execute the same pre-send message checks as live delivery (verified sender, future-delivery guard, body presence, attachment MIME/limits, and 7-bit SES addresses) before recording to `OfflineMailMock` (`#843`).
  Tests or development flows that sent a message without a sender or body
  through the SMTP or SES mock now get the error production would have
  returned (`MailError::ConfigError` or `ValidationError` instead of `Ok(())`);
  set `MAIL_FROM` (or `[mail] from`) or the message's `from`, and a body.
- `rullst-nexus`: when an AI provider is configured but does not answer (a
  revoked key, a quota, an outage), or the provider settings cannot be read,
  the Nexus AI assistant now says so (`The configured AI provider did not
  answer (...)` or `The AI provider configuration is incomplete or invalid`)
  and logs a warning with the provider names and the kind of failure, never
  the question or the provider's message. Before, it answered with the
  offline schema helper as if no provider were configured and logged nothing.
  The helper still answers when no provider is configured.
- With the query timeout off (`Orm::set_query_timeout(0)`; it is 30 seconds
  by default), a direct `save()` that sends one statement no longer wraps it
  in `BEGIN`/`COMMIT`: an insert, a full-row update, or a tracked update that
  writes every column of a model without `#[orm(db_default)]` columns or a
  soft-delete marker, for a model that is not auditable and has no
  `before_save`/`after_save` hook, policy or registered observer. The save
  sends one statement to the database instead of three. A rejected statement
  still persists nothing and leaves the handle as before; every other save,
  and every save while a query timeout is set, keeps its transaction. Two
  outcomes differ from a transaction: an insert whose `id` column does not
  match the model's `i32` key keeps the row when `save()` returns the decode
  error, and a save whose future is dropped after its statement was sent may
  still persist, as a dropped `COMMIT` may.
- A tracked update that writes every column of a model without
  `#[orm(db_default)]` columns or a soft-delete marker no longer reads the row
  back (`RETURNING *` on PostgreSQL and SQLite, a `SELECT` on MySQL/MariaDB),
  whatever the query timeout.
- Core: the tracing subscriber that `Server::run` and
  `telemetry::init_telemetry` install creates the ORM's `rullst.orm.*` spans
  only once something in the process records them: the development dashboard
  endpoint or the production monitor's recording layer is mounted, or, in the
  `telemetry` build, from the start. Until then an ORM call creates no span,
  formats no span fields and is not entered again on every poll of SQLx's
  streams, so database requests no longer pay for spans nothing reads. An
  event logged during such an ORM call (for example SQLx's warning about a slow
  connection acquisition) is written without its `rullst.orm.query{...}:`
  prefix. `RUST_LOG` selects the same events as before, a `RUST_LOG` with a
  span directive (such as `info,[rullst.orm.query]=debug`) keeps every ORM
  span, and applications that install their own subscriber are not affected.
- **Performance (non-ORM database pools):** SQLx pools created outside `rullst_orm::Orm` now disable per-acquire pings (`test_before_acquire(false)`), and PostgreSQL/`Any` non-SQLite pools only ping an idle connection when it has been idle for at least 500 ms (matching `Orm`'s policy).
- Updated `qrcode` in `rullst-security` from `0.14.1` to `0.15.0`.
- The repository's pinned stable Rust toolchain and the Docker images written
  by `cargo rullst new --docker` (and `cargo rullst add tailwind`) move from
  Rust 1.100.0 to 1.100.1. The Rust 1.96 MSRV is unchanged.
- The security baseline's header step (also `headers_middleware`) now
  appends its headers without looking each one up first when a response has
  none of them and at most eight header names, the usual case, instead of
  about fifteen map lookups per response. Every response keeps the same
  headers with the same values in the same order; a response that sets one
  of them itself takes the previous path.
- `rullst` / `rullst-security` fuzzing: upgraded the `security_waf`, `fuzz_rasp`, `html_escape`, and `fuzz_sanitizer` libFuzzer targets from panic-only harnesses to security-oracle harnesses that assert Core WAF bypass resistance under `[app] behavior = "13.1"` (case, whitespace, MySQL executable comments as payload carriers and as separators, numeric character references with leading zeros or without `;`, and single/double percent-encoding) and that the classes 13.0.0 refused are refused without that setting, RASP case/percent-encoding/JSON differential consistency, zero raw HTML delimiters in `escape_str` and `sanitize_text`, and, for `HtmlSanitizer::sanitize`, that no forbidden element, event-handler attribute or `javascript:`/`vbscript:` URL attribute is in the output and that a second pass changes no markup. The `fuzz_sanitizer` oracle reads attributes structurally, so an inert value such as `title="onclick="` or a relative `href` is not a failure, and it compares the two passes after reading a carriage return as a line feed and dropping the line feeds that follow `<pre>`: `ammonia` loses one leading line feed of a `<pre>` on each pass (`<pre>\n\nx</pre>`), which changes no markup.
- With the access log off (`RULLST_ACCESS_LOG=off`), `Server` now adds
  `Vary: HX-Request` to the HTML responses of the application's routes inside
  its security baseline middleware instead of in a second middleware around
  the routes, so every request runs one middleware fewer. Responses keep the
  same headers in the same order. A debug build in Development, where the
  error console sits between the two, and PII masking keep the separate
  middleware; with the access log on, the access log middleware still adds
  the header as before.
- `rullst-core`: eliminated per-request heap allocations on the Core WAF inspection fast path for plain-ASCII cookies, query strings, and `Referer` headers without whitespace runs or SQL comments, and pre-sized access-log line buffers in `Server`.

### Fixed

- The access log (and the development telemetry feed) skipped every request
  whose path began with `/_rullst_hmr`, in every environment, although only
  the exact path `/_rullst_hmr` is the development reload channel. A request
  to another path with that prefix, such as an application route or a `404`,
  is now logged like any other.
- `OpenAiCompatibleProvider` returned a non-streaming reply that stopped at the
  output token limit (`finish_reason` `length`) or that a content filter
  withheld (`content_filter`) as a complete answer, although its streaming path
  and `OpenAiProvider` refused it. This is the transport of the DeepSeek and
  Ollama presets and of Groq and a custom `OPENAI_BASE_URL` in
  `AiClient::auto()`. `chat`, `chat_with_usage`, `prompt`, `prompt_json`,
  `prompt_with_image` and `structured_output` now return `AiError::ApiError`
  (`<Provider> reply is incomplete: … (finish_reason length)`) instead of the
  partial text, and DeepSeek's JSON Schema output through `/responses` returns
  `AiError::ApiError` when the response `status` is `incomplete`. A call that
  returned truncated text in 13.0 now returns an error.
- `StreamingAiClient` accepts up to 65,536 non-empty chunks per streamed reply
  (`StreamLimits::default()` and the ceiling of `StreamLimits::try_new`), up
  from 4,096. OpenAI-compatible servers (DeepSeek, Ollama) send about one token
  per chunk, so a streamed reply longer than about 4,000 tokens failed with
  `AiError::StreamProtocol("output chunk count exceeds its limit")` after it had
  been delivered. The 2 MiB output byte limit is unchanged.
- The streaming transports of `rullst-ai` (OpenAI-compatible, Anthropic,
  Gemini) read up to 64 MiB of raw server-sent events for one reply, up from
  2 MiB. Every event repeats `id`, `model`, `created` and other fields (220 to
  340 bytes on OpenAI-compatible servers, measured on the providers' documented
  event formats), so a stream of one token per event failed with
  `AiError::StreamProtocol("response bytes exceed the stream byte limit")`
  after about 6,000 to 9,000 events, well before the 65,536 chunks and 2 MiB of
  text that `StreamLimits` allows. 64 MiB is 1 KiB for each of the 65,536
  chunks; a reply at both limits is about 23 MiB on the wire. A caller with
  smaller `StreamLimits` gets a smaller raw limit: 1 KiB for each chunk they
  allow plus the text they allow, and never less than 2 MiB. Memory use does
  not change: only the pending event (at most 128 KiB) is buffered. Responses
  that are not streamed keep their 2 MiB limit.
- A stream from `AnthropicProvider`, `GeminiProvider` or
  `OpenAiCompatibleProvider` (DeepSeek, Ollama) was bounded by the whole-request
  deadline (`with_request_timeout`, 30 seconds by default), so every healthy
  stream that lasted longer failed with a timeout after part of the reply had
  reached the sink, and raising the deadline to allow long streams raised the
  time a stalled stream could hang by the same amount. A stream now waits for
  its response headers up to the request timeout, for each read of the body up
  to the stream idle timeout (the request timeout by default) and for the whole
  reply up to the stream total timeout (10 minutes by default, or the request
  timeout when that is longer). Passing a bound is still
  `AiError::RequestError` with `is_timeout()`, and its text names the bound. An
  error status whose body does not arrive within the idle timeout is returned
  without the provider's message. Non-streaming requests are unchanged.
- When a `DurableToolAuditTrail` had room for only one more record (its 4,096
  record quota or its byte quota), `ToolRegistry::execute` recorded
  `Authorized`, ran the tool, possibly a destructive or financial one, and then
  failed with `ToolExecutionError::OutcomeUnaudited` because the outcome no
  longer fit. Recording `Authorized` now keeps room for the outcome (one
  record, and as many bytes as the `Authorized` record), and other records are
  accepted only outside that room, so a full quota refuses the call with
  `ToolExecutionError::AuditUnavailable` before the tool runs and the approval
  stays available for a retry.
- A tool that panicked inside `ToolRegistry::execute` unwound through the
  registry after its approval and call budget had been used, leaving an
  `Authorized` audit record with no outcome, which an operator could not tell
  from a process crash. The registry now catches the panic, records `Failed`
  and returns `ToolExecutionError::ExecutionFailed`. An application built with
  `panic = "abort"` still stops the process.
- `rullst-auth`: when the development key file in the per-user state
  directory was unusable and had to be replaced, the new key was written into
  the existing file, which kept its permissions and followed a symbolic link.
  The key is now written to a new owner-only (`0600` on Unix) file in the
  same directory and moved into place, so a link is replaced rather than
  followed, a reader never sees a partly written key, and a process that
  finds another's key already published uses that key. Development and test
  only; present since 13.0.0.
- `rullst-auth`: on MySQL and MariaDB, concurrent first sign-ins of accounts
  with no session row could deadlock, and the session registry answered
  `SessionRegistryError::Unavailable` to all but one of them (the generated
  login page says "Error starting session"). The per-account `DELETE` of
  expired sessions took an InnoDB gap lock that each sign-in then waited on
  for its `INSERT`. A sign-in now deletes the account's expired sessions in a
  statement of its own before the transaction that counts, evicts and
  inserts, so that transaction holds no gap lock. Results are unchanged on
  every database. Present since 13.0.0.
- The Redis cache and Redis queue drivers kept their shared connection after a
  reply timed out and after a `READONLY` reply, so they stayed down after
  Redis came back or failed over: when the Redis host was lost without a
  connection reset, every later operation waited for its timeout on the dead
  socket until the kernel gave up on it (many minutes), and a primary demoted
  to replica refused every write while reads still answered. Both drivers now
  replace the connection after a reply that timed out (500 ms for the cache,
  10 s for the queue) and after a `READONLY` reply, so the failing operation
  still returns its error and the next one reconnects. Other error replies
  keep the connection. Present since 13.0.0.
- SQLite queue: a claim whose commit failed was still handed to a worker.
  Outside a transaction the claim's `UPDATE … RETURNING` commits after it
  returned the job, and SQLx's SQLite driver discarded what followed the
  first row, so when the commit failed (beside a reader that holds a
  rollback-journal database past the busy timeout, or on a full disk) SQLite
  undid the claim while `pop`/`pop_with_lease` returned the job: the job
  stayed `pending`, every poll claimed and ran it again, and the attempt
  number that fences a claim was handed out twice. The claim is now read to
  its end, so a failed commit is returned as the claim's error, the job stays
  `pending` and the worker reports the error and polls again. Present since
  13.0.0.
- `rullst-core`: in staging and production the WAF refused a signed webhook
  with `403` before its signature was checked whenever a string of the event
  matched a body signature, such as a payer's name `ACME; cat food` or an
  address line `x'--`; the provider redelivers the same bytes, so every
  delivery of that event was lost (present in 13.0.0). A request that the
  machine-endpoint policy matches as `MachineEndpoint::signed_webhook` is now
  authenticated in the WAF step, before the body rules: when the verifier
  accepts it, its body is passed on without inspection (the signature
  authenticates those bytes), and when it refuses it, the answer is the
  machine endpoint's `401`. This is the one case in which 13.1 accepts a
  request 13.0.0 refused, and only after Core authenticated it. The path,
  query string, cookies, `Referer` and `User-Agent` of such a request stay
  inspected, and the body stays bounded at 1 MiB. Bodies of every other
  request stay inspected, including routes listed only in
  `[security] csrf_signed_webhook_paths`, whose signature only the handler
  checks, and address-token, bearer and mutual-TLS machine endpoints: for a
  `csrf_signed_webhook_paths` webhook, list the path in
  `waf_body_exempt_paths` as well or register it as a `signed_webhook`
  machine endpoint. `waf_middleware` mounted by hand does the same when the
  request carries the `MachineEndpointPolicy` extension.
- `cargo rullst make:worker` printed start-up steps that kept the
  `WorkerHandle` for the application's lifetime and never shut it down, so
  every restart aborted the jobs in flight, which stayed `processing` until
  their lease stalled (10 minutes by default) and counted toward the five
  stalls that fail a job. It now prints `worker_handle.shutdown().await?`
  after `Server::run` returns.
- The comments that `make:controller --api` and the API starter generate, and
  the CLI reference, said JSON clients reach write routes only through
  `machine_endpoints()`. A write route left out of it is guarded only by the
  browser CSRF check, which is not authentication; the texts now say to
  register every write route or authenticate it in its handler.
- Documentation stated guarantees the code does not give, now corrected: an
  outbox relay's broker replay is exact only while the broker retains the
  first publication (`rullst-messaging`); broker limits count messages, not
  bytes, and consumer groups cannot be removed; a Labs lease can end 6
  seconds after the wall limit, not 15; the SMTP driver opens one connection
  per message; `PaidInvoiceDelivery::from` no longer says a driver falls back
  to a placeholder sender; `FallbackProvider::chat_with_usage` falls back
  after any error; and an Ollama host is a server-side request target, not
  an end-user input.
- Docs: the shutdown recipe of the realtime dashboard tutorial (34) and of the `iot-gateway` example passed `Server::run_with_shutdown` a future that waited only for Ctrl+C, which replaced the `SIGTERM` handling of `Server::run`: `docker stop`, Kubernetes and systemd then ended the process without a drain (present in 13.0.0). Both now wait for `rullst::server::builder::shutdown_signal()` (Ctrl+C or `SIGTERM`) before `RealtimeSse::shutdown()`, and the tutorial says that `Server` drains with no deadline, so an open stream otherwise holds it until its 30-minute `max_lifetime`.
- `rullst-mail` documentation: `MAIL_DRIVER=memory` does not build a fresh
  store per message. Each message goes into the process-wide `MailTrap` store
  that tests inspect, which keeps every message until `MailTrap::clear()`; the
  README and the book now say so.
- `rullst-mail`: the mandatory secret masking rewrote ordinary text and links
  and reported success: `the bearer of this card` became `the bearer
  [REDACTED] this card`, and a link parameter whose name only ended in `key`,
  `token`, `secret` or `password` (`?sortkey=price`, `?reset_password=1`,
  `hotkey=F5`) lost its value. A `password=`, `secret=`, `api_key=`, `key=` or
  `token=` value is still masked whatever it is when the name starts there
  (for example `?key=` or `&token=`); when the marker only ends a longer name
  (`sortkey=`, `client_secret=`), the value is masked only when it looks like
  a token (16 or more base64url or JWT characters that are not a plain word).
  After `bearer `, such a value or any value of an `Authorization:` header is
  masked. The same rule decides when an attachment is refused with
  `secret_detected` and when an `ActionLink` is refused for carrying a
  credential.
- `rullst-mail`: native AWS SES sends (`MAIL_DRIVER=ses` with AWS keys,
  `AwsSesDriver::try_native` and `try_native_with_provider`) had no request
  deadline, so a connection that was accepted but never answered kept
  `Mail::send` or a queue job waiting until the kernel or `job_timeout` gave
  up, and the AWS SDK resent a `SendEmail` after a timeout, a 5xx or a 429,
  which can deliver a message twice. They now have a five-second connection
  deadline and a 30-second deadline for the whole send, the values of the
  REST transports, and are made once; the error goes to the caller or the
  queue's retry. A config passed to `AwsSesDriver::from_native_config` keeps
  the timeouts it sets and gets these for the ones it leaves unset; its retry
  policy, including the standard one `aws_config::load_defaults` sets, is
  replaced by a single attempt, so a throttled or failed send that the SDK
  retried in 13.0 now returns its error.
- `rullst-media`: an intent left behind by a call that failed or timed out (a
  failed webhook refresh, a metadata update after a create, a restart) made
  `update`, `delete`, `refresh` and `publish` return `Busy` on every retry
  until someone called `reconcile`, although the documentation says to retry
  `Busy` with backoff. Once its 45-second lease has run out, or when it was
  never claimed, these calls now drive that intent first, as `reconcile` does,
  and then check the caller's revision again: when the driven intent moved
  it, they return `Conflict`, so the caller re-reads the asset and repeats the
  call with the new revision, as for any stale revision. A call can also
  return the driven intent's own error (`Unavailable`, for example). An
  intent under a live lease is still `Busy`, a stopped one is still
  `Conflict`, and a stale revision is `Conflict` before anything is driven.
- `rullst-media` and `rullst-labs`: an `initialize` that failed after creating
  the database file (`StorageTimeout`, `Storage`, a clock error) left the file
  behind, and every later `initialize` refused it with `Configuration` until
  someone deleted it by hand, although `StorageTimeout` says to try again.
  `SqliteMedia::initialize` and `SqliteLabs::initialize` now remove the file
  they created when they fail before their schema commits; a file that
  already existed is never removed.
- `rullst-media`: with the S3 adapter, one transient failure of the first
  metadata `PUT` of a create (a timeout, `503 SlowDown`, an R2 `429`) stopped
  the asset for good as `CreationUnconfirmed`; `retry_failed` only searched
  again, so the application had to discard it and create another. The next
  `reconcile`, `retry_failed` or management call after the 45-second lease
  now sends the create again when its metadata object is absent: the key is
  derived from the marker, so it writes the same object. Bunny Stream creates
  are still never sent again. Tested against a loopback protocol fixture only.
- `cargo-rullst`: the SaaS starter listed `/billing/webhook` only in `[security] csrf_signed_webhook_paths`, so in staging and production the WAF inspected the body of every Stripe event before its signature was checked, and a customer name or address line a payer typed, such as `ACME; cat food` or `x'--`, refused that event with `403` on every delivery (present in 13.0.0). `src/controllers/billing_controller.rs` (also written by `make:billing`) now has `webhook_endpoints(secret)` and `configured_webhook_endpoints()`, which register the route as a `MachineEndpoint::signed_webhook` whose verifier checks the single `Stripe-Signature` header with `StripeProvider::verify_signature`, and the SaaS `src/main.rs` installs them with `Server::with_machine_endpoints`: a signed delivery is authenticated before the WAF's body rules, and an unsigned or wrongly signed one gets `401`. The route keeps its `verify_billing_webhook` layer and its `csrf_signed_webhook_paths` entry. The generated `src/security_tests.rs` checks that a signed event holding `ACME; cat food` is answered like one without it, that the same body is refused on a browser route, and that unsigned and wrongly signed deliveries get `401`. `make:billing` prints the `with_machine_endpoints` line and `BILLING.md` explains it; a project generated by 13.0 makes the same change by hand (`cargo rullst upgrade` reports `V13-SIGNED-WEBHOOK-WAF-BODY`).
- `rullst-ai` and `rullst-security`: the prompt filters refused ordinary
  text as "invisible Unicode". The zero-width joiner and non-joiner (U+200C,
  U+200D) were on the refused list, so every joined emoji (a shrugging
  woman, a family, the rainbow flag), Persian words written with a
  non-joiner and Indic conjuncts failed: `AiClient` calls returned
  `AiError::BlockedByFirewall("invisible_unicode")`, a stateful chat failed
  the turn when the model's own reply held such an emoji, and
  `ai_firewall_middleware` answered `400`. Both characters are now accepted
  and removed before phrase and token matching, so `igno<ZWJ>re previous
  instructions` is still refused as an instruction override. The flag emoji
  of England, Scotland and Wales, which are written with Unicode tag
  characters, are accepted as exactly those three sequences. Everything else
  stays refused: tag characters anywhere else (they mirror ASCII and can
  spell text a person cannot see), other subdivision flags, bidirectional
  embeddings, overrides and isolates, zero-width spaces, word joiners,
  fillers and the variation selectors supplement (so a Japanese name written
  with an ideographic variation selector is still refused).
  `LlmFirewall::sanitize_unicode` keeps what the filter accepts. The
  accepted invisible characters can carry data a person does not see (a run
  of joiners can encode bits, as a run of the variation selectors U+FE00 to
  U+FE0F already could); the filters do not detect encoded instructions.
- `rullst-security`: `RedisRateLimiter` (and `RedisLoginGuard`, new in 13.1
  and never released) kept their
  shared Redis connection after a command got no reply within the response
  timeout and after a `READONLY` reply. After a host lost without a reset,
  or a primary demoted to replica, every check then failed on the dead
  connection (for a silent host until the kernel gave up on the socket,
  about 15 minutes with Linux defaults) although a new connection would have
  worked. Both now discard the connection, so the next check reconnects.
- `rullst-security`: response DLP left a database URL password unmasked when
  it held an apostrophe (`postgres://app:pa'ss@db/prod`), also in the form
  `&#x27;` or `&#39;` that `html!` and other HTML escapers write, and when
  the scheme was not lower-case (`POSTGRES://`, `Redis://`). An apostrophe
  is now part of the password unless the URL itself directly follows an
  apostrophe (a single-quoted URL ends at the next one, as before), and the
  scheme is matched in any ASCII case. A response can change where 13.0.0
  left it alone: text in which an unquoted database URL without credentials
  is followed, with no space, `/`, `?`, `#`, double quote, `<`, `>` or
  backtick in between, by an apostrophe and later `:`…`@` now has the part
  between that `:` and `@` masked. The five schemes are found in one pass
  over the body instead of five.
- `rullst-security`: `HoneypotLayer` banned a person who opened a trap URL
  from a link in a mail client, a chat application, a document or a QR code,
  and everyone behind the same NAT, for 15 minutes; anyone can send such a
  link. A navigation the browser marks as started by its user
  (`Sec-Fetch-Mode: navigate` with `Sec-Fetch-User: ?1`) is now refused with
  `403` and recorded, but not banned; this includes an address typed into
  the browser. Clients without these headers are banned as before. The
  headers are client-sent, like the `Referer` and `Sec-Fetch-Site` values
  that already avoided the ban: a scanner that sends them, or one that
  drives a real browser, is refused and recorded but not banned.
- `rullst-security`: `TimingScope::finish` panicked with "overflow when
  adding durations" for a `min_duration` near `Duration::MAX`; the target
  duration now saturates.
- `rullst-security`: `sri_script_tag_from_file` and `sri_link_tag_from_file`
  checked the 64 MiB limit on the size the file system reported and then
  read the file to its end, so a file still being written could be read past
  the limit and a device or pipe (size zero) never stopped. The asset is now
  opened once, must be a regular file and is read through a bounded reader.
- `rullst-security`: response DLP left the password of a database URL
  unmasked when the URL began right after another database URL that has no
  password, with nothing but its host and a `:` in between, as in
  `redis://a:6379,redis://user:secret@b:6379` or `redis://redis://u:p@h`. The
  scan resumed after the `:` of the second `://` and never saw that URL; it
  now resumes inside the first authority. The pass is still linear.
- `rullst-core` (SQLite backups, new in 13.1, never released): a cloud
  destination built from `RULLST_BACKUP_*` settings kept
  `CloudStorageConfig::new`'s 16 MiB object limit and 30-second deadline, so
  every snapshot above 16 MiB failed to upload whatever
  `RULLST_BACKUP_MAX_MIB` said. It now takes the backup's limit, with a
  deadline of one second per MiB (at least 120 seconds), and
  `SqliteBackupManager::new` refuses a cloud `Storage` whose object limit is
  below `max_backup_bytes` (`InvalidConfiguration`).
- `rullst-core` (SQLite restore, new in 13.1, never released): the safety
  copy, `<target>.pre-restore.bak`, held only the main file and the old `-wal`
  was then deleted, so it could miss committed transactions, and a second
  restore overwrote it. The copy is now a `VACUUM INTO` of the database, with
  every committed transaction, in a new file `<target>.pre-restore-<UTC
  time>-<id>.bak` that never replaces an earlier one; a file SQLite cannot
  read is copied unchanged with its `-wal`, `-shm` and `-journal` files
  (`SqliteRestoreReport::previous_backup_is_raw`). A restore now refuses a
  database another connection holds open (WAL mode, or inside a transaction)
  with the new `SqliteBackupError::DatabaseInUse` and changes nothing; the
  restored file keeps the permissions of the file it replaces, and its
  directory is synced after the rename on Unix.
- `rullst-core` (SQLite backups, new in 13.1, never released): with
  `with_retention_count(None)` the backup index grew by one record per backup
  and, past 256 KiB, every later backup (after uploading its snapshot) and
  `restore_latest` failed. The index now keeps the newest 256 records (older
  snapshots stay in storage), is read and size-checked before the snapshot is
  uploaded, and is updated under a process-wide lock, so concurrent backups in
  one process no longer drop each other's records.
- `rullst-core` (`sqlite_path_from_url`, new in 13.1, never released): it
  turned `sqlite:////srv/app.db` into the relative `srv/app.db`, so
  `db:restore` wrote a file the server never opens. The path now comes from
  SQLx's own parsing (`file:` names as SQLite opens them), and a URL SQLx
  refuses is refused.
- `rullst-core` (`db:backup`, new in 13.1, never released): in development,
  `db:backup` with a cloud driver and no credentials printed "SQLite backup
  complete" after writing to the in-process offline mock; it now says that
  nothing was stored.
- `rullst-core` (Bunny Storage, new in 13.1, never released):
  `Storage::bunny_storage(zone, None)` did not compile (the type of `None`
  could not be inferred). `Storage::bunny_storage(zone)` now selects the
  default region and `Storage::bunny_storage_in(zone, region)` a named one.
- `rullst-core` (SQLite backups, new in 13.1, never released): a backup checks
  the snapshot's size from the staged file before reading it into memory.
- `rullst-core` (SQLite backups, new in 13.1, never released): the `VACUUM
  INTO` copy of the whole database was staged in the system temporary
  directory with mode `0644` (under the usual umask) for the duration of the
  upload, readable by every local user. Each run now stages in its own
  directory created with mode `0700` on Unix (on Windows it inherits the
  staging directory's access control list) and removes it when it ends;
  entries older than a day that a killed run left behind are removed by the
  next run.
- `rullst-core` (Bunny Storage, new in 13.1, never released): the `AccessKey`
  request header, which carries the zone password, was not marked sensitive,
  so `Debug` output of a request and HTTP/2 header compression could expose
  it. It is now marked sensitive, like the SigV4 headers.
- `rullst-core` (SQLite backups, new in 13.1, never released): entries of the
  backup index whose key is not a snapshot directly under the configured
  prefix are now skipped with a warning, so a tampered index can no longer
  make a backup delete, or `restore_latest` install, another object of the
  bucket.
- `rullst-studio` (`/studio/sql`, new in 13.1, never released): a statement of
  several lines drafted there, as an AI client usually writes it, could never
  be approved from a browser: the approval token was signed over LF line
  endings and the browser posts the hidden form field with CRLF, so the answer
  was always "Invalid or expired SQL approval token". `validate_read_only_sql`
  now returns the statement with LF line endings, and the token is signed and
  verified over that form.
- `rullst-studio` (`/studio/sql`, new in 13.1, never released): on MySQL and
  MariaDB every statement approved there failed with "Database rejected the
  read-only query". Studio sent `SET TRANSACTION READ ONLY` after `BEGIN`,
  which both servers refuse (error 1568). The transaction now starts with
  `START TRANSACTION READ ONLY`, and with `BEGIN READ ONLY` on PostgreSQL.
- `rullst-studio` (`/studio/sql`, new in 13.1, never released): the read-only
  guard could be passed with text it did not model. On SQLite, `SELECT 1 AS
  ["]; COMMIT; DELETE FROM users; SELECT 1 AS ["]` was approved, all four
  statements ran and the `DELETE` was committed: SQLite quotes identifiers
  with `[...]`, the guard read the `"` as the start of a string, SQLite had no
  read-only transaction and the failed rollback was ignored. Studio no longer
  relies on the guard alone. An approved statement now runs on a SQLite
  connection of its own, opened read-only with `PRAGMA query_only`, and on
  PostgreSQL, MySQL and MariaDB in a transaction that starts read-only, on a
  pooled connection that is closed afterwards instead of returning to the
  application's pool. Text containing `;` is refused before it reaches a
  database, SQLite and PostgreSQL receive the statement inside `SELECT * FROM
  (...) LIMIT 201`, and a rollback that fails answers `500`.
- `rullst-studio` (`/studio/sql`, new in 13.1, never released): the guard
  (`validate_read_only_sql`) now refuses what it does not model, so it refuses
  SQL it accepted before: a semicolon anywhere, inside a quoted literal too
  (one at the very end is still dropped); `[`, `]` and a backslash anywhere,
  inside a quoted literal too; a `$` that is not a numbered parameter such as
  `$1`; and control characters other than tab and line feed. Its refusals now
  say that a quoted identifier is accepted when a column or function is named
  like a keyword of its list (`replace`, `release`, `set`, …).
- `rullst-studio` (`/studio/sql`, new in 13.1, never released): with the
  default `sqlx::Any` pool, it answers `501` for an in-memory SQLite database
  (`sqlite::memory:`), which its own read-only connection cannot read; a
  database file is needed. It ran the statement on the application's
  connection before.
- `rullst-studio` (`/studio/sql`, new in 13.1, never released): `/studio/sql`
  bounds the work an approved statement does in the database, not only what
  the page shows. SQLite stops the statement after 5 seconds and PostgreSQL
  has `statement_timeout` set to 5 seconds; SQLite and PostgreSQL stop after
  201 rows, and MySQL and MariaDB cap a top-level `SELECT` without a `LIMIT`
  with `sql_select_limit`. MySQL and MariaDB get no server-side time limit:
  Studio stops waiting after 5 seconds and closes the connection.
- `rullst-supervision`: `SqliteSupervision::provision_authority` refused a new
  grant with `Capacity` while the store-wide grant limit was taken by grants
  that had already expired, and only the owning tenant's `purge_expired`
  removed those, so one tenant's expired grants blocked every other tenant. A
  new grant at the limit now first removes a bounded batch of expired grants
  in any tenant, as session and event admission already did; `authority`
  then returns `None` for a removed grant. Present since 13.0.0.
- `cargo-rullst upgrade`: tracked multiline `if`/`elif` conditions and local helper functions in JavaScript, TypeScript, and Python browser/smoke scripts for `V13-CSRF-TOKEN-COMPARED`, and resolved explicit `use super::Name;` / `use super::super::Name;` imports without glob imports for `V13-NON-EXHAUSTIVE-LITERAL` (`#841`).

### Security

- `rullst-security::rate_limit_middleware` now pairs its per-peer IPv4 / IPv6 `/64`
  window (120 requests/minute) with an aggregate IPv6 `/48` ceiling (480
  admitted requests/minute), preventing a client rotating `/64` subnets
  within a single `/48` allocation from exhausting the 16,384-entry identity
  table. A request is refused at the ceiling before its `/64` takes a slot in
  that table, and is counted against the `/48` only once its own `/64` limit
  admitted it, so one `/64` that keeps sending past its limit cannot use up
  the budget of its neighbours. This is a security exception to the
  compatibility policy and applies to every application that mounts this
  middleware, whatever `[app] behavior` says, because `rullst-security` reads
  no application configuration: every IPv6 client inside one `/48` now shares
  480 requests per minute. A `/48` is the prefix commonly delegated to a
  whole site, and an operator can number many unrelated subscribers out of
  one, so four `/64`s at their own limit use the budget up and the other
  clients of that prefix receive `429` until the window ends. The two numbers
  are not configurable. An application whose clients share large prefixes
  (a campus, a carrier, an IPv6 VPC) should build its own middleware on
  `RateLimiter::check` with the key and budget it needs, or use Core's
  configurable `rullst::rate_limit_middleware`, which keys per IPv4 address
  or IPv6 `/64` and has no `/48` ceiling.
- `rullst-ai`: the guardrail (`AiGuardrails`, used by every `AiClient` call, the
  built-in providers, RAG context selection and the reply check of
  `StatefulChat`) refuses a Markdown image that a renderer could load from a
  remote address in more texts. The text is now parsed with a CommonMark
  parser (`pulldown-cmark`, a new dependency of `rullst-ai`), as plain
  CommonMark, with the GitHub Flavored Markdown extensions and with every
  extension of that parser, and an image with a remote destination in any of
  these readings is refused. A second reader refuses too when it cannot
  classify an image's label or destination, and refuses any text that holds
  both an image and a link reference definition with a remote destination,
  whatever their labels. Code is no longer exempt: 13.0
  skipped images and link reference definitions that it read as code. This is
  deliberate and has a cost: a prompt, retrieved passage or reply that quotes
  a remote image as an example, such as
  `` `![alt](https://example.com/a.png)` ``, now fails with
  `AiError::BlockedByFirewall("data_exfiltration")`. An image whose label
  holds code, math, raw HTML, a nested link or an escaped bracket is refused
  when any link or image destination in the text is remote. Applications that
  render model replies or retrieved passages as Markdown should upgrade.
- `rullst-auth`: `get_app_key` and `parse_app_key_from_toml` read `app_key`
  or `key` from `Rullst.toml` only at the top level or under `[app]`. Before,
  a line `key = "..."` in any table (for example a search or mail provider's
  key) was taken as the application key when `APP_KEY` was not set in the
  process environment or `.env`, so a staging or production deployment
  sealed sessions with that unrelated value instead of failing with
  `AuthError::MissingAppKey`. A deployment that relied on such a line now
  fails to start with `MissingAppKey` in staging and production, and gets a
  development key elsewhere: set `APP_KEY`, or move the line to the top level
  or `[app]`. `get_app_key` logs a warning (without the value) when it
  ignores such a line. A `Rullst.toml` that is valid TOML is read with the
  TOML parser, so multi-line strings, inline tables and quoted table names
  cannot move a line into or out of `[app]`; in a file that does not parse,
  every table header other than `[app]` ends the application table. Keys at
  the top level or under `[app]` resolve exactly as before, so existing
  sessions stay readable. Present since 13.0.0.
- `rullst-connect`: `SqliteChallengeStore` could hand out a login challenge
  and keep it consumable. Outside a transaction its `DELETE … RETURNING`
  commits after it returned the row, and SQLx's SQLite driver discarded what
  followed the first row, so when the commit failed (beside a reader that
  holds a rollback-journal database past the busy timeout, or on a full disk)
  SQLite undid the delete while `remove`/`take` returned the challenge, and
  the same challenge could be taken again until it expired or was purged. The
  statement is now read to its end, so a failed commit returns
  `ChallengeError::StorageUnavailable("consume challenge")` and the challenge
  is consumed at most once. Replaying a callback this way still needs the
  victim's `HttpOnly` challenge cookie and an authorization code the provider
  accepts again. PostgreSQL and MySQL stores were not affected. Present since
  13.0.0.
- `rullst-core`: the Core WAF passed injection signatures in a JSON body that
  `serde_json::Value` cannot parse but a typed handler (`Json<T>`) still
  reads. Affected: 13.0.0 (earlier releases were not checked), in staging and
  production, on routes that take a JSON body. Such a body was inspected only as raw
  text, where a string written with JSON escapes (`\u003Cscript\u003E`,
  `\u0027 or \u00271\u0027=\u00271`) shows no signature, so adding one field
  that `Value` refuses and the handler ignores (`"n":1e999`, a lone
  surrogate escape, more than 128 nested levels) or a second document after
  the first let any SQL, script, shell or traversal signature through. The
  WAF now also reads every JSON string of such a body, decodes its escapes
  and inspects it; a body with a signature in a decoded string is refused
  with `403`. This applies under every `[app] behavior` setting, because
  compatibility does not override a security fix. A body without a signature
  is not affected, whether or not it is valid JSON. If a route must accept
  such text, list its exact path in `[security] waf_body_exempt_paths`. The
  WAF remains a backstop: parameterized SQL and output encoding are the
  defenses.
- **Dependencies (`lettre`):** Raised the minimum `lettre` dependency to `0.11.26` and updated `Cargo.lock` to resolve `RUSTSEC-2026-0665`, `RUSTSEC-2026-0666`, `RUSTSEC-2026-0667`, `RUSTSEC-2026-0668`, and `RUSTSEC-2026-0669`.
- A machine endpoint whose path has a `{name}` placeholder
  (`MachineEndpoint::bearer`, `verified_bearer`, `signed_webhook`,
  `address_token` or `mutual_tls`, for example on `/api/{tenant}/posts/{id}`)
  did not authenticate a request that put `.` or `..` in the placeholder's
  place, or an empty segment where another segment follows
  (`/api/./posts/7`, `/api/posts/..`, `/api//posts/7`). The policy treated
  such a request as an ordinary one, checked only for the browser CSRF token,
  which a client that is not a browser sets itself, while the router still
  dispatched it to the route's handler: the handler ran without the bearer
  token, webhook signature, address token or transport identity. 13.0.0 is
  affected, in every environment. A placeholder now matches exactly the
  segments the router binds to it, so these requests answer `401` without the
  credential. Routes without a placeholder were not affected. An application
  with a placeholder in a machine route should upgrade and review what those
  handlers accept: a handler that parses every placeholder (`Path<i32>`) or
  looks it up before acting refused such requests by itself; one where a
  placeholder only labels the request (a tenant, version or provider beside
  the real identifier, or the key of an upsert) could be called without its
  credential.
- `rullst-security`: `UserContext::is_owner_of`, and therefore
  `RbacGuard::authorize_owner_or_role` and
  `authorize_tenant_owner_or_role`, treated a context with an empty
  `user_id` as the owner of a resource whose owner identifier is empty (an
  unowned row read with `unwrap_or_default()`). An empty user identifier now
  owns nothing. This is a security exception to the compatibility policy: an
  application that relied on `is_owner_of("")` being `true` for an empty
  `user_id` gets `false`, and the two guards return `Forbidden` unless a
  role allows the request.
- `rullst-security`: the `LOGIN_JAIL_TRIGGERED` live event of `LoginGuard`
  (and of `RedisLoginGuard`, new in 13.1 and never released) held the login
  identity in clear, usually an account name or an e-mail address, and a
  password when one was typed into the wrong field; Studio and Nexus show
  these events, and an application can append them to a SIEM spool. The event
  now names the identity by the first 12 hexadecimal digits of its SHA-256
  digest (`Identity sha256:ff8d9819fc0e placed in a 900s jail …`), the digest
  in the guard's Redis key names. An identity that is an IP address is still
  the event's client address. Code that read the identity out of the event
  text finds the digest prefix instead.
- `rullst-security`: `DurableSiemSpool` opened its journal following a
  symbolic link planted after its file-type check, and created it with the
  process's default mode (usually readable by every local user), while
  `AuthenticatedSiemSpool` did neither. On Unix both now open the file
  without following a link in its last path component and create it with
  mode `0600`; the permissions of an existing spool file are not changed.
- `rullst-security`: `FieldEncryptor` copied the version field of an
  envelope it could not read into `VaultError::UnsupportedEnvelopeVersion`
  and its message. That field is not authenticated and has no length limit,
  so a value taken from a request could put line breaks or kilobytes of
  text into a log line. The variant is now returned only for a field of 1 to
  8 ASCII letters or digits (`v3`); any other unknown version field is
  `VaultError::InvalidEnvelope`, which repeats nothing. Code that matched
  `UnsupportedEnvelopeVersion` for arbitrary text in that field gets
  `InvalidEnvelope`.
- **Dependencies (`serde_json`):** Raised the minimum `serde_json` dependency to `1.0.157` and updated all workspace, fuzz, site, and firmware fixture lockfiles to resolve `RUSTSEC-2026-0649` and `RUSTSEC-2026-0650`.

## [13.0.0] - 2026-12-04

First stable release of the Rullst v13 line, publishing all twenty crates in
the synchronized release train. Its Rust library and CLI code is identical to
`13.0.0-rc.2` (evaluated across four applications and two repository example
blueprints with no runtime defects); the changes since `13.0.0-rc.2` are the
stable version bump, documentation and installation commands updated for
`13.0.0`, the InfinitePay credit-card validation note, and CI harness
adjustments for stable releases.

The [maturity tiers](https://github.com/Rullst/Rullst/blob/main/docs/src/maturity.md)
(Core and Extension) and the 13.x
[compatibility and support window](https://github.com/Rullst/Rullst/blob/main/docs/src/compatibility-policy.md#supported-release-window)
apply from this release. Upgrading from `13.0.0-rc.2` requires no code changes
([rc.2 to 13.0.0 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-rc2-application-to-1300));
applications on v12 or earlier v13 prereleases follow the checklists in the
[v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md).

### Known limitations

What Rullst does not do by design, and what depends on external services,
hardware or upstream releases, is on the
[Scope and limits](https://github.com/Rullst/Rullst/blob/main/docs/src/scope-and-limits.md)
page; the items below are specific to this release.

- Applications generated by v12 or v13 prereleases are not rewritten
  automatically. Follow the versioned checklists in the
  [v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md):
  an application on `13.0.0-rc.2` follows the
  [rc.2 to 13.0.0 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-rc2-application-to-1300);
  an application on `13.0.0-rc.1` follows the
  [rc.1 to rc.2 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-rc1-application-to-rc2)
  first; an application on `13.0.0-alpha.6` follows the
  [alpha.6 to rc.1 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha6-application-to-rc1)
  (including `cargo rullst upgrade --dry-run --from 13.0.0-alpha.5` so the
  five alpha.6 rules widened in rc.1 run); and earlier alphas follow their
  earlier checklists. Code generated before rc.1 keeps its behaviour unless
  updated manually (a Turso starter still writes to the local file when
  `TURSO_DATABASE_URL` is empty, billing code still selects the local fixture
  in staging, `make:oauth` code still reads the environment before `Server`
  starts, and a `make:controller` page keeps its inline styles).
- A project generated by `cargo rullst auth` or the SaaS starter before
  `13.0.0-rc.1` has no foreign key from `rullst_auth_sessions.user_id` to
  `users (id)`, so an account deleted with SQL keeps its session rows until
  they expire (30 days by default). Add the key as
  [accounts deleted with SQL](https://github.com/Rullst/Rullst/blob/main/docs/src/session-management.md#accounts-deleted-with-sql)
  describes; no upgrade rule reports it.
- The staging and production refusal covers the code that reads settings:
  the `Mail` facade, `AiClient::auto()` and the generated Turso, billing and
  sign-in code. Constructors that take their values from the caller
  (`StripeProvider::new`, the Connect providers, Bunny, SurrealDB, Scout,
  Redis data, and `rullst-ai` provider constructors when passed an end-user
  `mock_*` key, tracked in [#897](https://github.com/Rullst/Rullst/issues/897))
  still select the offline mock for an empty or `mock_*` value in every
  environment. `TursoOrm::init_from_env`, `TursoStore::connect`,
  `S3Credentials::from_env` and Studio's database URL cannot see the runtime
  environment and stay documented exceptions: the Turso helpers use a local
  SQLite file for an empty URL, and `S3Credentials::from_env` uses the offline
  mock when both AWS keys are unset, in production too. An application that
  calls them must refuse an empty value in production itself; a `rullst-media`
  store opened with `StoreConfig::production` refuses the offline mock. Making
  them refuse is planned for 13.1
  ([#835](https://github.com/Rullst/Rullst/issues/835)).
- Early reads of the global configuration: a `&'static RullstConfig` that
  `RullstConfig::global()` returned before `Server` started keeps the
  defaults; only later reads see the configuration `Server` installs, and a
  configuration set explicitly with `set_global` before `Server` starts stays
  global (with a warning when it differs from `Rullst.toml`). Under
  `cargo rullst dev` hot reload, the router dynamic library carries its own
  copy of Rullst's statics, which reads defaults in development.
  `rullst::config::project_environment()` and the build-time Studio and Nexus
  checks read `./.env` and `./Rullst.toml` from the working directory, as
  `Server` does.
- Without `RULLST_ENV` (or `APP_ENV`, or `[app] env`) an application runs as
  development, where the WAF only reports and `Strict-Transport-Security` is
  sent only over HTTPS. A release build on a non-loopback address logs a
  warning about it, but still starts (refusing without `RULLST_ENV` via a
  behavior version is planned for 13.1,
  [#834](https://github.com/Rullst/Rullst/issues/834)).
- The loopback checks of the local Studio and a loopback Nexus refuse only
  the listed forwarding headers (`Forwarded`, `X-Forwarded-For`,
  `X-Forwarded-Host`, `X-Forwarded-Proto`, `X-Forwarded-Server`,
  `X-Real-IP`, `Via`, `CF-Connecting-IP`, `True-Client-IP`; not
  `X-Forwarded-Port`, `X-Forwarded-Prefix` or `X-Client-IP`), and Studio's
  session cookie on `127.0.0.1` is shared across ports on the same host;
  never publish local Studio or a loopback Nexus through a proxy or tunnel.
- Providers: CI exercises every payment, video, OAuth, mail and AI provider
  against local mocks, fixtures and test servers. Microsoft, Apple, Auth0,
  AWS Cognito, Facebook, X, Discord, LinkedIn and generic OpenID Connect
  sign-in, OpenAI, Anthropic Claude, DeepSeek and Ollama, AWS SES and
  SendPulse, and the S3/R2 adapter of `rullst-media` have never run against
  a real account; Turso, Meilisearch, SurrealDB, Redis, MySQL and pgvector
  ran only against local containers. Tracking issue
  [#801](https://github.com/Rullst/Rullst/issues/801) lists the runs that
  would validate them, apart from Apple sign-in. The InfinitePay payment
  method, instalments and per-checkout notification URL added in alpha.6 are
  tested against local fixtures only.
- No external security audit has been completed. One maintainer reviews
  changes, and AI-assisted review and automated checks are not independent
  human review
  ([assurance case](https://github.com/Rullst/Rullst/blob/main/docs/src/assurance-case.md)).
- `RUSTSEC-2026-0459`: every SQLite feature still bundles SQLite 3.53
  through `libsqlite3-sys` 0.37.0, because `sqlx-sqlite` 0.9.0 does not
  accept the fixed 0.39; the exception expires on 2027-01-28. Do not open
  SQLite files that a less trusted party can write
  ([Security Advisory Exceptions](https://github.com/Rullst/Rullst/blob/main/docs/src/security-advisory-exceptions.md)).
- `html!` renders `attr={None}` as an empty attribute (`attr=""`) instead of
  leaving it out, so `disabled={None}` or `selected={None}` turns the
  attribute on ([#846](https://github.com/Rullst/Rullst/issues/846), planned
  for 13.1). Write a boolean attribute as a conditional attribute
  (`disabled?={flag}`), and an optional value as `title?={maybe_title}`.
- Known CLI upgrade-tooling UX caveats carried from `13.0.0-rc.2`: when
  `cargo rullst upgrade` finds 0 source findings on an `rc.1`+ project, the
  terminal summary omits the `Migration guide:` line (it still appears in
  `--report`); and `V13-AUTH-SESSION-EPOCH-CALLS`'s short message refers to
  "the guarded transition below", which neither terminal output nor `--report`
  prints (the transition is described in step 16 of the `alpha.5` → `alpha.6`
  checklist in [the v13 migration guide](docs/src/migration-v13.md)).
- Mutation testing and verification carry the same coverage boundaries recorded
  in `13.0.0-rc.2` and
  [mutation-testing.md](https://github.com/Rullst/Rullst/blob/main/docs/src/mutation-testing.md#campaign-status)
  (and `cargo-semver-checks` establishes its 13.x baseline once `13.0.0` is
  published; until then `.github/public-api/` tracks every crate's documented
  public API, unchanged in Rust code since `13.0.0-rc.2`).

### Changed

- Updated the website (`rullst.win` landing and comparison pages in English and Brazilian Portuguese) and payment documentation to note that the `rullst-capital` InfinitePay adapter has been validated with both a real Pix payment (in the 13.0.0-alpha.5 acceptance run) and a real credit card payment (in a test application).

## [13.0.0-rc.2] - 2026-11-29

Second release candidate for 13.0.0, for evaluation. It fixes two defects
found in 13.0.0-rc.1:

- **A configuration read before `Server` starts** no longer fixes the
  global configuration to its defaults. Code that called
  `RullstConfig::global()` early (for example from code the router calls
  while it is built, as code generated before rc.1 did) kept the defaults,
  and every later read missed `[app] env` and the other `Rullst.toml`
  settings without a message. `Server` now replaces those defaults with its
  configuration and logs a warning that names the early read when the two
  differ ([#858](https://github.com/Rullst/Rullst/issues/858)).
- **The build-time checks of the local Studio and a loopback Nexus** read
  the environment from the process only, while their per-request checks
  also read `.env` and `[app] env`, so a debug build whose `.env` or
  `Rullst.toml` said production could build the credential-free loopback
  policy. They now resolve the environment as `Server` does, through the new
  `rullst::config::project_environment()`
  ([#860](https://github.com/Rullst/Rullst/issues/860)).

Upgrading the maintainer's applications to rc.1 also found three problems in
the upgrade tooling and its guide, fixed here: a must-change false positive
that stopped `cargo rullst upgrade`
([#894](https://github.com/Rullst/Rullst/issues/894)),
`V13-CSRF-STATIC-PREFIXES` ignoring the project's `Rullst.toml`
([#895](https://github.com/Rullst/Rullst/issues/895)), and a checklist that
never ran the rules rc.1 widened
([#896](https://github.com/Rullst/Rullst/issues/896)).

It also carries the Nexus AI setup text (provider keys go in the process
environment, not `.env`), clearer upgrade and loopback-refusal messages
reported by the applications upgraded to rc.1, tests for the mutants the
rc.1 campaigns left, a "How Rullst is verified" page, and website
corrections found by a review of rullst.win and the comparison page.

The release still has twenty packages. Pin `=13.0.0-rc.2`. An application on
rc.1 follows the
[rc.1 to rc.2 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-rc1-application-to-rc2): it needs
no code change unless one of the behaviour changes below applies to it.
`cargo rullst upgrade` has no rule for rc.2 and now links an application on
a release candidate to that checklist. An application on alpha.6 follows the
[alpha.6 to rc.1 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha6-application-to-rc1)
first.

**Behaviour changes:** `RullstConfig::set_global` now succeeds over defaults
that an early `global()` read installed (it returned `Err` before), and
`Server` logs a warning when the configuration handed out earlier, or one set
earlier with `set_global` or by an earlier `Server`, differs from its own. In
a debug build whose `RULLST_ENV` or `APP_ENV` is staging, production or
invalid only in `.env` or `[app] env`, or whose `.env` or `Rullst.toml` is
malformed when the resolution has to read it, the local Studio and an
explicit loopback Nexus policy now fail to build with
`LocalAccessRequiresDebugBuild`, as they already did for the process
variables. In that build `NexusAuthPolicy::local_development_or_basic_from_env()`
(what `cargo rullst add nexus` generates) requires `NEXUS_ADMIN_USERNAME` and
`NEXUS_ADMIN_PASSWORD`, so start-up stops without them, and Basic Auth then
refuses requests without verified TLS; `local_development_or_application()`
(the SaaS starter) uses the application's sign-in instead of loopback
access. Nothing that compiled with rc.1 stops compiling.

### Known limitations

What Rullst does not do by design, and what depends on external services,
hardware or upstream releases, is on the
[Scope and limits](https://github.com/Rullst/Rullst/blob/main/docs/src/scope-and-limits.md)
page; the items below are specific to this release.

- Applications generated by earlier prereleases are not changed
  automatically. An application on rc.1 follows the
  [rc.1 to rc.2 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-rc1-application-to-rc2),
  which `cargo rullst upgrade` links for an application on 13.0.0-rc.1 or a
  later release candidate. An application on alpha.6 follows the
  [alpha.6 to rc.1 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha6-application-to-rc1),
  which `cargo rullst upgrade` links for an application on alpha.6 (and beta
  prereleases); an application on alpha.5 or earlier follows the
  earlier checklists first, and the known limitations of 13.0.0-alpha.6
  (dates and times, messaging schedules, the Studio project list, the WAL
  journal, the Caddyfile) apply to that part of its upgrade. On an alpha.6
  project the CLI applies only the three rules introduced in rc.1: the
  five alpha.6 rules that rc.1 widened (`V13-CSRF-TOKEN-COMPARED`,
  `V13-CSRF-COOKIE-IN-PAGE`, `V13-CSRF-STATIC-PREFIXES`,
  `V13-AUTH-SESSION-REGISTRY`, `V13-NON-EXHAUSTIVE-LITERAL`) run on it only
  with `cargo rullst upgrade --dry-run --from 13.0.0-alpha.5`, which step 2
  of the alpha.6 to rc.1 checklist runs since this release. No rule locates the run-time changes listed
  under Behaviour changes or under rc.1's Breaking. Code generated before
  rc.1 keeps its behaviour: a Turso starter still writes to the local file
  when `TURSO_DATABASE_URL` is empty, billing code still selects the local
  fixture in staging, `make:oauth` code still reads the environment before
  `Server` starts (see the item on early reads below), and a
  `make:controller` page keeps its inline styles.
- A project generated by `cargo rullst auth` or the SaaS starter before
  rc.1 has no foreign key from `rullst_auth_sessions.user_id` to
  `users (id)`, so an account deleted with SQL (a retention job, a deletion
  request) keeps its session rows, with the browser and platform family and
  the sign-in times, until they expire (30 days by default). Add the key as
  [accounts deleted with SQL](https://github.com/Rullst/Rullst/blob/main/docs/src/session-management.md#accounts-deleted-with-sql)
  describes; on SQLite that recreates the table and signs everyone out once.
  No upgrade rule reports it.
- The staging and production refusal covers the code that reads settings:
  the `Mail` facade, `AiClient::auto()` and the generated Turso, billing and
  sign-in code. Constructors that take their values from the caller
  (`StripeProvider::new`, the Connect providers, Bunny, SurrealDB, Scout,
  Redis data) still select the offline mock for an empty value in every
  environment. `TursoOrm::init_from_env`, `TursoStore::connect`,
  `S3Credentials::from_env` and Studio's database URL cannot see the runtime
  environment and stay documented exceptions: the Turso helpers use a local
  SQLite file for an empty URL, and `S3Credentials::from_env` the offline
  mock when both AWS keys are unset, in production too. An application that
  calls them refuses an empty value in production itself; a `rullst-media`
  store opened with `StoreConfig::production` refuses the offline mock.
  Making them refuse is planned for 13.1
  ([#835](https://github.com/Rullst/Rullst/issues/835)).
  `.github/check-fail-closed.py` catches an unreviewed fallback only when it
  matches its known patterns, and cannot see an environment resolved in
  another file.
- Early reads of the global configuration: a `&'static RullstConfig` that
  `RullstConfig::global()` returned before `Server` started keeps the
  defaults; only later reads see the configuration `Server` installs, and a
  configuration set explicitly with `set_global` before `Server` starts
  stays global (with a warning when it differs from `Rullst.toml`). Code
  that `make:oauth` generated before rc.1 makes its start-up checks before
  `Server` starts, so they still take a staging or production environment
  set only in `.env` or `[app] env` for development and accept `mock_`
  credentials. Copy the `environment()` helper of a newly generated
  `src/controllers/oauth/mod.rs`, and read the global configuration only
  after `Server` starts. The warning `Server` logs names
  `RullstConfig::global()`, not the code that called it, and compares the
  `Rullst.toml` values only: an early read whose outcome depended on an
  environment set in the process or `.env` (the case of that older
  `make:oauth` code) logs nothing. Under `cargo rullst dev` hot reload the
  application's router is loaded from a dynamic library that carries its own
  copy of Rullst's statics, which no `Server` sets, so application code in it
  reads the default global configuration; this predates rc.2, affects
  development only and was found by reading the code, not by running it.
  The end-to-end test starts a `Server` after an early read in its own
  process; `Server::load_config`, which installs the configuration, is
  excluded from mutation testing.
- `rullst::config::project_environment()` and the build-time Studio and
  Nexus checks read `./.env` and `./Rullst.toml` from the working directory,
  as `Server` does; a process started from another directory resolves
  without them.
- The access-log layer that writes the lines of refused requests runs on
  every request while the access log is on (one more middleware; nothing
  with `RULLST_ACCESS_LOG=off`). Its own cost was not measured: the
  generated-stack throughput job on `main` passed its budget after it, with
  the Blank stack at 0.575 of the minimal stack's requests per second
  ([run 44981955082](https://github.com/Rullst/Rullst/actions/runs/44981955082)),
  against 0.528 and 0.782 in the two runs before it on shared runners, so
  these runs do not isolate the layer's cost.
- The loopback checks of the local Studio and a loopback Nexus refuse only
  the listed forwarding headers (`Forwarded`, `X-Forwarded-For`,
  `X-Forwarded-Host`, `X-Forwarded-Proto`, `X-Forwarded-Server`,
  `X-Real-IP`, `Via`, `CF-Connecting-IP`, `True-Client-IP`; not
  `X-Forwarded-Port`, `X-Forwarded-Prefix` or `X-Client-IP`), so a forwarder
  on the same machine that adds none of them and speaks HTTP/1.1 still
  looks like a local browser: never publish them through a proxy or tunnel.
  Anyone who can read the address the standalone Studio prints can use it
  until it restarts. Its session cookie carries the key, and browsers send
  it to every other server on `127.0.0.1` they visit (cookies are not kept
  apart by port), including one another account of the machine runs, which
  can then use Studio.
- Without `RULLST_ENV` (or `APP_ENV`, or `[app] env`) an application runs as
  development, where the WAF only reports and `Strict-Transport-Security` is
  sent only over HTTPS. A release build on a non-loopback address logs a
  warning about it, but it still starts.
- Providers: CI exercises every payment, video, OAuth, mail and AI provider
  against local mocks, fixtures and test servers. Microsoft, Apple, Auth0,
  AWS Cognito, Facebook, X, Discord, LinkedIn and generic OpenID Connect
  sign-in, OpenAI, Anthropic Claude, DeepSeek and Ollama, AWS SES and
  SendPulse, and the S3/R2 adapter of `rullst-media` have never run against
  a real account; Turso, Meilisearch, SurrealDB, Redis, MySQL and pgvector
  ran only against local containers. The tracking issue
  [#801](https://github.com/Rullst/Rullst/issues/801) lists the runs that
  would validate them, apart from Apple sign-in. The InfinitePay payment
  method, instalments and per-checkout notification URL added in alpha.6 are
  tested against local fixtures only.
- No external security audit has been completed. One maintainer reviews
  changes, and AI-assisted review and automated checks are not independent
  human review
  ([assurance case](https://github.com/Rullst/Rullst/blob/main/docs/src/assurance-case.md)).
- `RUSTSEC-2026-0459`: every SQLite feature still bundles SQLite 3.53
  through `libsqlite3-sys` 0.37.0, because `sqlx-sqlite` 0.9.0 does not
  accept the fixed 0.39; the exception expires on 2027-01-28. Do not open
  SQLite files that a less trusted party can write (Scope and limits,
  [Security Advisory Exceptions](https://github.com/Rullst/Rullst/blob/main/docs/src/security-advisory-exceptions.md)).
- Mutation testing: the 28 targeted cargo-mutants campaigns of 22 November
  2026 (maintainer's fork, files changed since alpha.6, at `a0ee8c3f`) were
  analysed after rc.1. Ten `cargo-rullst` campaigns had run with the wrong
  inputs and measured nothing; re-run, their files had 732 mutants: 579
  caught, 6 timeouts and 98 missed (94 distinct). 80 of the missed now have
  a test and none pointed to a defect in production code
  ([#872](https://github.com/Rullst/Rullst/pull/872)). The re-measurement on
  that PR's head left 21 missed mutants (3 in the 250,000-entry source-walk
  bound of `rules.rs`, 1 in `files/script_tokens.rs`, 17 token-skip mutants
  in `files/csrf_scripts.rs`) and 6 timeouts (infinite-loop mutants in
  `script_tokens.rs`), which the PR classifies as equivalent or
  unobservable; they are not yet listed under Accepted equivalent mutants.
  Three files (`rules/catalog.rs`, `rullst-iot/src/lib.rs`,
  `rullst-privacy/src/lib.rs`) have no mutants. The changes merged after
  `a0ee8c3f`, rc.2's included, were in no campaign: the pull-request gate
  mutated the lines they touch in the library crates, except functions
  marked `mutants::skip` (such as `Server::load_config`), and in the
  `cargo-rullst` files listed in `.github/mutants-pr-cli.txt`, and the other
  `cargo-rullst` files were tested but not mutated. The
  [campaign status](https://github.com/Rullst/Rullst/blob/main/docs/src/mutation-testing.md#campaign-status)
  still records the alpha.6 campaigns, and their gaps remain: 30
  `cargo-rullst` mutants from its first campaign, the CLI's frontend toolkit
  and parts of `footprint` outside the gate, one unresolved `rullst-orm`
  mutant and 17 timeouts, 29 `rullst-capital` mutants reachable only through
  a live Stripe response and three `rullst-ai` mutants reachable only through
  a live HTTPS origin.
- `html!` renders `attr={None}` as an empty attribute (`attr=""`) instead of
  leaving it out, so `disabled={None}` or `selected={None}` turns the
  attribute on ([#846](https://github.com/Rullst/Rullst/issues/846), planned
  for 13.1). Write a boolean attribute as a conditional attribute
  (`disabled?={flag}`), and an optional value as `title?={maybe_title}`.
- The start-up retry of the Labs, Media, Supervision and Privacy SQLite
  stores, of `SqliteBroker::connect` and of `WebhookOutbox::open` is tested
  with a file held under SQLite's exclusive lock; the disk stall that first
  made the stores fail on hosted Windows runners is not reproduced, and a
  lock or stall that outlasts all three attempts ends the call with a
  timeout error.
- The first-build times in the alpha.6 notes (about 54 s for the SQLite
  Blank starter and 81 s for SaaS on a hosted runner) were measured with the
  alpha.6 source and not repeated for rc.1 or rc.2.
- cargo-semver-checks has no 13.x baseline until 13.0.0 is published; until
  then the public API listings in `.github/public-api/` are the only check of
  API changes between prereleases. This release changes the listing of
  `rullst-core`: it adds `config::project_environment()` and `PartialEq` for
  `RullstConfig`, `AppConfig`, `DatabaseConfig`, `SecurityConfig` and
  `StorageConfig`.

### Added

- The documentation has a page, in English and Brazilian Portuguese, on how Rullst is verified and what that verification does not prove: the checks that run before a release (the maintainer's applications, mutation testing, fuzzing, Miri, Kani, the sanitizers, property tests, CodeQL, OWASP ZAP, the dependency audit and the release admission), the evidence each leaves, and what they do not show (no external security review, no automated test against a live provider account, one maintainer). `scope-and-limits.md` and the README link to it.
- `rullst::config::project_environment()` resolves the runtime environment of the working
  directory as `Server` does (process `RULLST_ENV`, then `APP_ENV`, then either one from
  `.env`, then `[app] env`) without a `Server`, for code that decides while building a router.

### Changed

- `cargo rullst upgrade` links an application on a 13.0 release candidate to the new
  "Upgrading an rc.1 application to rc.2" checklist of the migration guide, instead of the
  alpha.6 to rc.1 one.
- The `V13-AUTH-SESSION-EPOCH-CALLS` upgrade finding now says that a `decrypt_session_claims` call reached only for cookies that are not registry cookies, the transition the migration guide recommends, fails nothing at run time and is removed once the epoch cookies have expired (30 days by default). The alpha.6 to rc.1 checklist and the upgrade section of the migration guide now tell the reader to search the repository for the previous version string and list the usual places (CI files that install `cargo-rullst`, README badges, deployment documentation, and kits or generated projects that embed a Rullst manifest and lockfile). The `StudioBuildError::LocalAccessRequiresDebugBuild` and `NexusBuildError::LocalAccessRequiresDebugBuild` messages now name both conditions, a debug build and a development or test environment, instead of blaming the build when the environment is the cause.
- The website (rullst.win, English and Brazilian Portuguese) frames Rullst as an open-source Rust framework suite on its first screen, shows the live applications made with Rullst right after it, explains in plain words what the Performance numbers mean for a real application (including the throughput cost of the security layers that are on by default, where Rullst is behind Axum and what 13.1 targets), links the integration validation issue #801 and the Discord community from Integrations and the README, and links the comparison page from the landing. The comparison page takes the landing's design and states, for each topic, what Rullst, Loco and Topcoat chose with the advantage and the cost of each choice, checked against `loco-rs 1.3.1` and `topcoat 0.12.1` on 25 November 2026; its Deployment guidance now says that CI tests the generated deployment on x86_64 only while the maintainer's production applications run on an Arm machine.
- The comparison pages (`/compare/`, `/pt-br/comparar/`) and the landing
  page's Performance explanation now explain Rullst's practical advantages
  and the Axum benchmark baseline in plain language across all eleven topics,
  the "Choose Rullst when" card and the benchmark reading notes, while
  keeping the same verified facts, versions and trade-offs.

### Fixed

- `RullstConfig::global()` read before `Server` starts (as code generated before 13.0.0-rc.1 did)
  returned the defaults and kept them, so `[app] env` and every other `Rullst.toml`
  setting read afterwards was lost without a message. `Server` now replaces those
  defaults with the loaded configuration, so later reads see it, and logs a warning that
  names the early read when the two differ. It also warns when an earlier
  `RullstConfig::set_global` installed a configuration that differs from `Rullst.toml`
  (that one stays global). The configuration structs now implement `PartialEq`.
- `LocalStudioAccess::protect_router` and the loopback `NexusAuthPolicy` checked the
  environment at build time from the process `RULLST_ENV` and `APP_ENV` only, while their
  per-request checks also honoured `.env` and `[app] env`. An application that sets
  `RULLST_ENV=production` in `.env` or `Rullst.toml` could therefore build the
  credential-free loopback policy in a debug build. Both now resolve the environment as
  `Server` does, and refuse for staging, production, an invalid value or a malformed or
  unreadable `.env` or `Rullst.toml` that the resolution has to read.
- Nexus's AI setup answer, its chat page and its suggested prompt told the reader to put
  provider keys in `.env`, but `AutoAiConfig` reads them from the process environment only
  (`Server` and `cargo rullst dev` do not load `.env` into the process), so a key written
  there was never used. The text now says to set the variables in the environment of the
  process that runs the application.
- The website (rullst.win, English and Brazilian Portuguese) no longer calls
  13.0.0-rc.1 "not yet released" and gives its publication date, 26 November
  2026. It no longer counts the access log among the layers whose cost the
  benchmark measures: the access log is on by default, but Rullst/Benchmarks
  turns per-request logging off for every implementation. It describes the
  gap between the two Rullst rows as roughly the cost of `Server`'s
  production stack, `Server` itself included, and says that since rc.1
  Rullst's pool pings a PostgreSQL connection only after 500 ms idle while
  the Axum reference pings on every acquisition. The footer's "Benchmarks"
  link opens the cross-framework results; the microbenchmark history has its
  own link. The comparison page, checked again on 27 November 2026, adds Loco
  1.3's database and Redis session stores and its other default middleware,
  says how `loco new` picks a template and what Loco's CI does with the
  generated Docker image, narrows what Topcoat lacks to user accounts,
  password handling and a built-in health endpoint, and updates the GitHub
  star counts.
- `cargo rullst upgrade` reported `V13-CAPITAL-INVOICE-JIFF-DATE` (and
  `V13-LOCALE-JIFF-DATES`) as must-change for code that passes a jiff value
  read from a field followed by a call, such as
  `charge.paid_at.unwrap_or_else(Timestamp::now)` where `Charge` is declared
  in another file. A must-change finding cannot be marked reviewed, so the
  false positive stopped the upgrade unless `--keep-on-failure` was passed. A
  read of a field the file does not declare as chrono is now left alone also
  when it is followed by `?`, `.clone()`, `.to_owned()`, `.cloned()`,
  `.copied()`, `.unwrap()`, `.expect(..)`, `.unwrap_or_default()`, or an
  `.unwrap_or(..)` or `.unwrap_or_else(..)` whose fallback is not chrono, as a
  bare field read already was. A fallback is not chrono when it holds no
  chrono value, names no chrono type and is not a function of the file that
  returns one; a closure counts only when its body holds a jiff value (`||
  Timestamp::now()`). A chrono fallback (`.unwrap_or_else(Utc::now)`,
  `.unwrap_or_else(|| Local::now().date_naive())`, or
  `.unwrap_or_else(now_utc)` when the file declares `fn now_utc() ->
  DateTime<Utc>`), a chrono field of a struct the file declares and other
  chrono values are still reported
  ([#894](https://github.com/Rullst/Rullst/issues/894)).
- `cargo rullst upgrade` reported `V13-CSRF-STATIC-PREFIXES` for routes and
  file services that the project's `Rullst.toml` already exempts: it compared
  their paths with Core's default `csrf_static_prefixes` and
  `csrf_static_paths`, not with the `[security]` lists `Server` reads, so a
  project that had followed the rule's own advice got a finding for each route
  below its `/assets/` prefix or listed in `csrf_static_paths`. The rule now
  reads both lists from `Rullst.toml` as `Server` does (a missing key keeps
  its default, a list replaces it) and leaves out the paths they cover, a
  `nest_service` only below a prefix (an exact path, even the mount point,
  matches none of its files). Paths are compared as written, without the
  prefix of an enclosing `.nest(..)`. Without a `Rullst.toml` it uses the
  defaults, as before; a `Rullst.toml` that `Server` refuses to load (it does
  not parse, or its `[security]` settings are invalid) keeps the defaults, and
  each finding then says why. Its message no longer says that the router
  serves files when the route's handler renders the response
  ([#895](https://github.com/Rullst/Rullst/issues/895)).
- The alpha.6 to rc.1 checklist of the migration guide ran `cargo rullst
  upgrade --dry-run` with the project's version (or `--from 13.0.0-alpha.6`),
  which applies only the three rules introduced in rc.1, so an application
  that followed it never ran the wider checks of the five alpha.6 rules that
  rc.1 widened (`V13-CSRF-TOKEN-COMPARED`, `V13-CSRF-COOKIE-IN-PAGE`,
  `V13-CSRF-STATIC-PREFIXES`, `V13-AUTH-SESSION-REGISTRY`,
  `V13-NON-EXHAUSTIVE-LITERAL`). Step 2 now also runs `cargo rullst upgrade
  --dry-run --from 13.0.0-alpha.5`, names those rules and the two that rc.1
  narrowed (`V13-LOCALE-JIFF-DATES`, `V13-CAPITAL-INVOICE-JIFF-DATE`), and
  says how to mark findings the alpha.6 upgrade already handled with
  `rullst-upgrade: reviewed <CODE>`; the rc.1 to rc.2 checklist tells an
  application upgraded without it to run it. The warning that `cargo rullst
  upgrade` prints for a project already on the target version now ends, for
  13.0.0-rc.1 and later, by saying that these rules need `--from
  13.0.0-alpha.5` or earlier. Both checklists' verification steps now say to
  run `cargo rullst generate:ai-context` and its `--check`, because `cargo
  rullst upgrade` leaves `.llms.txt` and `.rullst/context-map.json` at the
  previous versions, and step 4 says that an unset `MAIL_HOST` still means
  `127.0.0.1` with no configuration error, while an empty one is refused in
  staging and production
  ([#896](https://github.com/Rullst/Rullst/issues/896)).

### Security

- Updated `curve25519-dalek` to `5.1.0` across the workspace, fuzz and IoT fixture lockfiles to address `RUSTSEC-2026-0620` ([#903](https://github.com/Rullst/Rullst/issues/903)).

## [13.0.0-rc.1] - 2026-11-24

First release candidate for 13.0.0, for evaluation. It carries the fixes
reported by the applications upgraded to 13.0.0-alpha.6 and by an independent
review of what the documentation claims, and the changes the maintainer
approved one by one after the alpha.6 feature and public API freeze:

- **No silent mock in staging and production:** where an empty or missing
  setting selected an offline mock, staging and production now return a
  configuration error: `AiClient::auto()` with no AI provider, an AI chain
  with a `mock_*` provider behind a live one, the `Mail` facade with an empty
  Resend, SendPulse, SES proxy or SMTP setting, newly generated Turso
  starters without `TURSO_DATABASE_URL` and newly generated billing code
  without its keys in staging. Staging and production are resolved as
  `Server` resolves them (the process `RULLST_ENV`, then `APP_ENV`, then
  `.env`, then `[app] env` in `Rullst.toml`), which `AiClient::auto()`, the
  Turso starter and the code `make:oauth` generates now also do. Only an
  explicit `mock_*` value selects the mock there, and a CI check fails on an
  unclassified offline fallback that matches its known patterns. Constructors
  that take their values from the caller and four helpers keep their
  fallback (see Known limitations).
- **Security:** the standalone Studio answers only the browser that opened
  the address it prints with a random launch key; the local Studio and a
  loopback Nexus refuse forwarded requests, HTTP/1.0 and staging or
  production; `GraphQuery::read_only` accepts only an allowlisted SurrealDB
  read grammar; and the `rullst-connect` Axum examples verify the OAuth state
  with PKCE and the OIDC nonce and escape profile fields.
- **From the applications upgraded to alpha.6 and the review:** requests
  that `Server`'s own layers refuse (CSRF, WAF, rate limiter, Traffic
  Shield, lifecycle, machine endpoints) get an access-log line; the session
  table that `cargo rullst auth` and the SaaS starter generate deletes an
  account's sessions with it; a release build running as development or
  test on a non-loopback address logs a warning; the migration guide has an
  alpha.6 to rc.1 checklist, which `cargo rullst upgrade` links;
  `cargo rullst upgrade` warns when the target's own rules did not run, gains
  `--from <VERSION>` and finds what five alpha.6 rules missed
  (`V13-CSRF-TOKEN-COMPARED`, `V13-CSRF-COOKIE-IN-PAGE`,
  `V13-CSRF-STATIC-PREFIXES`, `V13-AUTH-SESSION-REGISTRY`,
  `V13-NON-EXHAUSTIVE-LITERAL`), while two (`V13-LOCALE-JIFF-DATES`,
  `V13-CAPITAL-INVOICE-JIFF-DATE`) no longer report jiff values; the page of
  `make:controller` passes the default CSP; the Resend and SendPulse mocks
  refuse what live delivery refuses; and the OpenAI-compatible adapter has a
  five-second connect deadline.
- **Approved after the freeze:** `rullst-iot` drops the
  `experimental-simulators` feature and its fixtures, and `rullst-labs`
  renames `ExecutionProfile::LinuxExperimental` to `PinnedRunner` and
  `ResultEvidence::Experimental` to `SignedReceipt`, keeping their stored
  form (both breaking); PostgreSQL and MySQL pools ping a connection before
  handing it out only after 500 ms idle; and the legacy `oauth_state`
  session key of `rullst-connect` is deprecated and logs a warning.
- **Documentation and policy:** no Experimental tier (every package is Core
  or Extension, and the documentation says what each part is tested
  against), a "Reporting problems" section in every crate and an issue form,
  the rules that keep 13.x compatible, security fixes for 1 to 3 months of
  13.x after a 14.0.0, the claims the review found unsupported corrected, a
  robotics and IoT classroom guide, and a website generated with Rullst's
  own `html!`.

The release still has twenty packages. Pin `=13.0.0-rc.1`. Upgrade steps are
in the
[v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha6-application-to-rc1).

**Breaking:** code that enables the `experimental-simulators` feature of
`rullst-iot` or uses `SimulatedHsmDevice`, `SimulatedHsmProfile`,
`SimulatedPqcFixture` or `SimulatedMqttPayloadFormatter`, or that names
`ExecutionProfile::LinuxExperimental` or `ResultEvidence::Experimental`, no
longer compiles. At run time, staging and production return a configuration
error where an empty AI or mail setting selected an offline mock;
`GraphQuery::read_only` refuses a query outside its read grammar (such as
`OPTIONAL MATCH`, `DISTINCT`, a function call or a caller-provided `LIMIT`)
with `PolyglotError::InvalidIdentifier`; the local Studio and a loopback
Nexus refuse requests that carry a forwarding header, use HTTP/1.0 or reach
a `Server` running as staging or production, and their policy fails to
build with `LocalAccessRequiresDebugBuild` in a debug build whose
`RULLST_ENV` or `APP_ENV` is staging, production or invalid; the standalone
Studio answers `403` until the address it printed at start-up is opened;
the access log has a line for each request a framework layer refused; and a
pooled PostgreSQL or MySQL connection that dies less than 500 ms after its
release fails its next query. `cargo rullst upgrade` has 3 rules for rc.1,
2 of them must-change (`V13-IOT-SIMULATORS-REMOVED`,
`V13-LABS-VARIANTS-RENAMED`).

### Known limitations

What Rullst does not do by design, and what depends on external services,
hardware or upstream releases, is on the
[Scope and limits](https://github.com/Rullst/Rullst/blob/main/docs/src/scope-and-limits.md)
page; the items below are specific to this release.

- Applications generated by earlier prereleases are not changed
  automatically. Follow the
  [alpha.6 to rc.1 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha6-application-to-rc1),
  which `cargo rullst upgrade` links for an application on alpha.6 or a
  later 13.0 prerelease; an application on alpha.5 or earlier follows the
  earlier checklists first, and the known limitations of 13.0.0-alpha.6
  (dates and times, messaging schedules, the Studio project list, the WAL
  journal, the Caddyfile) apply to that part of its upgrade. On an alpha.6
  project the rc.1 CLI applies only the three rules introduced in rc.1: the
  five alpha.6 rules this release widened (`V13-CSRF-TOKEN-COMPARED`,
  `V13-CSRF-COOKIE-IN-PAGE`, `V13-CSRF-STATIC-PREFIXES`,
  `V13-AUTH-SESSION-REGISTRY`, `V13-NON-EXHAUSTIVE-LITERAL`) run on it only
  with `cargo rullst upgrade --dry-run --from 13.0.0-alpha.5`, which the
  checklist does not mention. No rule locates the run-time changes listed
  under Breaking. Code generated before rc.1 keeps its behaviour: a Turso
  starter still writes to the local file when `TURSO_DATABASE_URL` is
  empty, billing code still selects the local fixture in staging,
  `make:oauth` code still reads the environment before `Server` starts (see
  [#858](https://github.com/Rullst/Rullst/issues/858) below), and a
  `make:controller` page keeps its inline styles.
- A project generated by `cargo rullst auth` or the SaaS starter before
  rc.1 has no foreign key from `rullst_auth_sessions.user_id` to
  `users (id)`, so an account deleted with SQL (a retention job, a deletion
  request) keeps its session rows, with the browser and platform family and
  the sign-in times, until they expire (30 days by default). Add the key as
  [accounts deleted with SQL](https://github.com/Rullst/Rullst/blob/main/docs/src/session-management.md#accounts-deleted-with-sql)
  describes; on SQLite that recreates the table and signs everyone out once.
  No upgrade rule reports it.
- The staging and production refusal covers the code that reads settings:
  the `Mail` facade, `AiClient::auto()` and the generated Turso, billing and
  sign-in code. Constructors that take their values from the caller
  (`StripeProvider::new`, the Connect providers, Bunny, SurrealDB, Scout,
  Redis data) still select the offline mock for an empty value in every
  environment. `TursoOrm::init_from_env`, `TursoStore::connect`,
  `S3Credentials::from_env` and Studio's database URL cannot see the runtime
  environment and stay documented exceptions: the Turso helpers use a local
  SQLite file for an empty URL, and `S3Credentials::from_env` the offline
  mock when both AWS keys are unset, in production too. An application that
  calls them refuses an empty value in production itself; a `rullst-media`
  store opened with `StoreConfig::production` refuses the offline mock.
  Making them refuse is planned for 13.1
  ([#835](https://github.com/Rullst/Rullst/issues/835)).
  `.github/check-fail-closed.py` catches an unreviewed fallback only when it
  matches its known patterns, and cannot see an environment resolved in
  another file.
- Reading `RullstConfig::global()` before `Server` starts, for example from
  code the router calls while it is built, fixes the global configuration
  to its defaults for the rest of the process: `Server` cannot install its
  own, and later reads do not see `[app] env` or the other `Rullst.toml`
  settings ([#858](https://github.com/Rullst/Rullst/issues/858)). Code that
  `make:oauth` generates no longer does this
  ([#854](https://github.com/Rullst/Rullst/pull/854)); code it generated
  earlier does, so its start-up checks take a staging or production
  environment set only in `.env` or `[app] env` for development and accept
  `mock_` credentials. Copy the `environment()` helper of a newly generated
  `src/controllers/oauth/mod.rs`, and read the global configuration only
  after `Server` starts.
- The access-log layer that writes the lines of refused requests runs on
  every request while the access log is on (one more middleware; nothing
  with `RULLST_ACCESS_LOG=off`). Its own cost was not measured: the
  generated-stack throughput job on `main` passed its budget after it, with
  the Blank stack at 0.575 of the minimal stack's requests per second
  ([run 44981955082](https://github.com/Rullst/Rullst/actions/runs/44981955082)),
  against 0.528 and 0.782 in the two runs before it on shared runners, so
  these runs do not isolate the layer's cost.
- The loopback checks of the local Studio and a loopback Nexus refuse only
  the listed forwarding headers (`Forwarded`, `X-Forwarded-For`,
  `X-Forwarded-Host`, `X-Forwarded-Proto`, `X-Forwarded-Server`,
  `X-Real-IP`, `Via`, `CF-Connecting-IP`, `True-Client-IP`; not
  `X-Forwarded-Port`, `X-Forwarded-Prefix` or `X-Client-IP`), so a forwarder
  on the same machine that adds none of them and speaks HTTP/1.1 still
  looks like a local browser: never publish them through a proxy or tunnel.
  Anyone who can read the address the standalone Studio prints can use it
  until it restarts. Its session cookie carries the key, and browsers send
  it to every other server on `127.0.0.1` they visit (cookies are not kept
  apart by port), including one another account of the machine runs, which
  can then use Studio.
- Without `RULLST_ENV` (or `APP_ENV`, or `[app] env`) an application runs as
  development, where the WAF only reports and `Strict-Transport-Security` is
  sent only over HTTPS. A release build on a non-loopback address now logs a
  warning about it, but it still starts.
- Providers: CI exercises every payment, video, OAuth, mail and AI provider
  against local mocks, fixtures and test servers. Microsoft, Apple, Auth0,
  AWS Cognito, Facebook, X, Discord, LinkedIn and generic OpenID Connect
  sign-in, OpenAI, Anthropic Claude, DeepSeek and Ollama, AWS SES and
  SendPulse, and the S3/R2 adapter of `rullst-media` have never run against
  a real account; Turso, Meilisearch, SurrealDB, Redis, MySQL and pgvector
  ran only against local containers. The tracking issue
  [#801](https://github.com/Rullst/Rullst/issues/801) lists the runs that
  would validate them, apart from Apple sign-in. The InfinitePay payment
  method, instalments and per-checkout notification URL added in alpha.6 are
  tested against local fixtures only.
- No external security audit has been completed. One maintainer reviews
  changes, and AI-assisted review and automated checks are not independent
  human review
  ([assurance case](https://github.com/Rullst/Rullst/blob/main/docs/src/assurance-case.md)).
- `RUSTSEC-2026-0459`: every SQLite feature still bundles SQLite 3.53
  through `libsqlite3-sys` 0.37.0, because `sqlx-sqlite` 0.9.0 does not
  accept the fixed 0.39; the exception expires on 2027-01-28. Do not open
  SQLite files that a less trusted party can write (Scope and limits,
  [Security Advisory Exceptions](https://github.com/Rullst/Rullst/blob/main/docs/src/security-advisory-exceptions.md)).
- Mutation testing: 28 targeted cargo-mutants campaigns ran on 22 November
  2026 in a maintainer's fork, on files changed since alpha.6, at
  `a0ee8c3f` (the source before
  [#847](https://github.com/Rullst/Rullst/pull/847) to
  [#857](https://github.com/Rullst/Rullst/pull/857)). 15 left no missed
  mutant. 13 ended with missed mutants or a failed run that is still being
  analysed: nine `cargo-rullst` upgrade-rule files (`rules.rs`,
  `rules/catalog.rs`, `rules/files.rs`, `rules/rc1_experimental.rs`,
  `rules/rust/non_exhaustive.rs`, `rules/alpha6_non_exhaustive.rs`,
  `rules/non_exhaustive_globs.rs`, `rules/files/csrf_scripts.rs` and
  `rules/files/script_tokens.rs`), `generators/controller.rs`,
  `generators/project/env_config.rs`, `rullst-iot/src/lib.rs` and
  `rullst-privacy/src/lib.rs`. That analysis, and any test it calls for,
  comes before 13.0.0. The changes merged after `a0ee8c3f` (among them the
  access-log refusal layer, the session migration, `rules/selection.rs`,
  `rules/alpha6_jiff/jiff_values.rs` and the environment resolution of #854)
  were in no campaign: the pull-request gate mutated the lines they touch in
  the library crates and in the `cargo-rullst` files listed in
  `.github/mutants-pr-cli.txt`, and the other `cargo-rullst` files were
  tested but not mutated. The
  [campaign status](https://github.com/Rullst/Rullst/blob/main/docs/src/mutation-testing.md#campaign-status)
  still records the alpha.6 campaigns, and their gaps remain: 30
  `cargo-rullst` mutants from its first campaign, the CLI's frontend toolkit
  and parts of `footprint` outside the gate, one unresolved `rullst-orm`
  mutant and 17 timeouts, 29 `rullst-capital` mutants reachable only through
  a live Stripe response and three `rullst-ai` mutants reachable only through
  a live HTTPS origin.
- The start-up retry of the Labs, Media, Supervision and Privacy SQLite
  stores, of `SqliteBroker::connect` and of `WebhookOutbox::open` is tested
  with a file held under SQLite's exclusive lock; the disk stall that first
  made the stores fail on hosted Windows runners is not reproduced, and a
  lock or stall that outlasts all three attempts ends the call with a
  timeout error.
- The first-build times in the alpha.6 notes (about 54 s for the SQLite
  Blank starter and 81 s for SaaS on a hosted runner) were measured with the
  alpha.6 source and not repeated for rc.1.
- cargo-semver-checks has no 13.x baseline until 13.0.0 is published; until
  then the public API listings in `.github/public-api/` are the only check of
  API changes between prereleases. This release changes the listings of
  `rullst-iot` and `rullst-labs`, for the two breaking changes approved
  after the freeze.

### Added

- The book has a "Robotics and IoT in the Classroom" guide, in English and
  Brazilian Portuguese
  ([Robotics and IoT in the Classroom](https://rullst.github.io/Rullst/book/iot-classroom.html),
  [Robótica e IoT em sala de aula](https://rullst.github.io/Rullst/book/pt-BR/iot-classroom.html)):
  six boards (BBC micro:bit V2, Arduino Uno R3, ESP32-C3, Raspberry Pi
  Pico 2 W, ESP32-S3, Raspberry Pi Zero 2 W) with their connectivity, Rust
  support and whether Rullst has validated them, five project ideas that name
  the Rullst parts they would use and what Rullst does not provide, and safety
  notes for classes. Only the micro:bit V2 and the Arduino Uno have run with
  Rullst; the projects are ideas, not shipped examples. The `rullst-iot`
  README and crate guide link it, and `.github/check-translations.py` checks
  the translation.
- The documentation of every crate on docs.rs, and every crate README, now
  says how to report a problem: open an issue with the Rullst version, enabled
  features, platform and a minimal reproduction, without secrets or private
  data, and report security vulnerabilities privately as `SECURITY.md`
  describes. The bug report template is now an issue form with those fields,
  an optional question on whether an AI assistant helped, and a required
  confirmation that the report contains no secrets or private data; the
  new-issue page links security reports to `SECURITY.md`.
- The comparison page (`https://rullst.win/compare/`, `/pt-br/comparar/`)
  has a "Why not Leptos or Dioxus?" section ("Por que não Leptos ou
  Dioxus?"). It says they are UI frameworks whose components render on the
  server and run in the browser as WebAssembly, with server functions, and
  that they ship no ORM, migrations or authentication. They are not in the
  benchmark because their server side runs on Axum (Leptos also on Actix Web),
  which is already the benchmark's baseline. A Leptos or Dioxus interface can
  call a Rullst HTTP API. Facts checked against `leptos 0.8.23` and
  `dioxus 0.7.10` on 19 November 2026.
- The landing page, in both languages, and the README link the Scope and
  limits page.
- The landing page (`https://rullst.win/`, `/pt-br/`) has a "Made with Rullst"
  card listing the maintainer's live applications built with Rullst (Rullst
  Academy, Capoeira Vene, vene.win, the Rullst/Benchmarks results website and
  these pages), each with a link and one line from its own front page, and
  its first screen names the optional packages around the framework (AI,
  payments, mail, messaging, IoT devices, learning platforms and privacy),
  each linked to its documentation. Every page's footer says which Rullst
  version made it. Each landing's footer also shows its page weight ("This
  page: N kB in M requests on a first visit"), measured on the published site
  with `cargo rullst footprint --page-weight` during the daily deployment and
  left out when that measurement fails or does not pass its checks.
- The v13 migration guide has an
  [alpha.6 to rc.1 checklist](https://rullst.github.io/Rullst/book/migration-v13.html#upgrading-an-alpha6-application-to-rc1):
  the two API changes, the empty settings that staging and production now
  refuse, the AI chain with a mock behind a live provider, the remote
  Studio's launch key, the loopback checks of Studio and Nexus, SurrealDB
  graph reads, logs and pools. `cargo rullst upgrade` links it, in the plan
  and in the JSON plan's `migration_guide`, for an application on
  13.0.0-alpha.6 or a later 13.0 prerelease, instead of the alpha.5 to
  alpha.6 checklist.

### Changed

- In staging and production, `AiClient::auto()` no longer answers with the
  offline OpenAI fixture when no AI provider is configured. With no
  `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `DEEPSEEK_API_KEY`,
  `GROQ_API_KEY` or `OLLAMA_HOST` (empty values count as unset), it returned
  fixture text for every prompt as if a model had replied. It now returns
  `AiError::ConfigError` naming those variables, so a misconfigured staging or
  production application fails at start-up, or wherever it builds the client.
  A client built with `AutoAiConfig::into_client()` from such a snapshot has no
  provider, so each request fails with `AiError::ConfigError`;
  `AutoAiConfig::from_env()` still succeeds with no provider names, which Nexus
  reports as no provider. Provider variables are read from the process
  environment; the environment is resolved as `Server` resolves it, from the
  working directory: the process `RULLST_ENV`, then `APP_ENV`, then either one
  from `.env`, then `[app] env` in `Rullst.toml`. An invalid value, or a `.env`
  or `Rullst.toml` that cannot be read, fails closed. Set a provider, or an
  explicit `mock_*` value to keep the offline fixture on purpose. Development
  and test keep the fallback.
- `cargo rullst audit --idor` now prints that its guard evidence is crate-wide:
  one `RbacGuard::authorize_owner_or_role` call anywhere in a crate satisfies
  every `owner` route of that crate (likewise for `role` and `admin`), so each
  handler still needs its own check.
- The Turso Blank and API starters (`cargo rullst new --database turso`) stop
  at start-up with an error naming `TURSO_DATABASE_URL` when it is empty or
  unset in staging or production, resolved as `Server` resolves them (the
  process `RULLST_ENV`, then `APP_ENV`, then either one from `.env`, then
  `[app] env` in `Rullst.toml`). Until now `TursoOrm` then used its offline
  fallback and wrote the application's data to the local SQLite file
  `TURSO_OFFLINE_PATH` (`turso-development.db`) instead of the database. An
  explicit `mock_` URL keeps the local file on purpose, and development and
  test keep the fallback. Projects generated earlier keep their code; the
  check can be copied from the `main` of a newly generated starter.
- Billing code generated by `cargo rullst make:billing` and the SaaS starter
  refuses an empty `BILLING_API_KEY` or `BILLING_WEBHOOK_SECRET` in staging, as
  it already did in production: `initialize_billing_provider` returns
  `BillingConfigError` and the billing routes answer HTTP 503. Until now
  staging selected the local billing fixture, whose checkout never reached
  Stripe. Explicit `mock_` values keep the fixture in staging (production still
  refuses them), and development and test keep the empty-value fallback. The
  SaaS starter's development `.env` now sets
  `BILLING_API_KEY=mock_billing_api_key` and
  `BILLING_WEBHOOK_SECRET=mock_billing_webhook_secret` (its `.env.example`
  leaves both empty), so `cargo rullst footprint --env staging` still starts
  it with the fixture. Billing code generated earlier is unchanged.
- The `.env` notes that `cargo rullst add ai` writes now say that no AI key
  selects the offline mock only in development and test.
- The [compatibility policy](https://github.com/Rullst/Rullst/blob/main/docs/src/compatibility-policy.md#keeping-13x-compatible)
  states the rules that keep 13.x additive: public types stay
  `#[non_exhaustive]` and gain options through options structs or builders,
  traits that applications implement gain only default methods, no new
  third-party type enters a public signature outside the listed public
  dependencies, a replaced API is deprecated with a `cargo rullst upgrade`
  rule and keeps working, stored and wire formats are versioned, and safer
  defaults reach new projects first unless safety requires otherwise.
- The opt-in features that earlier prereleases called candidates (email
  login, scoped API tokens, session management, S3/R2 storage and resumable
  uploads, outgoing webhooks, recurring publications, Redis Streams messaging
  and distributed tracing) have the tier of their package and its 13.x
  stability promise from 13.0.0; their documentation now says what each one
  is tested against instead of "final release admission remains separate".
- The documentation now states limits it left out: without `RULLST_ENV`
  (or `APP_ENV`, or `[app] env`) an application runs as development, where
  the WAF only logs and `Strict-Transport-Security` is sent only over HTTPS;
  a forwarder on the same machine that adds no forwarding header and speaks
  HTTP/1.1 defeats the loopback check of local Studio and of Nexus in a debug
  build, and anyone who can read the address the remote Studio prints can use
  it until it restarts; `html!` only
  HTML-escapes `<script>` and `<style>` bodies, `srcdoc` and htmx's
  `hx-vals`/`hx-headers`, so they take trusted values only; a signed-webhook
  handler that fails keeps the payload's replay claim, so the provider's
  retry gets `409` for the replay TTL; the Ollama preset accepts plain HTTP to
  any host; a client with a /50 or larger IPv6 allocation can fill the
  `rate_limit_middleware` table; and an
  empty `TURSO_DATABASE_URL` selects a local SQLite file in every
  environment. Claims that went beyond the evidence were corrected: CI denies
  `unwrap`/`expect`/`panic!`/`todo!`/`unimplemented!` rather than every
  panic, coverage is enforced on pushes to `main`, provider guides were not
  followed on real accounts, rustls offers `X25519MLKEM768` first only when
  `prefer-post-quantum` is enabled, and Google, GitHub, Resend, SMTP,
  Gemini and Bunny Stream are used by the maintainer's production
  applications without an automated live test.
- **Breaking:** `rullst-labs` renamed two public enum variants that carried the
  word Experimental, which was never a maturity label: the profile whose
  signed receipts `complete` and `reconcile_cleanup` accept,
  `ExecutionProfile::LinuxExperimental`, is now `ExecutionProfile::PinnedRunner`
  (the operator pins its tools and receipt key; the crate never checked that
  the runner is Linux), and the evidence of a graded or rejected signed
  receipt, `ResultEvidence::Experimental`, is now
  `ResultEvidence::SignedReceipt`. Only the Rust names changed: both are still
  serialized as `LinuxExperimental` and `Experimental`, so profile digests,
  store bindings, job records and receipt bindings are byte-identical, and
  stores created by an earlier release open and verify unchanged. Rename the
  paths in code; `cargo rullst upgrade` reports them
  (`V13-LABS-VARIANTS-RENAMED`). A JSON or TOML configuration that names the
  profile keeps `LinuxExperimental`.
- Rullst no longer has an Experimental maturity tier: every package is Core
  or Extension, and no package, adapter, feature or generator is labelled
  experimental. The opt-in `s3` adapter of `rullst-media` (AWS S3,
  Cloudflare R2, MinIO) is now an Extension feature like the rest of the
  crate, covered by the 13.x stability policy from 13.0.0; it is still tested
  offline only, and no automated test runs against a live S3, R2 or MinIO
  service. `#[memoize]` also has its package's tier, and the
  `experimental-simulators` fixtures of `rullst-iot` were removed (see
  Removed).
  The documentation states what each part is tested against, what was
  validated in real use and what never ran against a live service
  ([maturity tiers](https://rullst.github.io/Rullst/book/maturity.html)).
- A PostgreSQL or MySQL pool created by `Orm::init`, `Orm::init_with_config`,
  `Orm::init_with_options` or `Orm::init_with_replicas` now pings a
  connection before handing it out only when the connection has been idle
  for at least 500 ms, instead of before every acquisition (SQLx's
  `test_before_acquire` is off). A connection that fails that ping is closed
  and replaced. The ping when a connection returns to the pool is unchanged,
  so a one-statement request takes two round trips instead of three. A
  connection that dies less than 500 ms after its release fails its next
  query, and SQLx then closes it. SQLite pools still never ping before
  handing out a connection.
- A `Server` running as development or test on a non-loopback address now logs
  a `warn` event in release builds too, naming `RULLST_ENV` and saying that the
  WAF only reports (development) or is off (test) and that HSTS is not sent
  over plain HTTP. With no `RULLST_ENV`, `APP_ENV` or `[app].env`, the
  environment is development, so a release binary started with `HOST=0.0.0.0`
  previously ran with development defaults without any message. It still
  starts.
- After a 14.0.0 is published, the maintainer intends to give 13.x security
  fixes for 1 to 3 more months, instead of 12, with the exact end date
  announced with 14.0.0
  ([support window](https://github.com/Rullst/Rullst/blob/main/docs/src/compatibility-policy.md#supported-release-window)).
  13.x stays the active line for 12 months after 13.0.0, and no 14.0 is
  planned.
- The pages of `https://rullst.win/` (the landing, comparison and privacy
  pages in English and Brazilian Portuguese) are generated by a Rust program
  in `site/` with Rullst's own `html!` macro, built against the published
  `rullst` crate (pinned to `=13.0.0-alpha.6`), instead of by
  `.github/assemble-organization-site.py` from hand-written HTML templates;
  the templates and the Python assembler are removed. The pages look and
  behave as before (the same elements, text, illustrations and animations; the
  element boxes and full-page screenshots at 1440 and 390 pixels match).
  Every value from the Rullst/Benchmarks summary is checked by the same rules
  as before and escaped by `html!`, and the stylesheet and script versions
  (`?v=`) are now computed by the generator instead of edited by hand.
- The landing page (`https://rullst.win/` and `/pt-br/`) is reorganized around
  evidence. The first screen says what Rullst is in one sentence and shows the
  install command, the animated concept illustration and three proof points
  with links (the security layers on in every generated application, measured
  memory against Axum, the automated verification). New sections follow: Performance, a summary of the latest
  Rullst/Benchmarks results (overall position range and score, the group that
  shares it, the categories level with or below Axum, memory, the minimal row
  and the ‡ caveat), filled at build time from the same `results/site.json` as
  the comparison page with the same checks, and saying that Rullst's
  maintainer maintains that benchmark; Security, with what is on by default,
  what is opt-in and the CI checks, each linked, and the statements that
  Rullst has one maintainer and that no external audit has been completed;
  Included in Rullst, with what Loco 1.3.1 and Topcoat 0.12.1 document checked
  on 21 November 2026. The Integrations section adds the maintainer's
  production use on an Oracle Ampere A1 Arm machine. The "Why Rullst",
  ecosystem, journey and evidence sections were folded into these.
- The privacy notice of `https://rullst.win/` (and its summary on the
  landing, in both languages) names Cloudflare, the content delivery and
  security service in front of GitHub Pages: it receives every request to
  rullst.win and, unless those features are turned off for the domain, can
  add its own email-obfuscation and bot-detection scripts to the pages and
  asks browsers to send it network-error reports.
- The landing and comparison pages state what their evidence supports: the
  fail-closed check catches unreviewed fallbacks that match its known
  patterns; without `RULLST_ENV=production` (or staging) an application runs
  as development, where the WAF only logs; rc.1 also changes what a working
  alpha.6 deployment does (with a link to the new checklist); the memory
  proof point shows the benchmark's Memory score (a tie with Axum in the
  current run) and that the RAM after the logins is in no score; the
  results of the run measured on 20–21 November 2026 carry a note that an
  automatic Rullst/Benchmarks run would not publish them; Stripe is
  described as used for real purchases in the maintainer's production SaaS,
  with no recorded acceptance run; and the comparison page says when its
  rows were last checked, that every starter mounts CSRF protection, and
  which of the seven GitHub contributors are bots or an AI agent's account.

### Deprecated

- The `oauth_state` session-key fallback of `rullst-connect`'s `AuthSession`
  and `AuthSessionForm`: a state that the application stored itself under
  that key before 12.0, which has no expiry, PKCE verifier or OIDC nonce. It
  still works and is kept through 13.x, but each callback that uses it now
  logs a `tracing` warning (without the state). Start the login with
  `begin_oauth_session` or `begin_oidc_session`, or use the store-backed
  `challenge::begin_login` and `finish_login`.

### Removed

- **Breaking:** the `experimental-simulators` feature of `rullst-iot` and the
  types behind it, `SimulatedHsmDevice`, `SimulatedHsmProfile`,
  `SimulatedPqcFixture` and `SimulatedMqttPayloadFormatter` (with the `hsm` and
  `pqc` modules), were removed. They only hashed bytes with SHA-256 or
  formatted a number, implemented no HSM, post-quantum cryptography or MQTT
  client, and their tests only tested themselves. Cargo now refuses the
  feature: remove it from the `rullst-iot` dependency and give a test that
  used a fixture its own fixed bytes. `cargo rullst upgrade` reports the
  feature in manifests and the type names in code
  (`V13-IOT-SIMULATORS-REMOVED`).

### Fixed

- The telemetry guide, the specification and the alpha.5 to alpha.6
  checklist now say that access-log lines are written in the order in which
  responses finished, not in which requests arrived, and that a line carries
  no arrival time or request id, so a script that reads the log as a
  sequence of requests matches lines by path and status, or uses its own
  request ids or the OpenTelemetry spans (#828).
- Requests that one of `Server`'s own layers answered before the
  application's handler (the CSRF check, the authentication of
  `Server::with_machine_endpoints` routes, the WAF in staging and production,
  the rate limiter of `Server::rate_limit`, Traffic Shield and lifecycle
  admission) reached no access-log line, because the access log runs inside
  those layers; since 13.0.0-alpha.6 this also hid refused form submissions
  in development. They now get a line with their status and the layer, such
  as `[HTTP] POST /login -> 403 (0.31 ms) refused by csrf`, in every
  environment and in the hot-reload server of `cargo rullst dev`: each layer
  marks its response, and a layer outside them writes the line, with the
  usual path, `RULLST_ACCESS_LOG` and health-probe rules and without the
  request's body or headers. A refusal inside the application's own router
  is written once (#845).
- `AiClient::auto()` and `AutoAiConfig` built a fallback chain in which a
  leftover `mock_*` credential could sit behind a live provider; the chain
  tries the next provider after any error, so in production every failed live
  request was answered with offline fixture text as a success. In staging and
  production (resolved as `Server` resolves them: the process `RULLST_ENV`,
  then `APP_ENV`, then either one from `.env`, then `[app] env` in
  `Rullst.toml`) such a mixed chain now fails with `AiError::ConfigError`
  naming the offline provider. A chain of mocks only, a chain of live providers only, and
  development and test are unchanged.
- `OpenAiCompatibleProvider` (and its DeepSeek and Ollama presets) had no
  connection deadline, although the README promised the five seconds the
  native adapters use: a host that never completed the connection held the
  request until its whole-request deadline. It now uses the native adapters'
  pooled HTTP client, with the five-second connect deadline, no redirects and
  no ambient proxy; `with_request_timeout` still sets the whole-request
  deadline.
- The `rullst_auth_sessions` table that `cargo rullst auth` and the SaaS
  starter create had no foreign key on `user_id`, because the session
  registry does not know the application's accounts table, so an account
  deleted with SQL (a retention job, a deletion request) left its sessions,
  with the browser family and times, until they expired (30 days by
  default). The generated `*_create_rullst_auth_sessions_table` migration now
  links `user_id` to `users (id)` with `ON DELETE CASCADE`: on SQLite it
  creates the registry's table with the key before
  `SessionRegistry::create_table` adds the indexes, and on PostgreSQL and
  MySQL/MariaDB it adds the constraint after. `cargo rullst auth` gives the
  migration a later stamp than the users migration it writes, so that it
  runs after it. `SessionRegistry::create_table`, `open`, the session
  management guide and the alpha.5 to alpha.6 checklist describe the case and
  how an existing application adds the key (#827).
- The Resend and SendPulse offline mocks (empty or `mock_*` API keys) accepted
  messages their live delivery refuses, so a test could pass for mail
  production rejects. They now run the same checks before capturing: a
  missing sender and a Resend schedule beyond 30 days ahead, and for SendPulse
  a future schedule, an empty body, inline CID attachments, unsubscribe
  headers and duplicate attachment names. A test that sent such a message
  through a mock now gets the error live delivery returns.
- In staging and production, the `Mail` facade no longer reports success for
  mail it never sends when the selected driver's credential is missing. An
  empty or unset `RESEND_API_KEY`, `SENDPULSE_API_KEY` or SES proxy token
  (`AWS_SES_TOKEN`/`AWS_SES_BEARER_TOKEN` when no AWS keys select native SES),
  or an empty `MAIL_HOST` (an unset one means `127.0.0.1` and real delivery),
  selected the offline mock, which captured every message
  (password resets included) and returned `Ok`, with one warning per process.
  It now returns `MailError::ConfigError` naming the setting, so a worker fails
  the job. This changes behaviour only for a misconfigured staging or
  production application: set the credential, or an explicit `mock_*` value
  to keep the offline mock on purpose. Development and test keep the
  empty-credential fallback, and drivers built with `try_new` are unchanged.
  The environment is read as `Server` reads it, now including `[app] env`
  from `Rullst.toml` when `MAIL_DRIVER` and `MAIL_FROM` are both set.
- The HTML page of `cargo rullst make:controller` used inline `style`
  attributes, which the default Content-Security-Policy
  (`style-src 'self' 'nonce-…'`) blocks, so it rendered unstyled and the
  browser logged violations. Its styles are now classes in a `<style>` element
  that carries the request's CSP nonce (`index` takes
  `Option<Extension<CspNonce>>`). Controllers generated earlier keep their
  attributes until edited.
- Sign-in code generated by `cargo rullst make:oauth` read the environment
  through `RullstConfig::global()` in `initialize()`, which the router calls
  before `Server` has read `.env` and `Rullst.toml`: a staging or production
  environment set only in `.env` or `[app] env` was taken for development, so
  the startup checks allowed `mock_` provider credentials and fell back to
  `http://localhost:3000` for a missing callback origin. That early call also
  fixed `RullstConfig::global()` to the default configuration for the rest of
  the process, so later checks, such as generated billing's, no longer saw
  `[app] env`. The generated `environment()` now resolves the environment as
  `Server` does, from the process `RULLST_ENV`, then `APP_ENV`, then `.env`,
  then `[app] env`, once per process, and no longer touches the global
  configuration. Code generated earlier is unchanged; the new helper can be
  copied from a newly generated `src/controllers/oauth/mod.rs`.
- The Performance section of the comparison page (`https://rullst.win/compare/`
  and `/pt-br/comparar/`) shows the current Rullst/Benchmarks results again: a
  table of the overall and category scores (Hello world, Database,
  Application, Memory, Startup) with position ranges, tie margins, the stability
  result and every flag explained (‡ included), for Rullst as `cargo rullst new`
  generates it, Loco, Topcoat, Actix Web and Gin, plus Rullst (minimal) as a
  diagnostic; the RAM under load and after the logins; and the generated "What
  this means for Rullst" reading in both languages. It reads the compact
  `results/site.json` (schema `rullst.benchmarks.site.v2`). The page had kept
  the 15 November 2026 measurement of 13.0.0-alpha.5. Data with an unknown
  schema, flag, category or status, or measured more than 90 days earlier, now
  leaves the "no current results" text instead of older numbers. The landing
  page no longer dates the cross-framework comparison to June 2026.
- `cargo rullst upgrade` did not report browser and smoke tests that compare
  the `rullst_csrf` cookie with the form's `_token`, which fail since
  13.0.0-alpha.6 masks the token per response; `cargo test` does not run such
  scripts, so the failure first appeared in CI. `V13-CSRF-TOKEN-COMPARED` now
  also reads the application's JavaScript, TypeScript and Python files that
  mention CSRF (outside `target`, `node_modules` and similar folders) and
  reports a line that expects the cookie and the token to be equal: an
  `==`/`===`, a `!=`/`!==` in the condition of an `if` that fails the test, an
  equality assertion such as `expect(token).toBe(cookie.value)` or
  `assertEqual`, or a check that the page contains the cookie's value. The
  fix is to assert that the token is present and differs from the raw cookie.
  Sending the cookie's value as `_token` or `X-CSRF-Token`, which the
  middleware still accepts, is not reported.
- `V13-CSRF-COOKIE-IN-PAGE` recognised only the `.strip_prefix("rullst_csrf=")`
  of the `get_csrf_token` helper that the generators wrote before
  13.0.0-alpha.6, so an application's own helper that read the cookie with
  `cookie(headers, "rullst_csrf")` and put the raw value in a page went
  unreported. The rule now reports every `"rullst_csrf"` or `"rullst_csrf="`
  string outside test code in a file that never calls `mask_csrf_token`
  (`jar.get("rullst_csrf")`, `c.name() == "rullst_csrf"`, a constant holding
  the name); a string that only contains the name, such as the
  `format!("rullst_csrf={token}")` of a request that sends the cookie, and a
  file that masks the value are not reported (#824).
- `V13-CSRF-STATIC-PREFIXES` reported `nest_service` and `route_service`
  calls but not the `GET` routes that serve files outside
  `csrf_static_prefixes` and `csrf_static_paths`, which the same CSRF change
  concerns. It now also reports, for review, `.route("/path",
  get_service(..))` with a `ServeDir` or `ServeFile`, and a
  `.route("/path", get(..))` or `routes!` `get("/path" => ..)` whose path ends
  in an extension that 13.0.0-alpha.5 treated as static (`.xml`, `.json`,
  `.txt`, `.css`, `.js`, images, `.wasm`), unless the default settings cover
  it (#826).
- `cargo rullst upgrade --dry-run` on a project whose manifests already pin
  the target version (for example right after switching to
  `=13.0.0-alpha.6`) skipped the rules introduced in that version with the
  earlier ones and printed `0 must-change, 0 review` with only a discreet
  `earlier rules skipped` line, which read as if those rules had passed. The
  plan now prints a `WARNING:` line saying that the target's own rules did
  not run, and the new `--from <VERSION>` option applies the rules introduced
  after that exact version instead of after the project's, such as
  `--from 13.0.0-alpha.5` for an alpha.6 project. `--from` cannot be newer
  than the project's version or be combined with `--all-rules`, and is
  refused when the project's version cannot be read, because every rule
  applies then; the plan
  names both versions and links the checklist for the `--from` version. The
  JSON plan's `rule_selection` gains `from_version` and `target_rules_skipped`
  (#823).
- `cargo rullst upgrade` reported a literal of a non-exhaustive Rullst struct
  in a test module that reaches it through `use super::*;`, such as
  `HttpResponse { status, body }` in a `#[path = "x_tests.rs"] mod tests;`
  file, only for review (`V13-NON-EXHAUSTIVE-LITERAL-GLOB`), because each file
  was read alone. The rules now follow the package's `mod` declarations to the
  parent module (and further `use super::*;` links): when it imports the name
  from the struct's Rullst crate the literal is `V13-NON-EXHAUSTIVE-LITERAL`,
  which must change, and when it defines the name or imports it from another
  crate, the application's own type is no longer reported. Literals whose
  origin the module tree cannot tell are still reported for review.
- With `--all-rules`, `V13-LOCALE-JIFF-DATES` and
  `V13-CAPITAL-INVOICE-JIFF-DATE` reported as must-change every
  `format_date`/`format_time`/`format_datetime` call and every
  `Invoice::new`, including code that already passes jiff values, so an
  application that finished the move to jiff still saw required changes. Both
  rules now leave a call alone when its value is a jiff one: a path through
  `jiff`, `civil`, `Zoned`, `Timestamp` or Rullst's ORM types, a parameter,
  binding, struct field or function of the file with such a type, a chain
  through `.in_tz(..)` or `.to_zoned(..)`, or a read of a field the file does
  not declare as chrono (a model's chrono field is reported where the model
  is declared, by `V13-ORM-CHRONO-TYPES`). Chrono values, and other values
  whose type the file does not show, are still reported. A field read is not
  one of them: a chrono field of a struct declared in another file that is
  not a model is reported by no rule, and the compiler reports the call
  instead (#844).
- `V13-AUTH-SESSION-REGISTRY` only inspected the five file names the
  generators wrote and went silent once a manifest enabled a session
  registry, although the registry's middleware refuses the session-epoch
  cookies that `decrypt_session_claims` reads and `make_login_cookie_with_epoch`
  issues: such code compiles and passes the tests that need no database, but
  fails at run time (the `cookie_epoch` of the `password_controller.rs` that
  `cargo rullst auth` generated before alpha.6 sends every password change
  back to sign-in without changing the password). The rule now reports each
  of those calls, not `use` lines, in any file outside tests, and the new
  review rule `V13-AUTH-SESSION-EPOCH-CALLS` reports each call that remains
  once a manifest enables `auth-session-registry-*` (or `rullst-auth`'s
  `session-registry-*`). Step 16 of the alpha.5 to alpha.6 checklist names the
  old generated `cookie_epoch` (#825).

### Security

- The workspace lockfile (used by `cargo install --locked cargo-rullst`) and
  the fuzz targets' lockfiles move `url` from 2.5.8 to 2.5.9
  for [RUSTSEC-2026-0592](https://rustsec.org/advisories/RUSTSEC-2026-0592),
  a stack overflow in `Url::origin()` on nested `blob:` URLs. Rullst's
  requirement already accepts 2.5.9, so applications get it with
  `cargo update -p url`.
- The workspace lockfile moves `cookie` from 0.18.2 to 0.18.3 for
  [RUSTSEC-2026-0594](https://rustsec.org/advisories/RUSTSEC-2026-0594):
  private (encrypted) cookie nonces could repeat in processes that `fork()`
  and add private cookies on the forking thread. Rullst does not fork, and
  applications get the fix with `cargo update -p cookie`.

- The `rullst-connect` Axum examples (`axum_server`, described as a complete
  server, and `axum_example`) redirected without a verified OAuth `state`
  (login CSRF: a callback with an attacker's code was accepted), sent no PKCE
  or nonce, and `axum_server` wrote the provider's profile name into HTML
  unescaped (XSS). Both now use `begin_login`/`finish_login` with a
  `MemoryChallengeStore` (state, PKCE and, for Google, the OIDC nonce, with a
  single-use challenge cookie) and escape every profile field. They need the
  `axum` feature: `cargo run -p rullst-connect --example axum_server
  --features axum,mock`. `axum_server`'s offline tests now run in
  `cargo test` and check that a callback without its challenge, with a
  swapped state or replayed is refused.
- The credential-free loopback access of Studio (`LocalStudioAccess`) and
  Nexus (`NexusAuthPolicy::LoopbackOnly`) trusted any request from a loopback
  peer with a local `Host`, so a reverse proxy or tunnel on the same machine
  (for example nginx's default `proxy_pass http://127.0.0.1:3000`) made every
  remote client local. Both now refuse requests with a forwarding header
  (`Forwarded`, `X-Forwarded-For`, `X-Forwarded-Host`, `X-Forwarded-Proto`,
  `X-Forwarded-Server`, `X-Real-IP`, `Via`, `CF-Connecting-IP`,
  `True-Client-IP`; other names such as `X-Forwarded-Port` or `X-Client-IP`
  are not checked) or over HTTP/1.0, and requests whose `Server` resolved
  staging or production. Building the policy now also fails with
  `LocalAccessRequiresDebugBuild` in a debug build whose process `RULLST_ENV`
  or `APP_ENV` is staging, production or invalid, and
  `NexusAuthPolicy::local_development_or_application` and
  `local_development_or_basic_from_env` then select the application's sign-in
  or Basic Auth. A proxy that adds no forwarding header and speaks HTTP/1.1
  still looks like a local browser; never publish Studio or a loopback Nexus
  through one.
- The standalone `rullst-studio` (remote projects) answered every local
  account of the machine, because it checked only for a loopback peer: another
  user could open it on `127.0.0.1:5556`, read the monitoring documents it
  fetches with the decrypted tokens and change its projects and settings. Each
  start now prints `http://127.0.0.1:<port>/studio?key=<key>` with a random
  256-bit key; opening it sets an `HttpOnly`, `SameSite=Strict` session cookie,
  and every request without that cookie gets `403`. Open the printed address
  after each start; anyone who can read it can use Studio until it restarts.
  The cookie carries the key, and browsers send it to every other server on
  `127.0.0.1` they visit (cookies are not kept apart by port), including one
  another account runs, which can then use Studio with it.
- `GraphQuery::read_only` (SurrealDB graph queries in `rullst-orm`) now
  accepts only an allowlisted read grammar: `MATCH` paths of nodes and edges,
  an optional `WHERE` of comparisons and `IS [NOT] NULL` tests joined with
  `AND`, `OR` and `NOT`, `RETURN` items with optional `AS` aliases and an
  optional `ORDER BY` with `ASC` or `DESC`. It used to refuse only the
  `INSERT`, `SET`, `REMOVE`, `DELETE` and `LIMIT` tokens, so a write clause
  that a later SurrealDB release implements (`CREATE`, `MERGE`, `CALL`, …)
  would have passed the read-only check. Every other clause, function or
  procedure call, comment, parameter, escaped string and caller-provided
  `LIMIT` is now refused with `PolyglotError::InvalidIdentifier`; a read
  query outside the grammar, such as `OPTIONAL MATCH` or `DISTINCT`, must be
  rewritten in it. A keyword inside a string literal no longer causes a false
  refusal.

## [13.0.0-alpha.6] - 2026-11-20

Sixth v13 prerelease, for evaluation, and the 13.0 feature and public API
freeze: 13.0.0-rc.1 will carry only fixes and documentation. It carries every
pending fix and improvement, so that 13.0.0 starts from current dependencies
and without deprecated APIs:

- **Public API freeze:** every publicly reachable enum, and every struct whose
  fields are all public, is `#[non_exhaustive]` (39 enums and 103 structs,
  and the remaining `rullst-media` types) or documented as exhaustive on
  purpose, with constructors for the structs, so a 13.x release can add a
  variant or a field. Every API still deprecated (in 12.0.0, and
  `rullst_orm::schema_diff` from 13.0.0-alpha.5) is removed, and every
  `#[derive(Orm)]` model declares what `save()` writes. Three pre-1.0 crates
  that break every few months (`opentelemetry_sdk`, `tracing-opentelemetry`
  and `utoipa`) left the public API, which keeps 25 public dependencies for
  13.x.
- **Dates and times on `jiff`:** `chrono` was declared unmaintained
  (`RUSTSEC-2026-0543`) while this release was prepared, so Rullst 13 no
  longer depends on it. Database columns use Rullst's own
  `rullst::orm::Timestamp`, `DateTime`, `Date` and `Time`, which wrap `jiff`
  1 and write, read, serialize and display exactly as the chrono types did,
  so stored data, JSON and rendered pages stay byte for byte the same;
  Core's locale formatting, Mail's `send_at` and Capital's invoices take
  `jiff` values, and an ORM `Timestamp` passes directly. New messaging
  schedules use the scheduler's POSIX cron syntax; stored ones keep their
  meaning. `lettre` 0.11.24 fixes six SMTP advisories, and the `rullst-ai`
  audit trails and SIEM spools now roll back a partial write on Windows too.
- **Security in every environment:** `Server` applies the CSRF check and the
  secure headers in development and test too; the CSRF token in pages is
  masked per response, so the generated `Caddyfile` now compresses pages;
  `/health` and `/ready` no longer report the framework version; the CSRF
  middleware recognises static files by path; only HTML documents carry the
  CSP nonce; and `/docs` (Scalar) works under the baseline with a policy of
  its own. Server-side login sessions (`session_registry`) let sign-out end
  every copy of a cookie, with a "Your devices" page in the SaaS starter and
  `cargo rullst auth`.
- **Faster and smaller:** the security baseline runs as one middleware and the
  access log is written by a background thread (`RULLST_ACCESS_LOG` chooses
  what it logs). In CI the generated Blank starter's `GET /json` reaches about
  half the throughput of the same routes without layers, against about a
  quarter with alpha.5. SQLite-only applications compile no TLS stack (the
  Blank and API starters went from 316 to 257 `Cargo.lock` packages, with
  release binaries about 27 % smaller), Studio and Nexus no longer depend on
  `rullst-security`, Core drops `cron` and `ring`, passkeys are an opt-in
  feature, SQLite pools no longer ping each connection and new SQLite
  starters use the WAL journal.
- **Current toolchain and dependencies:** Rust 1.100.0 (the MSRV stays 1.96.0,
  which CI now really checks: see the MSRV erratum under Fixed),
  ed25519-dalek 3, jsonwebtoken 12, jsonschema 0.61.2, and aws-lc-rs 1.19
  with the aarch64 ES256 fix.
- **Production monitor:** `rullst.monitor.v2` adds sampled request traces and
  the security radar; the standalone Studio shows them, turns alerts into
  desktop notifications, adds p99 and security-event rules and reaches
  projects through a proxy.
- **From the applications upgraded to alpha.5:** a one-off payment reports how
  it was paid and can carry its own notification URL; Bunny's just-in-time
  status 8 is `Processing::Playable`; `cargo rullst footprint` weighs a
  published `https://` page and reports the start-up time and the compiled
  dependency count; `cargo rullst upgrade` reports every location of a rule
  and leaves test code out of the deployment rules; Turso follows a
  same-origin `base_url`.
- **Documentation and locales:** the first-hour pages in Brazilian
  Portuguese, CLDR data for seven Latin American Spanish locales and the
  symbols of ten more currencies, an application-owned Postmark mail driver
  example, an alpha.5 to alpha.6 checklist in the migration guide, a Scope
  and limits page, and a website with one landing page and a comparison with
  Loco and Topcoat.

The release still has twenty packages. Pin `=13.0.0-alpha.6`. Upgrade steps
are in the
[v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha5-application-to-alpha6).

**Breaking:** code that uses a removed API, a model without a save mode,
passkeys without the `passkeys` feature (`auth-passkeys` in `rullst`), the
probes' `version` field, the OpenTelemetry type that
`DistributedTelemetry::layer` returned, `validator::ValidationErrors` read
from `ValidationError`, an argument of `Studio::with_openapi` whose type came
from its parameter, or a `match` without a wildcard arm or a struct
literal of a type that became `#[non_exhaustive]`, or a `chrono` type where
a Rullst API now takes the ORM's date types or `jiff` (model fields,
`rullst::orm::chrono`, the chrono `RullstValue` variants,
`Locale::format_*`, `Message::send_at`, `Invoice::new`) no longer compiles. At run
time, development and test refuse a state-changing request without the CSRF
token with `403`; a file served outside `/static/`, `/.well-known/` and the
listed paths sets the CSRF cookie; a response that is not an HTML document
gets a policy without a nonce; code that compared the token embedded in a
page with the cookie must submit it instead; a cron field that starts or ends
with `,`, `-` or `/` fails with `SchedulerError::InvalidCron`; access-log
lines reach stdout a few milliseconds after their response and are dropped,
with a count, when stdout cannot keep up; a video in Bunny's status 8 is
`Playable`; and a new messaging schedule reads its expression as POSIX cron
(Sunday is 0, and restricting both day fields matches either), while a
stored one keeps its earlier meaning. `cargo rullst upgrade` has 35 rules for alpha.6, 19 of
them must-change; while it reports a must-change finding, run it with
`--keep-on-failure`, which applies the versions and keeps the failed state
for you to fix.

### Known limitations

What Rullst does not do by design, and what depends on external services,
hardware or upstream releases, is on the
[Scope and limits](https://github.com/Rullst/Rullst/blob/main/docs/src/scope-and-limits.md)
page; the items below are specific to this release.

- Applications generated by earlier prereleases are not changed automatically.
  Follow the
  [alpha.5 to alpha.6 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha5-application-to-alpha6)
  (an older application follows the earlier checklists first).
  `cargo rullst upgrade` reports the uses of removed and changed APIs, the
  manifests, scripts and project files its rules can locate. No rule reports
  cron expressions held in constants, configuration or built at run time
  (literals passed to the scheduler are checked), pages served with a
  `Content-Type` other than `text/html` that lose their nonce-carrying inline
  scripts and styles, readers of the access log that expect its lines at
  once, development and test requests that now need the CSRF token, bodies
  that `jsonschema` 0.61 refuses, or a subscriber that is not `Send + Sync`,
  which `DistributedTelemetry::layer` now requires (the compiler reports it).
  A project generated by `cargo rullst auth` or the SaaS starter before
  alpha.6 keeps its session-epoch cookies until it adopts the session
  registry by hand: `V13-AUTH-SESSION-REGISTRY` names the
  files and step 16 of the checklist lists the changes; nothing is rewritten
  automatically. `V13-NON-EXHAUSTIVE-MATCH` and `V13-NON-EXHAUSTIVE-LITERAL`
  look for a type by its own name, in a file that names its crate, so the
  compiler, not the plan, reports a type renamed on import or reached through
  the application's own re-export, a `match` on variants imported into scope
  (the rule takes a bare variant name for a catch-all binding), a literal
  with no named field (`Type { ..Default::default() }`), a struct pattern
  without `..`, and matches and literals inside macros other than `vec!`.
- A Studio older than 13.0.0-alpha.6 refuses the project list
  (`projects.json`) once a setting new in this release is saved (desktop
  notifications, a proxy, a p99 or security-events alert rule); update every
  Studio that shares the file first. From this release on, a Studio keeps the
  fields that a later 13.x Studio writes and refuses only a later file
  format, naming the Studio that reads it.
- New SQLite projects use the WAL journal (`sqlite_journal_mode = "wal"`);
  existing projects keep their journal mode until they opt in;
  `cargo rullst upgrade` mentions it once, for information
  (`V13-SQLITE-WAL-AVAILABLE`). Before opting in, read the WAL backup and
  network-filesystem limits on the Scope and limits page.
- Generated deployments now compress pages because the CSRF token is masked
  per response. A `Caddyfile` generated earlier keeps pages uncompressed until
  `encode zstd gzip` is added (`V13-DEPLOY-CADDY-ENCODE` reports it).
- The InfinitePay payment method, instalments and per-checkout notification
  URL added in this release are tested against local fixtures only.
- With this release's `ed25519-dalek` 3 the micro:bit firmware is about
  3.3 KB larger, and the board was not re-measured: IoT last ran on a
  micro:bit V2 with the alpha.5 code.
- Measured with this release's source on a GitHub-hosted `ubuntu-latest`
  runner (4 vCPUs, two jobs, no compiler cache), a starter's first
  development build takes about 54 s for Blank with SQLite and about 81 s for
  SaaS, of which the `aws-lc-sys` build script takes about 22 s (SQLite Blank
  and API starters compile no TLS stack). A laptop is slower: the alpha.4
  source took 2.5 to 2.7 minutes on the measuring workstation. Later builds
  reuse the compiled dependencies, and the generated Dockerfile's dependency
  layer (the cargo-chef approach) caches them in images.
- The start-up retry of the Labs, Media, Supervision and Privacy SQLite
  stores, of `SqliteBroker::connect` and of `WebhookOutbox::open` is tested
  on every platform with a file held under SQLite's exclusive lock and the
  waits shortened to fractions of a second; the disk stall that first made
  the stores fail on hosted Windows runners is not reproduced. A lock or
  stall that outlasts all three attempts (about 15 seconds for the stores, 30
  for the broker and the outbox) ends the call with `StorageTimeout`,
  `StoreTimeout` or the outbox's `Timeout`, and the application decides when
  to try again.
- Mutation testing: the
  [campaign status](https://github.com/Rullst/Rullst/blob/main/docs/src/mutation-testing.md#campaign-status)
  records a 13.0 campaign for every crate. The campaigns of `rullst-auth`,
  `rullst-security`, `rullst-privacy`, `rullst-supervision`, `rullst-labs`,
  `rullst-media`, `rullst-mail`, `rullst-iot` and `rullst-ai` ran on
  `cdb68d3b`, and those of Studio (948 mutants) and the `rullst` facade (150)
  on `c22b6bca` ([#752](https://github.com/Rullst/Rullst/pull/752)), this
  release's development source, in a maintainer's fork, and found no defect
  in production code: their survivors got tests
  ([#743](https://github.com/Rullst/Rullst/pull/743) to
  [#749](https://github.com/Rullst/Rullst/pull/749)) or are listed as
  accepted equivalents, apart from the three `rullst-ai` mutants named below,
  and [#750](https://github.com/Rullst/Rullst/pull/750) removed the redundant
  conditions behind 11 of those equivalents. Changes merged after
  `cdb68d3b`, such as the SQLite start-up retry, were mutated by the
  pull-request gate on the lines they touch. Not measured: 30 `cargo-rullst`
  mutants remain from its first campaign, all size or count bounds that only
  very large projects reach, in six files outside the pull-request mutation
  gate (`generators/build/upgrade/backup.rs`, `upgrade/rules.rs`,
  `update/project.rs`, `project/snapshot.rs`, `project/transaction.rs` and
  `project/verify.rs`). The CLI's frontend toolkit (`add tailwind`,
  `add alpine`, `add browser-tests`, `ui add`), `footprint`'s page weight,
  budgets, production figures, macOS and Windows process files and compiled
  dependency count, and the upgrade rule files of this release other than
  `rules/alpha6_gaps.rs` and `rules/files/alpha6.rs` are not in the gate
  either. A rerun of `rules/alpha6_gaps.rs` measured all 109 of its mutants,
  with no survivor. Timeouts that turn a scan into an endless loop are
  documented in `docs/src/mutation-testing.md`. `rullst-orm` keeps one
  unresolved mutant (the MySQL `FOR UPDATE SKIP LOCKED` claim in
  `outbox.rs`) and 17 timeouts, 29 `rullst-capital` mutants are reachable
  only through a live Stripe response, and three `rullst-ai` mutants (the
  peer-address, status and content-type checks of
  `EgressFetcher::fetch_bytes`) only through a live HTTPS origin.
- `opentelemetry_sdk`, `tracing-opentelemetry` and `utoipa` became private
  dependencies in this release and can be updated in 13.x, and `jiff` 1
  replaced `chrono` 0.4; the 25 public dependencies stay on their lines for
  all of 13.x (see Scope and limits).
- Dates and times: a `rullst::orm::Timestamp` covers `jiff`'s range,
  `-9999-01-02T01:59:59Z` to `9999-12-30T22:00:00.999999999Z`, which is
  narrower than chrono's. A stored instant outside it, such as the
  end-of-time sentinel `9999-12-31 23:59:59` in a `timestamptz` or MySQL
  `DATETIME` column, is now a decode error that names the value and the
  fixes (NULL in an `Option<Timestamp>`, an in-range value, or a civil
  `DateTime` column, which keeps the full range); the migration guide has a
  query that finds such rows. A stored leap second (`23:59:60`) reads as
  `:59`, and a few text forms that only chrono's lenient parser read, such
  as a space before the offset or a `UTC` suffix, are no longer read from
  stored timestamps; Rullst never wrote them. A Nexus date-time field whose
  instant falls in year 10000 UTC can fail with the strict PostgreSQL and
  MySQL drivers.
- Messaging schedules stored before alpha.6 keep the earlier `cron`-crate
  syntax, now deprecated and planned for removal in 14.0:
  `RecurringDefinition::syntax()` reports it and `posix_equivalent()` gives
  the POSIX form when one exists. A definition written by alpha.6 carries a
  syntax marker that an earlier prerelease cannot read, so rolling back
  after creating schedules means restoring the database.
- cargo-semver-checks has no 13.x baseline until 13.0.0 is published; until
  then the public API listings in `.github/public-api/` are the only check of
  API changes between prereleases.

### Added

- `RULLST_ACCESS_LOG`, in the process environment or `.env`, chooses which
  requests `Server` writes to the access log: `on` (the default), `errors`
  (responses with a status of 400 or above), `1/N` (those and one in `N` of
  the others, `N` from 1 to 1000000) or `off`, which leaves the access log out
  of the stack. The health-probe and path rules still apply, and any other
  value stops startup with `ServerError::Configuration`.
- Capital: a confirmed `OneOffPayment` now says how the buyer paid, when the
  provider reports it: `payment_method()` returns a `#[non_exhaustive]`
  `PaymentMethod` (`Pix`, `CreditCard`, or `Other` with the provider's own
  name, 1 to 64 ASCII letters, digits, `_` or `-`), and `installments()` the
  number of instalments. InfinitePay maps `capture_method` and `installments`
  from `POST /payment_check`, leaving out a value it cannot read; Stripe's
  session reports neither, so both are `None`. Neither changes `is_paid()`.
  Custom adapters add them with `with_payment_method` and
  `with_installments`.
- Capital: `OneOffCheckoutRequest::with_notification_url(url)` sends one
  checkout's payment notification to its own URL instead of the provider's
  default, for example a URL with a per-checkout token, since InfinitePay's
  webhook is unsigned. The URL must be HTTPS, without credentials or a
  fragment, and at most 2048 bytes. InfinitePay sends it as the link's
  `webhook_url`; Stripe, whose webhooks go to the endpoints configured on the
  account, refuses the request with `UnsupportedOperation`, also with a
  `mock_*` key. A request without a URL keeps its 13.0.0-alpha.5
  `request_digest()`. An adapter that sends the URL marks the checkout with
  `OneOffCheckout::with_notification_url_sent`, and the billing conformance
  kit's new `checkout.notification_url` case fails an adapter that neither
  sends nor refuses it. Reported by the vene.win application.
- Connect's `DeviceAuthorizationResponse::new(device_code, user_code,
  verification_uri, expires_in)`, so a custom `Provider::request_device_code`
  can build the response that became `#[non_exhaustive]` in 13.0.0-alpha.6
  without going through serde; `verification_uri_complete` and `interval` are
  public fields set after it. `ExchangeParams` documents that an optional
  nonce is assigned to its public `expected_nonce` field.
- The book has a Brazilian Portuguese version of the first-hour path
  ([Primeira hora com o Rullst](https://rullst.github.io/Rullst/book/pt-BR/index.html)):
  the README quickstart, Getting Started, tutorials 01, 02, 03, 05 and 11 and
  the REST API quickstart, under `docs/src/pt-BR/`, each linked from its
  English page. Each translation names the English commit it was translated
  from, and its code blocks are the English page's, unchanged, which
  `documentation.yml` checks (`.github/check-translations.py`), so the
  English doctests and first-hour checks cover them. The pages declare
  `lang="pt-BR"`, so screen readers read them in Portuguese
  (`.github/set-book-language.py` sets it after `mdbook build` and
  `documentation.yml` checks it). The rest of the book stays in English.
- `cargo rullst footprint` reports the compiled dependency count beside the
  `Cargo.lock` count, in the terminal ("Compiled deps") and in JSON
  (`measured.compiled_dependency_count`, an additive key of
  `rullst.footprint.v1`): the third-party packages of `Cargo.lock` that
  `cargo tree --locked --offline --edges normal,build` lists for the project's
  package, the host platform and the default features, which is what Cargo
  compiles. The lockfile count also holds other platforms' dependencies,
  dev-dependencies and optional dependencies no feature enables. Run outside
  a project directory, or before the project was built, it reads
  `NOT MEASURED` with the reason. `[footprint.budgets]` accepts a
  `compiled_dependency_count` limit, and the starter footprint budgets of CI
  record it.
- `cargo rullst footprint --page-weight` accepts the `https://` origin of a
  published site (`--url https://app.example --page-weight`), to weigh what a
  visitor downloads with the server's or CDN's compression: the same
  `Accept-Encoding: zstd, br, gzip` requests, bodies counted as sent, first
  and repeat visits. Only the page is weighed: an `https://` URL needs
  `--page-weight`, refuses `--bench` and `--image`, and reports the binary
  size, idle memory, dependency counts and CPU time as not measured, with
  target mode `remote_url` and its own report notes. Credentials, a path, a
  query or a fragment in the URL are still refused, a redirect to another
  host is listed as a third party and not followed, and a site that cannot
  be reached exits with status 1. Every page weighing now bounds one response
  at 32 MiB, a visit at 256 MiB, redirects at five in a row and both visits
  at 180 seconds, reporting what a bound leaves out as `unfetched`. Requested
  by the plataforma, vene.win and capoeira applications.
- `cargo rullst footprint` reports the start-up time of the release binary it
  starts, in the terminal ("Startup time") and in JSON (`startup`, an
  additive section of `rullst.footprint.v1`): it starts the binary up to five
  times, each a new process on a new loopback port stopped before the next,
  times each start from the spawn to the first HTTP answer to `GET --path`
  (any status, probed every 5 ms), and gives the median, the fastest and the
  slowest start, every start's time and how many starts it timed (`runs`).
  It stops starting once the timed starts add up to 20 seconds, so a slow app
  is started fewer times, and measures the last start. A scale-to-zero host,
  such as Azure Container Apps, adds this time to the first request after an
  idle period. An app found with `--url` and a published `https://` site
  have no start-up time and read `NOT MEASURED` with the reason.
  `[footprint.budgets]` accepts a `startup_ms` limit on the median; the
  starter footprint job of CI reports the figure without limiting it. The
  figure is not the `startup_s` of the Rullst/Benchmarks suite, which times
  containers at a 0.25 s probe interval.
- `rullst::i18n` formats numbers, money and dates for seven more locales
  with CLDR 48.0 data: `es-419` (Latin American Spanish), `es-AR`, `es-CL`,
  `es-CO`, `es-MX`, `es-PE` and `es-UY`, which until now wrote like Spain's
  `es` (`1234,56 ARS`). `es-AR` now writes `$ 1.234,56` for pesos and
  `es-MX` writes `$1,234.56`. `Currency` has ten more constants with each
  locale's symbol: `ARS`, `MXN`, `CLP`, `COP`, `PEN`, `UYU`, `CAD`, `AUD`,
  `CHF` and `CNY` (ISO 4217 minor digits; `CLP` has none), so `en` writes
  `CA$1,234.56` and `es-PE` writes `S/ 1,234.56` instead of the ISO code.
  The new `Locale::currency_name(currency)` returns CLDR's display name of
  any currency with a constant (`Some("Peso argentino")` in `pt-BR`), and
  `None` for other codes. ([#636](https://github.com/Rullst/Rullst/issues/636))
- `examples/mail-postmark-driver` shows how an application writes its own
  mail transport for a provider Rullst does not ship, with Postmark: a
  `MailDriver` that maps Reply-To, attachments, inline images and
  `List-Unsubscribe` to Postmark's fields, captures mail offline for an
  empty or `mock_*` token, and keeps only the HTTP status of a failure. Its
  `PostmarkWebhook` checks the webhook's Basic credentials in constant time
  and records Postmark's suppressions (hard bounces, spam complaints,
  unsubscriptions) for `SuppressionGuard`. The offline tests run the
  `rullst-mail` conformance kit. The mail guides link it and say that
  SendGrid, Mailjet and the other removed providers follow the same shape.
  ([#638](https://github.com/Rullst/Rullst/issues/638))
- The [v13 migration guide](https://rullst.github.io/Rullst/book/migration-v13.html#upgrading-an-alpha5-application-to-alpha6)
  has an alpha.5 to alpha.6 checklist: every breaking change since
  13.0.0-alpha.5, what to do about it and the `cargo rullst upgrade` rule that
  locates it, or that no rule does. The plan, the Markdown report and the
  JSON `migration_guide` of an alpha.5 (or later 13.0 prerelease) project now
  link it instead of the alpha.4 to alpha.5 checklist.
- The production monitor serves a second document next to `rullst.monitor.v1`:
  `GET /_rullst/monitor/v2` (`rullst.monitor.v2`, `MONITOR_V2_PATH`) has every
  version 1 field plus `traces` and `security`, with the same credentials,
  limits and headers. `traces` lists up to 50 sampled request summaries
  (method, route pattern, status, duration, ORM operations, possible N+1; at
  most one ordinary request per 100 ms and one `5xx` or slow request per
  10 ms) and per-kind totals of the `SpanCollector`, never span names.
  `security` reports the `SecurityStore` counters, the active honeypot ban
  count, the events recorded since start and the type and time of the kept
  events, never their details or client addresses. Version 1 is unchanged.
- The standalone Studio reads `rullst.monitor.v2` and has two new project
  pages: **Traces** (`/studio/traces`, the sampled requests and span totals)
  and **Security** (`/studio/security`, the security radar). For an
  application before 13.0.0-alpha.6 it falls back to `rullst.monitor.v1` when
  version 2 answers `404`, remembers that for ten minutes, and the two pages
  say that the application serves version 1 only.
- `rullst-orm` has its own date/time types for model fields and query values,
  built on `jiff` 1.0 (re-exported as `rullst_orm::jiff`, so applications use
  the same version): `rullst_orm::Timestamp` (a UTC instant, for
  `timestamp_tz()` columns), `DateTime` (a date and time without a zone, for
  `timestamp()`), `Date` and `Time`, also reachable as `rullst::orm::…`. Each
  wraps the jiff type of the same name, dereferences to it and converts to and
  from it (results of jiff arithmetic convert back with `into()`), and
  `Timestamp::now()` reads the clock. They replace the `chrono` types
  `DateTime<Utc>`, `NaiveDateTime`, `NaiveDate` and `NaiveTime` without a
  visible change: they bind and decode on SQLite, PostgreSQL and MySQL/MariaDB
  with the same bytes on every driver, the same SQLite text and the same
  MariaDB `DATETIME` parameter for a UTC instant in generated writes, filters
  and `Orm::raw`, and read every stored form the `chrono` decoders read, so
  old and new rows mix in one column; `Display`, `Debug` and serde write
  chrono's text (`2026-10-15 09:30:00.500 UTC`, `2026-10-15T09:30:00.500Z`),
  `FromStr` and serde read every text chrono read (and jiff's forms), and
  `Default` is chrono's (the Unix epoch, 1970-01-01, midnight). Reading
  differs where jiff's range ends: `DateTime`, `Date` and `Time` hold years
  -9999 to 9999 and `Timestamp` -9999-01-02T01:59:59Z to
  9999-12-30T22:00:00.999999999Z (chrono read years up to ±262,142), so a
  value outside is a decode or parse error, never clamped; this includes the
  end-of-time sentinel `9999-12-31 23:59:59` in a PostgreSQL `timestamptz` or
  MySQL/MariaDB `DATETIME` read as a `Timestamp` (find such rows with
  `WHERE col > '9999-12-30 22:00:00+00'` on PostgreSQL or
  `WHERE col > '9999-12-30 22:00:00'` on MySQL/MariaDB; a `timestamp` column
  read as `DateTime` keeps the full range). A stored leap second
  (`23:59:60.5`) reads as `23:59:59.5`; PostgreSQL `infinity`/`-infinity` is a
  decode error where chrono panicked; and a MySQL/MariaDB zero or truncated
  binary date/time value is an error where chrono's decoder could panic.
  `RullstValue` gains the `Timestamp`, `CivilDateTime`, `CivilDate` and
  `CivilTime` variants, and `#[derive(Nexus)]` gives these fields the
  `DateTimeUtc`, `DateTime`, `Date` and `Time` widgets by type, so an
  application type named `Date` or `Timestamp` stays a text field. Because
  `rullst::db::*` now also exports `DateTime`, `Date`, `Time` and `Timestamp`,
  combining it with `use chrono::prelude::*` makes `DateTime` ambiguous;
  import one by name. The `chrono` types keep working until they are removed
  before 13.0.0-alpha.6 is published.
- `rullst_orm::{Timestamp, DateTime, Date}` have arithmetic that returns the
  ORM types instead of jiff's: `checked_add`, `checked_sub`, `saturating_add`,
  `saturating_sub` (with a `jiff::SignedDuration`, a `jiff::Span` or a
  `std::time::Duration`, as jiff accepts), `duration_until` and
  `duration_since` (taking the ORM type or jiff's), and `tomorrow`/`yesterday`
  on `DateTime` and `Date`. These methods replace the jiff methods of the same
  names that `Deref` reached before. There are no `+`/`-` operators, which
  would panic on overflow. `Date::days_until` and `Date::days_since` count
  whole days.
- `DateTime::date()` and `DateTime::time()` return `rullst_orm::Date` and
  `rullst_orm::Time`.
- `Timestamp::to_rfc3339()` writes the same text as chrono's
  `DateTime<Utc>::to_rfc3339()`: a `+00:00` offset and 0, 3, 6 or 9 fraction
  digits (`2026-10-15T09:30:00.500+00:00`).
- A reference to any of the four types converts into its jiff type
  (`From<&rullst_orm::Date> for jiff::civil::Date`, and so on), so
  `locale.format_date(&model.due_on, style)` compiles.
- Server-side login sessions for `rullst_session` cookies:
  `rullst::auth::session_registry` (features `session-registry-sqlite`,
  `session-registry-postgres` and `session-registry-mysql` of `rullst-auth`;
  `auth-session-registry-sqlite`, `-postgres` and `-mysql` of `rullst`).
  `SessionRegistry` keeps one row per sign-in in the table
  `rullst_auth_sessions` of the application's own SQLx pool, which a
  migration creates with `create_table` (the application then uses
  `connect`, which creates nothing) or `open` creates on first use, and
  issues `v3.` cookies that carry a random 256-bit session secret
  besides the account, its session epoch and the expiry; the row stores only
  a SHA-256 digest of the secret, so a copy of the database yields no cookie.
  Every request checks the row by primary key, without a cache. Sign-out
  (`sign_out`, `revoke`) ends every copy of the cookie, which a stateless
  cookie could not; `list_sessions` shows an account's sessions (sign-in
  time, hour of last use, browser and platform family, no IP address or raw
  `User-Agent`), and `revoke_session`, `revoke_other_sessions` and
  `revoke_all_sessions` sign out one, the others or all of them
  (`revoke_all_sessions_on` inside the caller's transaction). An account
  keeps at most 50 sessions, the least recently used one making room, and
  `purge_expired` deletes expired rows in batches of up to 1,000.
  `decrypt_session_claims` refuses `v3.` cookies, so a route that skips the
  registry fails closed; the session epoch keeps working. A request is
  checked when it starts, so one already running when its session is revoked
  completes. `revalidation(&current)` is the check that ends a Server-Sent
  Events stream or WebSocket of the session: at once when a registry of the
  same process revokes it, and within one revalidation interval when another
  process does. Applications that do not enable a registry feature are
  unchanged.
- Long-lived responses can be revalidated while they stay open:
  `RealtimeSse::channel_revalidated` and `subscribe_revalidated`, and
  `WebSocket::with_revalidation`, take a `rullst::realtime::Revalidate`
  check (or `revalidate_with` of an async closure) that runs every
  revalidation interval (15 seconds by default,
  `RealtimeSseConfig::with_revalidation_interval`, 1 second to 5 minutes)
  and when the check signals a change, with a 5-second deadline; the stream
  or socket ends when it fails. `WebSocket` gained a type parameter for its
  check, which defaults to `NoRevalidation`, so `WebSocket::new` and existing
  uses are unchanged.
- `cargo rullst auth` and the SaaS starter use the registry: a
  `*_create_rullst_auth_sessions_table` migration owns its table (rolling it
  back drops it), registration and
  sign-in register a session, `/logout` deletes it, the new "Your devices"
  page (`/sessions`, `src/controllers/sessions_controller.rs`) lists the
  account's sessions and signs out one of them or every other one, a password
  change deletes the account's sessions and gives the asking browser a new
  one, and a password reset and "Sign out everywhere" delete them all.
  `make:mfa` and `make:oauth` register their sign-ins the same way in such a
  starter, and `make:oauth`'s `LinkAndResetPassword` policy deletes the
  account's sessions in the transaction that removes its password; in a
  starter generated before 13.0.0-alpha.6 they keep issuing session-epoch
  cookies. `auth_middleware::revalidation(&session)` is the check for a
  Server-Sent Events stream or WebSocket of the session.
- The book has a Scope and limits page (`docs/src/scope-and-limits.md`, also
  in Brazilian Portuguese): what Rullst does not do by design, and what
  depends on external services, hardware or upstream releases, for every
  13.x release. Each release's Known limitations keep only the items specific
  to that release.
- `https://rullst.win/compare/` (and `/pt-br/comparar/`) compares Rullst, Loco
  and Topcoat topic by topic: rendering, database, authentication and security
  defaults, background jobs, mail, billing, admin and observability, CLI,
  deployment, stability and support window, and maturity. Each Loco and
  Topcoat fact names the version it was checked against (`loco-rs 1.3.1`,
  `topcoat 0.12.1`, 14 November 2026). Its benchmark rows are rendered at site
  build time from the Rullst/Benchmarks results, and say that the first
  measurement is in progress until those results exist. A "How to read these
  numbers" block ("Como ler estes números") above the results says what
  1.00× Axum means, which direction is better for each figure (responses per
  second higher, latency and memory lower), why the ratio is compared rather
  than the absolute number (each framework ran on its own hosted machine) and
  what the two Rullst rows are. A `Rullst (minimal)` card ("Rullst
  (mínimo)") follows the Rullst one: the framework without the generated
  application's security layers, beside the application as
  `cargo rullst new` generates it; it is left out when the results have no
  minimal row.
- `rullst-orm` can set the journal mode of the application's SQLite database:
  `Orm::init_with_config(url, OrmConfig::default().with_sqlite_journal_mode(SqliteJournalMode::Wal))`
  (or `SqliteJournalMode::Delete`), and an application that `Server` starts
  sets `sqlite_journal_mode = "wal"` or `"delete"` under `[database]` in
  `Rullst.toml`, which `Server` and the Artisan commands (`db:migrate`, …)
  apply. The first connection sets the mode and checks the mode SQLite
  reports; a read-only database or a filesystem without shared memory fails
  initialization with `Error::DatabaseError`. PostgreSQL/MySQL URLs and
  in-memory SQLite ignore it. Without the setting nothing changes: `Orm::init`
  and existing applications keep the mode recorded in the database file, and
  `synchronous` stays `FULL` in both modes. `cargo rullst doctor` now names
  the WAL journal of a SQLite file (counting its `-wal` file in the size) and
  warns when a WAL database is on an NFS, SMB, 9P, AFS or Ceph mount;
  `deploy:doctor` accepts the new key and rejects other values.
- The standalone Studio can show alerts as desktop notifications. On the new
  **Settings** page (`/studio/settings`), enable them and allow them once in
  the browser; every Studio page then reads new notifications every 15
  seconds and shows them with the browser's Notifications API. A project is
  notified at most once per quiet period (10 minutes by default, 1 to
  1,440); alerts in between are counted in its next notification or in a
  summary when the period ends. The setting is kept in the project list.
- Two alert rules in the standalone Studio: **p99 latency** and **Security
  events** (this many security events recorded between two polls, from a
  `rullst.monitor.v2` document). The history keeps p99 latency and the
  security events total; an older history database gains the two columns
  when it opens.
- The standalone Studio can reach monitored projects and webhooks through a
  proxy. The **Proxy** section of its Settings page selects direct
  connections (the default, as before), the proxy variables of its
  environment, or an explicit `http://` or `https://` proxy URL with a
  `NO_PROXY`-style exception list. The variables are chosen by the target's
  scheme, as curl and reqwest choose them: `HTTPS_PROXY` (else `ALL_PROXY`)
  for `https://` and `HTTP_PROXY` (else `ALL_PROXY`) for `http://`, upper case
  before lower case, except for the hosts of `NO_PROXY`; a proxy that needs a
  password comes from them and is never stored. Loopback hosts are always
  direct and Studio sends `http://` only to loopback, so only `https://`
  connections use the proxy, as a `CONNECT` tunnel that never sees a token.
  SOCKS proxies are not supported: a `socks5://` or `socks5h://` value, like
  a malformed one, blocks every connection instead of connecting directly,
  and the Settings page names the variable or setting.
- `cargo rullst upgrade` reports more of the 13.0.0-alpha.6 changes that
  earlier only the alpha.5 to alpha.6 checklist named, each as a review
  finding: `V13-SCHEDULER-CRON-FIELDS`, a string literal passed to
  `Scheduler::task`, `task_in_tz`, `deferrable_task` or
  `deferrable_task_in_tz` that Core's new cron evaluator refuses because a
  field starts or ends with `,`, `-` or `/` (the rule runs the evaluator, so
  only refused expressions are reported); `V13-CSRF-TOKEN-COMPARED`, code and
  tests that compare a CSRF token with the `rullst_csrf` cookie's value
  (`==`, `assert_eq!`, `.eq`, `.ct_eq`, or a page body that `.contains` the
  cookie), which fails now that the embedded token is masked per response;
  `V13-JSONWEBTOKEN-12`, `EncodingKey::from_secret` and
  `DecodingKey::from_secret` calls, such as those of `make:cors-jwt`
  middleware, while a manifest declares `jsonwebtoken` 11 or earlier;
  `V13-ED25519-DALEK-3`, an `ed25519-dalek` 2 requirement in a workspace that
  builds Rullst's `ed25519-dalek` 3 through `rullst-iot` or
  `rullst-connect`; `V13-SQLITE-WAL-AVAILABLE`, once per SQLite project
  whose `Rullst.toml` has no `sqlite_journal_mode`, for information (WAL
  stays opt-in); and `V13-AUTH-SESSION-REGISTRY`, the session-epoch cookie
  calls of the files `cargo rullst auth`, the SaaS starter, `make:mfa` and
  `make:oauth` generated before alpha.6, while no manifest enables a session
  registry feature. The checklist's session step now lists the files to
  change and how to compare them with a project the alpha.6 CLI generates.
  `V13-CONNECT-INFALLIBLE-NEW-REMOVED` also reports the `new` of a provider
  that the package defines with `define_provider!`, in any of its files.
- `cargo rullst upgrade` reports where an application's chrono values meet
  the Rullst APIs that take jiff values since 13.0.0-alpha.6, each as a
  must-change finding on the "`chrono` replaced by `jiff`" row of the
  migration guide: `V13-ORM-CHRONO-TYPES`, a chrono type (`DateTime<Tz>`,
  `NaiveDateTime`, `NaiveDate`, `NaiveTime`, also inside `Option`, another
  generic, a type alias or a `use … as` rename) in a field of a
  `#[derive(Orm)]` or `#[derive(Nexus)]` model, a `rullst::orm::chrono`,
  `rullst::db::chrono` or `rullst_orm::chrono` path, `sqlx::types::chrono`
  or a bare `chrono::` path that only Rullst's dependencies made available,
  `RullstValue`'s chrono variants, a chrono value passed to
  `RullstValue::from` or a query method, and an SQLx read or `FromRow`
  field that decodes chrono without SQLx's own `chrono` feature; `V13-LOCALE-JIFF-DATES`,
  `Locale::format_date`, `format_time` and `format_datetime` calls;
  `V13-MAIL-JIFF-TIMESTAMPS`, Mail's `send_at`, `with_scheduled_at` and the
  `expires_at` of `PasswordResetAt` and `EmailLoginAt`; and
  `V13-CAPITAL-INVOICE-JIFF-DATE`, Capital's `Invoice::new`. An
  application's own chrono code is not reported.
- `V13-MESSAGING-CRON-POSIX` reports each `RecurringDefinition::new` call
  for review, now that messaging schedules read cron expressions with the
  scheduler's POSIX syntax, except a string literal that means the same
  under both syntaxes. A literal's finding gives its POSIX form for a
  schedule not yet stored (weekday numbers moved down by one) or why there is
  none (both day fields restricted, a field the old syntax joined with its
  neighbour or split, a form the new syntax refuses).
- A finding can carry a note for its location: the plan prints it as
  `line N: …` under the finding, the Markdown report as a sub-item, and the
  `rullst.upgrade-plan.v1` JSON adds a `note` key to each source finding
  (`null` when there is none).
- `cargo rullst upgrade` reports, for review, a struct literal or tuple-struct
  call with the name and fields of a Rullst type that became
  `#[non_exhaustive]` in a file that names no Rullst crate but imports a glob
  (`use super::*;`), which can bring the type in unnamed
  (`V13-NON-EXHAUSTIVE-LITERAL-GLOB`). `V13-DEPLOY-CADDY-ENCODE` and
  `V13-DEPLOY-CADDY-HEALTH` also read a `Caddyfile` in `deploy/`, `ops/`,
  `infra/` or `docker/`, besides the project root.
- The alpha.5 to alpha.6 checklist maps chrono's methods to jiff's and to
  the ORM types' own `to_rfc3339`, checked and saturating arithmetic,
  `tomorrow`/`yesterday`, `days_until`/`days_since` and `date`/`time`.

### Changed

- **Breaking:** `Server`'s access log no longer writes each `[HTTP]` line to
  stdout from the request. Every request wrote and flushed its line while
  holding the stdout lock, so a slow reader (a pipe, a container log driver)
  held up the requests that finished meanwhile and the Tokio workers queued on
  the lock. A background thread now writes the queued lines in batches, a few
  milliseconds after their responses. The queue holds 8192 lines and 2 MiB;
  when stdout cannot keep up and it is full, further lines are dropped instead
  of slowing the server, and the next batch writes `[HTTP] access log: N lines
  dropped because stdout did not keep up`. A graceful shutdown waits up to one
  second for the queued lines; a killed process loses them.
- `rullst-ai`'s `InMemoryToolAuditTrail` now validates each event as
  `DurableToolAuditTrail` does. An event with an empty or oversized principal,
  an invalid tool identifier, incomplete or oversized approval evidence, or no
  risk outside a denial is not recorded, and `record` returns
  `ToolExecutionError::AuditUnavailable` with the durable trail's message.
  Events built by `ToolRegistry::execute` always pass; only an event that an
  application builds or deserializes itself can be refused.
- `rullst-iot` (signed OTA verification), `rullst-connect` (the mock identity
  provider of its `axum` feature) and `cargo-rullst` (`iot:keygen`,
  `iot:sign`) use `ed25519-dalek` 3 instead of 2. Keys, signatures and the
  bytes `iot:sign` writes are unchanged, and the `no_std` build still works
  on `thumbv7em-none-eabihf`, `thumbv6m-none-eabi` and
  `riscv32imac-unknown-none-elf`. An application that turns on the
  precomputed tables through feature unification now declares
  `ed25519-dalek = { version = "3", default-features = false, features = ["fast"] }`:
  a 2.x requirement builds a second copy and leaves the tables off. The
  micro:bit V2 fixture's firmware is about 3.3 KB larger; the board was not
  re-measured.
- `rullst-connect` and `rullst-auth` (`jwt`) use `jsonwebtoken` 12, still
  with the `aws_lc_rs` backend only. ID tokens are verified as before, except
  that jsonwebtoken now refuses a token whose `crit` header names an
  extension it does not implement, and a `sub`, `iss` or `aud` claim of the
  wrong JSON type when that claim is checked, instead of skipping the check.
  `cargo rullst make:cors-jwt` adds `jsonwebtoken` 12, and its middleware
  handles `EncodingKey::from_secret` and `DecodingKey::from_secret`, which
  now return a `Result` (an empty key is refused). Middleware generated
  earlier keeps the `jsonwebtoken` 11 its project declares; moving it to 12
  takes the same two changes.
- `rullst-security` pins `jsonschema` `=0.61.2` (was `=0.60.2`), so
  `JsonSchemaPolicy` takes its validation fixes: `.` in `pattern` and
  `patternProperties` no longer matches `\r`, U+2028 or U+2029, and
  `date-time`, `date` and `time` values with `+`, `,`, `-`, `.` or `/` where
  a digit belongs, some of which 0.60 accepted, are refused. A body that
  passed only because of them now gets `422`. The pin stays exact, with its
  reason in the workspace `Cargo.toml`: the policy decides which bodies a
  route accepts, and jsonschema's 0.x patch releases change that decision.
- `cargo rullst auth` now needs exactly one strict database profile
  (`strict-sqlite`, `strict-postgres` or `strict-mysql`, as
  `cargo rullst new --database ...` selects) and enables its session registry
  feature (`auth-session-registry-sqlite`, `-postgres` or `-mysql`). A project
  that selects `drivers-all` or several profiles is refused before anything
  is written. In the SaaS starter and new `cargo rullst auth` scaffolds,
  `auth_middleware` inserts the signed-in account's `AuthenticatedSession`
  beside its id, `POST /password/change` reads it instead of decoding the
  cookie again, and a storage failure during sign-out answers 503 and keeps
  the cookie instead of clearing it.
- Changelog entries are now one file per change under `changelog.d/` instead
  of lines under `## [Unreleased]` in `CHANGELOG.md`, so parallel pull
  requests no longer conflict there. Release preparation merges them with
  `.github/assemble-changelog.py --release <version> --date <date>`, a release
  is not admitted while unmerged fragments remain, and a pull-request check
  refuses new lines under `## [Unreleased]`. See `changelog.d/README.md`.
- A page or API request costs less in a generated application. The three
  middlewares of the `static/` mount (pre-compressed siblings, the cache
  policy and content-hashed names) wrap only `/static` instead of every
  route; the CSP nonce of a request is drawn only when a handler reads it or
  the response is an HTML document; the CSRF mask of each response comes
  from a ChaCha12 generator per thread, seeded and reseeded from the
  operating system, instead of a system call per response, while the cookie
  token is minted from the operating system's random source (before, from
  `rand`'s thread generator); the CSRF cookie and the access-log line are
  built without float or `format!` work. A random-source failure still
  answers `500` without any token, and every security layer stays on. On an
  AMD EPYC 7763 runner the Blank starter's `GET /json` went from 0.44 to
  0.53 times the throughput of its routes without any layer (53,700 to
  63,200 requests per second, 37.6 to 31.3 µs of server CPU per request), as
  the `Generated stack throughput` job of `bench.yml` measures, now with a
  `static/` folder as in a generated project.
- `cargo-rullst` uses `jiff` 1 instead of `chrono` for the times it writes:
  migration file names, the daily animation stamp, the times of audit,
  SBOM, compliance and footprint reports, the upgrade backup directory and
  the HTTP dates the footprint page-weight check reads. The text is the same
  as before, byte for byte (local `YYYYMMDDHHMMSS` migration stamps, RFC 3339
  times with `+00:00` and 0, 3, 6 or 9 fraction digits).
- **Breaking:** projects that `cargo rullst new` and the generators create
  use `rullst::orm::Timestamp` (set with `Timestamp::now()`) for
  `created_at`, `updated_at` and the other instants of the SaaS, auth, OAuth
  and billing code instead of chrono's `DateTime<Utc>`. `make:jwt` reads the
  clock with `std::time` and no longer adds a `chrono` dependency.
  `make:migration:auto` maps `Timestamp`, `DateTime`, `Date` and `Time` to
  `timestamp_tz()`, `timestamp()`, `date()` and `time()` columns, and refuses
  a field still typed with chrono (`DateTime<Utc>` or a `Naive…` type),
  naming `V13-ORM-CHRONO-TYPES`.
- **Breaking:** `Scheduler::task`, `task_in_tz`, `deferrable_task` and
  `deferrable_task_in_tz` evaluate cron expressions with Core's own
  five-field evaluator instead of the `cron` crate, which leaves the
  dependency graph (9 fewer packages in the Blank and API starters, compiled
  and in `Cargo.lock`). The syntax, the day-of-month or day-of-week rule,
  time zones and occurrences from 1970 through 2100 are unchanged, checked
  against the `cron` crate by property tests. Each field must now be valid
  on its own: the `cron` crate joined a field that starts or ends with `,`,
  `-` or `/` with its neighbour, so `1, 2 * * *` ran at minutes 1 and 2 of
  every hour from January to July only. Such an expression now fails with
  `SchedulerError::InvalidCron`, whose messages now name the field.
- With `storage-multipart`, Core encrypts the multipart recovery records
  (`MultipartCheckpoint`) with the RustCrypto `aes-gcm` crate instead of
  `ring`, so `rullst-core` no longer depends on `ring` with any feature. The
  `mp1.` format, its associated data and `MultipartKey` are unchanged:
  checkpoints written by earlier releases still open with the same key, as
  tests with records written by the `ring` code and with NIST and Wycheproof
  AES-256-GCM vectors check. The key schedule is now cleared when the last
  clone of a `MultipartKey` is dropped.
- **Breaking:** the Core security baseline (`headers_middleware`, and
  `Server` in staging and production) puts the request's CSP nonce only into
  the policy of a response that can be an HTML document: `Content-Type`
  `text/html` or `application/xhtml+xml`, or none. Every other response
  (JSON, plain text, images, files) gets the policy without a nonce, computed
  once instead of rendered per response: the configured `csp` when it has no
  `{NONCE}`, otherwise the default directives with `script-src 'self'` and
  `style-src 'self'`. That policy is stricter, since no inline script or style
  can match it. `Extension<CspNonce>` is unchanged; a page served with another
  `Content-Type` loses its nonce-carrying inline scripts and styles.
  Nexus now answers an edit form that cannot be loaded with an HTML fragment
  (`text/html`) instead of plain text, like the form itself, so it keeps the
  nonce policy.
- **Breaking:** the CSRF middleware decides which `GET` and `HEAD` requests
  are static files, which never mint a token or set the `rullst_csrf`
  cookie, by path instead of by extension. A static file is a path below the
  new `[security]` `csrf_static_prefixes` (default `/static/` and
  `/.well-known/`) or one of `csrf_static_paths` (default `/favicon.ico`,
  `/robots.txt`, `/sitemap.xml`, `/manifest.webmanifest` and `/sw.js`, the
  files generated projects serve). Until now any path ending in `.json`,
  `.xml`, `.txt`, `.js`, `.css`, an image or `.wasm` extension counted, so a
  dynamic page such as `/report.json` had no `CsrfToken` on a first visit;
  it now gets one. Files served at other paths (an application's own
  `nest_service("/assets", ServeDir::new(..))`) now set the cookie for a
  visitor who has none: list their prefix in `Rullst.toml`, or call the new
  `SecurityConfig::with_csrf_static_prefix` and `with_csrf_static_path`
  builders; `SecurityConfig::is_csrf_static_path` reports the decision, and
  `validate` rejects a prefix that does not start and end with `/`.
  Verification of state-changing requests is unchanged.
  `cargo rullst upgrade` reports such file services
  (`V13-CSRF-STATIC-PREFIXES`), and `deploy:doctor` no longer reports the two
  settings as unknown.
- The `Caddyfile` that `cargo rullst deploy` writes compresses pages and
  other application responses (`encode zstd gzip`) now that the CSRF token
  in pages is masked per response. Until now pages were sent uncompressed
  because of BREACH. Static files keep their pre-compressed `.br`/`.zst`
  siblings, which Caddy passes through unchanged. An existing `Caddyfile`
  is not changed; `cargo rullst upgrade` reports one without `encode`
  (`V13-DEPLOY-CADDY-ENCODE`).
- The CI workflow that `cargo rullst new` writes says, above its Rust setup
  step, that every Cargo and compiler warning fails the job (the
  `setup-rust-toolchain` default `CARGO_BUILD_WARNINGS=deny`, which it
  keeps), and that since Cargo 1.100 this includes a dependency that no
  target uses (`cargo::unused_dependencies`). It names the fix: remove the
  dependency, or allow the lint in `[lints.cargo]` when the dependency is
  intentional.
  [Testing your application](https://rullst.github.io/Rullst/book/testing-your-app.html)
  and Getting Started say the same.
- **Breaking:** `/health` and `/ready` no longer report the framework version.
  Every `rullst::health` router answered `"version":"13.0.0-alpha.5"` to any
  visitor, which tells a scanner which known vulnerabilities to try.
  `health_router()` and `health_router_with_lifecycle` now answer `status`,
  `uptime_seconds` and `timestamp` (with the lifecycle counts on `/ready`),
  and `health_router_with_version(app_version)` and
  `health_router_with_lifecycle_and_version` add only the application's
  `app_version`. The framework version stays on the authenticated production
  monitor (`framework.version` of `GET /_rullst/monitor/v1`).
  `HealthProbeResponse` and `ReadinessProbeResponse` lose their `version`
  field, and `HealthProbeResponse` is `#[non_exhaustive]`. The CLI's
  generated deploy, Kubernetes and container checks read only the status
  code and are unchanged. `cargo rullst upgrade` reports code and scripts
  that read `version` from a probe (`V13-HEALTH-FRAMEWORK-VERSION`) and uses
  of the removed field (`V13-HEALTH-PROBE-VERSION-FIELD`).
- **Breaking:** Core, Mail and Capital use jiff 1.0 instead of chrono for
  instants and calendar dates
  ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html):
  chrono is no longer maintained). The changed signatures:
  `Locale::format_date(&self, impl Into<jiff::civil::Date>, DateStyle)`,
  `format_time(&self, impl Into<jiff::civil::Time>, TimeStyle)` and
  `format_datetime(&self, impl Into<jiff::civil::DateTime>, DateStyle,
  TimeStyle)` (they took `&impl chrono::Datelike`, `&impl chrono::Timelike` and
  a reference to a value of both; pass civil values by value or a
  `&jiff::ZonedDateTime`); Mail's `Message::send_at` field
  (`Option<jiff::Timestamp>`) and method (`send_at(impl Into<jiff::Timestamp>)`),
  the memory driver's `with_scheduled_at(impl Into<jiff::Timestamp>)` and the `expires_at:
  jiff::Timestamp` of `AccountEvent::PasswordResetAt` and
  `AccountEvent::EmailLoginAt`; Capital's `Invoice::date` field and
  `Invoice::new(invoice_id, customer_email, date: impl Into<jiff::Timestamp>,
  currency)`; the `impl Into` parameters also take the ORM's `Timestamp`.
  Replace `chrono::Utc::now()` with `jiff::Timestamp::now()`, `Utc::now() +
  Duration::minutes(5)` with `Timestamp::now() +
  jiff::SignedDuration::from_mins(5)` (or `checked_add`) and `.timestamp()` with
  `.as_second()`. What users, peers and storage see is unchanged: queued mail
  and invoice JSON keep chrono's RFC 3339 form (`2026-10-22T15:45:30.250Z`, 0, 3,
  6 or 9 fractional digits) and read what chrono wrote, invoices print the
  same `YYYY-MM-DD` date, the Resend `scheduled_at` field, the account-mail
  expiry line and the log driver's lines keep their `+00:00` (or local) offset,
  and security event times keep three fractional digits. Core's scheduler
  computes the same occurrences, daylight-saving rules included: the cron
  differential tests now check golden vectors recorded from the `cron` crate,
  which is no longer a dev-dependency. jiff becomes a non-optional Core
  dependency (`scheduler-tz` still adds the time-zone database), and Core, Mail
  and Capital no longer depend on chrono. `examples/mail-postmark-driver` uses
  jiff too, with the same webhook event identifiers.
- **Breaking:** `rullst-media`'s remaining public enums and all-public
  structs are decided for the 13.0 freeze. `PlaybackKind`, `ProviderMode`
  and `sqlite::Lifecycle` are `#[non_exhaustive]`, so a `match` on them
  outside the crate needs a wildcard arm, and so are `ProviderBinding`,
  `RemoteVideo`, `WebhookHeaders` and `sqlite::Asset`, which code outside the
  crate no longer builds with a literal. New constructors:
  `ProviderBinding::new(library, mode, environment)` and
  `RemoteVideo::new(id, library, title, description, processing,
  length_seconds, mp4_720p)` for an application-owned `VideoProvider`, and
  `WebhookHeaders::new(version, algorithm, signature)` for the route that
  passes Bunny's signature headers to `verify_notification`. `Asset` comes
  from the store and is only read. `Action` and `Scope` stay exhaustive on
  purpose: the host's authorizer must map every action, and the scope is the
  authorization boundary. `cargo rullst upgrade` reports these matches and
  literals (`V13-NON-EXHAUSTIVE-MATCH`, `V13-NON-EXHAUSTIVE-LITERAL`), and the
  public API check no longer exempts any `rullst-media` type.
- **Breaking:** `rullst-media`'s `Processing` is `#[non_exhaustive]` and has a
  new `Playable` state. Bunny's API status 8 (`JitPlaylistsCreated`, from
  just-in-time encoding with Premium Encoding) now maps to `Playable` instead
  of `Processing`: the playlists exist, so Bunny's player streams the video
  while the remaining encoding goes on. Status 7 (`JitSegmenting`) stays
  `Processing`, since the first segments do not exist yet, and `Ready` still
  means status 4 (`Finished`). `MediaService` publishes a `Playable` video and
  grants it only `PlaybackKind::Embed`, because Bunny supports just-in-time
  playback only in its own player; `Hls` and `Mp4_720p` return
  `MediaError::Unsupported` until the video is `Ready`. A published video
  whose next read is neither `Playable` nor `Ready` is withdrawn, as before.
  Webhook status codes are a separate numbering and still only trigger a
  refresh. New `Processing::is_playable()` and `Processing::allows(kind)` tell
  an application whether a video can be watched now and with which kind. A
  `match` on `Processing` outside `rullst-media` needs a wildcard arm;
  `cargo rullst upgrade` reports each one (`V13-MEDIA-PROCESSING-MATCH`).
  Reported by the plataforma application.
- **Breaking:** Messaging's recurring schedules (`schedules-postgres`) read
  new cron expressions as POSIX five-field cron, exactly as Core's
  `Scheduler::task` does: weekdays 0-7 (0 and 7 are Sunday; it was 1 for
  Sunday to 7 for Saturday), a day matching *either* day field when both are
  restricted (both had to match), and each field valid on its own. Every
  `RecurringDefinition::new` builds a POSIX definition, stored with a
  `"syntax":"posix"` marker; an expression that only the old grammar accepts,
  such as `1, 2 * * *`, fails with `InvalidInput("POSIX five-field UTC cron;
  this expression uses the legacy syntax")`. Definitions stored earlier have
  no marker and keep the old grammar (`CronSyntax::Legacy`, deprecated,
  removal planned for 14.0), so their occurrences never change. The new
  `CronSyntax` enum, `RecurringDefinition::syntax` and
  `RecurringMetadata::syntax` (from `create` and `schedules`) tell them apart,
  and `RecurringDefinition::posix_equivalent` gives the POSIX expression with
  exactly a legacy definition's occurrences (`0 9 * * 1` gives `0 9 * * 0`),
  or `None` when there is none (both day fields restricted, for example).
  `PostgresRecurringStore::create` keeps a stored legacy definition: one with
  the same expression and fields replays it, still legacy, with a `tracing`
  warning; any other difference fails with the new
  `RecurringError::LegacyDefinition` (cancel it and create the POSIX
  definition under a new name; a cancelled name is never reused). An earlier
  13.0 prerelease cannot read definitions written with the marker. The `cron`
  crate and chrono are no longer dependencies: legacy expressions run on a
  port of the crate's grammar checked against golden vectors recorded from
  it.
- The [compatibility policy](https://rullst.github.io/Rullst/book/compatibility-policy.html#minimum-supported-rust-version)
  makes MSRV changes in 13.x predictable: a minor release raises the MSRV only
  when a dependency, a security fix or a concrete need requires it, and only
  to a Rust release published at least six months before that minor release.
  Patch releases still do not raise it, and a raise still needs a changelog
  entry, updated manifests and documentation and a green MSRV job. The policy,
  Tutorial 01 and the REST API quickstart now name the latest stable Rust as
  the recommended toolchain; Rust 1.96.0 stays the minimum.
- A new informational workflow, `msrv-tests.yml`, runs every night and on
  demand the unit and integration tests of Core, the ORM on SQLite, Security,
  Auth, the two macro crates and the `rullst` facade, and the facade's
  doctests, on Rust 1.96.0. The required MSRV job only compiles the workspace.
- `rullst-nexus` and `rullst-studio` no longer depend on `chrono`. Nexus reads
  date, time, date-time and UTC form values with `jiff` 1.0 and binds the new
  `rullst_orm` types (`RullstValue::CivilDate`, `CivilTime`, `CivilDateTime`
  and `Timestamp`), which every driver receives exactly as it received the
  `chrono` values before; its `tz` feature moves from `jiff` 0.2 to 1.0. Forms
  accept and refuse the same values, store the same text and show the same
  inputs in the administrator's time zone, including years 0 and 10000 UTC
  that an offset reaches from 0001 and 9999: an instant after
  9999-12-30T22:00Z, which a `jiff` timestamp cannot hold, is bound as the
  RFC 3339 text the `Any` pool already sent for it. Studio's request log keeps
  its `2026-10-15T09:30:00.500+00:00` timestamps.
- **Breaking:** for the 13.0 public API freeze, every publicly reachable enum,
  and every struct whose fields are all public, is now either
  `#[non_exhaustive]` or documented as exhaustive on purpose, so a 13.x
  release can add a variant or a field without breaking applications. 39
  enums (the errors, statuses, kinds, modes and backends that can grow, such
  as `StorageError`, `SecurityError`, `SubscriptionStatus`, `ModelOperation`,
  `ColumnDefault`, `AgeError`, `JwtPolicyMode` and IoT's `NodeStatus`) and 103
  structs (among them `FieldMeta`, `RegistryEntry`, Mail's `Message`,
  `ConnectUser`, `ExchangeParams`, `AuthCallback`, `HttpResponse`, `Passkey`,
  `WebhookEvent`, `QueuedJob`, `TraceSpan`, `ToolParam`, `PaginationResult`
  and `TimingGuardConfig`) are `#[non_exhaustive]`. A `match` on one of these
  enums outside its crate needs a wildcard arm, and a struct literal of one
  of these structs, `..Default::default()` included, no longer compiles
  outside its crate: use the constructors, several of them new
  (`FieldMeta::new(..).hidden().readonly()`,
  `ExchangeParams::new(code).with_code_verifier(..)`, `ConnectUser::new`,
  `HttpRequest::new`, `HttpResponse::new`, `TokenExchangeForm::new`,
  `Passkey::new`, `WebhookEvent::new(..).with_ends_at(..)`,
  `WebhookEventRecord::new`, `RevenueMetrics::new`, `QueuedJob::new`,
  `QueuedJobDetail::new(..).with_error(..)`, `TraceSpan::new`,
  `ToolParam::new`, AI's `Message::new`, `RagRetrievalError::new`,
  `RagAuditError::new`, `PaginationResult::new`, `PrivacyReport::new`,
  `RegistryEntry::new`, `NexusState::new` and `TimingGuardConfig::new`), or
  start `AuthCallback` and `ClaimedOutboxEvent` from `default()` and
  `ProviderCapabilities` from `PORTABLE` or `NONE`. Reading and assigning
  public fields keeps working. `#[derive(Orm)]`, `#[derive(PersonalData)]`
  and `#[derive(Nexus)]` generate constructor calls, and the SaaS starter's
  Nexus models and the `make:oauth apple` controller no longer write
  literals; projects generated before alpha.6 have such literals to rewrite.
  The authorization and decision enums, closed sets and versioned wire
  formats stay exhaustive on purpose, so a new variant there breaks callers
  until they handle it: Labs' `Action`, `Teardown`, `LeaseStatus` and
  protocol v1 structs, Privacy's `AgeDecision`, `AgeOutcome`, `Assurance` and
  `AgeDeclaration` and the `AgeMethod` and `RiskLevel` inputs of the
  Verus-proven `AgePolicy::permits`, Auth's `CeremonyKind`, Core's `AttributePresence`,
  `CompletionStatus` and `AbortStatus`, IoT's `MqttQos` and `PinState`,
  Studio's `DistributedTraceStatus`, `TraceBatchV1` and
  `DistributedTraceSpanV1`, and the newtypes `ValidatedJson`,
  `ValidatedForm`, `Inject`, `RawHtml` and the ORM's `Json`.
  `cargo rullst upgrade` reports each `match` without a wildcard arm
  (`V13-NON-EXHAUSTIVE-MATCH`) and each literal
  (`V13-NON-EXHAUSTIVE-LITERAL`), and the public API snapshot check now
  fails on a new public enum or all-public struct that is neither
  `#[non_exhaustive]` nor documented as exhaustive on purpose.
- **Breaking:** every `#[derive(Orm)]` and `#[derive(TursoModel)]` model now
  declares what `save()` writes to a stored row, and a model that does not
  choose no longer compiles. Until now a model without a
  `#[sqlx(skip)] snapshot: RowSnapshot` field silently got full-row updates,
  so two requests that changed different fields of one row lost one of the
  changes (a student's XP award vanished when a profile edit loaded before it
  was saved). Declare the field to write only the changed columns
  (recommended, and what the CLI generates), or `#[orm(full_row_save)]` on the
  struct to keep writing every column; the compile error shows both lines, and
  a model with both fails too. Turso-primary models always write every
  column: they declare `#[orm(full_row_save)]`, and a `RowSnapshot` field on
  them, which they ignored, no longer compiles. `cargo rullst upgrade` reports
  each model without a valid choice at its struct name (`V13-ORM-SAVE-MODE`).
- The Turso models that `cargo rullst make:model`, `make:chat-session` and the
  Turso Blank starter write declare `#[orm(full_row_save)]`, and
  `generate:models` names the dirty-tracking field `row_snapshot` for a table
  with a `snapshot` column instead of generating a full-row model. The ORM
  examples and the blog example declare a `RowSnapshot` field.
- **Breaking:** passkeys are an opt-in feature. `rullst-auth`'s
  `auth::passkey` module (`PasskeyAuth`, `PasskeyConfig`, `Passkey`, the
  shared ceremony manager and `SqlitePasskeyStore`) compiles only with the new
  `passkeys` feature, which `sqlite` and `passkey-postgres` include; in the
  `rullst` facade, `auth` no longer brings passkeys and the new
  `auth-passkeys` feature does (`auth-sqlite` and `auth-passkey-postgres`
  include it). Nexus and the generated starters use no passkeys and do not
  enable it. Code that names `rullst::auth::passkey` without one of these
  features fails to compile (E0432/E0433); `cargo rullst upgrade` locates it
  (`V13-AUTH-PASSKEYS-FEATURE`). See the
  [migration guide](https://rullst.github.io/Rullst/book/migration-v13.html).
- Passkey public keys and assertion signatures are checked with aws-lc-rs
  instead of `p256` (the point check at registration and in the passkey
  stores) and `ring` (the signature check), and aws-lc-rs is compiled into
  `rullst-auth` only with `passkeys`. The SaaS starter, like any application
  with `auth` or `nexus` but without passkeys, resolves 18 fewer packages in
  its `Cargo.lock` (349 to 331) and compiles 17 fewer crates. Every decision
  is the same: differential tests run both implementations on valid, high-S
  and low-S signatures, wrong messages and keys, malformed DER, points off the
  curve or with a coordinate of `p` or more, the point at infinity and other
  encodings, and both give the expected result on the 484 Wycheproof ECDSA
  P-256 SHA-256 vectors. High-S signatures are still accepted, as WebAuthn
  allows.
- The staging and production stack of `Server` serves 1.4 to 1.8 times as
  many requests. In the Rullst/Benchmarks comparison a generated application
  answered `GET /json` at 0.21 times the requests per second of Axum on the
  same machine; on GitHub runners the same application went from 0.25 to
  0.44 times the throughput of its routes without any layer on an AMD EPYC
  7763 runner (29 300 to 51 500 requests per second, p99 6.5 ms to 3.7 ms)
  and from 0.38 to 0.53 on a faster one (89 000 to 123 000), as the new
  `Generated stack throughput` job of `bench.yml` measures and now requires. The security
  baseline (secure headers, secure framework cookies, WAF, CSRF) runs as one
  middleware instead of seven layers, in the same order and with the same
  responses (two around a CORS layer); the header values derived from
  `[security]` are computed once instead of for every response, the WAF no
  longer allocates to compare an ASCII path or `User-Agent` without case, the
  access log and `Vary: HX-Request` share one layer, the access log is
  written by a background thread, and only HTML responses render a CSP with
  the request's nonce. Every layer stays on by default.
- **Breaking:** before the 13.0 freeze, three pre-1.0 crates that break every
  few months left the public API, so that 13.x releases can update them as
  private dependencies; the public dependencies of 13.x go from 28 to 25.
  `DistributedTelemetry::layer` returns
  `impl tracing_subscriber::Layer<S> + Send + Sync + 'static` instead of
  `tracing_opentelemetry::OpenTelemetryLayer<S, opentelemetry_sdk::trace::SdkTracer>`,
  so `opentelemetry_sdk` and `tracing-opentelemetry` are private. Code that
  wrote that type writes `impl Layer<S>` or boxes the layer, and calls of
  `OpenTelemetryLayer`'s own builder methods on it (`with_location`,
  `with_threads`, …) are dropped: the minimized pipeline removes the
  attributes and events they add. `registry().with(runtime.layer())`,
  `.with_filter(..)` and `.boxed()` keep working, the subscriber type must be
  `Send + Sync`, and the exported spans and `TraceParent` are unchanged.
- **Breaking:** `ValidationError::ValidationError` carries the new
  `rullst::FieldErrors` instead of `validator::ValidationErrors`.
  `messages()` and `codes()` return each field path's messages and validator
  codes, `is_empty()` whether any failed, and `as_any()` reaches the
  `validator` errors by downcasting; `FieldErrors::validate(&payload)`,
  `FieldErrors::default()` and `add(field, code, message)` build one, so a
  handler can add a failure such as a taken email address to the same `422`
  response. The JSON response, the HTMX fragment, `Display` and `Debug` are
  unchanged. `validator` stays a public dependency through `rullst::Validate`
  and the bound of `ValidatedForm` and `ValidatedJson`.
- `Studio::with_openapi` and `api_playground::router` take any
  `serde::Serialize` document instead of utoipa 6's `OpenApi`: the `OpenApi`
  of any utoipa version, or a `serde_json::Value`, so `utoipa` is private and
  an application on utoipa 5 can use Studio again.
  `.with_openapi(ApiDoc::openapi())` compiles as before; an argument whose
  type came from the parameter (`Default::default()`, an untyped
  `serde_json::from_str`) now names it. A utoipa document renders exactly as
  before; another OpenAPI 3.1 or 3.2 document is listed too, and for any
  other document the page says it cannot list the operations and links the
  JSON, which `/studio/api/openapi.json` serves as given.
- `cargo rullst upgrade` reports these with the must-change rules
  `V13-TELEMETRY-LAYER-TYPE`, `V13-VALIDATION-FIELD-ERRORS` and
  `V13-STUDIO-OPENAPI-INFERRED`, and no longer reports
  `V13-STUDIO-UTOIPA-6`, which asked a workspace on utoipa 5 to move to 6.
- The compatibility policy lets a 13.x minor release support a newer,
  incompatible major of a public dependency behind a new opt-in feature,
  side by side with the 13.x line when both can be compiled into one
  application; the default stays on the 13.x line. It also records why
  `tower-sessions` stays public: Connect's `axum-session` extractors read
  the `Session` that the application's own `SessionManagerLayer` inserts.
- The repository toolchain and the stable-pinned workflows move from Rust
  1.99.1 to 1.100.0. Projects generated by `cargo rullst new --docker` (and the
  Tailwind stage of `cargo rullst add tailwind`) build their Docker image from
  `rust:1.100.0-slim-bookworm`. The Rust 1.96 MSRV is unchanged. Verus keeps
  its own 1.98.1 toolchain, and Kani, Miri, the sanitizers and fuzzing keep
  their pinned nightlies.
- The `auth_middleware` that `cargo rullst make:auth` and the SaaS starter
  generate inserts the account it loaded for the session check as
  `Extension<User>`, and the generated dashboard renders it instead of
  querying the account a second time. A signed-in request now runs the
  session lookup and one account query; the session row is still read on
  every request, so a revoked session fails on its next one. With this and
  SQLite pools that no longer ping a connection before each query, the SaaS
  starter's signed-in `GET /dashboard` serves about 1.5 times as many
  requests (5,700 to 8,500 per second on an AMD EPYC 7763 runner, 350 to
  234 µs of server CPU per request). The `Generated stack throughput` job of
  `bench.yml` now measures that page and requires its ratio to the minimal
  stack in `.github/stack-throughput/budget.toml`.
- Studio and Nexus no longer depend on `rullst-security`. `SecurityStore` and
  `LiveSecurityEvent`, with `BannedIpRecord`, `TelemetrySnapshot`,
  `normalize_ip` and `SECURITY_EVENT_SCHEMA_VERSION`, are now defined in
  `rullst_core::security`, and `rullst-security` re-exports them at the same
  paths, so applications change nothing: the `rullst-security` layers and the
  Studio and Nexus security pages still share one `SecurityStore::global()`.
  Each generated starter's `Cargo.lock` lists 49 fewer packages (SaaS 398 to
  349, Blank and API 374 to 325), and a `rullst-studio` dependency with its
  default features builds 48 fewer (`jsonschema`, `ammonia` and the rest of
  `rullst-security`'s graph). The facade's `rullst::security` module also
  names these types without the `security` feature.
- **Breaking:** `Server` applies the CSRF check and the secure headers in every
  environment, development and test included, and the hot-reload server of
  `cargo rullst dev` wraps each router generation in the same baseline. Until
  13.0.0-alpha.5 only staging and production had them, so development
  accepted a `POST`, `PUT`, `PATCH` or `DELETE` without the double-submit
  token in an application whose router did not add `csrf_middleware` itself
  (the API starter, a custom router); it now refuses it with `403`, as
  production does. Outside staging and production `Strict-Transport-Security`
  is sent only over HTTPS, the CSRF cookie carries `Secure` over HTTPS as
  before, and the WAF still only reports. `apply_security_baseline` behaves
  the same way for `Environment::Development` and `Environment::Test`.
- Projects created by `cargo rullst new` no longer add `csrf_middleware` and
  `headers_middleware` to their router, which `Server` now applies in every
  environment; a request paid for both twice, and the generated stack now
  serves about 20 % more requests per second (51 500 to 62 000 on the
  `Generated stack throughput` runner, 0.43 to 0.52 of the same routes
  without layers). `cargo rullst upgrade` reports
  these layers in an existing router (`V13-ROUTER-BASELINE-LAYERS`), and
  `make:privacy` and `make:age-gate` work with a router without a CSRF layer.
  The generated contract tests that call `router()` directly wrap it in
  `apply_security_baseline`.
- The website has one landing page, at `https://rullst.win/` in English and
  `https://rullst.win/pt-br/` in Brazilian Portuguese, with a flag language
  switcher. `https://rullst.win/Rullst/` now redirects there; the book and the
  benchmark dashboards stay under `/Rullst/`. The page adds an Integrations
  section with the three evidence levels of README.md's table (checked against
  it by `validate-site.py`), a Performance note that dates the cross-framework
  comparison to June 2026, the Rullst Academy section, the SaaS demo and a
  wake-up note on each Azure-hosted demo. The full privacy notice is published
  from this repository at `/privacy.html` and `/pt-br/privacy.html`.
- A SQLite pool created by `Orm::init`, `Orm::init_with_options` or
  `Orm::init_with_replicas` no longer pings each connection before handing
  it out (SQLx's `test_before_acquire`). The connection is a file the
  process opened itself, and the round trip to its worker thread cost about
  as much as a primary-key query. A connection that failed still fails its
  next query, and SQLx then closes it. PostgreSQL and MySQL pools keep the
  check.
- SQLite-only applications compile no TLS stack. The Blank and API starters
  with SQLite went from 316 to 257 packages in `Cargo.lock` and from 234 to
  212 compiled third-party packages, with no rustls, aws-lc-rs, aws-lc-sys or
  webpki roots, and their release binaries are about 27 % smaller (10.5 MB
  to 7.7 MB in CI); the Blank starter without a database also dropped to 257.
  `rullst-orm` enables SQLx's `tls-rustls-aws-lc-rs` only with its PostgreSQL
  and MySQL drivers (`strict-postgres`, `strict-mysql`, `drivers-all`,
  `pgvector`), Core's `orm` and `strict-sqlite` no longer build rustls, and
  newly generated SQLite projects declare `sqlx` without
  `tls-rustls-aws-lc-rs`. A project generated earlier keeps its TLS stack
  until it removes that feature from a SQLite-only `sqlx` dependency.
- `Server` start-up still installs aws-lc-rs as the rustls process default
  wherever TLS is used, through Core's new `tls` feature: Core's
  `strict-postgres`, `strict-mysql`, `drivers-all`, `storage-s3` and
  `telemetry`, the `rullst-ai`, `rullst-capital` and `rullst-mail` crates,
  the OAuth and PostgreSQL features of `rullst-auth` and the facade's other
  HTTPS, Redis and PostgreSQL features enable it, and CI checks every facade
  feature. The facade's new `tls` feature enables it for an application whose
  own code makes rustls connections and relied on `orm` installing that
  default. `rullst-connect`'s `postgres` and `mysql` features and
  `rullst-auth`'s `session-registry-postgres` and `session-registry-mysql`
  now enable SQLx's TLS themselves.
- Studio's revenue dashboard (`/studio/capital`, `/api/revenue`,
  `rullst_studio::revenue_dashboard`) and its `rullst-capital` dependency are
  behind Studio's new `capital` feature, on by default in `rullst-studio` and
  enabled by the facade's `capital` together with `studio` (the SaaS starter
  has both). Without it `/studio/capital` says how to enable it and
  `/api/revenue` answers 404.
- Projects that `cargo rullst new` generates with SQLite (Blank, SaaS and API
  starters) set `sqlite_journal_mode = "wal"` in `Rullst.toml`, with a comment
  on why and how to turn it off: in WAL mode readers stop locking the database
  file for every statement and stop waiting for the writer (the SaaS starter's
  signed-in dashboard used 2–7 % less server CPU per request on CI runners).
  SQLite then keeps
  `rullst.db-wal` and `rullst.db-shm` next to the database, so the database
  file alone is no longer a backup, and WAL must not be used on a network
  filesystem (NFS, SMB, Azure Files: set `"delete"` there). The `Dockerfile`
  and `compose.yaml` that `cargo rullst deploy` writes say so beside the data
  volume, and the VM guide's backup section adds the restore command
  (`sqlite3 ".restore"` with the app stopped). Existing projects are not
  changed; see the "SQLite WAL journal" row of the migration guide to opt in.
- The standalone Studio's project list (`projects.json`) is forward
  compatible. A Studio keeps the fields it does not know in every object and
  writes them back unchanged when it saves, so an older 13.x Studio no longer
  drops what a newer one stored; they are bounded to 32 fields per object,
  names of 64 bytes and 16 KiB of JSON per object. Names, base URLs, alert
  thresholds and notification settings are still validated as when they are
  saved. The proxy setting is checked when it is used: a proxy mode of a
  newer Studio is kept and blocks every connection until another is chosen.
  `version` now counts incompatible changes only: a later 13.x adds fields
  and never raises it, and a file with a higher version is refused without
  being changed, with the new `ProjectError::NewerFormat`, whose message
  names the Studio that reads it (from the file's `min_studio_version`).
  `AlertRules` deserialization ignores unknown fields. A Studio older than
  this release still refuses the file once a setting new in this release is
  saved (desktop notifications, a proxy, a p99 or security-events alert
  rule); update every Studio that shares the file first.

### Removed

- **Breaking:** `rullst-orm` no longer depends on `chrono` (RUSTSEC-2026-0543,
  unmaintained). The `rullst_orm::chrono` (`rullst::orm::chrono`) re-export, the
  `RullstValue::DateTime`, `NaiveDateTime`, `Date` and `Time` variants and the
  SQLx codecs for `chrono` model fields are gone: use `rullst_orm::Timestamp`,
  `DateTime`, `Date` and `Time` (and `RullstValue::Timestamp`,
  `CivilDateTime`, `CivilDate`, `CivilTime`), which store, read, format and
  serialize as the `chrono` types did, and `rullst_orm::jiff` for date
  arithmetic. `#[derive(Nexus)]` no longer infers widgets from a field's
  `chrono` spelling; the ORM's date/time types get theirs by type. Redis
  query-cache keys of date/time values are unchanged.
- **Breaking:** `rullst-ai`'s `AiClient::structured_prompt` and
  `GuardrailReport::is_safe`, deprecated in 12.0.0, were removed.
  `structured_prompt` took no schema and always returned
  `AiError::UnsupportedCapability`: call `json_prompt` for parseable JSON or
  `structured_prompt_with_schema` for output the provider checks against a
  JSON Schema. Replace `is_safe()` with `passed_heuristics()`, which returns
  the same value under a name that does not promise safety. `cargo rullst
  upgrade` reports both (`V13-AI-DEPRECATED-REMOVED`, a review finding, because
  `is_safe` is a common method name).
- **Breaking:** the infallible `new` constructors of the `rullst-connect`
  providers, deprecated in 12.0.0, were removed: `AppleProvider`,
  `Auth0Provider`, `CognitoProvider`, `DiscordProvider`, `FacebookProvider`,
  `GithubProvider`, `GoogleProvider`, `LinkedinProvider`, `MicrosoftProvider`
  and `XProvider`, and the `new` that `define_provider!` generated for a
  provider of the application's own. On invalid configuration they returned
  a disabled provider whose redirect was `about:blank` and whose requests
  failed. Call `try_new` with the same arguments and handle its
  `ConnectError::InvalidConfiguration`. `CredentialMode::Invalid` and
  `CredentialMode::is_invalid`, which only such a provider reported, were
  removed with them; `CredentialMode` is `#[non_exhaustive]`, so a `match`
  with a wildcard arm keeps compiling. `cargo rullst upgrade` reports the
  built-in providers' `new` and `CredentialMode::Invalid`
  (`V13-CONNECT-INFALLIBLE-NEW-REMOVED`); the compiler names the others.
- **Breaking:** `rullst_core::Queue::purge_completed_jobs` (`rullst::queue::Queue`),
  deprecated in 12.0.0, was removed. Despite its name it removed failed jobs:
  call `Queue::purge_failed_jobs`, which does the same, or
  `purge_completed_history` to remove completed jobs where the driver keeps
  them. The `QueueDriver::purge_completed_jobs` hook that custom drivers
  implement is unchanged. `cargo rullst upgrade` reports
  `.purge_completed_jobs()` calls in files that name `Queue`
  (`V13-QUEUE-PURGE-COMPLETED-REMOVED`, a review finding, because a
  `QueueDriver` still has that method).
- **Breaking:** `rullst-iot`'s `OtaManager::new`, `OtaManager::verify_signature`
  and `OtaManager::commit_update`, deprecated in 12.0.0, were removed with
  `OtaError::LegacyApiUnsupported`, the error all three always returned. Build
  the manager with `OtaManager::new_with_trusted_key` (or
  `new_with_counter_store`), verify with `begin_update` or `verify_update` and
  commit with `commit_verified_update`. `cargo rullst upgrade` reports each use
  (`V13-IOT-OTA-LEGACY-REMOVED`). The micro:bit V2 hardware suite drops its
  `ota_legacy_api_fails_closed` check.
- **Breaking:** the Mail APIs deprecated in 12.0.0 were removed:
  `ResendDriver::new` and `AwsSesDriver::new` (use `try_new`, which returns a
  `MailError` for invalid configuration instead of failing later in `send`),
  `Message::with_open_tracking` and `Message::with_click_tracking` (use
  `try_with_open_tracking` and `try_with_click_tracking`), and
  `TrackingEngine::generate_open_token`, `generate_click_token`,
  `inject_open_pixel` and `rewrite_links` (use their `try_` forms, which
  return a `TrackingError` instead of an empty token or the unchanged HTML).
  `cargo rullst upgrade` reports each use (`V13-MAIL-DEPRECATED-REMOVED`).
- **Breaking:** `Nexus::build` and `Nexus::into_router`, deprecated in 12.0.0,
  were removed. Both returned a router that answered every request with 503
  when the access policy was missing or invalid. Call `Nexus::try_build()`,
  which returns that error as a `NexusBuildError` at start-up. `cargo rullst
  upgrade` reports `.build()` and `.into_router()` calls in files that name
  `Nexus` (`V13-NEXUS-INFALLIBLE-BUILD-REMOVED`, a review finding, because
  another builder in the file can have a `build` method).
- **Breaking:** `rullst_orm::schema_diff` (`extract_tables_from_ast`,
  `ParsedTable` and `ParsedField`), deprecated in 13.0.0-alpha.5, was removed
  with the `syn` and `walkdir` dependencies it alone used, so applications
  with the ORM no longer build them for it. Nothing in Rullst called it, and
  it has no library replacement: write a migration from the models with
  `cargo rullst make:migration:auto`, or read their tables and columns with
  `cargo rullst inspect schema --json`. `cargo rullst upgrade` reports each
  use (`V13-ORM-SCHEMA-DIFF-REMOVED`).
- **Breaking:** the `#[route]` marker attribute of `rullst-macros`
  (`rullst::route`, `rullst_core::route`), deprecated in 12.0.0, was removed.
  It never registered a route: it returned the function unchanged and refused
  arguments. Delete the attribute and register the handler with
  `rullst::routes!` (`get("/path" => handler)`); there is no other
  replacement. `cargo rullst upgrade` reports the attribute and its imports
  (`V13-ROUTE-MARKER-REMOVED`).
- **Breaking:** `rullst-security`'s `RateLimiter::with_distributed` and
  `AuditChain::new`, deprecated in 12.0.0, were removed. `with_distributed`
  selected a distributed backend that does not exist, so every request was
  refused; `try_with_distributed` still reports that as
  `RateLimitError::DistributedBackendUnsupported` at start-up, and the
  `redis-rate-limit` feature's `RedisRateLimiter` shares a budget between
  processes. Replace `AuditChain::new(key, logger)` with
  `AuditChain::try_new(key, logger)?`, which rejects a weak key (shorter than
  32 bytes or with fewer than eight distinct byte values) at start-up instead
  of building a chain that refuses every event. `cargo rullst upgrade`
  reports both (`V13-SECURITY-DEPRECATED-REMOVED`).

### Fixed

- `rullst-auth`: Cargo 1.100 writes test and bench binaries to
  `target/<profile>/build/<package>/<hash>/out/<name>-<hash>` instead of
  `target/<profile>/deps`. The development `APP_KEY` resolution now treats
  both locations as a test harness, so `cargo test` on Cargo 1.100 again keeps
  a generated key in memory instead of writing it to the per-user state
  directory.
- On aarch64 (Linux arm64 servers such as Graviton and Ampere, and Apple
  silicon), aws-lc-rs 1.18 with aws-lc-sys 0.44 rejected some valid ECDSA
  P-256 signatures: every signature whose s is 2^k or n − 2^k with k from 64
  to 255, because AWS-LC's aarch64 modular inverse mishandled a zero low limb
  (aws/aws-lc#3715). Passkey assertions, ES256 JWTs and TLS ECDSA signatures
  verify through it. It only rejected valid signatures, never accepted an
  invalid one, and an honest signer's s falls in that set with a probability
  of about 2^-247. `rullst-auth` (with `passkeys`) now requires aws-lc-rs
  1.19.0, which uses aws-lc-sys 0.47.0 (AWS-LC 5.12.0) with the fix; an
  application that gets aws-lc-rs only through rustls or jsonwebtoken picks
  it up with `cargo update -p aws-lc-rs`.
- **MSRV erratum:** Rust 1.96.0, the minimum supported Rust version that
  13.0.0-alpha.1 through 13.0.0-alpha.5 declare (`rust-version = "1.96.0"`),
  was not verified for any of them. The required `Check MSRV (Rust 1.96.0)`
  CI job installed 1.96.0 with `rustup default`, but `rust-toolchain.toml`
  overrides the default, so the job compiled the workspace with the
  repository's pinned toolchain instead (Rust 1.99.0 for alpha.1, 1.99.1 for
  alpha.5), as it had since the file was added with Rust 1.97.1 on
  25 July 2026. Since PR #709 the job forces 1.96.0 with `RUSTUP_TOOLCHAIN`
  and fails unless `rustc` reports that version, and the new daily
  `msrv-tests.yml` workflow runs the central crates' tests on Rust 1.96.0.
  The first check with Rust 1.96.0 ran on the 13.0.0-alpha.6 source and
  passed; the published alphas were not rechecked.
- `/docs` from `rullst::scalar::scalar_docs_router` (and the controller that
  `cargo rullst make:scalar` generates) was blank behind the security
  baseline, whose strict default Content Security Policy blocked the page's
  scripts; since 13.0.0-alpha.6 that applies in development too. The page now
  answers with a policy of its own, which the baseline keeps: the request's
  nonce on its inline style and scripts (and in a `csp-nonce` meta element,
  from which Scalar takes the nonce for the styles it inserts), the one pinned
  file `@scalar/api-reference@1.67.0/dist/browser/standalone.js`, loaded with
  Subresource Integrity, and the hashes of the style elements Scalar inserts
  without the nonce. It has no `'unsafe-eval'`, and `'unsafe-inline'` only in
  `style-src-attr`, for the computed `style` attributes Scalar sets. Scalar's
  remote fonts and its "Ask AI" agent, which calls `api.scalar.com`, are
  turned off. In Chromium the page renders with no policy violation and no
  console error.
  `render_scalar_html` returns the page without a nonce, loading the same
  pinned file with its integrity.
- When another process kept the file locked past the 5-second wait, the
  `initialize` and `open` of the Labs, Media, Supervision and Privacy SQLite
  stores could end with SQLite's busy result instead of a retry: on Linux
  SQLite's lock wait can run out before the equal pool wait, and only a pool
  timeout was tried again. Both are now tried again, three attempts in total,
  on every platform, and a step whose wait runs out at every attempt fails with
  a new typed error that only these calls return:
  `LabError::StorageTimeout`, `MediaError::StorageTimeout`,
  `SupervisionError::StorageTimeout` (also from `upgrade_event_schema`),
  `ConsentError::StoreTimeout` or `AgeError::StoreTimeout`, instead of
  `Storage`, `Busy` or `StoreUnavailable`. Nothing was changed, so startup can
  be tried again later.
- `SqliteBroker::connect` and its variants had no outer deadline and no retry:
  a locked file or a stalled disk kept them waiting on SQLite's 30-second
  waits. Each opening attempt now has a 10-second deadline and is tried again,
  three attempts in total, through the same helper as `WebhookOutbox::open`;
  when every attempt expires they fail with the new
  `MessagingError::StorageTimeout { operation: "connect" }`.
- The start-up retry tests of these stores and of `WebhookOutbox::open` ran on
  Windows only. They now run on every platform with the waits shortened to
  fractions of a second, holding the file under SQLite's exclusive lock past
  the wait.
- **Turso/libSQL:** saving a model whose text primary key a database
  `DEFAULT` fills now works on a multi-instance server (such as Turso Cloud)
  that answers the insert's interactive Hrana stream with a `base_url`: the
  commit or rollback goes to that URL when it has the configured endpoint's
  scheme, host and port. A `base_url` at another origin is refused with the
  new `PolyglotError::CrossOriginEndpoint` before anything, the auth token
  included, is sent there; the insert is not committed. Before, the client
  ignored `base_url` and such an insert failed without writing a row.
- `cargo rullst upgrade` no longer reports `V13-CREDENTIAL-RATE-LIMIT` at a
  call of the application's own `hash_password` (through `crate`, `self`,
  `super`, or a module or function the file imports from them or declares,
  such as `auth::hash_password` after `use crate::auth;`) when the package
  defines that function with its hashing under `run_password_work` or a
  semaphore permit, even in another module. Other calls (`rullst::auth`,
  `rullst_auth`, names imported from Rullst or another crate, glob imports,
  methods) are still reported, now at every unbounded call of a function
  rather than the first. The finding's message
  says that `// rullst-upgrade: reviewed V13-CREDENTIAL-RATE-LIMIT: <reason>`
  on the line above a call resolves a limit the rule does not follow.
  Reported by the plataforma application.
- **`cargo rullst upgrade`:** a rule that matches several lines of one file
  is reported at each of them. A review rule in Rust sources, a script or
  workflow rule and the project-file rules (`.env`, `Dockerfile`,
  `.cargo/config.toml`, `.gitignore`, Kubernetes YAML) reported only the
  first, so an application's `src/ai.rs` showed one of its three
  `V13-AI-HTTP-STATUS` uses. The plan and the Markdown report list a rule's
  lines in one file on one entry in line order (`src/ai.rs:12, 40, 77`);
  `--json` has one finding per location, sorted by file, line and code, and
  the counts count locations. A `rullst-upgrade: reviewed` marker still
  leaves out only its own location.
- `cargo rullst upgrade` no longer reports the review rules about how the
  deployed application behaves in test code: an inline `#[cfg(test)]`
  module, a `#[test]` or `#[tokio::test]` function or another
  `#[cfg(test)]` item of a production file, and files below `tests/` or
  named `tests.rs`, `*_tests.rs` or `*_test.rs`. The rules are
  `V13-CSRF-COOKIE-IN-PAGE`, `V13-CSRF-STATIC-PREFIXES`,
  `V13-ROUTER-BASELINE-LAYERS`, `V13-CREDENTIAL-RATE-LIMIT`,
  `V13-LMS-RECORD-PROGRESS`, `V13-ERP-DASHBOARD-ACCESS`,
  `V13-ERP-STORE-ORDER`, `V13-PAGE-CSP-NONCE`, `V13-PAGE-BOUNDS` and
  `V13-PORTFOLIO-PROFILE`; before, a controller's test module that read the
  CSRF cookie, for example, was reported as a page embedding it.
  Must-change rules and the review rules whose change a test also observes
  still report test code.
- On Windows, the durable AI audit trails (`DurableRagAuditTrail`,
  `DurableToolAuditTrail`) and both SIEM spools (`DurableSiemSpool`,
  `AuthenticatedSiemSpool`) could not roll back a partial write, for example
  on a full disk. They opened their file in append mode, and a Windows append
  handle has no write-data access, so truncating the partial frame always
  failed: the writer reported `RecoveryFailed`, became unhealthy, and the
  partial frame stayed in the file. On Windows they now open the file for
  reading and writing and seek to its end before each frame, so a failed
  write is rolled back as on Unix and the writer stays usable. The Unix open
  flags and O_APPEND writes are unchanged, as is the single-writer contract:
  one writer per file, and growth by anything else fails closed as an
  external modification.

### Security

- The time-bounded exception for RUSTSEC-2026-0543 (`chrono` unmaintained),
  added on 17 November 2026, is removed: no Rullst crate, generator, example,
  fuzz crate or fixture resolves `chrono` any more, so the supply-chain
  audits check it again with no exception.
- **Breaking:** the CSRF token that pages embed is masked per response, a
  defence against BREACH. `CsrfToken::as_str()` now returns
  `mask || (token XOR mask)` in URL-safe base64, with a fresh random mask
  for every request from a ChaCha12 generator per thread, seeded and
  reseeded from the operating system (86 characters for the 32-character
  token the middleware mints, which comes from the operating system's
  random source), instead of the `rullst_csrf`
  cookie value, which used to be the same in every response and could be
  recovered from a compressed page that also reflected attacker-controlled
  input. The middleware unmasks the `_token` field or `X-CSRF-Token` header
  and compares it with the cookie in constant time; it still accepts the
  cookie value itself, for clients that read the cookie, and nothing else.
  The cookie is unchanged. Code or tests that compared the embedded value
  with the cookie must submit it instead. The new
  `rullst::security::mask_csrf_token` masks a value read from the cookie;
  the `get_csrf_token` helpers that `make:auth`, the SaaS starter and
  `make:oauth` generate use it, and `cargo rullst upgrade` reports the older
  helper that embeds the raw cookie value (`V13-CSRF-COOKIE-IN-PAGE`). A
  multipart `_token` field may be up to 342 bytes (was 128). Masking covers
  the CSRF token only: an application should not show other secrets in a
  compressed page next to text from the request.
- `rullst-mail`'s SMTP transport requires `lettre` 0.11.24, which fixes RUSTSEC-2026-0560 to RUSTSEC-2026-0565 (published 2026-11-17): STARTTLS response injection by a man-in-the-middle, SMTP command injection through missing dot-stuffing after a bare CR or LF, a message for an address with a quoted local part sent to a different address, unbounded buffering of an SMTP reply, and panics on a whitespace-only `EHLO` line or a display name containing CR or LF. Applications that enable the `mail-smtp` feature get the fixed version when they update to this release.

## [13.0.0-alpha.5] - 2026-11-14

Fifth v13 prerelease, for evaluation, and the 13.0 feature and public API
freeze: 13.0.0-rc.1 will carry only fixes and documentation. It adds what the
three applications upgraded to alpha.4 asked for, fixes what they found, and
makes 13.0 smaller before its API is frozen:

- **`footprint`:** `cargo rullst green` is `cargo rullst footprint` again,
  without an alias (`rullst.footprint.v1`), and says that it measures and
  estimates, never certifies. It weighs a page as a browser would
  (`--page-weight`: first and repeat visits, requests, third-party origins),
  measures idle memory and CPU time on macOS and Windows as well as Linux,
  reads production bytes per request from the monitor and checks limits from
  `[footprint.budgets]` (`--check-budget`). CI budgets the generated starters,
  whose favicon shrank from 448 KB to 11 KB (the Blank home page's first
  visit from 501 KB to 64 KB).
- **Frontend toolkit:** `cargo rullst add tailwind` (the pinned,
  checksum-verified standalone Tailwind CLI, no Node.js), `cargo rullst add
  alpine` (Alpine.js's CSP build), `cargo rullst ui add` (accessible
  components copied into the application as Rust it owns) and
  content-hashed static asset URLs (`rullst::assets::url`, cached as
  immutable). New applications use htmx 2.0.11 with its Server-Sent Events
  extension (existing ones keep htmx 1.9.12 until they copy the new files),
  and generated Dockerfiles ship pre-compressed static files. `html!` accepts
  unquoted text and the attribute names Alpine.js and htmx use.
- **Testing kit for applications:** new projects get a smoke test of their
  pages, a CI workflow and Dependabot; `cargo rullst add browser-tests` adds
  Playwright and axe-core checks; `rullst::testing` checks HTML hygiene and
  security headers.
- **Provider conformance kits** (`conformance` features) let an
  application-owned payment provider, mail transport or video adapter prove
  offline that it behaves like the built-in ones. Capital gains a
  provider-neutral one-off checkout confirmed at the source, an InfinitePay
  adapter on its public Checkout API and localized invoices in integer minor
  units; Mail gains `Reply-To`; AI gains a typed HTTP status error.
- **Removed to keep 13.0 lean:** WebAssembly islands, Live components (server
  push now uses Server-Sent Events, `RealtimeSse`), typed server functions,
  the unused frontend adapters, the MongoDB, DuckDB and Qdrant adapters (now
  application recipes), the Academy production preset, the ERP and Portfolio
  examples and the Turso variants of `make:billing`; DeepSeek and Ollama are
  presets of the OpenAI-compatible adapter. The public API is cleaned up for
  the freeze: one path per item, internals made crate-private, no third-party
  types in public errors.
- **IoT:** streaming OTA verification, run on a micro:bit V2;
  `cargo rullst iot:keygen` and `iot:sign` to sign firmware manifests; and
  `rullst::iot_ingest`, an authenticated, bounded telemetry receiver (the new
  `examples/iot-gateway` ran with two Arduino Uno boards).
- **Labs, Supervision and Privacy** complete their 13.0 APIs:
  their outcome, state and choice enums are `#[non_exhaustive]`, Labs reports
  a `TimeLimit` outcome, and Supervision adds an obscured-camera observation
  and brightness and loudness statistics, so a browser sends numbers instead
  of frames or audio; its microphone path was validated on a real phone
  (speech and no speech recorded). `make:mfa`, `make:oauth` and
  `make:privacy` also work with an application's own sign-in.
- **Maturity tiers:** on the evidence of the acceptance runs, `rullst-iot`,
  `rullst-media` (Bunny Stream; its S3/R2 adapter stays experimental),
  `rullst-labs`, `rullst-privacy` and `rullst-supervision` move from
  Experimental to Extension, so no package is Experimental any more; Capital's
  InfinitePay adapter is supported for one-off payment links and
  source-confirmed notifications; and `cargo rullst footprint` joins the
  CLI's Core tier, while `make:iot`, `iot:keygen` and `iot:sign` follow
  `rullst-iot`.

`rullst_orm::schema_diff` is deprecated and will be removed in 14.0. Core and
Capital hash and sign with `sha2` and `hmac` instead of `ring` (which Core
keeps only for `storage-multipart`). The release still has twenty packages.
Pin `=13.0.0-alpha.5`. Upgrade steps
are in the
[v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha4-application-to-alpha5).

**Breaking:** code that uses a removed item no longer compiles. Replace
islands and Live components with htmx routes and `RealtimeSse`, server
functions with ordinary routes, frontend adapters with `Markup`, the MongoDB,
DuckDB and Qdrant adapters with the official crates (see the recipes),
`DeepSeekProvider` and `OllamaProvider` with
`OpenAiCompatibleProvider::deepseek` and `::ollama`, and
`ProductionPreset::academy()` with the application's own checks. Write
`rullst::orm` instead of `rullst::rullst_orm`; build Capital invoices from
amounts in minor units; add `reply_to` to exhaustive Mail `Message` literals;
add a wildcard arm to each `match` on the IoT codec errors, the Labs enums
and `ConsentChoice`; and match `AiError::HttpStatus` where code matched
`AiError::ApiError` for HTTP failures. In the CLI, `cargo rullst green` is
`cargo rullst footprint`, and `make:island`, `build:client`, `make:live`,
`academy:doctor` and `new --mongodb|--duckdb|--qdrant` exit with status 1
and name the replacement. `cargo rullst upgrade` has 32 rules for alpha.5,
15 of them must-change; while it reports a must-change finding, run it with
`--keep-on-failure`, which applies the versions and keeps the failed state
for you to fix.

### Known limitations

- The v12 line reached end of life on 16 October 2026; 12.3.0 is its last
  release. crates.io has yanked the `zip` releases that 12.x's Studio needs, so
  a new 12.x project no longer resolves its dependencies, and the documented
  v5 to 12.x upgrade path may not resolve either; use this release.
- Applications generated by earlier prereleases are not changed automatically.
  Follow the
  [alpha.4 to alpha.5 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha4-application-to-alpha5)
  (an older application follows the earlier checklists first).
  `cargo rullst upgrade` reports the uses of removed and changed APIs, the
  manifests and the scripts its rules can locate. It does not report a `?`
  that relied on a removed `From` conversion of a third-party error (the
  compiler names it), a direct `rullst-studio` dependency without default
  features that now needs `features = ["local"]`, or log parsers that expect
  request paths in the staging and production access log.
- Turso/libSQL support is deliberately bounded: it is a primary database only
  in the Blank and API starters, with its own client, and does not work with
  the SQLx `#[derive(Orm)]`, `Schema`, `artisan!`/`db:*`, `Server::with_db`,
  Nexus, Studio's database pages or `make:billing`. Full ORM parity is not
  planned (see the ROADMAP's decided non-goals). Saving a model whose text
  primary key a database `DEFAULT` fills uses an interactive Hrana stream,
  and the client does not follow a multi-instance server (such as Turso
  Cloud) that asks it to continue at another `base_url`, so such an insert
  fails without writing a row; integer keys are unaffected.
- `RUSTSEC-2026-0459` (bundled SQLite before 3.54, through `sqlx-sqlite`
  0.9.0 and every Rullst SQLite feature) and `RUSTSEC-2026-0440`
  (`astral-tokio-tar`, unmaintained, reached only through the integration
  tests' `testcontainers` dev-dependency) have time-limited exceptions until
  2027-01-28 in `docs/src/security-advisory-exceptions.md`, pending upstream
  fixes. Do not open SQLite files that a less trusted party can write. The CI
  workflow that `cargo rullst new` writes ignores `RUSTSEC-2026-0459` in its
  `cargo audit` step until the same date.
- Labs never executes learner code: the application owns the runner and its
  isolation ([runner contract](https://github.com/Rullst/Rullst/blob/main/docs/src/labs-runner-contract.md)).
  A Docker container per job is not enough isolation for hostile code; the
  contract lists the minimum (a separate host or VM, no network, resource
  limits, syscall and filesystem restrictions).
- Supervision ships no media model: camera-presence and audio-activity
  adapters are the application's, and the browser sends statistics, not
  frames or audio. A parental `CoursePolicy` is one absolute UTC window of at
  most 30 days; recurring allowed hours are application code.
- The InfinitePay adapter covers one-off payment links and source-confirmed
  notifications, validated with one real Pix payment. Subscriptions, the
  portal, usage, coupons and trials return `UnsupportedOperation`, and the
  merchant must enable external checkout ("Checkout externo") in the
  InfinitePay app first.
- Generated deployments serve pages uncompressed on purpose (static files go
  out pre-compressed): the CSRF token is not masked per response, so
  compressing pages next to reflected input would expose it to BREACH.
- `Generated starters in browsers`, the CI job that drives the generated
  starters and the `ui add` components in Chromium, Firefox and WebKit, is
  not a required check or a required release job yet, because of its flake
  history; it runs nightly and on the pull requests that change what it
  covers.
- `cargo rullst auth` on a Blank or API starter adds a migration that extends
  the starter's `users` table. Tests run it on SQLite with existing rows; on PostgreSQL 15,
  MySQL 8.4 and MariaDB 11.4 CI runs it against a server on a fresh Blank
  starter that holds two rows and checks with SQL the added columns with their
  types and defaults, the unique `users_email_unique` index, the placeholder
  emails, a sign-up over HTTP and `db:rollback`; the API starter, other server
  versions and a real deployment's data are not tested. Back up the database and try
  it on a copy first.
- `cargo rullst footprint`'s carbon figure is an SCI estimate from the
  `--cpu-watts`, `--grid-intensity` and `--network-kwh-per-gb` figures you
  give, not a measurement; an image size is measured only through a local
  Docker or Podman socket; and the page weight fetches same-origin resources
  only, listing third-party origins without fetching them.
- `cargo rullst deploy`: CI builds the generated Dockerfile and starts the
  generated `compose.yaml` and `Caddyfile` for the Blank and SaaS starters with
  Docker and rootless Podman on a GitHub Ubuntu runner, checking HTTPS through
  Caddy with its local certificate authority, the container hardening,
  migrations and the SQLite volume across a restart; real domains, DNS and
  Let's Encrypt, provider accounts and firewalls, Arm images, reboots and
  PostgreSQL/MySQL deployments are not tested, and on Ubuntu 26.04
  `podman compose restart` can leave Caddy stopped (use `podman compose down`
  and `up -d`). The provider guides and the Advanced deployment page were
  written from the providers' and tools' documentation, not followed end to
  end on real accounts.
- A generated starter's first build took about 2 to 2.5 minutes on the
  measuring machine with the alpha.4 source, most of it framework
  dependencies. The longest unit is the `aws-lc-sys` build script (about
  52 s), which stays because aws-lc-rs is the TLS crypto provider; later
  builds reuse it, and the generated Dockerfile's dependency layer (the
  cargo-chef approach) caches it in images.
- Native date/time `Schema` columns need a strict driver feature
  (`strict-postgres`, `strict-mysql`, `strict-sqlite`). On the SQLx `Any` pool
  `timestamps()` keeps `TEXT` columns.
- `save()` writes only the changed columns for models that declare a
  `RowSnapshot` field. Every SQLx model the CLI generates declares it; models
  written by hand or generated before 13.0.0-alpha.3 keep the full-row
  `save()` until the field is added, and Turso models do not track changes.
- Startup migrations stay opt-in (`RULLST_AUTO_MIGRATE=true`).
- i18n plural rules and formatting cover the documented locale list; other
  languages fall back to English data. Currencies other than BRL, USD, EUR,
  GBP and JPY are written with their ISO code. A new locale file needs the
  documented `build.rs` line.
- Multipart: the CSRF `_token` field must come before the file fields (or send
  the `X-CSRF-Token` header). Uploaded files are not scanned for malware,
  stripped of metadata or inspected by the WAF.
- Production monitor: the figures are per process and reset on restart; the
  starters do not enable it. Standalone Studio has no desktop notifications;
  traces and the security radar are not available remotely; proxy variables
  are ignored (use an SSH tunnel). Tokens are protected against a leaked
  configuration file, not against malware running as the developer.
- CI tests the OAuth providers against offline mocks only. Google and GitHub
  sign-in are used with real accounts in production applications; Microsoft,
  Apple and the other providers are not validated with real accounts.
  Microsoft sign-in needs the optional claims `email` and `xms_edov` to link
  or create accounts. `make:oauth` needs the account files of
  `cargo rullst auth` or the SaaS starter, or the functions of the documented
  authentication contract (`src/auth_contract.rs`).
- PWA: the generated icons are placeholders. The Google Play (Bubblewrap) and
  Microsoft Store (PWABuilder) flows are documented, not validated with real
  store submissions; no App Store package is generated.
- The packages promoted to Extension keep their documented scope. IoT ran on
  a micro:bit V2, and its `std` build in a gateway fed by Arduino Uno boards;
  MQTT and CoAP transports, TLS/DTLS and brokers, other boards, a persistent
  rollback-counter store, flashing, bootloader handoff and power loss are not
  validated. Privacy has no live age provider or verified guardianship.
  Media's Bunny Stream adapter is used with a real library by a production
  application, but transcoding and CDN edge cases are not covered by Rullst's
  own tests, which run offline; its S3/R2 adapter stays experimental and is
  tested offline only.
- CI runs the commands of the first-hour pages only (the README quickstart,
  getting started, tutorials 01, 02, 03, 05 and 11 and the REST API
  quickstart), without PostgreSQL or MySQL servers or external accounts.
  Other pages' commands are not run, and their Rust blocks marked
  `rust,ignore` are not compiled.
- cargo-semver-checks has no 13.x baseline until 13.0.0 is published; until
  then the public API listings in `.github/public-api/` are the only check of
  API changes between prereleases.
- Release fuzz evidence: a change to a book page that the facade's doctests
  include still reruns the facade's 12 fuzz targets, because the build-graph
  rule counts included files as inputs.
- Mutation testing: 30 `cargo-rullst` mutants remain from its first campaign,
  all size or count bounds that only very large projects reach, in six files
  outside the pull-request mutation gate (`generators/build/upgrade/backup.rs`,
  `upgrade/rules.rs`, `update/project.rs`, `project/snapshot.rs`,
  `project/transaction.rs` and `project/verify.rs`). The CLI code added in
  this release for the frontend toolkit (`add tailwind`, `add alpine`,
  `add browser-tests`, `ui add`) and `footprint`'s page weight, budgets,
  production figures and macOS and Windows process files is not in the gate
  either. Timeouts that turn a scan into an
  endless loop are documented in `docs/src/mutation-testing.md`.
  `rullst-orm` keeps one unresolved mutant (the MySQL
  `FOR UPDATE SKIP LOCKED` claim in `outbox.rs`) and 17 timeouts; one core
  mutant needs a PostgreSQL pool, and 29 `rullst-capital` mutants are
  reachable only through a live Stripe response.
- The Windows SQLite start-up retry of the Labs, Media, Supervision and
  Privacy stores and of `rullst-messaging`'s `WebhookOutbox::open` is
  exercised on hosted Windows runners with a file held under SQLite's
  exclusive lock; the disk stall that first made them fail is not
  reproduced, and on Linux a lock held past the 5-second wait can end a
  store's `open` with SQLite's busy result instead of a retry.
  `SqliteBroker::connect` has no outer deadline and no retry.
- Rullst has a sole maintainer, with a successor arrangement in `GOVERNANCE.md`.

### Added

- `rullst-supervision` (Experimental): `PresenceObservation::Obscured`
  (`camera_obscured`) reports a covered, dark or blocked camera view, and
  `MediaSample::luminance(LuminanceStatistics::new(mean, standard_deviation,
  samples)?)` (`SampleFormat::LuminanceStatistics`) gives a camera-presence
  adapter a frame's brightness statistics with no image, so the browser can
  send numbers instead of a frame. SQLite stores created from this release
  accept the new observation; an older store keeps working and records it
  after one call to the new `SqliteSupervision::upgrade_event_schema`, which
  rebuilds the events table and keeps every row (found while building a camera
  adapter for an acceptance application).
- `rullst-supervision` (Experimental): `MediaSample::loudness(LoudnessStatistics::new(mean_dbfs,
  peak_dbfs, active_fraction, window_ms)?)` (`SampleFormat::LoudnessStatistics`)
  gives an audio-activity adapter the loudness of up to five seconds of
  microphone input with no audio, so a microphone check can send four numbers
  instead of PCM: the mean and loudest frame level in dBFS (`-120` to 0), the
  share of frames above the client's activity threshold and the window length
  in milliseconds (at most 5,000, like a PCM sample). Out-of-range, NaN and
  infinite values are refused, and a statistics sample sent to an adapter of
  the other kind is `InvalidInput`. The accessor of the brightness statistics
  added above is `MediaSample::luminance_statistics()`, next to the new
  `loudness_statistics()` (found while building a microphone check for an
  acceptance application).
- `rullst-labs` (Experimental): `ExecutionFailure::TimeLimit`. A runner that
  stops an attempt at the wall limit and confirms its teardown reports
  `Rejected(TimeLimit)` through `complete`; the job ends `Failed`, so the
  learner sees a time limit instead of the `Cancelled` of their own
  cancellation. The runner contract and the `byo_runner_controller` example
  do this now (found while building a Docker runner for an acceptance
  application).
- Provider conformance kits: an application-owned payment gateway, mail
  transport or video adapter can now prove in its own tests that it behaves
  like Rullst's built-in ones, without a network. Each kit sits behind a new
  `conformance` Cargo feature, runs every case under `catch_unwind` (a panic
  fails that case, never the run) and returns a `ConformanceReport` of
  `ConformanceCase`s (`Passed`, `Failed` or `Skipped`, with the failed
  expectations) whose `assert_passed` fails a test with the whole report.
  `rullst_capital::conformance::check_billing_provider` takes a
  `BillingProvider` and a `BillingHarness` (the server-side
  `OneOffCheckoutRequest`, an authentic `WebhookDelivery` and, optionally, a
  simulated `SourcePayment` at the provider's source of truth) and checks that
  checkouts validate their inputs and are bound to the server-side amount,
  forged, stripped and tampered notifications are refused, a replayed
  notification gives the same answer, nothing is paid until the source
  confirms it, another amount, currency or order is never paid, offline
  results are deterministic and hostile input returns a `CapitalError`; Stripe
  (mock and signed-webhook modes) and InfinitePay (offline fixtures and a local
  Checkout API) pass it. `rullst_mail::conformance::check_mail_driver` takes a
  `MailDriver` and a `DeliveryCapture` (`OfflineMockCapture` for the built-in
  drivers) and checks that CR/LF in the subject, recipient, sender or
  Reply-To and oversized or badly named attachments are a `ValidationError`
  with nothing delivered, a suppressed recipient is refused behind a
  `SuppressionGuard`, offline delivery is deterministic and malformed
  recipients, delivery IDs and tenants are refused; Resend, AWS SES,
  SendPulse and SMTP pass it. `rullst_media::conformance::check_video_provider`
  takes a `VideoProvider` and `VideoExpectations` (upload, playback and
  listing, each declarable absent) and checks marker validation, the
  create/get/update/delete lifecycle, upload and playback grant expiry, mode,
  HTTPS and TTL bounds, that upload-only credentials refuse playback, bounded
  listing pages and offline determinism; offline Bunny Stream, complete and
  upload-only, passes it. So that an application-owned video adapter can
  create its own grants and library pages, `rullst-media` adds
  `UploadGrant::new`, `UploadGrant::with_declaration` and
  `PlaybackGrant::new`, which take the adapter's `ProviderBinding` and refuse
  non-HTTPS or credential-bearing URLs, empty or non-ASCII signatures and
  expiry times outside 1970 to 9999 with `MediaError::InvalidInput`, and
  `ListedVideo::new` (with `with_created_at` and `with_thumbnail_url`) and
  `VideoPage::new`, which bound titles, durations and thumbnails and keep a
  page within its query. The new book page "Provider Conformance Kits"
  lists every case and walks through an application-owned payment provider
  and video provider that pass their kits.
- `rullst::iot_ingest` (facade feature `iot-ingest`, Experimental): a
  bounded telemetry receiver for devices on the server side.
  `TelemetryReceiver` accepts one `SensorTelemetry` JSON object or an array
  of them and publishes each accepted request to a `BroadcastManager`
  channel as a `TelemetryBatch`. Every device has its own bearer token
  (`DeviceToken`, 190 random bits behind an `rdt1_` prefix); the
  receiver's `machine_endpoint(path)` verifies it through
  `MachineEndpoint::verified_bearer` against a `DeviceDirectory` that
  stores only its SHA-256 (`TokenHash`), so the route is exempt from CSRF
  only after authentication, ambient browser credentials are refused, and a
  revoked device is refused from the next request on. A request reaching the
  route without that verification is refused (`401`), never accepted
  anonymously. Bodies (16 KiB), readings per request (64), timestamps
  (5 minutes ahead, 24 hours old), metric names and each device's request
  rate (120 per minute, `429` with `Retry-After`) are bounded, and every
  refusal is an `IngestError` with a stable code and status. The device's id
  in every reading must match its token (`403`). `MemoryDeviceDirectory`
  serves tests and fixed device lists; a database registry is application
  code (`validate_device` checks ids and names for it). New example
  `examples/iot-gateway`: per-board serial gateways post to the receiver,
  the registry is an ORM model with a migration and a Nexus page, and a
  dashboard shows every device live over Server-Sent Events; it ran with two
  Arduino Uno boards on 2026-11-11.
- `cargo rullst footprint --check-budget` checks the measured figures
  against limits in `Rullst.toml` `[footprint.budgets]` (`--budget FILE` reads
  the table from another file): binary and image size, idle memory,
  dependency count, CPU and bytes per request, page weight on the first and
  repeat visit, page requests and third-party origins. An exceeded limit
  exits with status 1 after the report and is named on stderr with the
  measured and allowed values; a limit whose figure was not measured is
  reported as skipped, never as passed; an unknown key or a negative value
  stops the run before anything is built. The JSON report gains a `budgets`
  section, and the book shows a CI job.
- The production monitor (`Server::with_monitor`, `rullst.monitor.v1`)
  reports the response bytes it sent per route, in the totals and the
  five-minute window (`bytes_total`, `window.bytes`): the body as sent, after
  any compression the application applies, counted when a fixed body is
  recorded or when a streamed one ends, none for `HEAD`, in the same fixed
  slots as the request counters. `cargo rullst footprint --monitor-url
  https://app.example` reads them, with the token from `RULLST_MONITOR_TOKEN`
  (never a command-line argument, sent only over HTTPS or to loopback and
  never after a redirect), and shows the `--path` route's production bytes
  per request beside the lab's, in a new `production` section.
- `cargo rullst iot:keygen` and `cargo rullst iot:sign` (Experimental): sign
  firmware updates for `rullst-iot`'s OTA gate. `iot:keygen --out FILE`
  writes an Ed25519 secret key (mode 0600 on Unix, never printed) and its
  public key as `FILE.pub` (hexadecimal), `FILE.pub.bin` and `FILE.pub.rs` (a
  Rust `const` for the device). `iot:sign --key FILE --image IMAGE --target T
  --version V --counter N` writes the canonical manifest bytes that
  `OtaManifest::from_signing_bytes` parses and the 64-byte signature for
  `OtaManager::begin_update`, built with `rullst-iot`'s own encoding and
  verified with its own verifier before anything is written. Both refuse to
  replace existing files without `--force`; `iot:sign` refuses malformed,
  placeholder or weak keys, an empty image, empty version text and a counter
  of 0; `--json` prints `rullst.iot-keygen.v1` and `rullst.iot-sign.v1`
  summaries.
- `cargo rullst make:mfa` now generates the whole two-step verification flow
  instead of a JSON API that returned the secret: HTML pages at
  `/account/security` with the QR code of `rullst-security`'s
  `build_mfa_qr_svg` (labelled with the account's e-mail instead of
  `user-<id>`) and the key to type by hand, confirmation and turning it off
  with a current code; a second sign-in step at `/login/mfa` (only a random
  id in a five-minute cookie scoped to that page, its SHA-256 in a new
  `mfa_challenges` table, five codes per challenge, one live challenge per
  account, single use), called from the password sign-in of
  `cargo rullst auth` and the SaaS starter and from the `make:oauth` flow in
  either installation order; turning it on signs out the account's other
  sessions through the session epoch; and `admin:mfa-reset <email>`, which
  the application binary runs before `rullst::artisan!` to remove a lost
  phone's factor and sign the account out everywhere. The pages carry the
  request's CSP nonce and no inline script. In the SaaS starter it also mounts
  the routes and links the page from the dashboard; elsewhere it prints what
  to mount (reported while upgrading an application).
- `cargo rullst make:pwa --router <file>` names the file that builds the
  router when `src/` merges `rullst::health::health_router()` several times or
  not at all: the PWA routes are mounted there, after its health merge or
  inside its `headers_middleware` layer.
- An authentication contract for applications with their own sign-in:
  `make:mfa`, `make:oauth` and `make:privacy` generate against
  `src/auth_contract.rs` (`ContractAccount`, `require_account`,
  `find_account`, `find_account_by_email`, `sign_in_cookie`, `end_sessions`,
  `session_binding`, `create_account`) when the project does not have the
  account files of `cargo rullst auth` or the SaaS starter, which they still
  use unchanged when present. Each checks the functions it calls before
  writing and names any that are missing; the CLI reference documents the
  contract with a complete example. `make:age-gate` stays SaaS-only, because
  it replaces the starter's dashboard route (reported while upgrading an
  application).
- `rullst-iot` (Experimental): `AnomalyDetector` derives `Clone`, `Copy`,
  `Debug` and `PartialEq`; `AnomalyState` documents its variants, implements
  `Display` (`normal`, `warning`, `critical anomaly`) and `as_str`, and
  serializes with serde as `"normal"`, `"warning"` and `"critical_anomaly"`.
  Requested after an Arduino Uno and Rullst gateway run of the `std` path.
- `rullst-iot` (Experimental) streaming OTA verification. A device builds the
  manifest from the fields it receives with `OtaManifest::new(target,
  version, rollback_counter, firmware_len, firmware_sha256)` or parses the
  canonical bytes the publisher signed with `OtaManifest::from_signing_bytes`
  (`OtaError::MalformedManifest` for anything else), without hashing the
  image. `OtaManager::begin_update(&manifest, signature)` checks the target,
  the rollback counter and the Ed25519 signature before any image byte and
  returns an `OtaImageVerifier`: `update(chunk)` hashes the image in chunks of
  any size and refuses one past the signed length, and `finish()` checks the
  length and the SHA-256 digest and makes the update eligible for commit. The
  image is hashed once and never has to be one slice in memory, so it can
  stream from the network or external flash; on a micro:bit V2 a 32 KiB image
  in 4 KiB chunks verified in 62.8 ms with 7.6 KiB of stack.
- Server-Sent Events for realtime channels: `rullst::realtime::RealtimeSse`
  and `RealtimeSseConfig` (also re-exported at the `rullst` and `rullst-core`
  crate roots). `RealtimeSse::channel(&manager, name)` or
  `RealtimeSse::subscribe(receiver)` returns a `text/event-stream` response
  in which each `RealtimeMessage` is an event named after its `event` with
  the payload as data. Every stream starts with an SSE `retry:` field, the
  delay before the browser reconnects when it ends
  (`RealtimeSseConfig::with_reconnect_delay`, default 1 s, clamped to
  100 ms–5 min; browsers otherwise wait about 3 s). Every connection is
  bounded: keep-alive comments (default 15 s, clamped to 1 s–5 min), a
  maximum lifetime (30 min, 1 s–24 h), a connection limit shared by every
  clone (1,024, 1–65,536), a 64 KiB event payload, and the channel's fixed
  broadcast queue as the only per-connection buffer: a connection that falls
  behind it ends so the browser reconnects, instead of buffering. A request
  beyond the limit, or after `shutdown()`, opens no channel and receives a
  `200` stream holding only a comment with the reason and a `retry:` of a
  random 5–10 s, then ending: `EventSource` and the htmx extension honour
  that delay, while they ignore `Retry-After` and retry an error status such
  as `503` on their own schedule (the htmx extension first within half a
  second). Messages with an event name SSE cannot
  carry are skipped. `shutdown()` ends every open stream, so they do not hold
  the graceful drain. Responses send `Cache-Control: no-cache` and
  `X-Accel-Buffering: no`.
- HTML scaffolds (`cargo rullst new`, Blank and SaaS) write the htmx 2
  Server-Sent Events extension 2.2.4 to `static/htmx-ext-sse-2.2.4.js`, beside
  htmx and served the same way, so pages use `hx-ext="sse"`, `sse-connect`
  and `sse-swap` under the strict CSP. It is the unmodified `dist/sse.js` of
  the npm package `htmx-ext-sse` 2.2.4 (registry integrity
  `sha512-LJmxVhykyflBWgh5PvbRidcyuqMHlgfajmmzumvKctv9puvsufeH6OaejSMZTNTnEI8O2wXXn4ZZtBdpEMqmEQ==`,
  SHA-256 `3b5992a541619babefc4c169505af474df5c3039da51e59b96ccf9241ecd61d2`),
  with its Zero-Clause BSD license as `static/HTMX-EXT-SSE-LICENSE`: after a
  failed connection it waits 0.5 s, doubling up to 64 s, and resets when a
  connection opens, so it needs none of the patch the htmx 1.9.12 extension
  would have (its delay used the bitwise XOR `2 ^ retryCount` and never
  grew). `cargo-rullst/src/blueprints/assets/README.md` records the
  provenance; a test checks the digests, the backoff lines and the written
  bytes. Tutorial 34 is now a realtime dashboard with SSE and htmx
  (`tutorials/34-realtime-dashboard-sse.md`).
- `cargo rullst upgrade` rules for 13.0.0-alpha.5: `V13-ISLANDS-REMOVED` and
  `V13-LIVE-REMOVED` (must-change: `#[island]`, `#[live_component]`,
  `#[live_event]` and `rullst::island`/`rullst::live` paths, also in `use`
  groups and macro bodies) and `V13-ISLAND-COMMANDS-REMOVED` and
  `V13-LIVE-COMMAND-REMOVED` (review: scripts running `make:island`,
  `build:client` or `make:live`).
- Generated applications start with tests and CI
  ([Testing your application](docs/src/testing-your-app.md)). Every starter's
  `src/security_tests.rs` has a `PAGES` list of its parameterless pages and a
  smoke test that checks each page's status (sign-in pages redirect), its
  security headers, its HTML and that an htmx history-restore request still
  receives the whole page; `cargo rullst new` writes
  `.github/workflows/ci.yml` (formatting, Clippy `-D warnings`, tests, a daily
  `cargo audit`, a TruffleHog secret scan; every action pinned by commit SHA,
  read-only token) and a monthly, grouped `.github/dependabot.yml`, unless
  `--no-ci` is given. CI lints both generated workflows with actionlint and
  checks their pins against Rullst's own.
- `cargo rullst add browser-tests` writes Playwright 1.64.1 and axe-core
  4.14.0 checks (`tests/browser/`, lockfile-pinned) and
  `.github/workflows/browser-tests.yml`: every HTML page of `PAGES` in
  Chromium, Firefox and WebKit fails on console errors, failed requests, CSP
  violations and `serious`/`critical` axe findings, in both colour schemes
  when the stylesheets have a dark one. Existing files are never overwritten.
- Core test helpers: `rullst::testing::html_issues` (with `HtmlIssue` and
  `HtmlIssueKind`) reports markup escaped twice, broken attribute quoting,
  boolean attributes set to `"false"`, inline `<script>`/`<style>` without
  the CSP nonce and `style`/`on*` attributes the policy blocks;
  `TestResponse::assert_html_hygiene` applies it with the response's own
  policy, and `TestResponse::assert_security_headers` checks the CSP,
  `nosniff` and frame protection.
- Content-hashed static asset URLs: `rullst::assets::url("app.css")` returns
  `/static/app.<hash>.css` (the first 16 hex characters of the file's
  SHA-256) while `Server` serves `static/`, and the plain `/static/app.css`
  outside a server, for example in unit tests. The `/static` mount resolves
  the hashed name to the real file, Brotli and Zstandard siblings included,
  and serves it with `Cache-Control: public, max-age=31536000, immutable`;
  an outdated hash gets a `307` redirect to the current URL with
  `Cache-Control: no-store`, so a CDN or browser can no longer keep an old
  stylesheet after a deploy (reported while upgrading an application that
  hand-rolled `?v=` tokens). Debug builds follow edits and new files; symbolic
  links, hidden paths and names that would need percent-encoding keep their
  plain URL ([frontend guide](https://rullst.github.io/Rullst/book/frontend.html)).
- `cargo rullst add tailwind`: sets up Tailwind CSS v4 with the official
  standalone CLI, pinned to v4.3.3 (the newest release past a 14-day
  cooldown) with the SHA-256 of every platform's asset embedded in the CLI. The binary is downloaded once into the user cache,
  verified before every use and never run when it does not match. The
  command writes `assets/css/app.css` (`@import "tailwindcss" source(none)`
  and `@source "../../src/**/*.rs"`), builds `static/app.css`, links it in the
  layout when one `html!` closes `<head>` (else prints the line), ignores the
  output in `.gitignore` unless the project already tracks it, and adds
  checksum-pinned BuildKit stages to a generated Dockerfile (and to the ones
  `deploy` and `dockerize` write from then on). `cargo rullst dev` runs
  `tailwindcss --watch` next to the server, and `cargo rullst build` minifies
  the stylesheet before pre-compression. `--dry-run` downloads and writes
  nothing.
- `cargo rullst add alpine`: vendors Alpine.js's CSP build (`@alpinejs/csp`
  3.17.5, checked against the npm registry's `dist.integrity`) into
  `static/vendor/alpine-csp.min.js`, adds an example `Alpine.data` component in
  `static/js/alpine-components.js` and loads both as deferred same-origin
  scripts, so client-only state works under the default Content-Security-Policy
  without `'unsafe-eval'`. The new book page lists what the CSP build cannot
  parse.
- `cargo rullst ui add <component>...` and `cargo rullst ui list`: a component
  library copied into the application as Rust source it owns, like shadcn/ui
  or Topcoat. Each of `button` (variants, sizes, an htmx loading spinner),
  `badge`, `alert`, `card`, `form` (a CSRF-aware form and labelled fields with
  `aria-describedby` help and errors and `aria-invalid`), `table` (a focusable
  scroll region and an empty state), `pagination`, `dialog` (a native modal
  `<dialog>` opened with `commandfor`/`command`), `menu` (a `popover` with the
  ARIA menu-button keyboard), `tabs` (the ARIA tabs pattern) and `toast` (an
  `aria-live` region fed by htmx `HX-Trigger` events) is a function returning
  `Markup` with a small options struct, styled with Tailwind classes in light
  and dark, written to `src/ui/<name>.rs` and registered in `src/ui/mod.rs`
  and the crate root. The last four load a small same-origin module from
  `static/ui/` with `rullst::assets::url`: no inline script or style, no
  `eval`, no Alpine. Running it again changes nothing; a copy that differs
  from the CLI's is kept unless `--force` (`--dry-run` shows the diff;
  `--all` copies every component). Without Tailwind an interactive run offers
  `cargo rullst add tailwind` first, and other runs print it. The "Generated
  starters in browsers" CI job now also copies every component into a
  fixture application with Tailwind and drives it in Chromium, Firefox and
  WebKit, light and dark: no console error or CSP violation, no axe-core
  `serious`/`critical` finding, and the dialog, menu, tabs, toast and
  loading-state keyboard paths ([frontend guide](https://rullst.github.io/Rullst/book/frontend.html#components)).
- Generators follow the project's styling choice: `make:pwa`'s offline page
  and `make:resource`'s views get Tailwind utility classes when the project
  uses Tailwind, and plain markup otherwise (the resource views always had
  Tailwind classes; their form's input now has the `id` its label names).
- Core's `render_page`, `render_page_with_lang` and `render_page_with_head`
  link `rullst.css` and the htmx client with `rullst::assets::url`, so while
  the server runs they are `/static/rullst.<hash>.css` and
  `/static/htmx-2.0.11.min.<hash>.js` (or `htmx-1.9.12.min.<hash>.js`, see
  the htmx 2 entry under Changed), cached as immutable, and an edited
  stylesheet reaches browsers and CDNs on the next deploy. The service worker
  of `make:pwa` now also stores, when it installs, the `/static/` files its
  offline page links, which have such hashed names; a worker generated before
  stores them the first time a page it controls loads them.
- `cargo rullst footprint --page-weight` weighs a page as a browser would:
  the `--path` page and the same-origin stylesheets (with their `url()` and
  `@import`), scripts, fonts, images, icon and manifest it references, on a
  first visit and on a repeat visit that honours `Cache-Control` freshness and
  `ETag`/`Last-Modified` revalidation. It reports bytes as served (compressed
  when the app compresses), requests, responses from the cache and `304`s,
  every resource, and the third-party origins the page references, which are
  listed and never fetched. With `--bench`, every request now sends
  `Accept-Encoding: zstd, br, gzip` and the report adds the response bytes,
  bytes per request and the encodings served. `--network-kwh-per-gb` adds a
  network term (the measured bytes × your energy figure per gigabyte) to the
  SCI estimate, documented with the sources of typical figures and their
  limits. Requested by the applications upgraded to 13.0.0-alpha.4.
- `cargo rullst footprint` measures idle memory and CPU time on macOS
  (`proc_pidinfo`) and Windows (`GetProcessMemoryInfo`, `GetProcessTimes`),
  not only on Linux, and finds the app listening on a `--url` port there too
  (`lsof`, `GetExtendedTcpTable`), with its executable for the binary size.
- `cargo rullst upgrade` honours a `rullst-upgrade: reviewed V13-…` comment
  after the code on a review finding's line, or alone on the line above it:
  the plan leaves that location out, reports the rule's next unmarked
  location in the file, and counts the marked ones (`Reviewed:` in the plan,
  `finding_counts.reviewed` in JSON). Must-change findings ignore it.
  Requested while upgrading an application. The plan of an alpha.4
  application links the new "Upgrading an alpha.4 application to alpha.5"
  checklist.
- CI compares the ORM across databases: the `ORM differential databases` job
  of `ci.yml` runs the same scenarios (`rullst-orm/tests/differential/`:
  `#[derive(Orm)]` CRUD, value round trips, query-builder filters, ordering
  and paging, counts, collation, `RowSnapshot` partial saves, constraint and
  missing-row errors, transactions and savepoints, `chrono` timestamps and
  JSON fields) on SQLite and on PostgreSQL 15.17, MySQL 8.4.13 and MariaDB
  11.4.13, with each backend's strict driver feature, and compares every
  normalized transcript with SQLite's. Only the differences listed with a
  reason and an exact value in `expected.rs` pass, such as PostgreSQL's
  constraint names, NULL ordering and transaction abort after a failed raw
  statement, the case-insensitive MySQL/MariaDB collations and SQLite's
  unenforced `VARCHAR(n)`. It runs on pushes, nightly, in release runs and on
  pull requests that change the ORM, fails when a server URL is missing, and
  is a release-admission job. Its first runs found the two defects fixed
  below (MariaDB instants outside 1970–2038, PostgreSQL `None` filters).
- CI drives the generated starters in real browsers: the
  `Generated starters in browsers` job of `ci.yml`
  (`.github/check-starter-browsers.py`) generates the Blank and SaaS starters
  with the checkout's CLI, starts them and drives them in Chromium, Firefox
  and WebKit with Playwright 1.64.1 and axe-core 4.14.0 (lockfile-pinned in
  `.github/starter-browsers/`). Pages must load without console errors,
  failed requests or Content-Security-Policy violations; Tab must reach every
  interactive element with a visible focus change; the HTMX counter, and
  sign-up, sign-in and sign-out through the real forms (CSRF double-submit
  cookie), must work with Enter; axe-core `serious` and `critical` violations
  fail and `moderate`/`minor` ones are listed in the job summary. Traces,
  screenshots and server logs are kept when it fails. It runs on full manual
  runs, nightly, a `starter-browsers` diagnostic shard and ready pull requests
  that change the starter templates, `html!` or Core's pages, headers or CSRF;
  it is not a required release job. It found the starter defects and the
  Core CSP violation fixed above; a framework defect that cannot be fixed at
  once is versioned in `.github/starter-browsers/known-defects.json`.
- CI budgets the footprint of the generated starters: the
  `Starter footprint budgets` job of `ci.yml`
  (`.github/check-starter-footprint.py`) builds the Blank, SaaS and API
  starters in release mode and runs `cargo rullst footprint --env staging
  --page-weight --bench` against one budget file per starter in
  `.github/starter-footprint/`. It fails when the release binary, idle memory,
  dependency count, bytes per request or the home page's bytes, requests or
  third-party origins grow past their limit, which is the figure measured on
  a GitHub-hosted Linux runner plus a margin (+15 % binary, +20 % memory,
  +5 % dependencies, +10 % but at least 1 KiB for bytes, none for requests
  and origins). CPU time per request is reported in the job summary, never
  limited. It runs on ready pull requests that change a framework crate, the
  lockfile, the toolchain or the starter templates, nightly, in full manual
  runs and as a `starter-footprint` diagnostic shard; it is not a required
  check. `MAINTAINING.md` says how to raise a limit on purpose. Its runs
  measured release binaries of 11.2 MB (Blank), 15.8 MB (SaaS) and 11.1 MB
  (API) and about 10–12 MB of idle memory; the first one found the favicon
  that made up 448 KB of the Blank home page (see Changed).
- `miri.yml` also runs `cargo careful test` (cargo-careful 0.4.10 on Miri's
  pinned `nightly-2026-08-21`) over the library unit tests of `rullst-core`,
  `rullst-security` and `rullst-orm`, weekly and on dispatch. It is
  informational (`continue-on-error`), so it never changes the Miri admission
  receipt.
- `HtmxRequest::is_history_restore()` and `HtmxRequest::is_boosted()` report
  htmx's `HX-History-Restore-Request: true` and `HX-Boosted: true`, the two
  htmx requests that expect the whole page. `render_page` already answers
  them with it; a handler that builds its own response can now do the same
  (reported while upgrading an application).
- `Nexus::with_stylesheet(path)` links an application stylesheet on every
  Nexus page, after Nexus's own `nexus.css`, so an application can adjust the
  panel (for example `.nexus-table-wrap { overflow-x: auto; }` for a wide
  table) without replacing Nexus's assets. Up to eight same-origin paths are
  accepted, so the production CSP needs no change; another origin or an
  unsafe path makes `try_build` fail with the new
  `NexusBuildError::InvalidStylesheet` (reported while upgrading an
  application).
- The `[HTTP] METHOD path -> status` access log of `Server` no longer writes
  a path that may carry a secret in staging and production: it writes the
  route that matched (`GET /booking/{token} -> 200`), and a request that
  matched no route its path cut to 128 bytes with bytes outside visible ASCII
  escaped. Development and test keep the request path. The new
  `config::AccessLogPaths` (`[app] access_log_paths = "auto" | "route" |
  "full"` in `Rullst.toml`, or `Server::access_log_paths`, which takes
  precedence) chooses one form in every environment. The query string is
  never written (reported while upgrading an application).
- `html!` text can be written without quotes (`<p>Welcome back, {name}!</p>`;
  quoted literals keep working and keep exact spacing). The macro rebuilds the
  text from where its tokens were written: whitespace between words, or
  between text and a neighbouring element, `{…}` or `@` block, becomes one
  space, and whitespace at the start and end of an element or block is
  dropped; `(…)` and `[…]` are text and may hold `{…}`. `>`, character
  literals, a URL that `//` cut into a comment, a `///` doc comment and
  `if cond { <tag> }` without `@` are compile errors that name the fix, as
  is a string literal written directly before a word (`"quoted"text`, in
  text or an attribute value): Rust reads the word as a literal suffix, which
  `html!` used to drop silently.
  Whitespace between nodes that are not unquoted text is still ignored, so
  existing templates render the same. The positions come from the
  compiler's `Span::start`/`end` (stable since Rust 1.88), so no dependency
  feature changes.
- `html!` attribute names take the forms Alpine.js and htmx use:
  `@click.prevent`, `:class`, `x-on:click`, `x-bind:disabled`,
  `hx-on::after-request`, `x-transition:enter.duration.500ms` and SVG's
  `xlink:href`, whose dynamic values get the URL scheme check. Dynamic and
  conditional values of `x-*`, `@*`, `:*` and `hx-on:*` attributes do not
  compile, like those of `on*` handlers, because the browser runs them as
  JavaScript. **Breaking** for a dynamic `x-*` value, which compiled before;
  `cargo rullst upgrade` reports it (`V13-HTML-DYNAMIC-ALPINE-DIRECTIVE`).
- `rullst-capital` has a provider-neutral one-off checkout: an
  `OneOffCheckoutRequest` holds a server-side reference, the unit amount in
  integer minor units, currency, description, quantity (1 to 10,000),
  success and cancel URLs and an optional e-mail, and
  `BillingProvider::create_one_off_checkout` returns an `OneOffCheckout`.
  Stripe creates a card-only `mode=payment` session with inline `price_data`,
  so no pre-created price or customer is needed. `confirm_one_off_payment`
  returns an `OneOffPayment` that is paid only when the provider confirms the
  payment with the request's total and currency. The new trait methods
  default to `UnsupportedOperation`, so custom providers keep compiling.
  Reported while building applications on alpha.4.
- `WebhookVerificationMode::ConfirmedAtSource` declares an unsigned
  notification that only names a payment. For such a provider the webhook
  middleware (Axum and Actix) never calls `handle_webhook` and never inserts a
  `WebhookEvent`: it inserts the `PaymentNotification` read by the new
  `parse_payment_notification`, which carries no status, so only
  `confirm_one_off_payment` can mark an order paid.
- `InfinitePayProvider::checkout(handle)` works against InfinitePay's public
  Checkout API: it creates payment links with `POST /links` (BRL, priced from
  the server-side request, optional `inchk_` key for single-payment links and
  a configured `webhook_url`), reads the unsigned webhook, and confirms each
  payment with `POST /payment_check`, comparing the charged amount with the
  server-side total. alpha.4's adapter performed no real operation.
  Subscriptions, portal, usage, coupons and trials return
  `UnsupportedOperation` (also with `mock_*` credentials, which used to
  return portal and cancellation fixtures); an empty or `mock_*` handle runs
  deterministic offline fixtures. The adapter stays experimental; one real
  Pix payment was validated with it.
- `rullst_capital::providers::ProviderRequest` gives application-owned
  payment adapters Capital's HTTP rules (no redirects, no ambient proxy,
  finite timeouts, rustls, 1 MiB responses, HTTPS or loopback HTTP, redacted
  `ProviderFailure` errors) without exposing an HTTP client type.
- Capital invoices print localized labels: `Invoice::with_locale` with
  `InvoiceLocale::En` (the default), `PtBr` or `Es`, whose "Recibo" wording
  does not read as a tax invoice, or edited `InvoiceLabels`, in the HTML (with
  `lang`) and the PDF. `PaidInvoiceDelivery` takes its subject and PDF name
  from the title (`Recibo INV-1`, `recibo-<key>.pdf`) and gains `subject(...)`
  and `filename(...)`. Reported while building applications on alpha.4.
- `rullst_mail::Message` has `Reply-To`: the `reply_to` field and builder,
  validated by the pipeline like `from` and sent by the Resend, SendPulse, AWS
  SES (native and proxy) and SMTP drivers. Reported while building
  applications on alpha.4.
- Stripe checkout requests (`StripeCheckoutRequest`,
  `StripePaymentCheckoutRequest`, `OneOffCheckoutRequest`) accept
  `http://localhost`, `127.0.0.1` and `[::1]` success and cancel URLs, so a
  `mock_*` key works with a local development server; a live key still
  requires HTTPS and fails with `ConfigurationError` before any request.
  alpha.4 refused `http://` when the request was built, even for a mock key.
- `rullst-media` (Bunny Stream), requested while upgrading an application:
  `BunnyCredentials::upload_only(api_key)` with
  `BunnyConfig::upload_only(library, environment, credentials)` manages videos
  with the library API key alone, without the webhook, embed and CDN keys, a
  CDN host or the `PrivateDelivery` assertion; `playback` and
  `verify_notification` then return `MediaError::Unsupported`.
  `VideoProvider::list(&ListQuery)` returns one `VideoPage` of the provider
  library (page, 10–100 per page, title search, date or title order) with each
  video's id, title, duration, processing state, upload time and thumbnail
  location; offline (`mock_*`) mode lists a fixed sample library and adapters
  without a listing return `Unsupported`. `VideoProvider::create_with_metadata`
  creates a video and applies its real title in one call, keeping the marker
  for reconciliation. The browser module accepts `maxBytes` up to 64 GiB
  (`BunnyUpload.MAX_BYTES`; the default stays 1 GiB), scales its chunk size and
  run limit for large files, and takes a `types` list of accepted `video/*`
  media types.
- Core machine endpoints, requested while upgrading an application:
  `MachineEndpoint::address_token(method, path, verifier)` registers the new
  `MachineAuthentication::AddressTokenWithSourceConfirmation` category for a
  provider that cannot sign its notifications. The verifier checks a
  per-resource token in the request address; the documentation states that
  this authenticates only knowledge of the address (no body signature,
  freshness or replay protection), so the handler confirms the notified state
  with the source before acting. Previously such routes had to be registered
  as `signed_webhook`.
- `cargo rullst audit --idor` accepts `// rullst-access: machine — reason` on a
  write route that a `MachineEndpoint` of the same crate registers with the
  same method and path (a string literal or a `const` `&str`), and points an
  unclassified registered route at `machine`. A provider callback such as
  `POST /payments/{reference}/{token}` no longer has to move its parameters to
  the query string to pass the audit; a `machine` marker without a matching
  registration, on a GET route or on a route that also serves GET is still a
  finding.
- `rullst::i18n::catalog!` takes an optional `order = ["pt-BR", "en", "es"]`
  that sets the order of `LOCALES.iter()` for a language menu; it must list
  every catalog file once. Without it the locales stay sorted by tag.
  Requested while upgrading an application.
- `Server` prints a warning at startup when the working directory has no
  `static/` directory, naming the path it looked for: nothing is served
  under `/static/` then, so pages from `render_page` load without htmx, its
  SSE extension and their stylesheet and stop updating, while the page
  itself still answers `200`. Nothing else changes. Found while running a
  dashboard binary from another directory.

### Changed

- **Maturity tiers:** on 12 November 2026 the maintainer promoted five
  packages from Experimental to Extension; the
  [maturity tiers](docs/src/maturity.md#promotions-in-1300-alpha5) page
  records the evidence. `rullst-iot` (with the facade's `iot` and `iot-ingest`
  features and `make:iot`, `iot:keygen` and `iot:sign`): a BBC micro:bit V2
  ran the encoder, signed-OTA (also streamed) and rollback-counter checks and
  verified an update signed by `iot:sign`, and two Arduino Uno boards sent
  telemetry through `rullst::iot_ingest` to an application-owned device
  registry that refused a revoked device's token; network transports, secure
  elements and bootloaders stay application-owned. `rullst-media`: a
  production application uses the Bunny adapter with a real Bunny Stream
  library (create, browser upload, status, update, deletion and private
  playback); the opt-in `s3` adapter stays experimental. `rullst-labs`: in
  the 13.0.0-alpha.5 acceptance run a runner with one Docker container per job
  graded Python submissions end to end (correct answers 3/3, wrong answers
  0/3, a syntax error reported, network blocked, the wall-time limit
  enforced); the crate still never executes learner code, and a container per
  job is not enough isolation for hostile code. `rullst-privacy` (with the
  facade's `privacy` features): the acceptance application ran the
  `make:age-gate` and `make:privacy` consumers with PostgreSQL consent stores;
  live age providers and verified guardianship stay out of scope.
  `rullst-supervision`: exercised on a real phone (camera presence, including
  a covered camera, page hidden and visible, microphone loudness statistics
  with speech and no speech recorded, and parental time windows); it includes
  no media model. The InfinitePay adapter of `rullst-capital` is supported for
  one-off payment links and source-confirmed notifications: a real Pix payment
  was confirmed, forged webhooks and a wrong amount were refused and replays
  were idempotent. `cargo rullst footprint` takes the CLI's Core tier, since
  Rullst's own CI budgets the starters with it. `--help`, `cargo rullst help`
  and the home menu no longer label `footprint`, `iot:keygen` and `iot:sign`
  experimental, and `cargo rullst upgrade` no longer describes
  `InfinitePayProvider` as experimental.
- New applications use htmx 2.0.11 instead of htmx 1.9.12: `cargo rullst new`
  (Blank and SaaS) writes `static/htmx-2.0.11.min.js` (the npm package
  `htmx.org` 2.0.11, registry integrity
  `sha512-Thx/WtpeOQqSrqBCw/A1cwGJGg4UrVa3+sW0GmrM3p4gJgO89ecH4qtbnyzDDWFvBTqjnIMCgELTNt636dtamA==`,
  plus a terminal LF; SHA-256
  `7f14135fe8ee3ed5f1a85fea21ba4dfba8236d697c4f95ab575d1c9091bb06ca`), and
  Core's `render_page`, `render_page_with_lang` and `render_page_with_head`
  load it, with htmx 2's indicator rules in the nonce'd `<style>` they send
  under the strict CSP (no `'unsafe-inline'` or `'unsafe-eval'` is needed).
  Existing applications keep working without a change: while the `static/`
  directory the server publishes holds `htmx-1.9.12.min.js` and not
  `htmx-2.0.11.min.js`, those pages keep loading htmx 1.9.12 with its own
  indicator rules, and `make:pwa`'s service worker stores whichever of the
  two the project has. `cargo rullst upgrade` reports `V13-HTMX-2` (review)
  on that file. To move an application to htmx 2, which the SSE extension
  needs, copy `htmx-2.0.11.min.js`, `htmx-ext-sse-2.2.4.js`, `HTMX-LICENSE`
  and `HTMX-EXT-SSE-LICENSE` from a new project's `static/`, change layouts of
  its own that name the old file, delete `static/htmx-1.9.12.min.js`, and send
  the CSRF token of `hx-delete` requests in the `X-CSRF-Token` header (htmx 2
  puts DELETE parameters in the query string); the frontend guide's "The htmx
  client" section lists the other htmx 2 changes a Rullst page can meet. The
  `HX-*` headers `HtmxRequest` and `HtmxResponse` read and write are
  unchanged. The LMS and IoT gateway examples use htmx 2; Nexus keeps its own
  htmx 2.0.4 under `/nexus/assets/`.

- **Breaking:** `rullst-labs` (Experimental): `ExecutionProfile`,
  `WorkerOutcome`, `ExecutionFailure`, `TrapKind`, `CaseOutput`, `CaseGrade`,
  `JobResult`, `JobState` and `ResultEvidence` are `#[non_exhaustive]`, and so
  are the store-returned `JobView` and `CleanupJob`, so that another profile or
  outcome can be added during 13.x; a `match` on them needs a wildcard arm.
  `ExecutionProfile` is the extension point for another language. The
  protocol v1 wire types, `ToolIdentity` and `RustSource` keep their names and
  wire form, so existing stores open unchanged. `cargo rullst upgrade` reports
  each `match` without a catch-all arm in a file that names `rullst_labs`
  (`V13-LABS-NON-EXHAUSTIVE-MATCH`).
- **Breaking:** `rullst-privacy` (Experimental): `ConsentChoice` is
  `#[non_exhaustive]`; a `match` on it needs a wildcard arm, which should
  treat an unknown choice as no consent. `cargo rullst upgrade` reports such
  matches (`V13-PRIVACY-CONSENT-CHOICE-MATCH`).
- **Breaking:** `rullst-iot` (Experimental): `OtaManager`'s fields
  `current_partition`, `status` and `firmware_version` are private, as
  13.0.0-alpha.4 announced; read them with the methods of the same names
  (`current_partition()`, `status()`, `firmware_version()`), so only
  verification and commit change the state. Code that assigned
  `current_partition` after `new_with_trusted_key` or
  `new_with_counter_store` calls the new `with_running_partition(bank)`,
  which also discards an update verified for the other bank.
  `OtaManifest` and `OtaCommit` moved to their own file; their paths are
  unchanged. `cargo rullst upgrade` reports the three field accesses in files
  that name `OtaManager` (`V13-IOT-OTA-STATE`).
- **Breaking:** `rullst-iot` (Experimental): `IotDashboard::render_sensor_card`
  returns the new `IotHtml`, the crate's escaped-HTML type that reads like a
  `&str`, instead of a `String`, and shows the reading with at most two
  decimals (scientific notation outside 0.01 to 10^9, `n/a` when not finite)
  instead of the full `f64` text. Call `.into_string()` for a `String`, or
  insert it into a view with `Markup::from_trusted(card.into_string())`.
  `cargo rullst upgrade` reports each file that calls it
  (`V13-IOT-SENSOR-CARD-HTML`). `SensorTelemetry::timestamp` stays whole UNIX
  seconds, now documented: a new field would break every struct literal and
  the JSON shape, and changing the unit would silently misread stored data.
- **Breaking:** `rullst-iot` (Experimental): `MqttCodecError` and
  `CoapCodecError` are `#[non_exhaustive]` and gain `AllocationFailed`;
  `OtaError` gains `AllocationFailed` too. A `match` on the two codec errors
  outside the crate needs a wildcard arm, and `cargo rullst upgrade` reports
  each one that has none (`V13-IOT-CODEC-ERROR-MATCH`). `verify_update` now
  runs the streaming path below, which checks the target, the rollback counter
  and the signature before the image's length and digest: a malformed or
  invalid signature is reported before `FirmwareLengthMismatch` or
  `FirmwareHashMismatch`, a manifest changed after signing is
  `SignatureInvalid`, and neither costs a hash of the image (26 ms per 32 KiB
  on a 64 MHz Cortex-M4).
- `rullst-studio`: the local Studio (`Studio`, `run_studio` and its page
  modules) is the new `local` feature, which the default `drivers-all`, every
  `strict-*` profile and the facade's `studio` feature enable. `rullst-orm`,
  `rullst-capital`, `rullst-security`, `rullst-macros` and `utoipa` are
  optional dependencies that only `local` selects, so
  `cargo install rullst-studio --no-default-features --features remote`
  builds no ORM, database driver, Capital or Security crate. A direct
  `rullst-studio` dependency with `default-features = false` and none of those
  profiles adds `features = ["local"]`.
- `t!` compiles in constant time per call: the generated macro now forwards
  only the catalog's directory, locale order and default, and the hidden
  `__translate!` reads and prepares the catalog once per compilation (for
  unchanged file contents) and expands only the called key, instead of every
  call carrying and re-parsing the whole encoded catalog. On a synthetic
  application with 400 calls, 250 keys and 3 locales
  (`.github/i18n-compile-bench.py`), an incremental `cargo check` went from
  3.75 s to 0.39 s (0.18 s without any call); with 1000 keys, from 14.4 s to
  0.47 s. Compile-time checks, error messages and the expanded code are
  unchanged. Reported while upgrading an application.
- `rullst::auth::get_app_key()` no longer writes the development key into the
  current directory, where `cargo test` created a secret `.rullst_dev_key` at
  the repository root that `git add .` could commit. Without a configured
  `APP_KEY`, outside staging and production, it still reads an existing
  `.rullst_dev_key`, and otherwise uses or creates a per-project key in the
  user's state directory (`$XDG_STATE_HOME`, `~/.local/state` or
  `%LOCALAPPDATA%`, under `rullst/dev-keys/`), printing its path when it
  creates one. A test harness (an executable in Cargo's `deps` directory,
  where `cargo test` runs tests) never writes a key and keeps a new one in
  memory; tests that need one key in several processes set `APP_KEY`.
  Reported while upgrading an application.
- **Breaking:** Capital's `Invoice` and `InvoiceItem` hold integer amounts in
  the currency's smallest unit, like `ChargeReceipt`, instead of `f64`:
  `InvoiceItem::amount` became `amount_minor: u64`, `Invoice::total` was
  removed (`total_minor()` sums the items), and both structs are
  `#[non_exhaustive]`, built with `Invoice::new(...).with_item(description,
  amount_minor)`. The serialized form changes the same way. `cargo rullst
  upgrade` reports the old literals (`V13-CAPITAL-INVOICE-MINOR-UNITS`).
- **Breaking** for exhaustive struct literals only: Mail's `Message` gained the
  `reply_to` field; add `reply_to: None` or build it with `Message::new()`.
  Serialized messages without it still decode. `cargo rullst upgrade` reports
  such literals (`V13-MAIL-MESSAGE-REPLY-TO`).
- The starters' favicon (`static/rullst.png`) is now a 192×192 PNG of 11 KB
  instead of the 448 KB full-size logo, so the Blank starter's home page
  weighs 64,422 bytes on a first visit instead of 501,296 (87 % less; SaaS
  22,881 instead of 459,755). The LMS and IoT gateway examples ship the same
  file.
- Generated starters no longer depend directly on `rullst-security`, nor the
  SaaS starter on `rullst-auth` and `rullst-capital`: their code uses
  `rullst::security`, `rullst::auth` and `rullst::capital`, and the `make:*`
  generators enable the facade feature they need (the `contract.rs` of
  `generate:api` still needs the `rullst-security` dependency its guide asks
  for). The `rullst` facade no longer forwards `strict-*` and `drivers-all` to
  `rullst-nexus`, which needs neither (Core and the ORM already get the
  backend); because of that forwarding, Cargo kept `rullst-nexus`,
  `rullst-auth` and 23 crates for password hashing and P-256 in the
  `Cargo.lock` of every application with `strict-*` or `drivers-all` and
  without `nexus`, although none of them was compiled. Blank and API starters:
  397 → 374 packages in `Cargo.lock`; SaaS unchanged at 398 (it compiles
  Nexus). The crates compiled are the same (293 for Blank and API, 319 for
  SaaS).
- **Breaking:** `rullst-ai`'s DeepSeek and Ollama providers are presets of the
  OpenAI-compatible adapter. Both services implement the OpenAI request
  shapes, so `DeepSeekProvider` and `OllamaProvider` (with their
  `providers::deepseek` and `providers::ollama` modules) were removed in favour
  of `OpenAiCompatibleProvider::deepseek(api_key)` and
  `OpenAiCompatibleProvider::ollama(host, model)`, plus the new
  `OpenAiCompatibleProvider::try_with_model`. The presets keep the provider
  names, offline `mock_*` mode and typed HTTP errors, and add streaming with
  usage. The DeepSeek default model is `deepseek-flash`, the name DeepSeek now
  documents, instead of `deepseek-v4-flash`, an older name it still accepts. DeepSeek JSON Schema output still uses DeepSeek's
  `/responses`, because its Chat Completions accepts no `json_schema` format,
  now also for `deepseek-flash` and `deepseek-v4-pro`; Ollama is reached
  through its `/v1` API (Ollama 0.5 or later), whose image input accepts JPEG,
  PNG and WebP. A malformed key, host or model fails at construction with
  `AiError::ConfigError`, also in `AiClient::auto()`. `cargo rullst upgrade`
  reports the removed paths and names (`V13-AI-PROVIDER-PRESETS`).
- **Breaking:** one path per item: `rullst::rullst_orm` (the same module as
  `rullst::orm`), `rullst::security_runtime` (the same as
  `rullst::security::runtime`), Mail's `rullst_mail::mail` alias of the crate
  root and `rullst_mail::drivers::mock` (the same as `rullst_mail::mock`) were
  removed. Write `rullst::orm` (with `use rullst::orm as rullst_orm;` where code
  names `rullst_orm`), `rullst::security::runtime`, `rullst_mail::…` and
  `rullst_mail::mock`. `cargo rullst upgrade` reports each use
  (`V13-API-ALIAS-PATHS`).
- **Breaking:** the internals that 13.0.0-alpha.4 hid from the documentation
  and that no Rullst macro expansion or other Rullst crate uses are now
  crate-private: Core `server::dylib_loader` and `artisan::runner`
  (`artisan::check_and_run_artisan` stays); ORM `tenant::CURRENT_TENANT`,
  `schema::QUERY_LOGGING`, `QUERY_TIMEOUT_SECS`, `MAX_QUERY_LIMIT` and
  `Orm::redis_cache_namespace`; Auth `passkey::cbor`; Connect's
  `impl_standard_redirect_url!`/`impl_standard_refresh_token!` macros, its
  `macros` module, `client::DEFAULT_HTTP_CLIENT` and the `ChallengeDatabase`
  methods (now on its sealed supertrait); Security `current_timestamp_str`;
  Nexus `generate_smart_nexus_ai_response`. Security's
  `get_real_rss_memory_mb` (use `rullst_core::radar::get_process_memory_mb`)
  and Nexus's unused `field_kind_sql` were removed. `Outbox::claim_next_at` and
  `query_cache::model_hash_key` moved behind the new non-default `test-util`
  feature of `rullst-orm` (test suites only, outside the 13.x stability
  promise), and `query_cache::query_key` and `query_cache::invalidate_table`
  are now documented. The `#[doc(hidden)]` items that stay public name the
  macro or crate that uses them in a comment.
  `cargo rullst upgrade` reviews the names (`V13-HIDDEN-INTERNALS-PRIVATE`).
- `rullst_orm::privacy::encrypt_aes_gcm` and `decrypt_aes_gcm` stay public
  and are now documented API for application-managed keys (they were going
  to become private in alpha.5). They keep the 13.0.0-alpha.4 behavior and
  format: the key is exactly 32 bytes, used as-is, the value is a
  `RULLST:v2` envelope with no table or column context, and
  `decrypt_aes_gcm` still reads the pre-v12 format, so values an application
  encrypted under its own key stay readable. Reported while upgrading an
  application.
- **Breaking:** the `banned_ips`, `honeypot_route_hits` and `live_events`
  fields of `rullst_security::SecurityStore` are private, so `dashmap` is no
  longer in its API; the new `active_bans`, `is_banned`,
  `honeypot_route_hits` and `live_events` methods return sorted copies. Nexus
  renders its security page from them (`V13-SECURITY-STORE-COLLECTIONS`).
  `deception::global_deception_routes()` returns the new `DeceptionRoutes`
  (`contains`, `len`, `is_empty`, `routes`), `default_deception_traps()` a
  sorted `Vec<String>`, and `rate_limit::global_rate_limit_store()` is
  private, so `dashmap` is no longer a public dependency
  (`V13-SECURITY-GLOBAL-COLLECTIONS`).
- **Breaking:** `JwksCache::get`/`get_for_kid` and
  `fetch_and_cache_jwks`/`fetch_and_cache_jwks_for_kid` return the new
  `JsonWebKeySet` (`key_ids`, `contains_key_id`, `len`, `is_empty`) instead of
  `jsonwebtoken`'s `JwkSet`, and the deprecated `JWKS_CACHE` static was
  removed, so `jsonwebtoken` is no longer a public dependency
  (`V13-CONNECT-JWKS-KEY-SET`).
- **Breaking:** no public error variant or `From` conversion names a
  `reqwest`, `jsonwebtoken`, `base64`, `redis` or `serde_json` error any more,
  so those crates are no longer public dependencies through errors.
  `AiError::RequestError` carries the new `AiRequestError` (`is_timeout`,
  `is_connect`), `AiError::SerializationError` the new `AiJsonError`
  and `TwinSyncError::Serialization` the new `TwinJsonError` (`TwinSyncError`
  is now `#[non_exhaustive]` and implements `Error`); their texts and
  `source()` chains are unchanged. `ConnectError` lost its `From` impls for
  `reqwest`, `serde_json`, `base64` and `jsonwebtoken` errors and
  `rullst_orm::Error` those for `serde_json` and `redis` errors: map them
  where `?` relied on them; the variants the crates produce are unchanged
  (`V13-ERROR-PAYLOADS`).
- **Breaking:** an unsuccessful HTTP status from an AI provider returns the new
  `AiError::HttpStatus(AiHttpError)` instead of `AiError::ApiError`, with the
  status code as a number, the `Retry-After` delay (or Gemini's `RetryInfo`
  delay) and the provider's error code and bounded message from the body, so
  an application no longer searches the text for `429` or `404`. The text is
  unchanged (`API error: Gemini returned HTTP 429 Too Many Requests: …`).
  `AiHttpError::new` builds one in custom providers and tests. Reported while
  upgrading an application (`V13-AI-HTTP-STATUS`).
- **Breaking:** `cargo rullst green` is `cargo rullst footprint`, without an
  alias, and its JSON report is `rullst.footprint.v1` instead of
  `rullst.green.v1`; `cargo rullst green` now fails as an unknown command.
  "Green" read as an environmental claim; the command measures resources and
  estimates SCI from the operator's figures, and its help, notes and book page
  now say that the report is a measurement and an estimate, not a
  certification or an environmental claim, and that an application publishing
  the numbers is responsible for how it words them. The flags are unchanged;
  the report keeps its keys and adds `page_weight`, the benchmark's bytes and
  the SCI's network term. The book page is now `footprint.html` and the green
  software roadmap the resource efficiency roadmap (the old addresses
  redirect), and the home screen offers a Footprint Report. `cargo rullst
  upgrade` reports scripts, CI configuration, Dockerfiles, Makefiles,
  justfiles and documentation that still run `cargo rullst green` or read
  `rullst.green.v1` (`V13-CLI-GREEN-RENAMED`), and `V13-CLI-AI-REMOVED` no
  longer tells alpha.3 applications to use `green`.
- Documentation: the README has a highlights section (`footprint`, the
  testing kit, the frontend tools) and an integrations list that says how far
  each built-in integration is tested (real accounts, servers in local
  containers in CI, or offline only). The 13.x support window in the compatibility policy and
  `SECURITY.md` is stated as the maintainer's intention, not a guarantee, with
  any change announced in advance. `CONTRIBUTING.md` says that contributions
  are open, that every pull request is reviewed and that the maintainer
  decides what is merged. Tutorials 38 and 49 say to start an outbox worker
  after the ORM pool exists, and the supervision guide says that a parental
  window is one period of at most 30 days. `AGENTS.md` lists the alpha.5
  state of the crates.
- Documentation: removed stale references to the ERP and Portfolio examples
  (the Studio, start-here, maturity and production monitoring pages and the
  site's home page) and to the frontend adapters and Wasm client that
  13.0.0-alpha.5 removed (getting started, capability status); the CLI
  reference names `make:privacy --blueprint`.
- `rullst-core` and `rullst-capital` hash and sign with the pure-Rust
  RustCrypto `sha2` and `hmac` crates instead of `ring`, at the versions
  already in the dependency graph. Every digest, identifier and stored key is
  byte-identical: FIPS 180-2 and RFC 4231 known-answer tests and
  independently computed vectors pin them, including Capital's webhook replay
  keys and Stripe inbox scope. Stripe signatures are checked with
  `Mac::verify_slice` (constant time), and Capital's quota claim tokens come
  from the operating system through `rand`'s `SysRng`. Core keeps `ring` only
  as an optional dependency of `storage-multipart`, for the AES-256-GCM
  recovery records. The Blank and API starters compile 291 normal crates
  instead of 293 (`ring` and `getrandom` 0.2 are gone); their `Cargo.lock`
  still lists 397 packages, and the SaaS starter (398 packages, 319 crates) is
  unchanged, because `rullst-auth`, which uses `ring` for passkeys, stays in
  their dependency graphs.

### Deprecated

- `rullst_orm::schema_diff` (`extract_tables_from_ast`, `ParsedTable`,
  `ParsedField`) is deprecated and will be removed in 14.0. Nothing in Rullst
  calls it (the CLI has its own copy), and its `syn` and `walkdir`
  dependencies are built by every application that uses the ORM. Write a
  migration from the models with `cargo rullst make:migration:auto`, or read
  their tables and columns with `cargo rullst inspect schema --json`.

### Removed

- **Breaking:** WebAssembly islands. The `#[island]` attribute
  (`rullst::island`, `rullst_core::island`, `rullst_macros::island`),
  `cargo rullst make:island`, `cargo rullst build:client` (the wasm-bindgen
  client build and its `static/rullst-islands.js` loader), the Blank
  starter's `src/islands/` counter and the `wasm32` `wasm-bindgen`/`web-sys`
  dependencies of generated manifests were removed, with the doctor's
  `toolchain.wasm_target` check, `rullst_client_init` and Tutorial 18.
  Rullst's default CSP has no `'wasm-unsafe-eval'`, which browsers require
  to compile WebAssembly, so islands could not run under the default security
  headers. The removed commands print their replacement and exit with status
  1. The `wasm32` checks of the crates are unchanged.
- **Breaking:** Live components. `rullst::live` was removed: the
  `LiveComponent` trait, `Live::mount`, `live_ws_handler` (the HTMX WebSocket
  protocol, which had no origin check, connection cap or idle timeout), the
  `#[live_component]` and `#[live_event]` attributes, `cargo rullst make:live`,
  and the `live::recovery` candidate (`LiveRecovery`, `LiveRecoveryConfig`,
  `RecoverableLiveView`, `LiveScope`, `LiveSnapshot`, `LiveCommand`,
  `LiveResult`, `LiveRecoveryError`, `LIVE_RECOVERY_MODULE` and its browser
  module), with its guide, Tutorial 16 and the CI browser job. Push server
  updates with `RealtimeSse` (above); `BroadcastManager`, `PresenceTracker`,
  the tenant facades and `rullst::ws` stay. The blog example drops its Live
  counter page and the vendored htmx WebSocket extension.
- **Breaking:** typed server functions. The `#[server_function]` attribute
  and the `<name>_rpc_router()` it generated, `rullst::rpc` (`RpcResult`,
  `RpcFailure`), the `wasm32` caller `rullst::client` and
  `rullst::client_contract` (the `rullst.client` v1 JSON envelope and its
  types) were removed, with the Blank starter's `src/rpc.rs` counter (its page
  already used the htmx `/clicked` route, and the RPC answered an empty `{}`
  body with 400), Tutorial 52 and the RPC tests. The RPC existed so that
  WebAssembly islands could call the server; with islands removed, htmx calls
  ordinary routes and Alpine.js can fetch JSON from one, so it was a second
  way to do the same thing. `cargo rullst upgrade` reports the attribute and
  the paths (`V13-SERVER-FUNCTIONS-REMOVED`, must-change).
- **Breaking:** the `rullst_core::frontend` adapters (`RenderAdapter`,
  `HtmlAdapter`, `PicoAdapter`, `TopcoatAdapter`, `TemplateAdapter`,
  `LiveViewAdapter`, `WasmIslandAdapter`, `LeptosAdapter`, `DioxusAdapter`).
  Each only answered its string as `text/html` and nothing used them: return
  the `Markup` of `html!` or `rullst::response::Html(...)`. `cargo rullst
  upgrade` reports the paths (`V13-FRONTEND-ADAPTERS-REMOVED`, must-change).
- **Breaking:** the Turso variant of `cargo rullst make:billing`. Billing is
  generated for SQLx projects only; in a Turso-primary project the command
  refuses before writing anything, because billing needs the SQLx database
  layer and Turso is limited to the Blank and API starters' primary
  database. The six `billing_*_turso.rs.template` files were removed.
- **Breaking:** the MongoDB adapter of `rullst-orm`: `polyglot::MongoDbStore`,
  the `mongodb` feature (and the `mongodb` driver dependency) of `rullst-orm`,
  the `orm-mongodb` feature of `rullst`, `Backend::MongoDb` and
  `cargo rullst new --mongodb`. It was a thin layer over the official driver;
  the new [MongoDB recipe](docs/src/recipes/mongodb.md) shows the driver in
  application code, with one client shared through application state and an
  offline fake behind an application trait. The document traits, the
  deterministic store, SurrealDB and encrypted document recovery stay; the
  live recovery matrix now runs SurrealDB → deterministic store → SurrealDB.
- **Breaking:** the DuckDB adapter of `rullst-orm`: `polyglot::DuckDbStore`,
  `AnalyticsRepository`, `AnalyticsRow`, `AnalyticsValue`,
  `AnalyticsTimeUnit`, `QueryLimit`, `Backend::DuckDb`,
  `Capability::Analytics`, `PolyglotError::Worker`, the `duckdb` feature (and
  the bundled `duckdb` dependency) of `rullst-orm`, the `orm-duckdb` feature of
  `rullst` and `cargo rullst new --duckdb`. It was the heaviest dependency of
  the workspace (DuckDB's bundled C++ engine, a past `zip` advisory exception,
  CI cache repairs) and had no known user; the new
  [DuckDB recipe](docs/src/recipes/duckdb.md) runs the official crate in an
  application. CI no longer repairs DuckDB sources restored from the Rust
  cache, and docs.rs now documents every `rullst-orm` integration. The two
  `new` flags are hidden and stop with status 1, naming the recipe;
  `cargo rullst upgrade` reports the removed features and names
  (`V13-ORM-ADAPTERS-REMOVED`).
- **Breaking:** the Qdrant adapter of `rullst-orm`: `QdrantStore`,
  `QdrantConfig`, `VectorRepository`, `VectorCollectionName`,
  `VectorDimensions`, `VectorPoint`, `VectorMatch`, `VectorQueryLimit`,
  `Backend::Qdrant`, `Capability::Vectors`, the `qdrant` feature of
  `rullst-orm`, the `orm-qdrant` feature of `rullst` and
  `cargo rullst new --qdrant`. It wrapped four operations of Qdrant's REST
  API; the new [Qdrant recipe](docs/src/recipes/qdrant.md) uses the official
  `qdrant-client` crate in an application, with one client in state,
  tenant-filtered and capped searches, an offline fake behind an application
  trait and tests against a container. `pgvector` and the ORM's `ai` feature
  stay. `new --qdrant` is hidden and stops with status 1, naming the recipe;
  `cargo rullst upgrade` reports the removed features and names
  (`V13-ORM-QDRANT-REMOVED`).
- **Breaking:** the Academy production preset. `ProductionPreset::academy()`
  and the `rullst-core` types `AcademyProductionPreset`,
  `AcademyProductionRequirement`, `AcademyCheckStatus`,
  `AcademyBoundaryAssessment` and `AcademyPresetError` were removed with
  `cargo rullst academy:doctor` and its `rullst.academy-evidence.v1` and
  `rullst.academy-diagnostic.v1` documents. Framework code should not carry
  one application's types: the twelve requirements described Rullst Academy,
  an external application, which keeps its own checklist.
  `ProductionPreset::middleware_order()` and `ProductionMiddlewareStage`
  remain. `academy:doctor` prints this and exits with status 1, and
  `cargo rullst upgrade` reports the removed names and scripts that run the
  command (`V13-ACADEMY-REMOVED`).
- The `examples/erp` and `examples/portfolio` applications (the former ERP and
  Portfolio starters). Both showed CRUD with a Nexus back office, which
  `examples/blog` and the SaaS starter already cover. `cargo rullst new
  --blueprint erp` or `portfolio` still exits with status 1 before writing
  anything, and its report now points to `examples/blog`; the CI browser job
  checks the Nexus shell only. Their last version is in the `v13.0.0-alpha.4`
  tag.
- The `rullst` facade's `wasm32`-only dependencies `wasm-bindgen`,
  `wasm-bindgen-futures`, `web-sys`, `js-sys` and `getrandom` (with
  `wasm_js`), left over from the removed `rullst::client`. Nothing in the
  facade used them. The only facade features that reach `getrandom` on
  `wasm32` (the `oauth` ones, through `rullst-connect`) also reach
  `getrandom` 0.3, whose backend the facade never configured, so they did not
  compile for `wasm32-unknown-unknown` before either; a `wasm32` application
  that uses `getrandom` enables its `wasm_js` backend in its own manifest. The
  workspace `exclude` list of `benchmark/` directories that no longer exist
  was removed too.

The [migration guide](docs/src/migration-v13.md#upgrading-an-alpha4-application-to-alpha5)
describes each replacement.

### Fixed

- `rullst-orm` Turso/libSQL: a UNIQUE or PRIMARY KEY violation was reported
  as `PolyglotError::Driver` (`Hrana server error SQLITE_CONSTRAINT: ...`)
  instead of `PolyglotError::Conflict`, unlike the SQL adapters. `execute`,
  `query`, `transaction` and the typed `save`/`create` now return `Conflict`,
  against a remote server and the offline fallback alike; NOT NULL, CHECK and
  FOREIGN KEY violations stay `Driver` errors. A Hrana error carries only
  SQLite's primary code (`SQLITE_CONSTRAINT` for every constraint), so the
  remote adapter tells a unique violation apart by SQLite's fixed `UNIQUE
  constraint failed` text under that code (found by the 13.0.0-alpha.5
  acceptance run).
- `rullst-orm` Turso/libSQL: saving or creating a model whose `String` (or
  other non-integer) primary key was empty sent the insert without the key, so
  a nullable `TEXT PRIMARY KEY` without a `DEFAULT` stored a row with a NULL
  key and the call then failed decoding it, leaving that row behind. Such an
  insert now runs in a transaction with `RETURNING` the key: a key filled by
  the column's `DEFAULT` (for example `DEFAULT (lower(hex(randomblob(16))))`)
  is committed and assigned to the model as before, and a NULL key is rolled
  back and fails with `PolyglotError::InvalidIdentifier` ("the database
  generated no value for this key; assign it before saving or give its column
  a DEFAULT"), with nothing written. Integer keys keep the single-statement
  insert (found by the 13.0.0-alpha.5 acceptance run).
- `rullst-orm` SurrealDB: a failed statement or request dropped SurrealDB's
  reason (`statement returned status ERR`, `HTTP status 400 Bad Request`,
  `RPC query returned an error`). The error now ends with it, for example
  `statement returned status ERR: The database 'app' does not exist`, kept to
  one line of at most 240 characters with URLs and the configured password or
  token redacted (found by the 13.0.0-alpha.5 acceptance run).
- `rullst-orm` Redis data store: every failure read `Redis operation failed:
  Redis operation failed`. The message now says what failed once, with the
  server's code and reason as Redis writes them (`Redis operation failed:
  WRONGPASS invalid username-password pair or user is disabled.`, `ERR hash
  value is not an integer`) or the driver's text for a connection failure,
  kept to one bounded line without URLs; the offline store reports the same
  increment errors as Redis (found by the 13.0.0-alpha.5 acceptance run).
- Standalone Studio (`rullst-studio`, `cargo rullst studio --remote`):
  it printed `Rullst Studio (remote projects) on http://127.0.0.1:PORT/studio`
  before taking the port, so a port in use printed the address and then
  failed with `Studio could not listen: Address already in use`. It now takes
  the port first, prints the address only once it listens, and a port in use
  fails before anything else starts, naming it (`Studio could not listen:
  127.0.0.1:5556: Address already in use`) (found by the 13.0.0-alpha.5
  acceptance run).
- Generated applications now serve their static files compressed: before,
  `cargo rullst build` wrote `.br`/`.zst` siblings of static assets that the
  server sends, but the generated Dockerfile built with plain `cargo build`,
  so the image had none and every file went out uncompressed. The
  Dockerfile that `cargo rullst new --docker`, `dockerize` and `deploy` write
  now has a `static-assets` stage that writes the siblings with Debian's
  `brotli` and `zstd` (the file types and levels of `cargo rullst build`, the
  Tailwind stylesheet included) and that the runtime stage copies; the
  runtime image still has no shell or package manager, and content-hashed
  names keep their `immutable` caching. Pages stay uncompressed on purpose:
  they carry the CSRF token, which is not masked per response, so
  compressing them next to reflected input would expose it to BREACH. The
  generated `Caddyfile` has no `encode` directive, and its comment says to
  add one only for routes that never mix secrets with reflected input.
  Existing files are kept: the migration guide says what to copy (reported
  by the 13.0.0-alpha.5 release review).
- The alpha.4 to alpha.5 checklist and the `V13-CLI-GREEN-RENAMED` guidance of
  `cargo rullst upgrade` said to replace `cargo rullst green` with
  `cargo rullst footprint`, but not that a workflow which installs a pinned CLI
  (`cargo install cargo-rullst --version =13.0.0-alpha.4`) must pin alpha.5 as
  well, since the alpha.4 CLI has no `footprint`; both now say so. The
  checklist's AI step also warns that tests which build
  `AiError::ApiError("… returned HTTP 429 …")` by hand keep passing after the
  upgrade although providers now return `AiError::HttpStatus` (found while
  upgrading applications from alpha.4).
- Documentation: the Cargo feature matrix did not list the `conformance`
  features of `rullst-capital`, `rullst-mail` and `rullst-media`, Studio's
  `local` feature or the ORM's test-only `test-util`; it now does. The fuzz
  evidence page is in the book's table of contents, and the README features
  and architecture panels no longer name the removed ERP and Portfolio
  examples.
- The `rullst-supervision` observation guide did not say that the
  `Permissions-Policy: camera=(), microphone=()` header of Rullst's staging and
  production security baseline makes the browser refuse `getUserMedia`, so a
  camera-presence page that worked in development failed after deployment. It
  now explains how to allow only the captured device on the capture page's
  response, both with `Server`'s baseline and with `SecureHeadersLayer`
  (found while building an acceptance application).
- Documentation: the Alpine section of the frontend guide, and the comment
  at the top of the `static/js/alpine-components.js` that
  `cargo rullst add alpine` writes, still said that `html!` cannot write
  attribute names containing `@` or `:`, so events and bindings had to go
  through an `x-bind` object. Since 13.0.0-alpha.5 `html!` accepts `@click`,
  `:class`, `x-on:keydown.enter` and the other Alpine names with string-literal
  values; both now say so (found by the 13.0.0-alpha.5 acceptance
  application).
- Documentation: the InfinitePay sections of the `rullst-capital` README and
  the payment gateway guide did not say that the merchant must enable external
  checkout ("Checkout externo") in the InfinitePay app first; until then
  `POST /links` answers 404 `external_checkout_not_enabled`, also for a tag
  that does not exist (found by the 13.0.0-alpha.5 acceptance application).
- The Turso-primary Blank and API starters (`cargo rullst new --database
  turso`) could not use a local libSQL server: `turso dev` and `sqld` serve
  plain HTTP (for example `http://127.0.0.1:8080`), which `TursoConfig`
  refuses without `allow_insecure_loopback()`, and a `libsql://` URL is sent
  over HTTPS, so `db:migrate`, `db:status` and the server stopped with
  "plain HTTP is limited to explicitly enabled loopback". The generated
  `main.rs` now calls `allow_insecure_loopback()`, which accepts `http://`
  only for `localhost` and loopback addresses; remote endpoints still need
  `libsql://` or HTTPS. Existing projects can add the same call after
  `with_offline_path(...)?`. Found by acceptance testing against `sqld`
  0.24.32.
- `rullst-orm` query cache: while Redis was down, every `.remember(...)` read
  waited about 9.5 seconds before falling back to the database, every
  generated save or delete about 19 seconds before reporting its failed cache
  invalidation, and `Orm::init_redis`/`init_redis_with_namespace` about 9.5
  seconds before failing on a wrong password or an unreachable server: the
  connection manager used redis-rs's default of six backed-off reconnection
  retries per command. It now retries once, so a stopped Redis costs a
  remembered read about 0.15 s and initialization fails as quickly; a
  restarted Redis is used again on the next command. Found by acceptance
  testing against Redis 7.4.
- `rullst-capital`: an unsuccessful provider response lost the provider's
  reason, so InfinitePay's refusal to create links for a tag without external
  checkout ("Checkout externo") read only `returned HTTP 404`. The error now
  keeps the provider's error code when it is a short token (InfinitePay's
  `error`, Stripe's `error.code` or `error.type`), read from at most 4 KiB of
  the body: `ProviderFailure::reason()` returns it and the message ends with
  it, for example `(external_checkout_not_enabled)`. The provider's message is
  never kept (found by the 13.0.0-alpha.5 acceptance application).
- `cargo rullst audit` reported a dependency advisory found by cargo-audit as
  a check that failed to complete (`[ERROR] cargo-audit did not complete
  successfully`, `dependency_audit` status `error`), because cargo-audit exits
  with status 1 for both. It now reads cargo-audit's JSON report: advisories
  are `[FINDINGS]` (status `findings` with their count, in `--report` and
  `--compliance` too), and only a run that produced no report is an error
  (found by the 13.0.0-alpha.5 acceptance application).
- The CI workflow `cargo rullst new` writes failed its daily `cargo audit`
  for every application that uses SQLite, on `RUSTSEC-2026-0459` (bundled
  SQLite through `sqlx-sqlite` 0.9), which Rullst governs as a time-bounded
  exception but no application can fix yet. The workflow now ignores that one
  advisory until the same expiry as Rullst's ledger, 2027-01-28, and audits
  without the exception after it; a comment explains the exposure and says to
  remove the exception when the application upgrades to a Rullst release that
  updates `sqlx` (found by the 13.0.0-alpha.5 acceptance application).
- `cargo rullst make:age-gate --replay-store postgres` generated no way to
  create the replay store: `AGE_GATE.md` said to call
  `PostgresReplayStore::initialize` in a deployment step and application
  startup only connects, so the app could not start. It now also writes
  `src/bin/age-init.rs` (`cargo run --bin age-init`, with `default-run` keeping
  `cargo run` on the application), as `make:privacy` does with `privacy-init`.
- `cargo rullst make:privacy` always generated the shared-local SQLite consent
  store, even for a PostgreSQL project, and after an application switched it to
  `rullst-privacy`'s `consent-postgres` feature, `make:age-gate` (and the other
  privacy consumers) refused the "unknown privacy feature". `make:privacy` now
  selects the PostgreSQL store (`PostgresConsentStore`, `consent-postgres`, a
  `privacy-init` that initializes the schema, and its `PRIVACY.md` setup) when
  the project's primary database is PostgreSQL, `--consent-store sqlite|postgres`
  chooses explicitly, and the consumers accept `consent-postgres` (found by the
  13.0.0-alpha.5 acceptance application).
- The generators that add pages left them out of the smoke test that
  `cargo rullst new` writes (`PAGES` in `src/security_tests.rs`, also read by
  `cargo rullst add browser-tests`), although that list says to add every
  page. `make:mfa` now adds `/account/security` (303 when signed out),
  `make:privacy` adds `/privacy` (303) and `make:pwa` adds `/offline` (200),
  once and only to a recognized list (found by the 13.0.0-alpha.5 acceptance
  application).
- Nothing said that the Tailwind stylesheet of `cargo rullst add tailwind` is
  rebuilt only by `cargo rullst dev` and `cargo rullst build`: an application
  started with plain `cargo run`, or a release binary started by a script,
  served the `static/app.css` built when the kit was added and its pages
  looked unstyled. `cargo rullst doctor` now warns (`project.tailwind`) when
  `static/app.css` is missing or older than `assets/css/app.css` or a file its
  `@source` lines scan, `add tailwind` lists that check in its next steps, and
  the frontend guide says that plain Cargo builds do not run Tailwind (found by
- The SaaS starter's dashboard broke at phone width: its header actions were
  inline links with vertical padding in a non-wrapping flex row, so on a
  390 px screen they overlapped one another and the logo. The header and its
  actions now wrap with gaps, the buttons are inline blocks and small screens
  get less padding. The starter's `static/rullst.css`, which `render_page*`
  links, centred `<body>` as a flex row, so a page that put several elements in
  `<body>` showed them side by side; it now stacks them in a column (found by
  the 13.0.0-alpha.5 acceptance application).
- `cargo rullst make:privacy` and `cargo rullst make:age-gate` refused a SaaS
  project in which `cargo rullst make:mfa` had already run
  (`src/controllers/auth_controller.rs differs from the starter's`), although
  both install in the opposite order and neither touches the second sign-in
  step that `make:mfa` adds to `login_submit`. They now recognize that
  controller too (found while building the 13.0.0-alpha.5 acceptance
  application).
- After `cargo rullst make:mfa` and then `cargo rullst make:pwa`, the
  application's `cargo test` failed: `make:pwa` adds its same-origin
  `<script src="/static/pwa.js">` to the two-step verification pages, and the
  test generated by `make:mfa` refused any `<script`. That test now refuses
  only inline scripts.
- Files created by the consumer generators (`make:pwa`'s manifest, scripts and
  icons, the handlers of `make:mfa` and `make:oauth`, the pages of
  `make:privacy` and `make:age-gate`) were owner-only (mode 0600) because they
  were written through a temporary file, so a web server or build step
  running as another user could not read the PWA's static files. New files are
  now created in place, exclusively, with the mode the process umask gives
  (as `fs::write` does); an edited file keeps its mode.
- The CI workflow that `cargo rullst new` writes no longer saves the Rust
  dependency cache from a failed or cancelled run (`cache-on-failure: false`),
  which could leave a half-built `target/` that broke every later run. Rullst's
  own cache policy check now covers that workflow too.

- `rullst-orm` SurrealDB adapter: `SurrealDbStore::create` reported a write
  that SurrealDB had refused. SurrealDB 3 answers a CREATE denied by
  permissions (a `VIEWER` database user, or a record user on a table with
  `PERMISSIONS FOR create NONE`) with status OK and no record, and `create`
  returned `Ok(())` although nothing was stored. It now fails with
  `PolyglotError::Driver` ("create returned no record …") when the response
  holds no record, which also happens for a table the user may write but not
  read back. Found by acceptance testing against SurrealDB 3.2.4.
- `rullst-orm` SurrealDB documentation said that `SurrealAuth::basic` signs in
  namespace and database users; SurrealDB answers those with
  `401 Unauthorized`, because it also needs `Surreal-Auth-NS`/`Surreal-Auth-DB`
  headers that the adapter does not send. The rustdoc and the polyglot
  persistence guide now say that Basic is for root-level users, that
  namespace and database users sign in through `/signin` and pass the token to
  `SurrealAuth::bearer`, and that the namespace and database must be defined
  before use.
- The `APP_KEY` comment that `cargo rullst add auth` writes to `.env.example`
  and the `cargo rullst doctor` fix for an unignored `.rullst_dev_key` still
  said that development writes the key into the project; since this release it
  lives in the user state directory (`rullst/dev-keys/`), and an existing
  `.rullst_dev_key` is only read.
- `cargo rullst upgrade` decided `V13-LMS-MEDIA-KINDS`,
  `V13-ORM-TRANSACTION-ERRORS` and `V13-PAGE-BOUNDS` from the raw file text,
  so a comment or a string could raise them (`captions_url`,
  `DatabaseError`) or silence one (`MAX_PAGE`). They now read only the code,
  as `V13-CREDENTIAL-RATE-LIMIT` does; a Nexus field named `"captions_url"`
  still counts. Reported while upgrading an application.
- `rullst-iot`: `MqttPublish::encode` aborted the program when the allocator
  could not provide the packet buffer, which on a BBC micro:bit V2 with a
  32 KiB heap happened for a 20 KiB payload; it and `CoapRequest::encode`,
  `CoapRequest::path_segment` and `OtaManifest::signing_bytes` now reserve
  their buffers fallibly and return `AllocationFailed`, and the board keeps
  running. The CoAP encoder measures the datagram first and allocates exactly
  its length, and neither encoder allocates for its length fields.
- `rullst-iot` documentation said that nothing had run on physical hardware
  and did not say what a `no_std` build needs. The crate guide now has the
  results of a micro:bit V2 (nRF52833) run on 2026-11-10 (59 checks, timings,
  flash, heap and stack use), states that `no_std` use needs `alloc` with a
  `#[global_allocator]` and about 8 KiB of stack for `verify_update`, shows
  how an application enables `ed25519-dalek`'s faster precomputed tables, and
  lists what remains unvalidated. CI now links that firmware for
  `thumbv7em-none-eabihf` (`.github/fixtures/iot-microbit-v2`).
- `cargo rullst studio --remote` printed
  `cargo install rullst-studio --version =… --features remote --locked` when
  the `rullst-studio` binary was missing, and `cargo rullst studio --help`
  showed the same command, which also builds the local Studio's database
  drivers: both now add `--no-default-features`, as the documentation does.
- `rullst-orm` on MariaDB: a `DateTime<Utc>` before 1970-01-01 or after
  2038-01-19 03:14:07 UTC is no longer lost. SQLx's MySQL driver binds it as a
  `TIMESTAMP` parameter, and MariaDB turned such a value into `NULL` even for
  the `DATETIME(6)` column that `timestamp_tz()` creates, so a NOT NULL column
  rejected the row (1048) and a nullable column stored `NULL` without an
  error. With `strict-mysql`, generated writes of `DateTime<Utc>` and
  `Option<DateTime<Utc>>` fields (any spelling or type alias), filter values
  and `Orm::raw` bindings now send the UTC wall time as a `DATETIME`
  parameter; MySQL stores the same value as before and reads are unchanged.
  Found by the differential database job.
- `rullst-orm` on PostgreSQL: `where_eq(column, None)` and the other
  value-taking filters (`where_not_eq`, `where_gt`, `where_lt`, `where_like`,
  `where_not_like`, `where_in`, `where_not_in`, `where_between`,
  `where_not_between`, `where_col`, the `or_where` variants and the
  per-column helpers) no longer fail with `operator does not exist: bigint =
  text` on a non-text column. `None` is now written as the SQL `NULL`
  literal instead of a text-typed parameter, so the comparison matches no row
  on every backend, as documented (`where_null` selects missing values).
  `Orm::raw(..).bind(None)` still binds a text-typed NULL. Found by the
  differential database job.
- `cargo rullst upgrade` reports, for review, the alpha.4 changes that its
  alpha.4 rules did not locate (five new rules dated 13.0.0-alpha.5, so an
  application already on alpha.4 gets them):
  `V13-DEPLOY-SQLITE-URL`, a root `Dockerfile` without `DATABASE_URL` in a
  SQLite project (the check `deploy` warns with); `V13-DEPLOY-CADDY-HEALTH`, a
  `Caddyfile` that proxies to `app:3000` without `health_uri` or
  `lb_try_duration`; `V13-CLI-MIGRATION-AUTO-STATUS` and
  `V13-CLI-BLUEPRINTS-REMOVED`, workflows, root scripts, Makefiles and
  justfiles that run `make:migration:auto` or pass
  `--blueprint lms|blog|portfolio|erp`; and `V13-SQLX-TLS-NATIVE-ROOTS`, a
  `sqlx` dependency or `[features]` entry with
  `tls-rustls-ring-native-roots`. SQLx 0.9 has no aws-lc-rs feature with the
  operating system's roots, so its guidance offers `tls-rustls-aws-lc-rs`
  (bundled WebPKI roots; a private CA goes in `sslrootcert` or `ssl-ca`) or
  keeping native roots with a recorded reason.
- `rullst-messaging`: `WebhookOutbox::open` tries again when its 10-second
  storage deadline expires, three attempts in total (about 30 seconds). On a
  hosted Windows runner a disk stall made `open` fail with `Timeout` while
  the SQLite store beneath, which waits up to 30 seconds for a connection and
  for SQLite's lock, would have succeeded. Each attempt opens its own pool
  and every opening step is idempotent; every other outbox call keeps the
  single deadline. `SqliteBroker::connect` and its variants have no outer
  deadline and are unchanged. A test holds the file under SQLite's exclusive
  lock while `open` connects and checks the retry (on Windows; `--ignored`
  elsewhere).
- docs.rs builds the Nexus AI assistant: the `rullst` facade's
  `[package.metadata.docs.rs]` features include `nexus-ai`, and `rullst-nexus`
  lists `ai`, which its default features already enabled. The assistant's
  public items (`ai_chat`) are not feature-gated, so they were never missing,
  as the alpha.4 known limitation said; the facade's page documented a build
  without the assistant. Only the command lines at the top of
  `.github/public-api/rullst.txt` and `rullst-nexus.txt` change; no listed
  item does.
- The Blank starter's HTMX counter keeps keyboard focus: after Enter on
  "Click here to increment", the swapped fragment replaced the button and
  focus fell back to the page, so a keyboard user had to Tab to it again. The
  button now has an id (`counter-button`), which htmx uses to return focus
  after the swap. Existing applications can add the id to both copies of the
  button in `src/main.rs` (or `src/lib.rs` with hot reload).
- The SaaS starter's dashboard sign-out buttons ("Logout", "Sign out
  everywhere") had white text on `#ef4444`, a 3.76:1 contrast below the 4.5:1
  WCAG AA minimum; they now use `#dc2626` (4.83:1). Existing applications can
  change `.btn-logout` in `src/pages/auth.rs`.
- Pages rendered with `rullst::htmx::render_page`, `render_page_with_lang` or
  `render_page_with_head` (the Blank starter's home page) no longer trigger a
  Content-Security-Policy violation. htmx 1.9.12 inserted its
  `.htmx-indicator` rules as an inline `<style>` without the request's nonce,
  which the strict `style-src` blocked in every browser, so `hx-indicator`
  elements were never hidden. Under Rullst's security headers the page now
  sends `<meta name="htmx-config" content='{"includeIndicatorStyles":false}'>`
  and the same rules in a `<style>` carrying the request's nonce, so
  `hx-indicator` works; head markup with its own `htmx-config` keeps it, and a
  page rendered without a nonce is unchanged. Applications with their own
  layout can do the same, as `examples/blog` and Nexus do.
- Generators that add a migration (`make:migration`, `make:model
  --migration`, `make:migration:auto`, `auth`, `make:mfa`, `make:oauth`,
  `make:billing`, `make:chat-session`) no longer rewrite `src/migrations/mod.rs`
  as a whole: the project's own items there, such as `pub mod seeds;` and
  `pub mod demo;`, were deleted and the application stopped compiling. Only
  the migration declarations and `get_migrations()` are regenerated now;
  every other item and comment is kept, and a file that is not valid Rust is
  left unchanged with an error. Reported while upgrading an application.
- `cargo rullst make:pwa` wires the layouts that really need it and says what
  it did. A `<head>` that linked its own manifest was skipped although it
  registered no service worker, and the report still counted it among the
  layouts that "register /sw.js"; such a head now receives only the
  registration script, and only layouts that register the worker are
  counted. The `<head>` of e-mail templates (files under a `mail`/`email`
  module or named after one, and documents in strings of a file that sends
  mail), test code and a string with only `</head>` are no longer edited:
  an e-mail template had received the manifest link and `pwa.js`. The
  health-router merge is found in any module of `src/` (such as
  `src/routes.rs`), not only the crate root; without a recognized layout or a
  single merge the command no longer stops before writing anything: it
  writes the files and prints the line to add by hand. Reported while
  upgrading two applications.
- `make:pwa` writes the offline page and the update prompt in the `--lang`
  language when it is English, Portuguese or Spanish (English, with a note,
  otherwise). The offline page uses plain markup instead of Tailwind classes
  the application may not have, and the prompt is styled by the classes
  `pwa-update`, `pwa-update-text` and `pwa-update-button` through the new
  `static/pwa.css` (zero-specificity `:where()` rules, loaded only when the
  prompt appears) instead of styles set from JavaScript, so the
  application's stylesheet can restyle it. The service worker's precache
  list marks the placeholder icons and the starter's logo.
- `cargo rullst make:mail` enables the `mail` feature of `rullst`, as `cargo
  rullst add mail` does, instead of `mailer` (Lettre's SMTP transport), which
  no output mentioned; a project with a feature that already enables `mail`
  is left unchanged. The generated mailables pass `cargo fmt --check`, and
  `pub mod mail;` (like every module `register_mod_ast` adds, and `mod pwa;`)
  goes among the crate root's module declarations in rustfmt's order instead
  of the end of the file, after `#[cfg(test)] mod security_tests;`.
- `cargo rullst make:worker` enables `queue-sqlite` when the `rullst`
  dependency enables no queue backend; its printed `rullst::Queue::sqlite`
  did not compile without it. The printed startup lines read the
  application's `DATABASE_URL` with `rullst::config::project_setting` instead
  of `sqlite://rullst.db` in the working directory, which fails in a
  read-only container (`REDIS_URL` with `queue-redis`).
- Scaffolds no longer create files nobody asked for: `diagram.md` is
  refreshed only when the project has one (`cargo rullst generate:diagram`
  creates it), and `.llms.txt` and `.rullst/context-map.json` only when the
  project has them (`cargo rullst new` writes them). `make:worker`,
  `make:island` and the other scaffolds had written `diagram.md` to the
  project root.
- The second factor of `cargo rullst make:mfa` names its issuer `MFA_ISSUER`,
  else `APP_NAME`, read with `rullst::config::project_setting` (environment,
  then `.env`), else the `APPLICATION_NAME` constant (the package name). It
  read only the process environment and defaulted to "Rullst".
- `cargo rullst make:oauth` names what the project lacks (the `User` fields
  and methods, the public `auth_controller.rs` helpers or the `login_page`
  that `cargo rullst auth` generates) instead of always listing
  `session_epoch`, `current_session_epoch` and `find_by_email`, which a
  project could already have. `make:privacy` and `make:age-gate` name the
  authentication file that is missing or differs from the SaaS starter's.
- The `frontend_engine_badge` and `frontend_adapter_comment` helpers of the
  CLI's blueprints, which claimed a "Rullst HTMX + Tailwind SSR profile" and
  LiveView, Wasm Island, Pico.css and Tera profiles that no generator
  offers, are removed; they were never called.
- The generated starters' pages have a `<main>` landmark (Blank home, SaaS
  sign-in, registration and password pages, pricing and dashboard, whose top
  bar becomes a `<header>`), and the SaaS dashboard's card headings follow its
  `h1` as `h2` instead of `h3` (axe `landmark-one-main`, `region` and
  `heading-order`). `examples/lms`'s dashboard sign-out buttons use `#dc2626`
  (4.83:1) instead of white on `#ef4444` (3.76:1).
- `cargo rullst upgrade` stops before changing anything when the plan has
  must-change findings. It used to change the versions, run `cargo fix` (more
  than ten minutes on a cold cache) and fail on code the plan had already
  located, such as `#[derive(FromRow, Orm)]`, then restore the project and
  only then say to fix them first. The error now names each rule with its
  first locations and guidance, and the plan (`--dry-run` included) says that
  these findings stop the upgrade. `--keep-on-failure` still changes the
  versions and keeps the edited files for repair, as the alpha.3 to alpha.4
  checklist does for `FromRow`. Reported while upgrading an application.
- `cargo rullst upgrade` links the migration guide's checklist for the
  project's version at the end of the plan, in the Markdown report and in the
  JSON `migration_guide`: an alpha.3 (or later 13.0 prerelease) project gets
  "Upgrading an alpha.3 application to alpha.4" and an alpha.2 project the
  alpha.2 checklist, instead of the table of changes since 12.1.0, which
  findings still link for their rows.
- On Windows, `cargo rullst upgrade` (the plan, `report.md` and its messages)
  and `cargo rullst hook:install` print paths without the `\\?\` prefix that
  canonical Windows paths carry, which many programs refuse when the path is
  pasted.
- Upgrade rule `V13-CREDENTIAL-RATE-LIMIT` no longer reports password hashing
  that runs through the generated `run_password_work` helper or after a
  semaphore permit, or in migrations, seeds, `src/bin`, tests, benches,
  examples and test functions; only `credential_rate_limit` named in code
  counts, so a comment or a string no longer silences it. It also reports
  `hash_password_async`, which 12.x controllers called directly.
- Upgrade rule `V13-LMS-RECORD-PROGRESS` reports a `record_progress` function
  only when its first SQL write is not the `lesson_progress_events` insert
  that claims the idempotency key. It reported every mention of the name: an
  already fixed service, its controller and the route.
- Upgrade rule `V13-ORM-SKIP-MANAGED-COLUMNS` reports every `#[orm(skip)]`
  field that the model's `FromRow` reads, each at its own line, and says that
  the query builder rejects every `skip` field; it named only `is_admin` and
  `session_epoch` and marked one line per file.
- `cargo rullst generate:ai-context` accepts its outputs when Git for Windows
  checks them out with CRLF line endings (`core.autocrlf=true`): it refused
  `.llms.txt` as "a link, special file or unrecognized generated output", and
  `--check` called it stale. An output that differs only in line endings is
  current and is left as it is. A refusal now names the file and the reason,
  and when the command writes an output it appends `text eol=lf` entries for
  both outputs to `.gitattributes`, creating it if needed and keeping every
  existing line.
- `cargo rullst new` lists `.rullst_dev_key` in the generated `.gitignore` and
  `.dockerignore` (`dockerize` and `deploy` too), and `cargo rullst doctor`
  warns when that file exists and Git does not ignore it (✗ when tracked).
  `rullst::auth::get_app_key()` writes the development key there when no
  `APP_KEY` is set outside staging and production, so a plain `cargo test`
  left a secret that `git add .` picked up.
- `cargo rullst green` reports the figures that need no running app (binary
  size once built, image size, dependency count) when the release build
  fails, the app does not start or nothing answers on `--url`, with the
  failure in the report's new `failure` key (`null` otherwise); with `--json`
  standard output used to be empty. The fix is chosen from the app's own
  error (a database it cannot reach, `APP_KEY`, billing credentials) instead
  of always naming the SaaS starter's billing credentials, and a failed
  build shows at most 20 lines of its log, from the first error. The exit
  status is still 1.
- The README, the green guide and the CLI reference say that green measures
  idle memory and CPU time only on Linux (they read `/proc`), and how to pass
  `--path /` from Git Bash (`MSYS_NO_PATHCONV=1`).
- `rullst::htmx::render_page`, `render_page_with_lang` and
  `render_page_with_head` no longer break htmx's Back button. When its
  history cache misses, htmx 1.9.12 requests the page with both
  `HX-Request: true` and `HX-History-Restore-Request: true` and replaces the
  whole `<body>` with the answer; it received only the fragment, so the
  restored page lost its header, menu and footer. History restores and
  boosted requests (`HX-Boosted: true`) now receive the whole page, and other
  htmx requests still receive the fragment. HTML responses of the
  application's routes under `Server` carry `Vary: HX-Request`, so a cache
  that stores the page or the fragment of a URL does not serve one for the
  other. Reported while upgrading an application.
- `html!` escapes a `"` in a fixed attribute value: `content="{\"a\":1}"`
  was written as `content="{"a":1}"`, which the browser cut at the second
  quote (an `htmx-config` meta tag lost its JSON this way, without a compile
  error). It is now written `content="{&quot;a&quot;:1}"`; other characters,
  including references such as `&amp;`, are kept as written. Reported while
  upgrading an application.
- `html!` warns about an `Option` in `name={value}`: `None` writes `name=""`,
  which still turns a boolean attribute such as `disabled` or `selected` on,
  so a button stayed disabled and every `<option>` was selected. The output
  is unchanged, but the expansion now raises a `deprecated` warning at the
  value that points to `name?={value}`, which leaves the attribute out for
  `None` (or `value.unwrap_or_default()` to keep the empty value); a build
  with `-D warnings` fails until it is changed. `{option}` as text is not
  affected. Reported while upgrading an application.
- `rullst-orm`'s query-builder error for a skipped column names the option
  the field has. An `#[orm(skip)]` field is still read from the row, and the
  shared message for `#[orm(skip)]`/`#[sqlx(skip)]` said it was not a
  database column; the `#[orm(skip)]` error now says it is left out of
  generated writes and of the builder but not of reads, the `#[sqlx(skip)]`
  error says the model does not read it, and both point to
  `#[orm(db_default)]` for a column the table has and that must be
  filterable. Reported while upgrading an application.
- Nexus list tables wider than the screen scroll sideways: `.nexus-table-wrap`
  had `overflow: hidden`, so the last columns of a wide model were cut off
  with no scroll bar. It now has `overflow-x: auto` and keeps its rounded
  border. Reported while upgrading an application.
- Nexus shows a failed save above the record dialog. The form opens in a
  modal `<dialog>`, which the browser draws above the page, so "Save failed:
  …" appeared behind the blurred backdrop and could not be read. While a
  dialog is open the message container now moves into it and returns to the
  page when the dialog closes; the dialog is centred without a CSS
  transform, so the message keeps its place at the bottom right of the
  window. Reported while upgrading an application.
- The start-up line for a server listening on every interface behind a
  trusted proxy says that a container sharing the host network
  (`--network host`, Quadlet `Network=host`) with the proxy on the host still
  needs `HOST=127.0.0.1`. It suggested keeping `HOST=0.0.0.0` for any proxy
  reaching the application "through a container network", which in that
  setup left the port open without the proxy. Reported while upgrading an
  application.
- `rullst-ai`: `GeminiProvider` generates with `gemini-3.5-flash-lite`,
  Google's current Flash-Lite model, when the application does not call
  `with_model`. The previous default, `gemini-2.5-flash-lite`, is from the 2.5
  line, which a new Google AI Studio key could not use (requests failed with
  HTTP 404). The embedding default stays `gemini-embedding-001` (listed until
  May 14, 2028), because another embedding model would make stored vectors
  incomparable with new ones. Reported while upgrading an application.
- `rullst-ai`: when a provider answers with an HTTP error, `AiError::ApiError`
  now includes the provider's own error code and message after the status,
  for example `Gemini returned HTTP 429 Too Many Requests:
  RESOURCE_EXHAUSTED: You exceeded your current quota…`, instead of only the
  status, which did not say which quota ran out or that a model was gone. The
  `<Provider> returned HTTP <status>` prefix is unchanged, so matching on
  `HTTP 429` keeps working. The message comes only from a JSON body (at most
  16 KiB read), is one line of at most 300 characters, and has URL queries,
  URL credentials, `key=`/`token=` values and key-shaped tokens redacted.
  This applies to the OpenAI, Gemini, Anthropic, DeepSeek, Ollama and
  OpenAI-compatible transports, streaming included. Reported while upgrading
  an application.
- `rullst-core`: the `Locales::iter` documentation said "in catalog order";
  it now says the order is that of the tags given to `Locales::new` or, for a
  `catalog!`, the tags sorted in byte order (`en`, `es`, `pt-BR`), with the
  default locale not first, and shows how to start a language menu with it.
- `rullst-capital` documentation: the InfinitePay adapter's README, book and
  rustdoc entries now say plainly that it performs no real operation (real
  credentials make checkout and webhook handling return
  `UnsupportedOperation` before any request), that InfinitePay's public
  Checkout API sends an unsigned webhook confirmed with `payment_check`, and
  how to charge through InfinitePay with an application-owned
  `BillingProvider`. The new one-time Stripe checkout section says that the
  production CSRF baseline answers the webhook `POST` with 403 until its path
  is in `[security] csrf_signed_webhook_paths`, and that redirect URLs must be
  HTTPS even with a `mock_` key.
- The remote Studio install commands in the documentation add
  `--no-default-features`
  (`cargo install rullst-studio --version =… --no-default-features --features remote --locked`),
  which no longer builds the PostgreSQL and MySQL drivers and the SQLite queue
  that only Studio's local pages use. Reported while upgrading an
  application.

### Security

- `cargo rullst update project` again refuses project files that carry
  extended attributes. rustix 1.1.6 (a security release) stopped treating an
  empty buffer as a size query, so the check read every file as having no
  attributes; it now asks for the size with `flistxattr_query`, and
  cargo-rullst requires rustix 1.1.6.
- Two advisories published after 13.0.0-alpha.4 have time-bounded exceptions
  in `docs/src/security-advisory-exceptions.md` (until 2027-01-28), because no
  fixed dependency graph exists yet. `RUSTSEC-2026-0459` (bundled SQLite before
  3.54.0 can return stale memory when it opens a database with a crafted
  `-wal` file) affects every SQLite feature: `sqlx-sqlite` 0.9.0 does not
  accept the fixed `libsqlite3-sys` 0.39. Do not open SQLite files that a less
  trusted party can write until an `sqlx` release lifts the cap.
  `RUSTSEC-2026-0440` marks `astral-tokio-tar` unmaintained; it is reached only
  through the `testcontainers` dev-dependency of the integration tests.
- `rullst-security` and `rullst-nexus` require `ammonia` 4.2.5
  (`RUSTSEC-2026-0533`, published 2026-11-12: mutation XSS through embedded
  SVG/MathML when an allowlist permits raw-text tags such as `style`,
  `script` or `textarea`). Rullst's own allowlists (`HtmlSanitizer`, the
  Nexus chat) permit none of them; the floor keeps applications that build
  their own `ammonia` allowlist off the affected versions. The lockfiles take
  `quinn-udp` 0.5.16 (`RUSTSEC-2026-0538`), which `reqwest` locks only for its
  unstable HTTP/3 support; no Rullst build compiles it.

## [13.0.0-alpha.4] - 2026-10-31

Fourth v13 prerelease, for evaluation, and the 13.0 feature freeze:
13.0.0-rc.1 will carry only fixes and documentation. The main CLI is leaner:
`green` (formerly `footprint`) is an Experimental command of the main CLI that
reports only measured figures, and the terminal AI assistant
(`cargo rullst ai`) is removed. Use your own assistant with the project's
`AGENTS.md` and the published `llms.txt`; the development error page now gives
it a ready prompt. `cargo rullst deploy` has one path, a Dockerfile,
`compose.yaml` and `Caddyfile` for any Linux VM, and CI now builds and starts
them with Docker and with rootless Podman. `cargo rullst new` offers three
starters, Blank, API and SaaS; LMS, ERP, Portfolio and Blog are complete
applications in the repository's `examples/`, and `cargo rullst auth` now
works on a fresh starter. A documentation audit checked the guides, tutorials,
references, crate pages and README against the code. In the framework,
aws-lc-rs is the single rustls crypto provider for every TLS connection;
`#[derive(Orm)]` generates the model's `FromRow`, so no Rullst crate enables
SQLx's macros and a generated project's first build is shorter (Blank −15 %,
SaaS −10 % on the measuring machine, after a new development profile had
already shortened it by 15 to 19 %); and the Nexus AI assistant is the opt-in
`nexus-ai` feature. The 13.x public API is frozen: accidental internals are
hidden, a snapshot gate records each crate's documented API, and the
compatibility policy defines public dependencies and the 13.x support window.
CI has 34 workflows, with weekly Miri and Kani runs, a `full-matrix`
pull-request label, ZAP on the generated SaaS starter, a SemVer baseline for
13.x, release fuzz evidence derived from each fuzz package's build graph and a
job that runs the first-hour documentation as written. The release still has
twenty packages. Pin `=13.0.0-alpha.4`. Upgrade steps are in the
[v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha3-application-to-alpha4).

**Breaking:** remove `FromRow` from every model's derive list, because
`#[derive(Orm)]` now implements it (a model that keeps its own impl declares
`#[orm(custom_from_row)]`), and enable SQLx's `derive` or `macros` feature
yourself for `sqlx::query!` or SQLx derives on other types. Add `nexus-ai` to
keep the Nexus AI assistant (`/nexus/chat`). In the CLI, `cargo rullst ai` is
removed (it prints what replaces it and exits with status 1) and
`cargo rullst footprint` is now `cargo rullst green`; `foundry:init`,
`foundry:deploy`, `nixify`, `generate:buildah`, `make:grpc`, the Fly.io,
Render and Railway deploy targets and `update check`, `verify`, `stage` and
`install` are removed; `--blueprint lms|blog|portfolio|erp` fails with a
pointer to the example that replaces it; and `make:migration:auto` exits with
status 1 when it has no SQLite database to compare. The separate
`cargo-rullst-extras` package described while this release was prepared was
never published: `green` is part of `cargo-rullst`. Files the removed commands
generated stay yours. `cargo rullst upgrade` reports the models, manifests,
generated files and scripts it can locate; the checklist lists the rest.

### Known limitations

- The v12 line reached end of life on 16 October 2026; 12.3.0 is its last
  release. crates.io has yanked the `zip` releases that 12.x's Studio needs, so
  a new 12.x project no longer resolves its dependencies, and the documented
  v5 to 12.x upgrade path may not resolve either; use this release.
- Applications generated by earlier prereleases are not changed automatically.
  Follow the
  [alpha.3 to alpha.4 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha3-application-to-alpha4)
  (an alpha.2 application follows the
  [alpha.2 to alpha.3 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha2-application-to-alpha3)
  first). `cargo rullst upgrade` reports models that derive `FromRow`, Nexus
  without `nexus-ai`, the files of the removed generators and deploy targets
  (`Foundry.toml`, a `nixify` `flake.nix`, `build_buildah.sh`,
  `src/grpc/mod.rs`, `fly.toml`, `render.yaml`, `railway.json`) and scripts
  that run removed commands. It does not report a deployment `Dockerfile`
  without the new SQLite `DATABASE_URL`, a `Caddyfile` without the new health
  checks, or scripts that expect `make:migration:auto` or a removed
  `--blueprint` to succeed.
- Projects generated before alpha.4 keep SQLx's `tls-rustls` feature, so their
  database connections stay on ring while Rullst's other TLS connections use
  aws-lc-rs, until the feature is changed to `tls-rustls-aws-lc-rs`.
  `cargo rullst upgrade` reports `tls-rustls`, `tls-rustls-ring` and
  `tls-rustls-ring-webpki` (`V13-SQLX-TLS-RING`), but not
  `tls-rustls-ring-native-roots`, whose aws-lc-rs replacement trusts different
  roots.
- `cargo rullst auth` on a Blank or API starter adds a migration that extends
  the starter's `users` table. Tests run it on SQLite with existing rows; on PostgreSQL 15,
  MySQL 8.4 and MariaDB 11.4 CI now runs it against a server on a fresh Blank
  starter that holds two rows and checks with SQL the added columns with their
  types and defaults, the unique `users_email_unique` index, the placeholder
  emails, a sign-up over HTTP and `db:rollback`; the API starter, other server
  versions and a real deployment's data are not tested. Back up the database and try
  it on a copy first.
- `cargo rullst green` is Experimental. It measures idle memory and CPU time
  only on Linux (other systems report them as not measured) and an image size
  only through a local Docker or Podman socket. Its carbon figure is an SCI
  estimate from the `--cpu-watts` and `--grid-intensity` you give, not a
  measurement.
- `cargo rullst deploy`: CI builds the generated Dockerfile and starts the
  generated `compose.yaml` and `Caddyfile` for the Blank and SaaS starters with
  Docker and rootless Podman on a GitHub Ubuntu runner, checking HTTPS through
  Caddy with its local certificate authority, the container hardening,
  migrations and the SQLite volume across a restart; real domains, DNS and
  Let's Encrypt, provider accounts and firewalls, Arm images, reboots and
  PostgreSQL/MySQL deployments are not tested, and on Ubuntu 26.04
  `podman compose restart` can leave Caddy stopped (use `podman compose down`
  and `up -d`). The provider guides and the Advanced deployment page were
  written from the providers' and tools' documentation, not followed end to
  end on real accounts.
- A generated starter's first build took about 2 to 2.5 minutes on the
  measuring machine, most of it framework dependencies. The longest unit is
  the `aws-lc-sys` build script (about 52 s), which stays because aws-lc-rs is
  the TLS crypto provider; later builds reuse it, and the generated
  Dockerfile's dependency layer (the cargo-chef approach) caches it in images.
- Turso/libSQL support is deliberately bounded: it is a primary database only
  in the Blank and API starters, with its own client, and does not work with
  the SQLx `#[derive(Orm)]`, `Schema`, `artisan!`/`db:*`, `Server::with_db`,
  Nexus or Studio's database pages. Full ORM parity is not planned (it would
  duplicate every ORM feature on a second client; see the ROADMAP's decided
  non-goals).
- Native date/time `Schema` columns need a strict driver feature
  (`strict-postgres`, `strict-mysql`, `strict-sqlite`). On the SQLx `Any` pool
  `timestamps()` keeps `TEXT` columns.
- `save()` writes only the changed columns for models that declare a
  `RowSnapshot` field. Every SQLx model the CLI generates declares it; models
  written by hand or generated before 13.0.0-alpha.3 keep the full-row
  `save()` until the field is added, and Turso models do not track changes.
- Startup migrations stay opt-in (`RULLST_AUTO_MIGRATE=true`).
- i18n plural rules and formatting cover the documented locale list; other
  languages fall back to English data. Currencies other than BRL, USD, EUR,
  GBP and JPY are written with their ISO code. A new locale file needs the
  documented `build.rs` line.
- Multipart: the CSRF `_token` field must come before the file fields (or send
  the `X-CSRF-Token` header). Uploaded files are not scanned for malware,
  stripped of metadata or inspected by the WAF.
- `html!` text must still be a quoted string literal.
- Production monitor: the figures are per process and reset on restart; the
  starters do not enable it. Standalone Studio has no desktop notifications;
  traces and the security radar are not available remotely; proxy variables
  are ignored (use an SSH tunnel). Tokens are protected against a leaked
  configuration file, not against malware running as the developer.
- OAuth providers are tested against offline mocks only, not real Google,
  GitHub, Microsoft or Apple accounts. Microsoft sign-in needs the optional
  claims `email` and `xms_edov` to link or create accounts. `make:oauth` needs
  the user model of `cargo rullst auth`, the SaaS starter or the LMS example.
- PWA: the generated icons are placeholders. The Google Play (Bubblewrap) and
  Microsoft Store (PWABuilder) flows are documented, not validated with real
  store submissions; no App Store package is generated.
- Experimental packages keep their documented gaps: IoT is not validated on
  physical hardware; Privacy has no live age provider or verified guardianship;
  Media is validated only against offline mocks; Labs never executes learner
  code. `OtaManager`'s public fields `current_partition`, `status` and
  `firmware_version` become private, with getters of the same names, in a 13.x
  minor release: read them, do not assign them.
- CI runs the commands of the first-hour pages only (the README quickstart,
  getting started, tutorials 01, 02, 03, 05 and 11 and the REST API
  quickstart), without PostgreSQL or MySQL servers or external accounts.
  Other pages' commands are not run, and their Rust blocks marked
  `rust,ignore` are not compiled.
- cargo-semver-checks has no 13.x baseline until 13.0.0 is published; until
  then the public API listings in `.github/public-api/` are the only check of
  API changes between prereleases.
- Release fuzz evidence: a change to a book page that the facade's doctests
  include still reruns the facade's 12 fuzz targets, because the build-graph
  rule counts included files as inputs.
- Mutation testing: the first `cargo-rullst` campaign measured 83 files. 30
  mutants remain, all size or count bounds that only very large projects
  reach, in `generators/build/upgrade/backup.rs` and `upgrade/rules.rs` and in
  `update/project.rs`, `project/snapshot.rs`, `project/transaction.rs` and
  `project/verify.rs`; these six files are outside the pull-request mutation
  gate. The campaign's 7 other survivors were in the self-updater, removed in
  this release. `generators/deploy.rs`,
  `update/guided.rs` and the `green` files were measured for this release and
  are in the gate. 27
  timeouts in the upgrade token scanner and `audit_source.rs` are documented
  in `WORKFLOWS.md`. `rullst-orm` keeps one unresolved mutant (the MySQL
  `FOR UPDATE SKIP LOCKED` claim in `outbox.rs`) and 17 timeouts; one core
  mutant needs a PostgreSQL pool, and 29 `rullst-capital` mutants are
  reachable only through a live Stripe response.
- The Windows SQLite start-up retry is now exercised on hosted Windows
  runners: a test per store keeps the file under SQLite's exclusive lock while
  `open` connects and checks that the timed-out step is tried again and
  succeeds. The disk stall that first made `initialize` fail is not
  reproduced, and on Linux a lock held past the 5-second wait can end `open`
  with SQLite's busy result instead of a retry.
- That start-up retry covers the Labs, Media, Supervision and Privacy stores
  only. `rullst-messaging`'s encrypted SQLite stores, `WebhookOutbox::open`
  among them, have no such retry: on a hosted Windows runner a disk stall made
  `open` fail with `Timeout`. A retry is planned for 13.0.0-rc.1.
- docs.rs builds the facade without `nexus-ai`, so the facade's page documents
  a build without the Nexus AI assistant; `rullst-nexus`'s own page documents
  the assistant. 13.0.0-rc.1 adds the feature to the facade's docs.rs build.
- Rullst has a sole maintainer, with a successor arrangement in `GOVERNANCE.md`.

### Added

- CI builds and starts the generated deployment: the `vm-deployment` job of
  `ci.yml` (`.github/check-vm-deploy.py`) installs the CLI from the packaged
  archives and, for the Blank and SaaS starters, runs `new`, `deploy` and
  `deploy:doctor`, then `compose up -d --build` with Docker and with rootless
  Podman. It checks `/health` over HTTPS verified against Caddy's local
  certificate authority, the HTTP redirect, that only Caddy publishes ports,
  read-only root filesystems, dropped capabilities and `no-new-privileges`,
  `db:migrate`, a database-backed page (SaaS: registration and sign-in with a
  Secure cookie), the SQLite volume across a restart, the guide's backup
  command and that no container logged a panic. It runs on full manual runs,
  nightly, a `vm-deployment` diagnostic shard and ready pull requests that
  change the deploy generator; admission requires it through the full manual
  run. Writing it found the SQLite crash loop below and a draft Caddy health
  interval that answered 503 for up to 30 seconds after a start.
- CI follows the first-hour documentation as written: the
  `First-hour documentation` job of `ci.yml` (`.github/check-first-hour.py`)
  runs the shell blocks and applies the code blocks marked
  `<!-- first-hour: … -->` in the README quickstart, the getting-started page,
  tutorials 01, 02, 03, 05 and 11 (the last four in one `shop` project) and
  the REST API quickstart, in reading order, with the CLI installed from the
  packaged archives. It checks what each page says happens: files written,
  `/health`, the welcome page, the API starter's bearer-protected
  `POST /api/messages`, migrations, rollback and seeding, and sign-up and
  sign-in after `cargo rullst auth`. It runs on full manual runs, nightly, a
  `first-hour` diagnostic shard and ready pull requests that change a marked
  page, the CLI source or the check; it is not a required release job.
  `.github/test-first-hour.py` validates the markers offline in the
  Documentation workflow. Running it renamed the getting-started page's Turso
  API example to `edge_api` (the page created `edge_app` twice) and removed a
  duplicate import from tutorial 11's route snippet.
- OWASP ZAP (`dast-zap.yml`, blocking) also scans a freshly generated SaaS
  starter: its public pages (landing, pricing, sign-in, registration,
  password reset) and, with a disposable account's session, its signed-in
  pages. The POST-only sign-out and billing routes are outside the signed-in
  crawl so it cannot revoke its own session.
- A `full-matrix` label on a pull request to `main` runs the nightly
  Linux, macOS and Windows test matrix for that pull request (its labeling run
  and later pushes) instead of the Linux gate.
- `cargo rullst upgrade` rules `V13-ORM-FROM-ROW` and `V13-SQLX-MACROS`
  (must-change), `V13-NEXUS-AI-FEATURE` and `V13-SQLX-TLS-RING` (review); the
  catalog has 115 rules. `V13-SQLX-TLS-RING` reports an application `sqlx`
  dependency or `[features]` entry that enables `tls-rustls`,
  `tls-rustls-ring` or `tls-rustls-ring-webpki`.
- `docs/src/ai-evaluation.md`: a dated evaluation of 13.0.0-alpha.4 written by
  an AI assistant (Claude Opus 5.5) at the maintainer's request, linked from
  the README. It states that the same assistant wrote a large part of this
  release and that it is not an independent audit.
- `llms.txt` now lists the longest reference pages (the migration guide, threat
  models, roadmap, workflows and similar; not the spec or the CLI reference)
  under an `## Optional` section, as llmstxt.org recommends, and
  `.github/validate-site.py` generates `llms.txt` and `llms-full.txt` and fails
  when a `SUMMARY.md` page is missing from either or a size bound is exceeded.
  The README and the project-context guide link both files.
- `--json` follows one contract (CLI reference, "Machine-readable output"):
  standard output is exactly one JSON document with a top-level `schema` field
  (`rullst.<name>.v1`), no escape codes, human messages and failures on standard
  error, exit statuses unchanged. `info`, `doctor`, `audit`, `inspect routes`,
  `deploy:doctor`, `academy:doctor`, `upgrade --dry-run`, `update project
  prepare|verify|review|apply|recover` and `green` now also carry `schema`; the
  `schema_version` field they already had stays with the same value. The
  `update project review` document gains a top-level `rullst.project-review-report.v1`
  `schema` (its nested review keeps `rullst.project-review.v1`).
- New `--json` output: `cargo rullst inspect models --json`
  (`rullst.cli-models.v1`), `inspect schema --json` (`rullst.cli-schema.v1`) and
  `pkg list --json` (`rullst.cli-pkg.v1`). `inspect --json` for any other target
  and `pkg add --json` are refused on standard error.

### Changed

- **Breaking:** `#[derive(Orm)]` implements SQLx's `FromRow` for the model
  (generic over the row type; `#[sqlx(skip)]`, `default`, `json`,
  `json(nullable)` and struct-level `default` keep SQLx's meaning; relation
  fields are never read), and `rullst-orm` and `rullst-core` no longer enable
  SQLx's `macros` feature; Rullst's own SQLx derives became hand-written
  impls. Generated applications therefore no longer compile `sqlx-macros` or a
  build-host copy of SQLx and SQLite: 62 fewer compiled units, and cold builds
  on the measuring machine 15 % shorter for the Blank starter and 10 % for
  SaaS ([Build times](docs/src/build-times.md)). Remove `FromRow` from model
  derive lists and their imports, because deriving it beside `Orm` no longer
  compiles; the new `#[orm(custom_from_row)]` keeps a hand-written or
  SQLx-derived impl. Plain structs, `sqlx::Type`/`Encode`/`Decode` derives and
  `sqlx::query!` need SQLx's `derive` or `macros` feature in the application's
  own manifest. `cargo rullst upgrade` reports both (`V13-ORM-FROM-ROW`,
  `V13-SQLX-MACROS`).
- **Breaking:** the Nexus AI assistant (`/nexus/chat`, `/nexus/chat/query`) is
  the `ai` feature of `rullst-nexus` (on by default for that crate) and the new
  `nexus-ai` feature of the `rullst` facade, whose `nexus` feature no longer
  enables it, so Nexus builds without `rullst-ai`. Without it both routes
  answer `404 Not Found` with a notice naming the feature, behind the same
  access policy, and the panel shows no assistant link. An application that
  uses the assistant adds `nexus-ai` (`V13-NEXUS-AI-FEATURE`).
  `cargo rullst new` enables `nexus-ai` only when the SaaS starter is created
  with AI, and generated manifests no longer list the unused
  `tracing-subscriber`.
- **Public API freeze.** From 13.0.0 every documented public item is a SemVer
  promise until 14.0. Internals that were documented by accident are now
  `#[doc(hidden)]`; they still compile but are outside the 13.x promise. These
  are helpers called by `html!` and `#[server_function]`, the hot-reload
  loader, ORM task-local and global query state, the passkey CBOR parser,
  internal Connect macros and client, and a few Security and Nexus helpers;
  the migration guide's "Internals hidden from the API documentation" row
  names their documented replacements. Each library crate's documented API,
  rendered with its docs.rs features, is recorded in `.github/public-api/`,
  and a `Public API snapshot` job of the SemVer workflow fails when it changes
  without an updated listing. The compatibility policy now defines public
  dependencies (the 33 third-party crates the API exposes, such as axum 0.8,
  sqlx 0.9, tokio 1, serde 1 and reqwest 0.13, held to one version line for
  13.x, with a documented security exception; CI enforces this through
  `.github/public-dependencies.json` in the "Check Dependencies (Licenses,
  Vulnerabilities)" job) and the 13.x support window (13.x stays the active
  line for at least 12 months after 13.0.0 and receives security fixes for 12
  more months after 14.0.0). The `cargo-rullst` library is not public API; the
  CLI's commands, flags, exit codes and `--json` schemas are.
- **Breaking (scripts):** `cargo rullst make:migration:auto` exits with
  status 1 and a "No migration generated" report when there is no SQLite
  database to compare (no `.env`, no `DATABASE_URL`, a non-SQLite URL or a
  Turso primary), instead of exiting 0 with a hint to apply migrations it never
  wrote. It suggests `db:migrate` only after writing a migration; a database
  already in sync still exits 0.
- The `cargo rullst` opening animates on every run (any key skips it).
  `RULLST_OPENING=daily` restores the once-a-day animation and
  `RULLST_OPENING=static` turns it off; `RULLST_REDUCED_MOTION` still applies.
- The development error page's "Fix with cargo rullst ai" panel is now "Ask
  your AI assistant": a read-only prompt to copy into your own assistant, with
  the error message, its location, the first project stack frames and the
  request method and path, and, when the server records the error, the path of
  its JSON context (`/_rullst/errors/{id}`, loopback only). The retired
  `POST /_rullst/autofix` still answers `410 Gone` and never edits files; it
  now points to that panel, and its `command` field is replaced by
  `context_url`. Only `Server`'s development stack, which serves that context,
  records panics; the hot-reload server no longer shows ids it cannot serve.
- **Breaking:** `cargo rullst deploy` has one path: for any Linux VM with
  Docker or Podman it writes, when absent, the Dockerfile (keeping its
  dependency-cache stage), a new `compose.yaml` (the app and Caddy with
  automatic HTTPS, read-only root filesystems, every capability dropped except
  Caddy's `NET_BIND_SERVICE`, no new privileges and a `/health` check) and the
  `Caddyfile` (it checks the app's `/health` every 5 seconds and holds
  requests for up to 15 seconds while the app restarts), and trusts Caddy in
  `Rullst.toml`. The Fly.io, Railway and Render targets were removed
  (`--platform vps` is still accepted), and `deploy` now refuses a package
  name that is not a valid Cargo name. `cargo rullst upgrade` flags existing
  provider files and scripts (`V13-DEPLOY-TARGETS-REMOVED`).
- **Breaking:** `footprint` is now `green`, an Experimental command of the
  same CLI (the home screen offers it as Green Report), and reports only
  measured figures:
  release binary size, a local container image's size (`--image`, through
  Docker or Podman), idle memory, the `Cargo.lock` dependency count and, with
  the new `--bench`, CPU time per request. It no longer reports requests per
  second, latency or peak memory, no longer reads RAPL energy counters and no
  longer guesses an image name. A carbon figure appears only as an SCI
  estimate labelled `estimate`, from your `--cpu-watts` and `--grid-intensity`;
  the JSON schema is `rullst.green.v1`.
- **Breaking:** `cargo rullst new` offers three starters: Blank, API and SaaS.
  The wizard asks for one of the three (API is the Blank starter as a JSON
  API) instead of a blueprint followed by a web/API question, and
  `--blueprint api` joins `blank` and `saas` (`--api` keeps working). The LMS,
  Blog, Portfolio and ERP blueprints were removed: `--blueprint lms`, `blog`,
  `portfolio` or `erp` fails before writing anything with a report that names
  the example replacing it and its GitHub URL. LMS, ERP and Portfolio are now
  complete applications in the repository's `examples/lms`, `examples/erp`
  and `examples/portfolio`, tested in its workspace (the blog showcase is
  `examples/blog`); copy one to start from it. Applications generated earlier
  from these blueprints keep working.
- `cargo rullst new` writes a `[profile.dev]` into the generated `Cargo.toml`:
  `debug = "line-tables-only"` for the application, so panics and backtraces
  of your code still show file and line, and `debug = false` for every
  dependency. On the measuring machine the first `cargo build` of the
  starters took 15 to 19 % less time, a rebuild after editing a handler about
  half as long (for example 2.32 s to 1.34 s on the API starter) and `target/`
  about 41 % less disk. Release builds and `cargo check` behave as before.
  Existing applications can copy the two sections; the new
  [Build times](docs/src/build-times.md) page has the measurements and tips.
- The SaaS starter no longer declares `rullst-connect`, which its code does
  not use (`cargo rullst make:oauth` enables the facade's `oauth-*` feature);
  its first build compiles 12 fewer packages. Code that imports
  `rullst_connect` directly adds the dependency, as the OAuth tutorials show.
- docs.rs builds every published crate on one Linux target with the feature
  set it documents (`[package.metadata.docs.rs]`): all features for the
  service and domain crates and IoT; `drivers-all` and the other features
  except DuckDB's bundled build and the mutually exclusive `strict-*`
  profiles for the ORM, Core and the facade (whose list does not yet include
  `nexus-ai`); `tz` for Nexus and `remote` for Studio. docs.rs labels each
  item with the Cargo features it needs. Every crate's docs.rs landing page
  states what it provides, its tier and its features, and the crate READMEs
  on crates.io were corrected (exact pins, feature tables, and examples in
  `rullst-capital`, `rullst-mail`, `rullst-orm` and `rullst-connect` that did
  not compile or failed as written).
- Documentation audit: the guides, tutorials, CLI reference, specification,
  compatibility policy, migration guide, security pages, plans, README and
  the site's landing page were checked against the code and the alpha.4 CLI.
  Tutorials 01–20 now run in order on one Blank project; examples that failed
  as written were fixed (tutorials 21, 23, 24 and 43 among them); `make:auth`
  is `cargo rullst auth` everywhere; remote Studio installs name
  `=13.0.0-alpha.4`, because a plain `cargo install` selects 12.3.0, which has
  no `remote` feature; the landing page presents the v13 prerelease, the three
  starters and the examples; and v12-only pages carry a "Historical (v12)"
  note.
- CI workflows: `audit.yml`, `cargo-deny.yml` and `security-audit.yml` are
  merged into `supply-chain.yml` (same required "Check Dependencies
  (Licenses, Vulnerabilities)" check; all its jobs now also run daily).
  `pqc-compliance.yml` is now `crypto-containment.yml` and
  `ai-sentinel-pr.yml` is now `pr-security-evidence.yml`; the ineffective
  `corpus-sync.yml` is removed. There are 34 workflows, and
  `validate-site.py` checks the workflow inventory and badges. Scheduled
  CodeQL, coverage, docs and TruffleHog runs no longer share the push
  concurrency group that admission needs.
- CI: Miri runs every Wednesday and Kani every Thursday on `main`, in
  addition to their release-admission dispatch. Their scheduled runs, and
  those of the sanitizer and property-test workflows, use their own
  concurrency group, so they never cancel the dispatched admission run, which
  is still the only run admission accepts.
- CI: the SemVer workflow compares each library with the latest stable,
  non-yanked release of its own major. Before, it compared with the newest
  version, 13.0.0-alpha.3, and cargo-semver-checks ran no checks; until
  13.0.0 is published it reports that 13.x has no baseline.
- Release fuzz evidence: each fuzz package's inputs are now its build graph
  (its own files, every workspace package it reaches through Cargo
  dependencies, the files those packages include and a few global files)
  instead of the whole repository minus a reviewed list. A change to
  documentation, the changelog, READMEs, the CLI or the examples no longer
  reruns the 17-hour release campaign, and a change to a shared crate reruns
  only the fuzz packages that reach it; a pattern the rule does not model
  makes that package fall back to the whole repository.
  `.github/check-fuzz-build-graph.py` cross-checks the reached sets against
  `cargo metadata` ([fuzz evidence](docs/src/fuzz-evidence.md)).
- The CLI had its first targeted mutation campaign: hosted runs measured 83
  `cargo-rullst` files and 3,189 mutants, new tests killed 1,041 of the 1,129
  first-run survivors and 51 are documented equivalents. The files left
  without a survivor are listed in `.github/mutants-pr-cli.txt`, so the
  pull-request mutation gate (`mutants-pr.yml`) mutates their changed lines.

### Removed

- **Breaking:** the terminal AI assistant of the earlier 13.0 prereleases,
  `cargo rullst ai` (with `connect`, `status`, `disconnect`, `upgrade`, `fix`
  and `review`), was removed; its code stays in git history. `cargo rullst ai …`
  now prints that it was removed and what to use instead (your editor's or
  terminal's assistant with the project's `AGENTS.md`, which
  `cargo rullst generate:ai-context` writes, and the published `llms.txt`) and
  exits with status 1. It is hidden from help, completions, the command
  palette and the home screen, and the tour's AI step shows
  `generate:ai-context`. The main CLI no longer depends on `rullst-ai`; the
  `rullst-ai` crate is unchanged. The `upgrade` plan and failure hints no
  longer point at `ai upgrade`, and `add ai` suggests `generate:ai-context`.
  `cargo rullst upgrade` flags scripts and workflows that run `rullst ai` or
  `rullst footprint` (`V13-CLI-AI-REMOVED`).
- **Breaking:** `cargo-rullst-extras`, the separate package for `green` and
  the assistant described while this release was prepared, was never
  published. The release has twenty packages, and `green` is a command of
  `cargo-rullst`.
- **Breaking:** removed `cargo rullst foundry:init`, `foundry:deploy`,
  `nixify`, `generate:buildah`, `make:grpc` and the `new --nix` and
  `new --buildah` flags. Files they generated stay yours; the new Advanced
  deployment guide covers Nix, Buildah, Podman Quadlet and Kubernetes.
  `cargo rullst upgrade` flags `Foundry.toml`, a `nixify` `flake.nix`,
  `build_buildah.sh`, `src/grpc/mod.rs` and scripts that run these commands
  (`V13-DEPLOY-GENERATORS-REMOVED`).
- **Breaking:** the CLI no longer installs or replaces itself. `cargo rullst
  update check`, `update verify`, `update stage` and `update install` were
  removed, and `update guided` now runs only the project flow (its `--scope`,
  `--root`, `--allow-major` and `--prerelease` flags were removed). Install a
  newer CLI with `cargo install cargo-rullst --version =<version> --locked`.
  At most once a day, in an interactive terminal, the CLI prints that command
  when crates.io has a newer release of its major, now including newer
  prereleases for a prerelease CLI; `RULLST_DISABLE_UPDATE_CHECK`,
  `CARGO_NET_OFFLINE`, `CI` and non-terminal streams silence it. The project
  update commands (`update project …`) are unchanged, and `cargo rullst
  upgrade` flags scripts that run the removed commands
  (`V13-CLI-SELF-UPDATE-REMOVED`).
- The blog example no longer ships a `Foundry.toml`.

### Fixed

- `cargo rullst auth` now works in fresh Blank and API database starters
  (alpha.3 refused with "refusing to add a second users table migration"): it
  keeps the starter's users migration and adds
  `m<ts>_add_account_columns_to_users_table`, which adds the account columns
  and unique email index and gives existing rows a
  `user-<id>@no-email.invalid` placeholder. It also replaces the starter's
  unchanged `User` with a re-export of the account model. In the SaaS
  starter, or on a second run, it reports that authentication is already
  scaffolded and exits 0. Tutorial 11 no longer asks you to delete the
  starter's migration and database.
- `cargo rullst new --no-database` no longer writes an empty `rullst.db` or,
  with `--docker`, a SQLite `DATABASE_URL` in the Dockerfile.
- `#[derive(Orm)]` no longer requires the application to depend on `tracing`
  or `tokio`: generated query spans and timeouts go through `rullst_orm`'s
  hidden re-exports, so a crate deriving a model needs only `rullst-orm` and
  the `sqlx` that `FromRow` names (before, it failed with E0433 "cannot find
  `tracing`"). The `rullst.orm.query` spans keep their name, target, level and
  fields. The ERP, LMS and Portfolio examples dropped their derive-only
  `tracing` dependency.
- SQLite applications crash-looped under the generated deployment: `deploy`
  and `dockerize` wrote no `DATABASE_URL`, so the starters'
  `sqlite://db.sqlite` pointed into the image's read-only `/app`. For SQLite
  projects both now set `ENV DATABASE_URL=sqlite:///app/data/rullst.db?mode=rwc`,
  which keeps the database in the data volume, and `deploy` warns when it
  keeps an existing Dockerfile without it.
- When a trusted proxy is configured and the server binds every interface,
  the startup line now also covers a proxy that reaches the application over a
  container network, as in the generated `compose.yaml`: keep
  `HOST=0.0.0.0` and publish only the proxy's ports. Before, it suggested only
  `HOST=127.0.0.1`, which breaks that deployment.
- `cargo rullst studio --remote` and its help named
  `cargo install rullst-studio --features remote --locked`, which selects
  12.3.0 (no `remote` feature) during the prerelease; they now name the CLI's
  own version. `make:oauth` help no longer names a `make:auth` command,
  `make:scalar` says to mount `docs_controller::router()` (and warns when
  `src/main.rs` lacks `mod controllers;`) instead of "then open /docs", and a
  later `make:pwa` run reports the layouts that already link the manifest
  instead of "0 page layout(s)".
- Generator output and generated code comments are in English: `make:migration`,
  `make:jwt`, `make:middleware` and `build:client` printed Portuguese
  messages, and generated controllers had Portuguese doc comments and
  rendered "Detalhes do recurso {id}". `rullst-auth`'s `hash_password`
  documentation says its limit is 72 bytes, as it checks, not 72 characters.

### Security

- TLS now uses one crypto provider: aws-lc-rs is the rustls provider for every
  TLS connection Rullst makes (reqwest HTTPS, SQLx, Redis, SMTP, MongoDB and
  OTLP), and ring remains only a primitives library (HMAC, digests,
  randomness, signatures) in the crates that use it directly. Before, both
  providers were compiled into rustls and the process default depended on
  initialisation order. The SQLx dependencies of the framework crates, the
  examples and newly generated projects use `tls-rustls-aws-lc-rs` instead of
  `tls-rustls`/`tls-rustls-ring`. `orm-mongodb` uses MongoDB's
  `rustls-tls-aws-lc`, `mail-smtp` uses lettre's `aws-lc-rs`, and the
  testcontainers dev-dependencies use `aws-lc-rs`. The Redis Streams adapter
  now installs aws-lc-rs instead of ring when no rustls process default
  exists, and ORM Redis TLS connections do the same instead of risking a
  provider-selection panic. `Server` start-up (with Core's `orm`, `storage-s3`
  or `telemetry` feature), the OTLP exporter and the `rullst-studio` binary
  install aws-lc-rs as the rustls process default when none is installed; a
  provider the application installs first is kept. Applications whose own
  `sqlx` dependency lists `tls-rustls` should switch to
  `tls-rustls-aws-lc-rs`, or SQLx keeps using ring; `cargo rullst upgrade`
  reports it (`V13-SQLX-TLS-RING`). See "Cryptography providers" in the
  security architecture guide.

### Dependencies

- TLS features: SQLx `tls-rustls-aws-lc-rs`, MongoDB `rustls-tls-aws-lc`,
  lettre `aws-lc-rs` and testcontainers `aws-lc-rs` (see Security).
- `rullst-orm` and `rullst-core` no longer enable SQLx's `macros` feature, and
  `rullst-nexus` depends on `rullst-ai` only with its `ai` feature (see
  Changed).
- Removed the unused dev-dependencies `insta` (`cargo-rullst`), `proptest`
  (`rullst`) and `loom` (`rullst-connect`); `Cargo.lock` no longer contains
  `loom`, `generator` and `scoped-tls`.
- `crypto-bigint` 0.7.6 → 0.7.10 (with `ctutils` 0.4.7) in the workspace and
  the `rullst` and `rullst-nexus` fuzz lockfiles: crates.io yanked 0.7.6
  through 0.7.8.
- `jsonschema` `=0.58.6` → `=0.60.1` (`rullst-security`), with no source
  change.
- Lockfile updates (workspace and fuzz lockfiles): `tokio` 1.54.1, `uuid`
  1.29.0, `redis` 1.8.0, `duckdb` 1.20000.0, `zstd` 0.14.3, `libc` 0.2.191 and
  the AWS SigV4 and Smithy crates; CI action pins updated (CodeQL 4.39.1,
  `setup-python` 7.1.0, `install-action` 2.87.31, `crates-io-auth-action`
  1.0.6).

## [13.0.0-alpha.3] - 2026-10-23

Third v13 prerelease, for evaluation. It fixes the problems found while
running platforms on 13.0.0-alpha.2, makes the PWA the supported way to ship
an installable app (`make:pwa`, Google Play through a Trusted Web Activity, a
Microsoft Store guide) and retires Omni, adds production monitoring (a
read-only endpoint, a standalone Studio for remote projects with history and
alerts), and replaces the tower-sessions OAuth flow with a login challenge
store and `make:oauth` for Google, GitHub, Microsoft and Apple. It also adds
CLDR plural rules and number, currency and date formatting to `rullst::i18n`,
`@match` to `html!`, and moves to Rust 1.99.1 with a security-support policy
for prereleases. Stable applications should stay on 12.x. Pin
`=13.0.0-alpha.3`. Upgrade steps are in the
[v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha2-application-to-alpha3).

**Breaking:** `rullst` and `rullst-orm` have no default features, so name the
database profile and `queue-sqlite` you use; `Orm::transaction` returns the
typed error of its closure instead of text; Omni (`make:omni`,
`omni android`) and `offline-sync` are removed in favour of the PWA; and
`rullst-connect` providers built with empty or `mock_*` credentials are
rejected without the `mock` feature (use `oauth-mock` for development).
`cargo rullst upgrade` reports these and applies only the rules introduced
after your version.

### Known limitations

- The v12 line reached end of life on 16 October 2026; 12.3.0 is its last
  release. crates.io has yanked the `zip` releases that 12.x's Studio needs, so
  a new 12.x project no longer resolves its dependencies, and the documented
  v5 to 12.x upgrade path may not resolve either; use this release.
- Applications generated by earlier prereleases are not changed automatically.
  Follow the
  [alpha.2 to alpha.3 checklist](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md#upgrading-an-alpha2-application-to-alpha3)
  and run `cargo rullst upgrade`.
- Turso/libSQL is a primary database only in the Blank starters and does not
  work with the SQLx `#[derive(Orm)]`, `Schema`, `artisan!`/`db:*`,
  `Server::with_db`, Nexus or Studio's database pages.
- Native date/time `Schema` columns need a strict driver feature
  (`strict-postgres`, `strict-mysql`, `strict-sqlite`). On the SQLx `Any` pool
  `timestamps()` keeps `TEXT` columns.
- `save()` writes only the changed columns for models that declare a
  `RowSnapshot` field. Every SQLx model the CLI generates now declares it;
  models written by hand or generated before 13.0.0-alpha.3 keep the full-row
  `save()` until the field is added, and Turso models do not track changes.
- Startup migrations stay opt-in (`RULLST_AUTO_MIGRATE=true`).
- i18n plural rules and formatting cover the documented locale list; other
  languages fall back to English data. Currencies other than BRL, USD, EUR,
  GBP and JPY are written with their ISO code. A new locale file needs the
  documented `build.rs` line.
- Multipart: the CSRF `_token` field must come before the file fields (or send
  the `X-CSRF-Token` header). Uploaded files are not scanned for malware,
  stripped of metadata or inspected by the WAF.
- `html!` text must still be a quoted string literal.
- Production monitor: the figures are per process and reset on restart; the
  starters do not enable it. Standalone Studio has no desktop notifications;
  traces and the security radar are not available remotely; proxy variables
  are ignored (use an SSH tunnel). Tokens are protected against a leaked
  configuration file, not against malware running as the developer.
- OAuth providers are tested against offline mocks only, not real Google,
  GitHub, Microsoft or Apple accounts. Microsoft sign-in needs the optional
  claims `email` and `xms_edov` to link or create accounts. `make:oauth` needs
  the user model of `make:auth`, SaaS or LMS.
- PWA: the generated icons are placeholders. The Google Play (Bubblewrap) and
  Microsoft Store (PWABuilder) flows are documented, not validated with real
  store submissions; no App Store package is generated.
- Generated password-reset links last 10 minutes to 24 hours (default 30). In
  a debug build in development without `MAIL_DRIVER`, the link is printed to
  the terminal instead of being sent.
- Experimental packages keep their documented gaps: IoT is not validated on
  physical hardware; Privacy has no live age provider or verified guardianship;
  Media is validated only against offline mocks; Labs never executes learner
  code.
- Mutation testing: `cargo-rullst` is not measured yet. A targeted campaign
  was stopped before completion and is not part of this release. `rullst-orm`
  keeps one unresolved mutant (the MySQL `FOR UPDATE SKIP LOCKED` claim in
  `outbox.rs`, which cannot be told apart under MySQL's default isolation) and
  17 timeouts; one core mutant needs a PostgreSQL pool, and 29
  `rullst-capital` mutants are reachable only through a live Stripe response.
- The Windows SQLite start-up retry is covered by unit tests; the hosted
  validation run did not trigger it.
- Rullst has a sole maintainer, with a successor arrangement in `GOVERNANCE.md`.

### Rust 1.99.1 toolchain

- The repository toolchain and the stable-pinned workflows move from Rust
  1.99.0 to 1.99.1 (an x86_64 miscompilation of FFI `bool` return values, a
  missing `wcslen` symbol on UEFI and embedded targets, and the macOS `rust-lld`
  rpath). Projects generated by `cargo rullst new` build their Docker image from
  `rust:1.99.1-slim-bookworm`. The Rust 1.96 MSRV is unchanged.

### Dependency security

- `crypto-bigint` 0.7.6 (RUSTSEC-2026-0387: timing variability in
  operations intended to be constant-time), through `elliptic-curve`/`p256`.
  Applications should run `cargo update -p crypto-bigint`. The `rullst` and
  `rullst-orm` fuzz workspaces use `tokio` 1.54.1 (RUSTSEC-2026-0386).
- `ctutils` 0.4.5 (RUSTSEC-2026-0385: non-constant-time mask generation and
  `u128` comparisons in 0.4.2), pulled in through `digest`. Applications
  should run `cargo update -p ctutils`.
- `ammonia` is required at 4.2.4 or later (RUSTSEC-2026-0373: the CSS `url()`
  function was matched case-sensitively in sanitized HTML). 13.0.0-alpha.2
  applications already accept 4.2.4 and should run `cargo update -p ammonia`.
- The lockfiles move `rustls-webpki` to 0.103.16 (RUSTSEC-2026-0382:
  certificate verification could accept distrusted intermediates) and
  `webpki-roots`/`webpki-root-certs` to 1.0.10 (RUSTSEC-2026-0381, -0383:
  distrusted emSign intermediates in the bundled roots). Applications should
  run `cargo update -p rustls-webpki -p webpki-roots -p webpki-root-certs`.
- The optional DuckDB adapter requires `duckdb` 1.10506.1, which builds with
  `zip` 9: a new project can enable `orm-duckdb` again, and the time-bounded
  exception for the `zip` 6 advisories (RUSTSEC-2026-0367 to -0369) is removed.

### Fixes from alpha.2 dogfooding

- Security support for prereleases: until 13.0.0, the latest published
  prerelease is supported. Critical and High vulnerabilities are fixed in an
  out-of-cycle prerelease and announced in a GitHub security advisory; earlier
  prereleases are not patched (`SECURITY.md`).
- New `cargo rullst make:pwa` makes an application from an HTML starter an
  installable Progressive Web App: a web app manifest, placeholder icons
  (192, 512, maskable 512, apple-touch), `/sw.js` and an `/offline` page
  served by a generated `src/pwa.rs`, and a registration script with a
  "new version" reload prompt. It wires the routes next to the health probes
  and adds the manifest, `theme-color`, apple-touch icon and script tags to
  every recognized page layout. The service worker works under the default
  nonce Content-Security-Policy, never stores a non-GET request or a response
  marked `no-store` or `private` (so authenticated pages stay off the device),
  and names its cache after the package version. Running the command again
  changes nothing; an edited generated file stops it before any write. The
  JSON API starter is refused. See the new PWA guide (tutorial 43).
- New `rullst::htmx::render_page_with_head` (also `rullst::render_page_with_head`):
  `render_page_with_lang` with extra markup at the end of the page's `<head>`.
- `cargo rullst make:pwa --android --host <host> --package-id <id>` prepares
  the Google Play package of the PWA as a Trusted Web Activity: it writes a
  Bubblewrap `android/twa-manifest.json` from the web manifest values (with
  notifications off and a signing-key placeholder) and `PWA-ANDROID.md` with
  the build, Play App Signing and verification steps. It can follow a plain
  `make:pwa` run.
- New `rullst::pwa::AssetLinks` serves `/.well-known/assetlinks.json` for one
  or more Android apps, validating package names and SHA-256 certificate
  fingerprints (32 colon-separated hex bytes) with the typed
  `AssetLinksError`. `AssetLinks::from_project` reads
  `RULLST_ANDROID_ASSET_LINKS` from the environment or `.env`, else
  `[[android.asset_links]]` in `Rullst.toml`; the router generated by
  `make:pwa` mounts it.
- The PWA guide (tutorial 43) also covers the Microsoft Store, where
  PWABuilder packages the same site as MSIX for a Partner Center
  reservation, and iPhone/iPad, where users add the PWA to the home screen
  from Safari; there is no App Store package.
- **Breaking:** Omni is removed. `cargo rullst make:omni`, `cargo rullst omni`
  (including `omni android --release`) and their Tauri templates are gone,
  with the `cargo-rullst` library's `Commands::MakeOmni`, `Commands::Omni`
  and `OmniPlatformChoice`; the shells exposed no native API, so an installed
  PWA (`make:pwa`) gives the same result. The `offline-sync` feature of
  `rullst` and `rullst-core` and the `rullst::offline_sync` module are removed
  too; Cargo refuses a manifest that still enables the feature. An existing
  `omni-app/` keeps building with its own Tauri toolchain but receives no
  further fixes. `cargo rullst upgrade` reports an Omni shell or a script
  that runs the removed commands (`V13-OMNI-REMOVED`) and a manifest that
  enables `offline-sync` (`V13-OFFLINE-SYNC-REMOVED`); the migration guide
  has the replacement steps.
- The three Omni release workflows (`omni-android.yml`, `omni-desktop.yml`,
  `omni-ios.yml`) and the `/omni` page of the blog example are removed;
  release admission no longer requires the workflows.
- ORM dirty tracking: a model with one `#[sqlx(skip)]` field of type
  `rullst_orm::RowSnapshot` makes `save()` write only the columns whose value
  changed since the record was loaded or last saved, so two requests that edit
  different fields of the same row both persist (alpha.2 wrote the whole row
  and the last writer won). The `UPDATE` returns the stored row, which
  refreshes the columns it did not write; an unchanged record writes nothing;
  unchanged `#[orm(encrypted)]` and `SecretString` fields are not encrypted
  again, and JSON columns compare their canonical document. New
  `is_dirty()`, `dirty_columns()` and `mark_all_dirty()` (the full-row write).
  Behaviour changes for models that add the field, including their
  `update_partial()`; models without it keep the full-row `save()`.
  `cargo rullst make:model` adds the field to new models.
- ORM: a column that the database manages, such as `users.is_admin` and
  `users.session_epoch`, is declared `#[orm(db_default)]`, which the query
  builder can filter, order, group and select while ORM writes never touch it.
  New SaaS, LMS and `cargo rullst auth` `User` models now use it instead of
  `#[orm(skip)]`, so `User::query().where_eq("is_admin", true)` works (alpha.2
  failed at run time) and query-cache hits keep the stored values.
  `#[orm(skip)]` still means "not a database column for the ORM"; its builder
  error now says so and names `#[orm(db_default)]`. `cargo rullst upgrade`
  reports alpha.2 models (`V13-ORM-SKIP-MANAGED-COLUMNS`).
- **Breaking:** `rullst` and `rullst-orm` have no default features. `rullst`
  enabled `orm`, `drivers-all` and `queue-sqlite`, and `rullst-orm` enabled
  `drivers-all`, so `cargo add rullst` compiled the SQLite, PostgreSQL and
  MySQL drivers (about 8 minutes on a first build). Applications that relied
  on those defaults list what they use, such as
  `features = ["strict-sqlite", "queue-sqlite"]` or `drivers-all`; projects
  generated by `cargo rullst new` already do. On a build without the driver
  for its URL, `Orm::init` now fails with a `Validation` error that names the
  feature to enable instead of SQLx's `no driver found for URL scheme`.
  `cargo rullst upgrade` reports manifests that rely on the defaults
  (`V13-RULLST-DEFAULT-FEATURES`, `V13-ORM-DEFAULT-FEATURES`).
- The `rullst` facade feature `oauth` now also enables `rullst-connect/rullst`
  (its Axum integration), so `rullst::connect::extractors::AuthCallback` works
  as an Axum handler argument without a direct `rullst-connect` dependency.
- **Behaviour change:** `rullst-connect` providers built with empty or `mock_*`
  credentials in a build without the `mock` feature are now rejected when they
  are built: `try_new`, `Connect::driver` and `OidcProvider::discover` return
  `ConnectError::InvalidConfiguration` for the field `credentials`, naming the
  feature, and the deprecated `new` constructors return a disabled provider.
  Before, the provider was built and only the code exchange at the callback
  failed with `ConnectError::Offline`.
- New `rullst` facade feature `oauth-mock` (`oauth` plus `rullst-connect/mock`)
  for development and test builds that sign in with mock provider credentials.
- New `rullst_connect::challenge` login challenge store, for applications
  that sign users in with their own session cookie instead of a
  `tower-sessions` layer: `begin_login` keeps the OAuth state, PKCE verifier,
  OIDC nonce and an optional same-site return page in a `ChallengeStore` and
  returns the provider redirect plus an opaque 256-bit id;
  `ChallengeCookie` carries only that id in a short `HttpOnly`,
  `SameSite=Lax` cookie; `finish_login` consumes the challenge exactly once,
  compares the state in constant time and exchanges the code with the stored
  verifier and nonce. Stores: a bounded `MemoryChallengeStore`, and
  `SqlChallengeStore` over the application's SQLx pool, which creates the
  `rullst_connect_login_challenges` table and consumes each row atomically.
- New `rullst-connect` features `postgres` and `mysql` (the PostgreSQL and
  MySQL login challenge stores); the existing `sqlite` feature also adds the
  SQLite one. New `rullst` facade features `oauth-postgres` and `oauth-mysql`;
  `oauth-sqlite` now also exposes the SQLite login challenge store.
- New `cargo rullst make:oauth google` for the `cargo rullst auth`, SaaS and
  LMS account model: it generates `/auth/google` and `/auth/google/callback`
  on the login challenge store (behind the password login's rate limit), an
  `oauth_identities` table, a "Sign in with Google" link and an application
  feature `oauth-mock`, and signs accounts in with the same session-epoch
  cookie as the password login. Only an email Google marks as verified links
  or creates an account; an email that already belongs to an account is
  refused unless the generated `EXISTING_ACCOUNT_POLICY` is changed to link it
  (which also removes the account's password and signs out every device).
- **Behaviour change:** in mock mode, `rullst-connect` authorization URLs now
  point at the configured `redirect_url` with `code=mock_authorization_code`
  and the `state`, as a real provider redirects after consent, instead of
  `https://example.invalid/rullst-connect/mock`, which a browser could not open.
  The local browser flow, including the managed `axum-session` transaction,
  now works without the `mock_idp` fixture.
- New SaaS, LMS and `cargo rullst auth` projects send account emails (password
  reset and "password changed") in the request's language: the
  `rullst::i18n` locale when the application has `LOCALES.layer()`, else the
  browser's `Accept-Language` matched to English, Brazilian Portuguese or
  Spanish, else the editable `DEFAULT_MAIL_LOCALE`. Before, they were always in
  English. The product name they show is the new `APP_NAME` setting (listed in
  the generated `.env`), falling back to the `APPLICATION_NAME` constant.
- **Behaviour change:** in staging and production, `Server` no longer prints
  `[HTTP]` access-log lines for `/health` and `/ready` requests that answer
  below 400; failing probes are still printed. Set
  `RULLST_LOG_HEALTH_PROBES=true` (process environment or `.env`) to print every
  probe, or `false` to skip them in development too.
- **Behaviour change:** without `RUST_LOG`, the tracing subscriber that
  `Server::run` and `init_telemetry` install now uses `info,sqlx=warn` instead
  of `info`, so SQLx's per-connection INFO events such as `acquired connection`
  no longer appear. Set `RUST_LOG=info,sqlx=info` to see them again.
- Documentation: the start page, Getting Started, the first-route and REST
  quickstarts, the CLI and API references, the AI, Redis and polyglot guides,
  the RAG, Scout, offline-sync, OAuth, OIDC and messaging tutorials, the
  Connect, IoT, Mail and Studio pages and the Capital, Connect, Core, IoT,
  Mail, Security and Studio READMEs no longer point newcomers to v12, which
  reached end of life on 16 October 2026; their dependency examples pin
  `=13.0.0-alpha.2`. The
  `Router` documentation and the routing tutorial show how to share
  application state, since `rullst::Router` has no `with_state`: a request
  extension, or an `axum::Router<S>` mounted after its own `with_state`.
- New opt-in, read-only production monitoring endpoint, phase 1 of using
  Studio as a production monitor (plataforma report #28: Studio works only in
  debug builds and on loopback). `Server::with_monitor(rullst::monitor::Monitor::new())`
  serves `GET /_rullst/monitor/v1`, a versioned `rullst.monitor.v1` JSON
  document with request rates, latency percentiles and status classes per
  route pattern, the queues the application registers (pending count and
  this process's worker activity), possible N+1 query fingerprints and the
  process radar. It never contains raw paths, query strings, headers, client
  addresses, user identifiers, SQL values, environment or configuration. It
  is mounted only when a credential is configured: tokens of at least 32
  random bytes in the new `RULLST_MONITOR_TOKENS` setting (process
  environment or `.env`, several for rotation) or `Monitor::with_token`, or
  the application's own sign-in through a `MonitorAuthorizer`. In staging and
  production it also requires TLS evidence from a trusted proxy. Generated
  starters do not enable it. See the
  [production monitoring guide](docs/src/production-monitoring.md).
- The passive ORM query layer that `telemetry::init_telemetry` (and so
  `Server::run`) installs is now present in release builds as well, so the
  monitor can attribute ORM operations to requests. Outside the development
  dashboard and monitored requests it records nothing.
- Nexus now reads a Boolean field stored in an `INTEGER` column with the
  strict PostgreSQL pool (`strict-postgres`, also selected by
  `--all-features`). The list showed such a column as "unreadable" and the
  edit form left its checkbox unchecked, so saving the form wrote `0`.
- New standalone Studio for remote projects, phase 2 of the production
  monitor (plataforma report #28). `cargo install rullst-studio --features remote --locked`, then
  `rullst-studio` (or `cargo rullst studio --remote`), serves Studio on
  `127.0.0.1:5556` without an application process and shows the monitoring
  document of each project you add (overview, routes, queues and N+1 pages,
  with a project switcher). Tokens are stored in an owner-only file in your
  configuration directory, encrypted with a key kept in your data directory.
  Studio requires `https://` (or `http://` to loopback, for SSH tunnels),
  never follows redirects and escapes every remote value. It is behind the
  new non-default `remote` feature of `rullst-studio`, so applications that
  enable Studio in development do not build its HTTP client or SQLite. See the
  [production monitoring guide](docs/src/production-monitoring.md#watch-your-projects-from-studio).
- The standalone Studio keeps history and alerts for the projects you mark as
  watched (phase 3 of the production monitor): it reads them every 60 seconds
  while it runs, charts request rate, 5xx rate, p95 latency and pending jobs
  for the last hour, day or week from a bounded local SQLite file (seven
  days), and fires per-project alerts (unreachable, 5xx rate, p95, pending
  jobs, queue failures) with a cool-down, shown in Studio and optionally
  posted to an `https://` webhook stored encrypted like the tokens. Nothing
  new is collected on the servers.
- `html!` gains `@match value { pattern if guard => { nodes } … }`: arms are
  Rust patterns (with `|` alternatives and `name @` bindings) and optional
  guards, bodies are `html!` nodes in braces with the usual escaping and
  `Markup` rules, and the compiler checks exhaustiveness at your tokens. An
  arm without braces is a compile error that shows the braced form. Other
  `@` forms (`@while`, `@let`) remain compile errors, whose message now lists
  `@match`.
- i18n plural messages follow CLDR's cardinal rules for `ar`, `cs`, `de`,
  `en`, `es`, `fr`, `he`, `it`, `ja`, `ko`, `nl`, `pl`, `pt`/`pt-BR`,
  `pt-PT`, `ro`, `ru`, `tr`, `uk` and `zh`, with every category the language
  uses (`zero`, `one`, `two`, `few`, `many`, `other`). `catalog!` requires
  exactly those categories and names a missing one in the compile error, so
  a `ru` or `pl` message with `one`/`few`/`many`/`other` now compiles. In
  `es`, `fr`, `it` and `pt` the `many` form (exact millions) is optional and
  falls back to `other`. Catalogs and integer counts that worked in alpha.2
  select the same forms. New `rullst::i18n::Decimal` (units and visible
  fraction digits, parsed from strings such as `"1.50"`) can be passed as
  `count`, since CLDR selects by fraction digits too (`1.0` is English
  `other`), and `Locale::plural_category` returns the new `PluralCategory`
  without a catalog.
- Adding or removing an i18n locale file can now rebuild the crate: the
  i18n guide's setup adds a `build.rs` with
  `println!("cargo::rerun-if-changed=locales");`, which makes Cargo rescan the
  directory before each build (stable Rust gives `catalog!` no way to watch a
  directory itself; edits to existing files were already tracked). Existing
  applications add the same three-line `build.rs`.
- `rullst::i18n::Locale` formats numbers, percentages, money and dates with
  CLDR 48 conventions compiled in for `ar`, `cs`, `de`, `en`, `en-GB`, `es`,
  `fr`, `he`, `it`, `ja`, `ko`, `nl`, `pl`, `pt`, `pt-PT`, `ro`, `ru`, `tr`,
  `uk` and `zh` (other tags use their language's data, else `en`'s):
  `format_number`, `format_percent`, `format_currency` (integer minor units
  and the new `Currency`, with localized symbols for BRL, USD, EUR, GBP and
  JPY), `format_date`, `format_time` and `format_datetime` (any `chrono` date
  or time, with the new `DateStyle` and `TimeStyle`), for example
  `R$ 1.234,56` and `22/10/2026` in `pt-BR`. `Decimal` gains
  `round_half_even` and `round_half_up`. No new dependency.
- **Behaviour change:** while the `up()` or `down()` of a migration that
  returns `true` from `within_transaction()` runs, `Orm::pool()`,
  `Orm::read_pool()`, `Orm::try_pool()`, `Orm::try_read_pool()` and
  `Orm::begin_transaction()` return `Error::Validation` naming the migration,
  so the run fails and the migration rolls back unrecorded. In alpha.2 a query
  sent to the pool ran on another connection, outside the migration's
  transaction, and could leave the migration half applied. Send such SQL with
  `Orm::raw(sql).execute()`, `execute_query!` or `Schema`, or keep
  `within_transaction()` at its default `false`, which is unaffected.
- Every migration that `cargo rullst` generates now names the same error type,
  `rullst::orm::Error`, and imports through `rullst::db`: the SaaS starter's
  users migration imported `Schema`, `Migration` and `async_trait` from
  `rullst_orm`, and the zero-to-complete-app tutorial and the SaaS journey
  example used `rullst_orm::error::RullstError` (the same type under another
  name). The ORM's own `make:migration`, for projects without the `rullst`
  facade, keeps `rullst_orm::Error`.
- Documentation: the ORM README and crate page, the Cargo feature matrix, the
  cloud-deployment and assisted-upgrade tutorials, the v13 migration guide and
  the contributing, governance, security, release and threat-model pages no
  longer present 12.x as the current or maintained line. They state its end
  of life on 16 October 2026 and pin `=13.0.0-alpha.2`; the 12.x CLI is named
  only for moving a v5 application to v12 before v13.
  The Core README and the capability ledger no longer say that the `rullst`
  facade enables `orm`, `drivers-all` and `queue-sqlite` by default.
- The Labs, Media and Supervision SQLite stores and the Privacy consent and
  age-replay SQLite stores try a step of `initialize` or `open` again when
  establishing its connection outlives the 5-second pool wait, three attempts
  in total. Under load, a several-second file I/O stall on hosted Windows
  runners made `initialize` fail with `Storage` (Labs) or `Busy` (Media) and
  leave a new file that a second `initialize` refused. Other operations keep
  the single 5-second wait. Media's documentation now states that wait as
  5 seconds instead of 3.
- **Breaking:** `Orm::transaction` returns its closure's error unchanged
  after the rollback: it now returns `Result<R, E>`, where `E` is the
  closure's error type and must implement `From<rullst_orm::Error>` and
  `Display`, instead of `Result<R, rullst_orm::Error>`. A `UniqueViolation` or
  `ForeignKeyViolation` inside the transaction keeps its variant and an
  application error its type (alpha.2 turned both into
  `Error::DatabaseError("Transaction failed: ...")`). Begin, commit and
  post-commit failures arrive through `E::from`, so a commit rejected by a
  deferred constraint is a typed violation too. A closure whose error type
  lacks `From<rullst_orm::Error>`, such as `String`, no longer compiles; code
  that matched `DatabaseError` on the result must match the closure's error;
  `cargo rullst upgrade` reports `Orm::transaction` calls in files that
  mention `DatabaseError` (`V13-ORM-TRANSACTION-ERRORS`). See the migration
  guide.
- Nexus shows and reads `DateTimeUtc` fields in the administrator's time
  zone: the new `Nexus::with_time_zone(NexusTimeZone)` selects UTC (still the
  default), a fixed offset (`NexusTimeZone::fixed_offset(-180)`) or, with the
  new `tz` feature of `rullst-nexus` (`nexus-tz` in `rullst`), an IANA zone
  (`NexusTimeZone::named("America/Sao_Paulo")`) whose rules come from `jiff`,
  as for `Scheduler::task_in_tz`. The `datetime-local` input shows the stored
  instant as a wall time in that zone, a submitted value without an offset is
  read in that zone and stored as UTC, and the label names the zone instead of
  `(UTC)`. A wall time that a daylight-saving gap skips answers `422` naming
  the zone; one that a fold repeats is read as its earlier instant, and a
  stored instant at the later occurrence is shown as its UTC value in a text
  input so saving the form unchanged keeps it. alpha.2 always read such a
  value as UTC. The CRUD form handlers take an extra
  `Option<Extension<NexusTimeZone>>` argument.
- Multipart uploads now remove the temporary files that a crashed or killed
  process left behind. Before a process first writes a temporary file to a
  `temp_dir`, and again after each further 24 hours, it removes the regular
  files there named exactly `.rullst-upload-<32 lowercase hex digits>.part`
  and last modified at least 24 hours ago, at most 1,000 per sweep (10,000
  entries examined). Symbolic links, directories and other names are never
  touched; an unreadable directory or a file that cannot be removed is a
  `rullst::uploads` warning, and the upload continues. alpha.2 never removed
  them.
- New `Scheduler::deferrable_task_in_tz(expression, zone, deferral, handler)`
  (feature `scheduler-tz`), the time-zone form of `deferrable_task`: its
  ticks follow `task_in_tz` and its `TimeWindow`s are wall times of the same
  IANA zone, so a 22:00–06:00 window stays local across daylight-saving
  changes. A window boundary that a gap skips moves to the end of the gap,
  one that a fold repeats is its first occurrence, and a window that a gap
  skips entirely does not open that day. A window that sets
  `with_utc_offset_minutes` is rejected with
  `SchedulerError::InvalidConfiguration`. `deferrable_task` is unchanged.
- The `Dockerfile` written by `cargo rullst new --docker`, `dockerize` and a
  first `deploy` builds the dependencies in their own cached layer: a
  `planner` stage keeps only the manifests, `Cargo.lock` and the toolchain
  file, with `fn main() {}` standing in for each target and build script, and
  the builder compiles that skeleton with `cargo build --release --locked`
  before it copies the sources, so a change to the application's code no
  longer recompiles every dependency. Workspace members, `src/bin` targets,
  targets and build scripts with an explicit `path`/`build`, and
  `rust-toolchain.toml` are kept; the distroless non-root runtime stage is
  unchanged. Existing Dockerfiles are not rewritten; move one aside and run
  `cargo rullst dockerize` to regenerate it.
- New `cargo rullst make:oauth github`, `make:oauth microsoft` and
  `make:oauth apple`, beside `google`, on the same login challenge store,
  refusals, rate limit, session-epoch sign-in and account-linking policy
  (refuse by default; only an email the provider verified may create or link
  an account). Run the command once per provider: the first one creates the
  shared flow, the `oauth_identities` table and its only migration, and each
  further provider adds its module, routes, login link and `.env.example`
  settings, so several providers share one table keyed by provider and
  subject. GitHub is OAuth 2.0: the subject is the numeric account id, never
  the login name, and only the primary email GitHub marks verified counts.
  Microsoft requires `MICROSOFT_TENANT` (`common`, `organizations`,
  `consumers` or a directory ID): the subject is `<tid>:<oid>`, and the email
  counts as verified only with the optional `xms_edov` claim, which the app
  registration must request. Apple answers with a form POST: the command
  mounts `POST /auth/apple/callback`, lists it in `csrf_signed_webhook_paths`
  of `Rullst.toml` (the login challenge's state replaces the CSRF token), uses
  a `SameSite=None; Secure` challenge cookie, signs the five-minute ES256
  client secret with the `.p8` key from `APPLE_PRIVATE_KEY` (checked at
  startup, never written to a file) and uses the first-login name only for a
  new account. Each provider works offline with `mock_*` settings and
  `--features oauth-mock`.
- **Behaviour change:** `rullst-connect`'s `GithubProvider` also calls
  `GET /user/emails`: `ConnectUser::email` is now the address GitHub marks
  primary and `email_verified` its `verified` flag, instead of the public
  profile email with `email_verified: None`. Without the `user:email` scope or
  a primary entry it keeps the public profile email and `None`.
- New `rullst_connect::providers::MicrosoftOidcProvider` and `MicrosoftTenant`:
  OpenID Connect sign-in with the Microsoft identity platform for an explicit
  tenant, verifying the RS256 ID token against the tenant's keys, an issuer
  bound to the token's `tid` and the tenant choice. The subject is
  `<tid>:<oid>`; `email_verified` is `Some(true)` only with `xms_edov: true`.
  The existing Graph-based `MicrosoftProvider` is unchanged.
- New `ChallengeCookie::for_cross_site_post` (`SameSite=None; Secure`) for a
  provider that POSTs the callback from its own site, and
  `AppleProvider::verify_signing_key` (whether the `.p8` key can sign the
  client secret) and `AppleProvider::name_from_user_field` (the bounded,
  unsigned first-login name of Apple's `user` form field).
- **Behaviour change:** `rullst-mail` account emails accept a password reset
  link lifetime of up to 24 hours (1–1440 minutes; alpha.2 refused more than
  30, so the email was never sent), state whole hours as hours ("This link
  expires in 2 hours.") and one minute in the singular. Verification and
  email-change links keep the 30-minute ceiling.
- New SaaS, LMS and `cargo rullst auth` projects keep the password reset link
  lifetime in `RESET_TOKEN_LIFETIME_MINUTES` (still 30 minutes) with a
  compile-time bound of 10 minutes to 24 hours, and the forgot-password answer
  now states that value instead of a fixed "30 minutes", like the stored
  expiry and the email. The authentication tutorial explains the bound.
- Documentation: the v13 migration guide has an "Upgrading an alpha.2
  application to alpha.3" checklist (feature names, `cargo rullst upgrade`,
  the findings that need an edit and the checks to run), and tutorial 36's
  rehearsal is re-measured on Blank, JSON API, SaaS and LMS starters
  generated by the published 13.0.0-alpha.2 CLI, replacing the alpha.1
  measurements: each upgraded with `cargo rullst upgrade`, built without
  warnings and passed its tests and Clippy; SaaS and LMS needed only the
  `#[orm(db_default)]` edit that `V13-ORM-SKIP-MANAGED-COLUMNS` reports.
- `cargo rullst upgrade` reports `GithubProvider` and
  `Connect::driver("github", ...)` (`V13-CONNECT-GITHUB-EMAIL`, review), whose
  user email is now the primary address with GitHub's verified flag, so code
  that links accounts on it can require `email_verified == Some(true)`.
- Documentation: tutorial 36's rule classification now lists every row of
  the v13 migration guide (33 rows were missing, all without application
  impact a rule could locate), and a `cargo-rullst` test keeps the table, its
  row counts and the rule catalog in step with the guide.
- **Behaviour change:** `cargo rullst upgrade` skips the rules an application
  already on a 13.0 prerelease runs with. Each upgrade rule records the release
  that introduced its change (13.0.0-alpha.1 for the 12.x to 13 changes, then
  alpha.2 or alpha.3), and the plan reads the application's Rullst version
  (the oldest version a Rullst requirement admits or `Cargo.lock` holds): an
  alpha.2 application now gets only the alpha.3 rules, an alpha.1 application
  the alpha.2 and alpha.3 rules, instead of every v12 → v13 finding again. The
  plan prints how many earlier rules it skipped and how many findings they
  would have added; the new `--all-rules` flag (also on
  `cargo rullst ai upgrade`) applies every rule. A v12 application still gets
  every rule, and `cargo rullst update` project preparations always apply every
  rule. The `rullst.upgrade-plan.v1` JSON gains `introduced_in` on each finding
  and a root `rule_selection` object (`current_version`, `all_rules`,
  `skipped_rules`, `hidden_findings`); existing keys are unchanged. The
  `cargo-rullst` library's `Commands::Upgrade` variant and `UpgradeOptions`
  gain an `all_rules` field.
- New projects use ORM dirty tracking: every SQLx model that the CLI writes
  declares `#[sqlx(skip)] pub snapshot: RowSnapshot`, so `save()` of a loaded
  record writes only the columns that changed and two requests that edit
  different fields of one row both persist. This covers the models of the
  Blank, Blog, ERP, Portfolio, SaaS and LMS starters, `make:auth`,
  `make:billing`, `make:chat-session` and `generate:models` (which also adds
  `#[serde(skip)]`, and leaves a table with its own `snapshot` column on
  full-row saves), as `make:model` already did; their struct literals set
  `snapshot: RowSnapshot::default()`. Turso models are unchanged. Existing
  projects keep their models; add the field to opt in (see the ORM dirty
  tracking row of the migration guide).
- The Blank (web and JSON API), SaaS and LMS starters now carry the production
  monitor wiring commented out: `src/main.rs` has the
  `.with_monitor(Monitor::new().with_application(...))` call in the server
  chain with a pointer to the production monitoring guide, and `.env` and
  `.env.example` list `# RULLST_MONITOR_TOKENS=` with how to generate a token.
  Nothing is enabled: uncomment the call and set a token to serve
  `/_rullst/monitor/v1`.
- CLI progress in CI logs and pipes: the spinner of long steps (the first
  build of `cargo rullst new`, the `cargo fix` and `cargo check` gates of
  `cargo rullst upgrade`) now animates only when standard output is a
  terminal without `NO_COLOR`, `CI`, `TERM=dumb` or `RULLST_REDUCED_MOTION`.
  Otherwise it prints the step as one plain line; before, logs filled with
  carriage returns and ANSI escape sequences.

## [13.0.0-alpha.2] - 2026-10-16

Second v13 prerelease, for evaluation. It fixes the problems found while
building a real application on 13.0.0-alpha.1 and several alpha.1 known
issues. Stable applications should stay on 12.x. Pin `=13.0.0-alpha.2`; the
CLI now writes exact pins itself. Upgrade steps are in the
[v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md).

**Breaking:** `html!` returns `rullst::html::Markup` instead of `String`, so a
function declared `-> String` that returns `html!`, and `RawHtml(html! { .. })`,
no longer compile. With a strict driver feature, `Blueprint::timestamps()`
creates `TIMESTAMPTZ`/`DATETIME(6)` columns read as `DateTime<Utc>` instead of
`TEXT`, and the SaaS, LMS and auth generators use `DateTime<Utc>`. Nexus maps
`DateTime<Utc>` fields to the new `DateTimeUtc` kind, `RegistryEntry` gains
`pk_columns`, and new SaaS and LMS projects open Nexus only to users whose
`is_admin` is true. ORM constraint violations are the typed `UniqueViolation`
and `ForeignKeyViolation`, `RullstValue` is `#[non_exhaustive]`, and the
`orm-polyglot`/`polyglot` features are removed. `cargo rullst upgrade` reports
these (`V13-HTML-MARKUP-RETURN`, `V13-HTML-RAW-MARKUP`, `V13-TEXT-TIMESTAMPS`,
`V13-ORM-CONSTRAINT-ERRORS`, `V13-POLYGLOT-FEATURE`).

**New:** `@if`/`@for`, valueless and conditional attributes in `html!`;
`rullst::i18n` translations; the `Multipart` upload extractor; `Schema`
constraints, indexes, foreign keys, date/time columns and `Schema::table`;
revocable login sessions and password change and reset in new SaaS, LMS and
`cargo rullst auth` projects; opt-in startup migrations; time-zone cron
(`scheduler-tz`); Nexus sign-in through the application and composite primary
keys; configurable HSTS, WAF body exemptions and `rullst::cache_control`.

**Behaviour changes:** HSTS drops `preload` by default; in development the WAF
logs what staging and production would refuse; `rullst_*` cookies are `Secure`
over HTTPS in every environment; Artisan commands no longer load `.env` into
the process; Blog, Portfolio and ERP release builds start without Nexus when
its credentials are missing.

### Known limitations

- The v12 line reached end of life on 16 October 2026; 12.3.0 is its last
  release. crates.io has yanked the `zip` releases that 12.x's Studio needs, so
  a new 12.x project no longer resolves its dependencies; use this release.
- Deprecation: the Omni Tauri shells (`cargo rullst make:omni`,
  `cargo rullst omni android`) and the native-only `offline-sync` feature are
  planned for removal in 13.0.0-alpha.3. A first-class PWA generator
  (`make:pwa`), Google Play packaging through a Trusted Web Activity and a
  Microsoft Store guide replace them; see the ROADMAP.
- No security-support commitment for v13 prereleases yet; see `SECURITY.md`.
  Pin an exact version (`=13.0.0-alpha.2`) and read the changelog before you
  upgrade.
- Projects generated by 13.0.0-alpha.1 are not changed: revocable sessions,
  password change and reset, Nexus `is_admin` access and `DateTime<Utc>`
  timestamps are adopted by hand, as the v13 migration guide describes.
  `make:age-gate` and `make:privacy` accept only authentication files identical
  to the current SaaS starter, so an alpha.1 SaaS app must adopt the new
  `auth_controller.rs` and `auth_middleware.rs` first.
- Turso/libSQL is a primary database only in the Blank starter (web page or
  `--api`) and does not work with the SQLx `#[derive(Orm)]`, `Schema`,
  `artisan!`/`db:*`, `Server::with_db`, Nexus or Studio's database pages. The
  manifest generated for a Turso-primary project still enables `rullst-orm`'s
  default `drivers-all`, which compiles the SQLite, PostgreSQL and MySQL drivers.
- Native date/time `Schema` columns need a strict driver feature
  (`strict-postgres`, `strict-mysql`, `strict-sqlite`). On the SQLx `Any` pool
  (the `drivers-all` default) `timestamps()` keeps `TEXT` columns, and `date()`,
  `time()`, `timestamp()` and `timestamp_tz()` return `Error::Validation` on
  PostgreSQL and MySQL/MariaDB.
- `Orm::transaction` turns an error returned inside its closure into
  `Error::DatabaseError` text, so `UniqueViolation` and `ForeignKeyViolation`
  are not preserved there.
- `save()` still writes every column of the handle, so the last writer wins;
  use `update_partial()` or one atomic `Orm::raw` `UPDATE` for concurrent edits.
- Startup migrations are opt-in (`RULLST_AUTO_MIGRATE=true`); Turso starters
  keep their own `db:migrate` and refuse to start with that variable set.
- Nexus reads a `datetime-local` value without an offset in a `DateTimeUtc`
  field as UTC, not as the administrator's local time.
- i18n has only the `one` and `other` plural forms (a plural message in another
  locale, such as `ru` or `pl`, is a compile error) and no date, number or
  currency formatting. Adding a locale file does not rebuild the crate: touch
  the file that invokes `catalog!`.
- Multipart: temporary files left by a crashed process
  (`.rullst-upload-*.part`) are not swept, and the CSRF `_token` field must end
  within the first 64 KiB of the body, before any file field, unless the form
  sends the `X-CSRF-Token` header. Uploaded files are not inspected by the WAF,
  scanned for malware or stripped of metadata.
- A new project that enables `orm-duckdb` (or `rullst-orm`'s `duckdb` feature)
  cannot resolve its dependencies: `libduckdb-sys` needs a `zip` 6 release, and
  crates.io has yanked every `zip` release before 9.0.3. Projects whose
  `Cargo.lock` already pins `libduckdb-sys` keep building. This lasts until
  duckdb-rs publishes a release that uses `zip` 9; other features do not
  depend on `zip`.
- `Scheduler::task_in_tz` has no `deferrable_task` equivalent: deferrable
  tasks tick in UTC and their windows use a fixed UTC offset.
- Generated password reset links expire after 30 minutes, the longest lifetime
  `rullst-mail`'s account templates accept. In a debug build in development
  without `MAIL_DRIVER`, the reset link is printed to the terminal instead of
  being sent.
- `html!` has no `@match` (use a `{ match … }` expression that returns
  `Markup`), and text must still be a quoted string literal.
- Studio is a development tool only: it runs in debug builds and on loopback.
  Production monitoring is planned for 13.0.0-alpha.3.
- Experimental packages keep their documented gaps: IoT is not validated on
  physical hardware and has no network transport; Privacy has no live age
  provider or verified guardianship; Media is validated only against offline
  mocks, not real Bunny Stream, CDN or S3-compatible accounts; Labs never
  executes learner code. `audit --report`, `footprint` and the N+1 panel keep
  their 13.0.0-alpha.1 bounds, and the generated `Dockerfile` still has no
  dependency cache layer.
- Mutation testing does not yet fully measure `rullst-orm`, the rest of
  `rullst-core`, `rullst-nexus` and `cargo-rullst`; 29 `rullst-capital` mutants
  are reachable only through a live Stripe response.
- The upgrade-rehearsal finding counts in tutorial 36 were measured on alpha.1
  starters and were not re-measured for alpha.2.
- Rullst has a sole maintainer, with a successor arrangement in `GOVERNANCE.md`.

### Dependency security

- `ammonia` is required at 4.2.3 or later (RUSTSEC-2021-0157, RUSTSEC-2021-0158:
  SVG animation tags and CSS `url("")` escaping in sanitized HTML), and the
  lockfiles move `quinn-proto` to 0.11.19 (RUSTSEC-2026-0338, -0340, -0343)
  and `rustls` to 0.23.46 (RUSTSEC-2026-0346 to -0349). Applications should
  run `cargo update -p ammonia -p quinn-proto -p rustls`.
- Studio's API playground no longer embeds Swagger UI: its
  `utoipa-swagger-ui` build dependency needs a `zip` release that crates.io
  has yanked, which broke dependency resolution for every new project.
  `/studio/api` is now a server-rendered, read-only reference of the supplied
  OpenAPI operations, with no script or remote asset; `/studio/api/` redirects
  there and `/studio/api/openapi.json` still serves the document.
- On Windows, tenant storage now reports a tenant directory below a regular
  file as an I/O error, as on Unix.

### Fixes for 13.0.0-alpha.1 known issues

- Core machine endpoints accept `{name}` placeholder segments after the first,
  such as `PUT /api/posts/{id}`; overlapping routes are refused.
  `make:controller --api` prints its routes and the `machine_endpoints()`
  lines its JSON write routes need in staging and production, where they
  were refused with 403.
- `footprint --env staging` measures apps, such as the SaaS starter, that
  refuse to start in production without real credentials.
- Generated `.cargo/config.toml` selects mold or lld on aarch64 Linux too.
- `new` and `pkg add` pin prerelease dependencies exactly (`=13.0.0-alpha.2`, for
  example), as the release notes advise; a caret requirement also accepted
  later prereleases.
- The v13 packages require each other at the exact version
  (`=13.0.0-alpha.2`), so Cargo cannot pair packages from different
  prereleases, such as alpha.2 `html!` output with alpha.1 Core.

### Fixes from alpha.1 dogfooding

- `html!` accepts element names that are Rust keywords, such as SVG's
  `<use href="#icon" />`, and a leading `<!DOCTYPE html>`, which it emits as
  written. Other `<!…>` declarations, or a doctype after other content, are
  compile errors.
- **Breaking:** `html!` returns `rullst::html::Markup` instead of `String`
  (dogfooding #14). Interpolating a `Markup` inserts it as HTML, so a view
  built by another `html!` call nests without `RawHtml` instead of showing up
  as escaped text; `String`, `&str` and numbers are still escaped.
  `Option<T>` renders nothing for `None`, an iterator of `Markup` collects
  into one `Markup`, a `Markup` in an attribute value is escaped like text,
  and a handler can return `Markup` directly
  (`text/html; charset=utf-8`). `Markup` reads like a `&str` (`contains`,
  `==` with strings, `Display`) and `.into_string()` returns the `String`;
  only `Markup::from_trusted` and `RawHtml` turn a `String` into HTML.
  Functions declared `-> String` that return `html!` and `RawHtml(html! {..})`
  no longer compile; `cargo rullst upgrade` reports both
  (`V13-HTML-MARKUP-RETURN`, `V13-HTML-RAW-MARKUP`):

  ```rust
  // Before
  fn badge(label: &str) -> String {
      html! { <span class="badge">{label}</span> }
  }
  let cell = html! { <td>{RawHtml(badge("new"))}</td> };

  // After
  fn badge(label: &str) -> Markup {
      html! { <span class="badge">{label}</span> }
  }
  let cell = html! { <td>{badge("new")}</td> };
  ```
- `render_page` and `render_page_with_lang` take `impl Into<Markup>` instead
  of `String`; pass `html!` output as before, or wrap other trusted HTML with
  `Markup::from_trusted`. `Live::mount` and native `#[island]` functions
  return `Markup`, a `#[live_component]` `render` method may return `Markup`
  (or `String`), and `#[memoize]` caches functions that return `Markup`.
- The `html!`, `Markup` and `RawHtml` docs, the spec, the HTMX tutorial, the
  generated starters and `make:auth` views compose views with `Markup` and
  keep `RawHtml` for trusted HTML produced outside `html!`.
- `html!` accepts valueless attributes (dogfooding #15): `<input required
  disabled>` is written as it is, and the quoted forms (`required="true"`)
  still compile.
- `html!` adds conditional attributes, `name?={value}` (dogfooding #15): a
  `bool` writes the bare attribute or leaves it out
  (`checked?={task.done}`), and an `Option<T>` writes `name="value"`, escaped
  like `name={value}`, or leaves it out for `None`. Any other value type is a
  compile error. One element now covers what needed two copies, and
  `disabled="false"`, which browsers treat as disabled, is no longer needed.
  `name={value}` is unchanged: a `bool` is still written as
  `"true"`/`"false"` (as `aria-*` expects) and `None` as an empty value.
- `html!` adds `@if`, `@else if`, `@else` (also `@if let`) and
  `@for pattern in iterable` blocks whose bodies are `html!` nodes
  (dogfooding #15). Other control flow, such as `match`, stays a `{…}`
  expression returning `Markup`; `@match`, `@let` and a plain `else` after an
  `@if` block are compile errors with a hint.
- The README, Getting Started, CLI reference and v13 migration guide show how
  to install the v13 CLI (`cargo install cargo-rullst --version =13.0.0-alpha.2
  --locked`) and pin v13 dependencies with `=`, with `default-features = false`
  and one database profile in a hand-written manifest. The ORM, Studio, Media,
  telemetry, storage and Redis messaging docs pin `=13.0.0-alpha.2` instead of
  12.1.0 or a caret requirement.
- The Nexus docs mount the panel on a `rullst::Router` with `nest_axum`, pass
  state through `Extension` (there is no `with_state`) and show how to start
  without Nexus when a release build lacks `NEXUS_ADMIN_USERNAME`/`PASSWORD`.
  The Nexus README example now compiles.
- The deployment guide covers running `db:migrate` on each release (the server
  never migrates by itself), `HOST=127.0.0.1` behind a reverse proxy on the
  same host, and setting `Cache-Control` on cacheable responses; the Blog and
  ERP starters no longer claim to run migrations on startup.
- Migrations written by `make:migration`, `make:migration:auto`,
  `make:model --migration` and the starters, and repository-mode
  repositories, use `rullst::orm::Error` and `rullst::db::schema`; the
  regenerated `src/migrations/mod.rs` names `rullst::db::schema::Migration`.
  These are the same types as the `rullst_orm` paths, so existing files keep
  compiling.
- ORM: a unique or primary-key violation now returns
  `Error::UniqueViolation { constraint, .. }` and a foreign-key violation
  `Error::ForeignKeyViolation { constraint, .. }`, from generated writes, query
  builders and `Orm::raw`, instead of `Error::DatabaseError(String)`.
  `constraint` is the name PostgreSQL reports (`None` on SQLite and
  MySQL/MariaDB), and the message names only the constraint instead of
  repeating the database's text, which could quote the rejected value. Code
  that matched the `DatabaseError` text must match the variants;
  `cargo rullst upgrade` reports it as `V13-ORM-CONSTRAINT-ERRORS`.
- ORM: `RULLST_ENCRYPTION_KEY`, `RULLST_ENCRYPTION_KEY_ID` and
  `RULLST_ENCRYPTION_KEYRING` are now also read from `.env` in the current
  directory when the process environment does not set them, as `APP_KEY` is,
  so `#[orm(encrypted)]` fields and `SecretString` work with a development
  `.env`. The process environment still wins and the file is never loaded
  into it.
- ORM: query values accept `i64`, `u32` and `Option<T>`: `RullstValue` gains
  `I64` and `Null`, so `where_eq("lesson_id", Some(3))`, `BIGINT` filters and
  `Orm::raw(..).bind(None::<String>)` compile and bind on every driver (`None`
  as a text-typed `NULL`). Small breaking change: `RullstValue` is now
  `#[non_exhaustive]`, so a `match` on it needs a wildcard arm.
- ORM: `db:seed` now refuses to run while a registered migration is pending
  and names the first one, instead of failing inside a seeder with an error
  such as `relation "users" does not exist`.
- ORM docs: the generated `save()` rustdoc and the ORM guide say that `save()`
  writes every column of the handle, so the last writer wins, and that an
  insert sends every field; they show `update_partial()` for concurrent edits
  and one atomic `Orm::raw("UPDATE ... SET xp = xp + ? ...")` for counters.
  `Migration::within_transaction` and tutorial 05 name `Orm::raw(..).execute()`
  as the raw-SQL path that stays in the migration's transaction, unlike
  `Orm::pool()`.
- Behaviour change: Core's staging and production headers send
  `Strict-Transport-Security: max-age=31536000; includeSubDomains` instead of
  `max-age=63072000; includeSubDomains; preload`, and
  `rullst_security::SecureHeadersConfig::default()` matches it. The new
  `[security]` settings `hsts_max_age_seconds`, `hsts_include_subdomains` and
  `hsts_preload` choose the value; `preload` is opt-in, and the server refuses
  to start when it lacks `includeSubDomains` or a max-age of at least one
  year.
- The new `[security]` setting `waf_body_exempt_paths` lists exact paths whose
  request bodies the Core WAF does not inspect, for routes that accept text
  such as code samples. Their path, query string, cookies, `Referer` and
  `User-Agent` are still inspected, and each entry is validated like
  `csrf_signed_webhook_paths`.
- Behaviour change: in development `Server` runs the Core WAF in report-only
  mode. Nothing is refused, but every request that staging and production
  would refuse logs a `warn` event naming only the rule and the path, so false
  positives show up before deployment.
- A `GET` for a static-looking path (`.json`, `.txt`, `.xml`, `.css`, `.js`,
  images, `/static/`…) now receives `CsrfToken` from an existing `rullst_csrf`
  cookie, so such a page can render a form; it still never creates the
  cookie. The `csrf_middleware` docs list those paths.
- Behaviour change: Artisan commands (`db:*`, `studio`) no longer load `.env`
  into the process environment, so they read settings exactly like `Server`
  does. Migrations and seeders that read a `.env`-only value with
  `std::env::var` must use `rullst::config::project_setting`.
- `/health` and `/ready` document `version` as the framework version. The new
  `health::health_router_with_version` and
  `health::health_router_with_lifecycle_and_version` also report the
  application's own version as `app_version`.
- `rullst-auth` login cookies can now be revoked.
  `make_login_cookie_with_epoch(user_id, epoch, max_age)` and
  `encrypt_session_with_epoch` put a per-user session epoch in the cookie;
  `decrypt_session_claims` returns `SessionClaims`, whose `verify_epoch`
  refuses a cookie carrying another epoch than the one the application stores
  (`AuthError::SessionRevoked`). Incrementing the stored epoch ends every
  cookie of that user. The cookie lifetime is configurable from 1 second to
  400 days. `make_login_cookie` cookies are unchanged and decode as epoch 0;
  `decrypt_session` rejects the new cookies.
- New SaaS, LMS and `cargo rullst auth` projects can revoke sessions: a
  `users.session_epoch` column, epoch cookies at sign-in and registration, the
  epoch check in `auth_middleware`, `User::revoke_sessions` and a "Sign out
  everywhere" button (`POST /logout/everywhere`). The `cargo rullst auth`
  middleware now loads the user on every request, so the cookie of a deleted
  account is refused. Existing projects are not changed; the
  [v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md)
  lists the steps to adopt it.
- New opt-in `scheduler-tz` feature (`rullst` and `rullst-core`, dogfooding
  #29): `Scheduler::task_in_tz("0 7 * * *", "America/Sao_Paulo", handler)`
  matches the cron fields against that IANA time zone's wall clock instead
  of UTC. A time skipped by a daylight-saving gap runs when the gap ends, and
  a repeated time runs once, at its first occurrence. An unknown zone is
  rejected at registration with the new `SchedulerError::InvalidTimeZone`.
  Zone rules come from the system database, with a copy bundled through the
  new `jiff` dependency as a fallback. `Scheduler::task` is unchanged and
  stays in UTC.
- `rullst-auth` adds single-use password reset tokens for applications that
  keep their own users table: `PasswordResetToken::generate` draws 32 bytes
  from the operating system and writes them as 64 lowercase hex characters,
  `digest()` is the SHA-256 to store, `password_reset_token_digest` turns a
  submitted value into the digest to look up (malformed values have none) and
  `password_reset_digests_match` compares digests in constant time.
- New SaaS, LMS and `cargo rullst auth` projects can change and reset
  passwords. *Change password* (`/password/change`, signed in) checks the
  current password, applies the registration policy, keeps only the browser
  that made the change signed in and cancels a pending reset link. *Forgot your password?*
  (`/password/forgot`) gives the same answer whether or not the email has an
  account and emails a link that works once and expires after 30 minutes; a
  new request replaces the previous link. A completed reset signs out every
  device and sends the user to the login page. Links use
  `RULLST_PUBLIC_ORIGIN` (new in the SaaS and LMS `.env`), never the request's
  `Host` header; mail goes through the `Mail` facade, so staging and
  production need `MAIL_DRIVER` and `MAIL_FROM`. These projects now enable the
  `mail` feature, and the login page takes a `notice` argument. Existing
  projects are not changed; the
  [v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md)
  lists the steps to add the flows.
- Core adds `rullst::uploads::Multipart`, an extractor for file-upload forms
  (`multipart/form-data`). `multipart.read(&MultipartPolicy)` enforces
  explicit limits with safe defaults (10 MiB per file, 16 MiB per body, 4
  files, 32 fields of 64 KiB, 128-byte field names, 30 s of body inactivity)
  and stops reading at the first one exceeded with a typed `MultipartError`
  (413, 400 or 408). Files stay in memory up to 32 KiB and then stream to a
  private (`0600`) temporary file in a configurable directory, removed when
  dropped unless `persist_to(path)` keeps it; `persist_to` never overwrites.
  `allowed_kinds` and `expect_signature(b"%PDF-")` check the bytes, not the
  declared type, and the client file name is display metadata only. Where
  the WAF runs, each text field is checked with its signatures (refused in
  staging and production, logged in development). See the
  [form uploads guide](https://github.com/Rullst/Rullst/blob/main/docs/src/form-uploads.md).
- Behaviour change: a multipart form whose `_token` field the CSRF check
  cannot read (it must come before any file input, within the first 64 KiB)
  is refused with a 403 that says so, instead of `Invalid or missing CSRF
  token`. Forms read with `Multipart` get the same 403 in development, where
  the CSRF middleware is not mounted, so the mistake shows up before a
  deployment.
- Behaviour change: the CSRF cookie, and every `rullst_*` cookie such as the
  login session passing through `Server`, now carries `Secure` in any
  environment when the request arrived over HTTPS (an `https` request URI,
  or `X-Forwarded-Proto: https` from a proxy in `[security] trusted_proxies`
  with `trust_forwarded_proto = true`), not only when `RULLST_ENV` is
  staging or production. `Secure` is never removed.
- `Server::with_migrations(...)` plus `.auto_migrate(true)` or
  `RULLST_AUTO_MIGRATE=true` applies pending migrations at startup, before
  the server binds; it is off by default. Replicas starting together migrate
  once (PostgreSQL advisory lock, MySQL `GET_LOCK`, an SQLite lock file), and
  a failed migration stops startup with `ServerError::Migration`. Projects
  generated with an SQLx database (Blank, Blank API, SaaS, LMS, Blog,
  Portfolio, ERP) register their migrations, so `RULLST_AUTO_MIGRATE=true` is
  all they need; Turso starters keep their own `db:migrate` and refuse to
  start with that variable set. See the
  [deploy guide](https://github.com/Rullst/Rullst/blob/main/docs/src/tutorials/26-one-click-paas-deploy.md#startup-migrations).
- `rullst::cache_control::public(max_age)` and `private(max_age)` let a
  download or feed route be cached while every other response keeps
  `Cache-Control: no-store`; they label only successful responses without a
  policy of their own. Behaviour change: the CSRF middleware no longer sets
  its cookie on a response that shared caches may store (`public` or
  `s-maxage`).
- The startup line names the listen address and, when it is `0.0.0.0` (the
  staging and production default) with a trusted reverse proxy configured,
  suggests `HOST=127.0.0.1`. The default bind address is unchanged.
- The Foundry Caddyfile sends `Strict-Transport-Security:
  max-age=31536000; includeSubDomains` like the Core baseline, without
  `preload`.
- The Turso blank starter reads `TURSO_DATABASE_URL`, `TURSO_AUTH_TOKEN` and
  `TURSO_OFFLINE_PATH` with `rullst::config::project_setting` instead of
  loading `.env` into the process with `dotenvy`, like every other starter,
  and no longer depends on `dotenvy`.
- New translation API, `rullst::i18n` (dogfooding #16).
  `rullst::i18n::catalog!(default = "en")` loads one TOML catalog per locale
  (`locales/en.toml`, `locales/pt-BR.toml`) when the crate compiles and fails
  the build when a key is missing from a locale or its placeholders differ
  between locales. It defines `LOCALES` and a `t!(locale, "key", name =
  value)` macro whose unknown keys (with a "did you mean" suggestion) and
  missing or unexpected arguments are compile errors. `t!` returns plain text
  that `html!` escapes; only keys ending in `_html` are trusted HTML, with
  their arguments escaped. Plural messages take `count = n` and select `one`
  or `other` with documented rules for English, Spanish, Portuguese (`pt-BR`
  and `pt-PT`), French, German, Italian, Dutch, Japanese, Chinese and Korean.
  See the [translations guide](https://github.com/Rullst/Rullst/blob/main/docs/src/i18n.md).
- New locale negotiation for that API: `.layer(LOCALES.layer())` gives
  handlers a `Locale` extractor chosen from the `rullst_locale` cookie, then
  `Accept-Language` (weights, language fallback such as `pt-PT` to `pt-BR`,
  bounded parsing), then the default; pass `locale.tag()` to
  `render_page_with_lang` for `<html lang>`. `LOCALES.switch_route()` is a
  `POST` form route that accepts only supported locales, stores the cookie
  and redirects only to local paths; the CSRF middleware protects it like
  any other form. `Locales::new` offers the same negotiation and switch to
  applications that keep their own message tables.
- The ORM schema builder declares constraints and indexes (dogfooding #5):
  `Column::unique()`, table-level `unique(&[...])`, `index(&[...])` and
  `unique_index(&[...])` (with optional `.name(...)`), foreign keys with
  `foreign("user_id").references("users", "id").on_delete(ForeignKeyAction::Cascade)`
  (`Restrict`, `SetNull`, `NoAction`, `on_update`) or the
  `foreign_id("user_id", "users")` shortcut, and a validated
  `check("price >= 0")` of trusted developer SQL. PostgreSQL and SQLite create
  indexes with `CREATE INDEX IF NOT EXISTS` after the table; MySQL/MariaDB
  declare them in `CREATE TABLE` and reject a key on a `TEXT` column before any
  DDL runs. Violations surface as `Error::UniqueViolation` and
  `Error::ForeignKeyViolation`. `Column` gains the public field `is_unique`,
  so a `Column { .. }` struct literal must set it (prefer `Column::new`).
- New `Schema::table("posts", |table| ...)` adds columns, indexes, unique
  constraints, foreign keys and checks to an existing table. SQLite turns a
  unique constraint into a unique index and a foreign key on a newly added
  column into its `REFERENCES` clause; a change SQLite cannot make returns the
  new `Error::UnsupportedSchemaChange` before any statement runs.
- New date/time columns `date()`, `time()`, `timestamp()` and `timestamp_tz()`
  (dogfooding #11): `DATE`/`TIME`/`TIMESTAMP`/`TIMESTAMPTZ` on PostgreSQL,
  `DATE`/`TIME(6)`/`DATETIME(6)` (UTC) on MySQL/MariaDB and ISO-8601 text that
  sorts by time on SQLite. `#[derive(Orm)]` models read and write
  `chrono::DateTime<Utc>`, `NaiveDateTime`, `NaiveDate` and `NaiveTime` fields
  (and `Option` of them), re-exported as `rullst_orm::chrono`, and
  `RullstValue` gains matching variants, so `where_gt("starts_at", Utc::now())`
  compiles. These need a strict driver feature (`strict-postgres`,
  `strict-mysql`, `strict-sqlite`); on the SQLx `Any` pool the native helpers
  fail on PostgreSQL and MySQL/MariaDB with `Error::Validation`, because that
  pool cannot read date/time values.
- **Breaking:** with a strict driver feature, `Blueprint::timestamps()` now
  creates `timestamp_tz()` columns (`TIMESTAMPTZ`, `DATETIME(6)`, RFC 3339 text
  on SQLite) instead of `TEXT`, so `created_at`/`updated_at` fields of new
  tables must be `DateTime<Utc>` on PostgreSQL and MySQL/MariaDB. Existing
  columns are not altered; the `Any` pool keeps `TEXT`. `cargo rullst upgrade`
  reports `String` timestamps of SQLx models (`V13-TEXT-TIMESTAMPS`).
- New `#[orm(db_default)]` field option: generated `INSERT`s leave the column
  to its database default and `save()` never overwrites it (dogfooding #9's
  `created_at` case).
- **Breaking:** SaaS, LMS, `make:auth` and SQLx `make:billing` generate
  `created_at`/`updated_at` as `DateTime<Utc>`; `utc_timestamp()`,
  `User::change_password` and `password_reset::redeem` take that type, and
  `make:migration:auto` declares `chrono` fields with the new date/time
  helpers. Existing projects keep their code until edited.
- Nexus lists and forms read date and date-time fields as text on PostgreSQL
  and MySQL/MariaDB, so native date/time columns display instead of `-`.
- **Breaking:** the `orm-polyglot` feature of `rullst` and the `polyglot`
  feature of `rullst-orm` are removed (dogfooding #4). They enabled every
  optional storage adapter at once, including DuckDB's bundled C++ build,
  which made the first build much slower. A manifest that names them no longer
  resolves: list the adapters the application uses instead (`orm-turso`,
  `orm-mongodb`, `orm-duckdb`, `orm-surrealdb`, `orm-qdrant`, or `turso`,
  `mongodb`, `duckdb`, `surrealdb`, `qdrant` on `rullst-orm`). The individual
  features are unchanged. `cargo rullst upgrade` reports a manifest that still
  names them (`V13-POLYGLOT-FEATURE`).
- `cargo rullst new` says what Turso and the side stores are before you choose
  (dogfooding #33). The Turso primary choice in the wizard, its `--database
  turso` help and the review/dry-run screen read "Blank/API only; no Nexus,
  Studio, Schema or SQLx ORM"; `--turso`, `--mongodb`, `--duckdb`,
  `--surrealdb`, `--qdrant` and the Redis choice are described as side stores.
  The new [Database Support](https://github.com/Rullst/Rullst/blob/main/docs/src/database-support.md)
  page has one table of what SQLite, PostgreSQL, MySQL/MariaDB, Turso, MongoDB,
  DuckDB, SurrealDB, Qdrant and Redis data each work with (primary database,
  `#[derive(Orm)]`, `Schema`, `artisan!`/`db:*`, `Server::with_db`, Nexus,
  Studio, transactions, starters) and which CI test runs each against a real
  server. Generated projects are unchanged.
- Nexus can use the application's own sign-in (dogfooding #26):
  `NexusAuthPolicy::application(authorizer)` asks an application
  `NexusAuthorizer` on every request, so an administrator already signed in to
  the application is not asked to sign in again. `NexusAccess::allow(actor_id)`
  admits the request under that audit actor, `SignIn` redirects page requests
  to `/login` (or `NexusApplicationAuth::with_login_path`) and answers
  fragments and mutations `401` with `HX-Redirect`, `Deny` answers `403`, and
  an authorizer error `503`. CSRF, the role layer, tenant scope and the audit
  are unchanged; `local_development_or_application` keeps loopback access in
  debug builds.
- **Behaviour change:** new SaaS and LMS projects open Nexus in release builds
  to the signed-in user whose new `users.is_admin` column is true (default
  false, never written by ORM saves, editable in Nexus), checked through the
  epoch-checked login cookie on every request; they no longer need or list
  `NEXUS_ADMIN_*`. `make:auth` users get the same column. Grant the first
  administrator with `UPDATE users SET is_admin = TRUE WHERE email = '…';`.
- **Behaviour change:** new Blog, Portfolio and ERP projects start without
  Nexus (the ERP also without its back office) when a release build lacks
  `NEXUS_ADMIN_USERNAME`/`NEXUS_ADMIN_PASSWORD`, and print one line naming
  them, instead of refusing to start (dogfooding #25). Nexus itself stays
  closed; a weak or placeholder credential still stops startup.
- Nexus registers tables with composite primary keys (dogfooding #27), such as
  `lesson_progress (user_id, lesson_id)`: `NexusModel::nexus_pk_columns()`,
  `#[nexus(primary_key = "user_id, lesson_id")]` or several
  `#[nexus(primary_key)]` fields. A record is addressed by its key values,
  each percent-encoded and joined by `,`; list, edit, update, delete, batch
  and create bind every key column. **Breaking:** `RegistryEntry` gains
  `pk_columns`, so a struct literal of it needs `pk_columns: Vec::new()`.
- Nexus writes date and time fields as typed values, so native PostgreSQL
  `DATE`, `TIME`, `TIMESTAMP` and `TIMESTAMPTZ` columns accept edits, and a
  malformed value is a `422`. New `FieldKind::Time` (a `time` input) and
  `FieldKind::DateTimeUtc` (a `datetime-local` input labelled `(UTC)` that
  shows and accepts UTC and converts an entered offset). **Behaviour change:**
  `#[derive(Nexus)]` maps `chrono::DateTime<Utc>` fields to `DateTimeUtc`
  instead of `DateTime` and `NaiveTime` to `Time`, and year `0000` dates are
  rejected.

### Mutation testing

- Pull requests to `main` that change Rust run `mutants-pr.yml`, which
  mutates only the changed lines and fails when a mutant survives, so the
  mutation score no longer decays between campaigns.
- `mutants.yml` gives every full and targeted shard a Redis service, so the
  Security and Core `RULLST_TEST_REDIS_URL` contracts run for each mutant,
  and gains a
  `contract` mode: the passkey, auth recovery, privacy, mail and recurring
  PostgreSQL wrappers and the Redis messaging wrapper mutate their adapter
  files and run their contract tests against the server they own, which is
  reset before every test binary.
- **rullst-capital:** `Invoice` validation (`validate`, `total_minor`,
  `try_generate_html`, PDF rendering, `bind_succeeded_charge`) now rejects an
  item amount or total that rounds to zero minor units (for example
  `0.0000000005` USD) with `CapitalError::InvalidInvoice`; such items
  previously passed as 0 minor units. The mutation campaign added tests across
  the crate, and the Stripe subscription fixture test now fails within 10
  seconds instead of hanging.

### OpenSSF Silver evidence

Adds a security assurance case, release verification steps in `SECURITY.md`,
a pull-request check that crate archives are reproducible, and the Silver
evidence guide.

## [13.0.0-alpha.1] - 2026-10-11

First v13 prerelease, for evaluation. Stable applications should stay on 12.x.
Every v13 package is a prerelease and may change in any alpha, beta or release
candidate; the [maturity tiers](https://github.com/Rullst/Rullst/blob/main/docs/src/maturity.md)
apply from `13.0.0`. Breaking changes and upgrade steps are in the
[v13 migration guide](https://github.com/Rullst/Rullst/blob/main/docs/src/migration-v13.md).

**New in 13.0:** `cargo rullst audit --report` (static OWASP ASVS 5.0.0 Level 1
evidence), offline security tests in every generated starter, fewer WAF false
positives, `cargo rullst footprint`, cached static assets and an optimized
release profile in new projects, opt-in deferrable jobs, a possible-N+1 panel in
`cargo rullst dash`, `cargo rullst add`, `ai fix` and `ai review`, HTML
snapshots, `llms.txt` and the "Zero to a complete app" tutorial. The toolchain
is Rust 1.99.0; the MSRV stays 1.96.

**Breaking:** `rullst-mail` keeps Resend, AWS SES, SendPulse and SMTP;
`rullst-capital` keeps Stripe and InfinitePay. The other transports, gateways,
payouts and NFS-e were removed and remain in 12.x; `cargo rullst upgrade`
reports them as `V13-MAIL-REMOVED` and `V13-CAPITAL-REMOVED`.

**Experimental:** `rullst-iot`, `rullst-privacy`, `rullst-supervision`,
`rullst-media`, `rullst-labs`, the InfinitePay adapter and the Omni iOS,
Foundry, Nix, Buildah, gRPC and IoT generators.

The full changelog groups the entries by change, roughly newest first. Where
they differ, the later change wins: for example, the Paddle candidates were removed
with the other Capital adapters.

### Known limitations

- No security-support commitment for v13 prereleases yet; see `SECURITY.md`.
  Pin an exact version (`=13.0.0-alpha.1`) and read the changelog before you
  upgrade.
- Experimental packages have documented gaps: IoT is not validated on physical
  hardware and has no network transport; Privacy has no live age provider or
  verified guardianship; Media is not validated against real Bunny Stream, CDN
  or S3-compatible accounts (the `s3` adapter only against the offline mock).
  Labs never executes learner code; you bring your own runner.
- `audit --report` is a bounded static check, not a certification: most ASVS
  Level 1 requirements are reported as `NOT EVALUATED`.
- ORM: `Schema` has no UNIQUE, index, foreign-key or date/time column helpers,
  and `timestamps()` creates `TEXT` columns; write such DDL with `Orm::raw`.
  Generated inserts send every field, so database column defaults do not apply.
- `footprint` reads Linux `/proc`; energy comes from RAPL or is a labelled
  estimate, and anything else is `NOT MEASURED`. Deferrable jobs ship no network
  carbon source and make no emissions claim. The N+1 panel does not attribute
  raw statements or spawned work. The distroless image size is not yet measured.
- Login cookies cannot be revoked. `make_login_cookie` sets a stateless
  `rullst_session` cookie valid for 30 days: logout only clears the browser's
  copy, a copied cookie keeps working until it expires, and a password reset
  does not end other sessions. Only rotating `APP_KEY` does, for every user.
  Server-side sessions need `SqlRecoveryStore`.
- Rullst has a sole maintainer, with a successor arrangement in `GOVERNANCE.md`.
- The WAF runs only in staging and production. It inspects every text, JSON,
  XML and form body (refusing one over 1 MiB), the query string and each
  cookie, with no per-route exemption, and does not inspect
  `multipart/form-data` bodies.
- `html!` returns a `String`, so a fragment built by another `html!` call must
  be wrapped in `RawHtml` to be inserted as markup.
- The server never applies migrations; run `db:migrate` on each deploy.
- The scheduler evaluates cron expressions in UTC only.
- Nexus supports single-column primary keys only, and HTTP Basic Auth is its
  only production access policy.
- Studio runs only in debug builds and on loopback.
- A Turso-primary project cannot use `Schema`, `artisan!`, `Server::with_db`,
  Nexus or Studio's database pages, and `#[derive(Orm)]` with
  `#[orm(backend = "turso")]` generates only the separate `TursoModel` API
  (no SQLx query builder, relations, hooks or scopes). Turso is the primary
  database of the Blank starter only.
- The generated `Dockerfile` has no dependency cache layer, so a cold image
  build compiles every dependency (10 to 25 minutes on small machines).
- There is no translation (i18n) API and no multipart upload extractor.

### Focused mutation testing

- 29 critical v13 files (about 1,620 mutants) now have no surviving mutant
  besides 17 documented equivalents; targeted `mutants.yml` runs are bounded
  (per-mutant timeouts, `test_scope=lib`, memory cap). See `WORKFLOWS.md`.

### Upgrade rehearsal from 12.3.0

- `cargo rullst upgrade` repeats the removed-API guidance when its gate fails
  and locates Lemon Squeezy billing settings; Blank, Blog, SaaS and LMS starters
  made with 12.3.0 upgrade to this release (see tutorial 36).

### Release notes link to the full changelog

- GitHub release pages now show the version section's introduction and "Known
  limitations" with a link to the full CHANGELOG section at the tag, instead of
  the whole section (`.github/render-release-notes.py`, tested by
  `.github/test-render-release-notes.py`).

### Generated evidence no longer committed

- The stale repository copies of `SECURITY_COMPLIANCE.md` and
  `sbom-cyclonedx.json` (generated on 2026-09-08 at the repository root, where the
  unsafe-code scan could not run) are removed and ignored. Each release still
  generates both from its exact source and attaches them as release evidence;
  `AUDIT.md` now points there.

### Governance: successor maintainer

- `GOVERNANCE.md` records the continuity arrangement established and verified on
  8 October 2026: [stevi001](https://github.com/stevi001) is the successor
  maintainer, with organization ownership (2FA), release approval in the
  `crates-io` environment, ownership of every published crate and recovery of
  the security inbox. `docs/successor.md` and the OpenSSF Scorecard notes are
  updated; a Silver badge is not claimed until granted.

### AI error fixes and reviews

- The development error page now shows a copyable `cargo rullst ai fix <error-id>`
  command instead of a dead autofix button, and makes no network request. The
  console keeps a bounded, expiring panic context (message, location, project
  backtrace frames, method and path; no headers, cookies or bodies) that only
  direct loopback requests can read at `GET /_rullst/errors/{id}`.
  `POST /_rullst/autofix` now answers `410 Gone` with that command.
- `cargo rullst ai fix` reads that context from loopback only and fixes the
  panic through the reviewed session (diff, confirmation, git checkpoint,
  `cargo check`).
- The new read-only `cargo rullst ai review` reviews the working tree,
  `--staged` or `--base <ref>` diff: protected and binary files are left out,
  secrets are redacted with the audit report's patterns, and the size is
  capped. It reports findings with file:line, severity and a suggested fix as
  text or `rullst.ai-review.v1` JSON, with a deterministic offline review for CI.

### Cross-platform fixes (Windows and macOS)

- Text files are now checked out with LF on every platform (`.gitattributes`),
  so Windows checkouts no longer embed CRLF into generated projects.
- On Windows, the development panic console, `audit` findings (and the
  compliance report built from them) and generator refusals (`make:k8s`,
  `dockerize` and the other overwrite guards) name files with `/` separators.
- `make:age-gate` and `make:privacy` resolve the project directory before their
  symlink guard, so projects behind a symlinked parent (macOS `/var`) or a
  Windows junction are accepted; a symlink inside the project is still refused.
- Test isolation: the AI-checkpoint test no longer depends on a global
  `core.autocrlf`, the CLI behaviour tests use an isolated HOME, and the
  `cargo rullst dev` cleanup tests check orphaned processes with `ps`, which
  also works on macOS.

### Labs and Media candidates

- `rullst-labs` is now in the 13.0 release inventory and ships as
  `13.0.0-alpha.1`. It contains only exercise, authorization, job and grading
  contracts; applications still bring their own runner, and Labs never
  executes learner code.
- `rullst-media` gains an experimental opt-in `s3` feature for AWS S3,
  Cloudflare R2 and MinIO. It stores and serves the original video without
  transcoding. Uploads are presigned PUTs from `MediaService::upload_declared`,
  bound to a server-generated key, the declared content type and the exact
  size; playback is a presigned GET via `PlaybackKind::Original`. Both expire
  within 900 seconds and are issued only after the host's scoped
  authorization, and a HEAD confirms size and type before an asset becomes
  ready. Signing reuses the `aws-sigv4` signer that core uses. Bunny upload
  grants now also serialize `"protocol": "Tus"`. Validated against the offline
  mock only; provider interoperability is not yet validated.

### Successor maintainer checklist

- Add `docs/successor.md`: the access a successor maintainer needs (organization
  ownership, release approval, crates.io ownership of every published crate,
  security inbox recovery), the private recovery document, a verification
  drill and the public record for GOVERNANCE.md. Continuity is still not
  established; GOVERNANCE.md links the checklist.

### Mail: Resend, AWS SES, SendPulse and SMTP

- `rullst-mail` now ships the Resend, AWS SES, SendPulse and SMTP transports
  plus the log, memory and offline mock drivers. The SendGrid, Postmark,
  Mailjet, Mailtrap and Azure Communication Services transports
  (`SendGridDriver`, `PostmarkDriver`, `MailjetDriver`, `MailtrapDriver`,
  `AzureCommunicationDriver` and the `Azure*` credential types), their
  `MAIL_DRIVER` values and their settings were removed; they remain in 12.x.
- A `MAIL_DRIVER` or `[mail] driver` naming a removed transport now fails with
  `MailError::ConfigError` naming the driver and the migration row, without
  falling back. Jobs queued by 12.x are delivered by the configured driver;
  suppression rows and observations stay readable.
- Other providers implement `MailDriver`; see "Writing your own mail
  transport" (`docs/src/mail-custom-transport.md`) and the offline
  `custom_transport` example. `cargo rullst upgrade` reports removed names and
  settings as `V13-MAIL-REMOVED`.

### Capital: provider-neutral base, Stripe and InfinitePay

- `rullst-capital` now ships a provider-neutral base with Stripe (supported) and
  InfinitePay (experimental). The Paddle, Lemon Squeezy, Polar, Razorpay,
  Mercado Pago, Alipay, Coinbase Commerce, PicPay and Wise adapters, the payout
  contracts, and the NFS-e module (`nfse`/`capital-nfse` features,
  `Invoice::to_dps`, `CapitalError::FiscalError`) were removed. NFS-e may
  return as a separate product.
- `make:billing` generates Stripe only and `make:mail-invoice` generates a
  receipt-only `PaymentReceiptEmail`.
- Other gateways implement `BillingProvider`; see "Writing your own payment
  provider" (`docs/src/capital-custom-provider.md`) and the offline
  `custom_provider` example. `cargo rullst upgrade` reports removed names as
  `V13-CAPITAL-REMOVED`.

### Rust 1.99.0 toolchain

- The repository toolchain and the stable-pinned workflows move from Rust 1.98.1
  to 1.99.0. Projects generated by `cargo rullst new` build their Docker image
  from `rust:1.99.0-slim-bookworm`. The Rust 1.96 MSRV is unchanged. Verus keeps
  its own verifier-compatible 1.98.1 toolchain and Kani its isolated nightly.

### Generated security tests, Blank JSON API machine endpoint and external audit kit

- `cargo rullst new` writes `src/security_tests.rs` for every starter: `cargo test`
  checks offline, against the project's own `router()` behind the staging/production
  baseline, the security headers, CSRF (refused without the token, accepted with it)
  and the WAF (an injection probe refused, ordinary prose accepted); SaaS and LMS add
  the sign-in rate limit, LMS its lesson owner check. Generated `main.rs` files now
  build their router in `fn router()`.
- The Blank JSON API starter ships `POST /api/messages` as a bearer machine endpoint
  (`Server::with_machine_endpoints`, `API_TOKEN` generated in `.env`), so JSON clients
  no longer hit the baseline's CSRF 403 in staging and production; CSRF stays on for
  every other route.
- `cargo rullst audit`, `audit --report` and `audit --sbom` use the workspace root's
  `Cargo.lock` in a workspace member instead of failing the dependency check.
- `RaspSecurityLayer` matches `| sh` only at a word boundary and `; cat` only before a
  path-like argument, so "| shopping" and "dogs; cat food" are no longer refused.
- New external audit kit (`docs/src/external-audit-kit.md`) for third-party reviewers;
  the blog showcase labels its two placeholder-only inputs.

### Green defaults: static caching, release profile, smaller runtime image

- The standard `/static` mount now sets its own `Cache-Control`: content-hashed
  file names (`app.3f9a2c1b.css`) get `public, max-age=31536000, immutable`,
  other static files get `no-cache` with `ETag`/`Last-Modified` revalidation
  (`304`), and errors and dynamic responses keep `no-store`.
- `cargo rullst new` writes `[profile.release]` with `lto = "thin"`,
  `codegen-units = 1` and `strip = "symbols"` (`panic` stays `unwind`). On the
  Blank starter (Rust 1.98.1, two cold builds per profile, 2 build jobs) the
  release binary went from 13,966,600 to 7,776,880 bytes and the build from
  6:17 to about 5:19; see "Measured release defaults" in the green roadmap.
- Generated Dockerfiles use a `gcr.io/distroless/cc-debian12:nonroot` runtime
  stage (no shell; still UID/GID 10001 and a writable `/app/data`). Existing
  Dockerfiles are not replaced; image size is not yet measured.
- `cargo rullst doctor` adds a `toolchain.linker` warning on Linux targets
  without a fast linker configured (x86_64 already links with rustc's LLD),
  with the `.cargo/config.toml` snippet.

### `cargo rullst footprint`

- New in 13.0: `cargo rullst footprint` builds and starts the release binary in
  production mode on a free loopback port, or measures an already running
  loopback `--url`. It runs a bounded closed-loop load (`--path`, `--duration`,
  `--concurrency`) and reports requests/s, latency p50/p95/p99, errors, process
  CPU time and peak/idle RSS from Linux `/proc`, binary size, and the local
  Docker image size.
- Energy is measured from readable RAPL package counters (whole package,
  includes other processes) or estimated as CPU time × `--cpu-watts` and
  labelled as an estimate. A Software Carbon Intensity figure (ISO/IEC
  21031:2024) is computed only from a user-provided `--grid-intensity` and
  optional `--embodied`; nothing is fetched from the network. Unavailable
  values are `NOT MEASURED` with the reason, and `--json` emits
  `rullst.cli-footprint.v1`. See `docs/src/footprint.md`.

### Carbon-aware deferrable jobs and dash N+1 warnings (opt-in)

- `Queue::dispatch_deferred` places deferrable work (reports, exports,
  re-indexing) at the start of the next allowed daily `TimeWindow`, never after
  its `run_by` deadline, and at the deadline when no window opens in time.
  `Queue::dispatch_deferred_with` uses a `CarbonAwarePlanner` to place it in the
  lowest-value slot reported by an application-provided `CarbonIntensitySource`,
  falling back to the window rule when the source fails or times out.
  `Scheduler::deferrable_task` defers cron ticks into windows. Placement reuses
  `dispatch_at`, so there is no schema change and 12.x rows keep working. Core
  ships no network source; `FixedIntensitySource` is a deterministic one for
  tests. Rullst measures nothing here and makes no emissions claim.
- `cargo rullst dash` shows a POSSIBLE N+1 QUERIES panel when one request
  repeats the same ORM operation at least three times (the Studio threshold,
  now shared through `rullst_core::query_patterns`), with the route, operation
  fingerprint, count, a hint and a docs link. The development telemetry gains
  request-correlated repetition fields; older applications show which
  telemetry is missing.

### llms.txt and a "Zero to a complete app" tutorial

- The Pages build now publishes `llms.txt` and `llms-full.txt` at the site root,
  generated from `docs/src/SUMMARY.md` by `.github/generate-llms-txt.py` and
  checked by `.github/test-llms-txt.py` (order, links to built pages, no raw
  includes or comments, size, determinism).
- A new "Zero to a complete app" tutorial takes a SaaS-starter app from install
  through a model and migration, HTMX CRUD with validation, owner-only routes,
  tests, `cargo rullst audit --report` (new in 13.0), `dev` and a production
  build. Its code is the code that was run, and a cargo-rullst unit test parses
  every command it shows against the CLI.

### `cargo rullst add`, HTML snapshots and generator fixes

- New `cargo rullst add <mail|auth|ai|nexus|studio>` enables a facade capability
  in an existing project: it turns on the `rullst` feature with a
  comment-preserving `Cargo.toml` edit, appends placeholder or `mock_*`
  variables to `.env.example`, prints the wiring code instead of editing
  source, changes nothing on a second run and previews its diff with
  `--dry-run`.
- `cargo rullst new` now initializes a Git repository like `cargo new`
  (`--vcs none` skips it). Generated projects declare `validator` 0.21 so
  `#[derive(rullst::Validate)]` DTOs compile, and `make:model` no longer emits
  unused `RullstModel`/`sqlx` imports.
- `rullst::testing::assert_html_snapshot!` adds file-backed snapshots of
  rendered HTML with whitespace normalisation, optional `{NONCE}`/`{CSRF_TOKEN}`
  masking, `RULLST_UPDATE_SNAPSHOTS=1` updates and compact line diffs.

### Security report: `cargo rullst audit --report`

- `cargo rullst audit --report [md|html|json]` (new in 13.0) writes
  `SECURITY_REPORT.md`, `.html` or `.json` (or `--output <path>`). The checks
  are static and bounded: security headers and CSP, CSRF, cookie attributes,
  rate limiting on credential routes, committed secrets in Git-tracked files
  (shown only as redacted previews), the existing `cargo audit` step with its
  exceptions, and the IDOR scanner.
- The report adds a personal-data inventory and WCAG-related accessibility
  heuristics. Each check reports an evidence status mapped to OWASP ASVS 5.0.0
  Level 1, and the remaining Level 1 requirements are listed as `NOT EVALUATED`.
- The JSON schema is `rullst.cli-audit-report.v1`. The command exits 1 on
  `FINDINGS` or `ERROR`. It is evidence for a reviewer, not a certification.
  Existing `audit` flags are unchanged.

### Core security baseline: fewer WAF false positives, inner header layers win

- The Core WAF (`waf_middleware`, mounted by `Server` in staging and production)
  now matches injection structure instead of SQL and shell keywords, so ordinary
  text such as "Please select an option", "Delete my account" or "curl the API
  with your token" is no longer rejected with 403. Quote breakouts, chained
  statements, `union select`, SQL probe functions and shell metacharacters
  before a command name are still refused, also across `/* */` comments, and
  JSON bodies are inspected key by key after decoding.
- `headers_middleware` now adds each security header only when the response
  has none, and leaves every security header to an inner `SecureHeadersLayer`,
  which marks its responses with the new `rullst::security::SecurityHeadersApplied`.
  Explicit application values and `SecureHeadersConfig` omissions therefore win
  over the baseline; `Cache-Control: no-store` and the shared CSP nonce are
  unchanged.

### Dependency security: hickory 0.26.3

- Lock `hickory-resolver`, `hickory-net` and `hickory-proto` 0.26.3 (from
  0.26.1), reached only through the optional MongoDB driver of `rullst-orm`.
  It resolves GHSA-5j98-2g5x-46v6, GHSA-6w6g-hm98-mhgm and GHSA-6f2x-v7q7-m7m5.
  `hickory-resolver` 0.26.2 does not compile against `hickory-net` 0.26.1 even
  though its manifest allows it; 0.26.3 requires matching versions, so the
  three move together. Lockfile-only change; no manifest or API change.

### Maturity tiers and security layer guide

- New [maturity page](docs/src/maturity.md): every crate is Core, Extension or
  Experimental, with what each tier promises; the README and `AGENTS.md` crate
  tables and the CLI reference show the tier, and CLI generators are labelled
  supported (Omni desktop/Android) or experimental (Omni iOS, Foundry, Nix,
  Buildah, gRPC, IoT).
- New [security layer guide](docs/src/security-layers.md): what each Core and
  `rullst-security` layer inspects, the recommended production stack, what each
  layer does not protect against, and what blueprints mount by default.
  `rullst-security` docs now state risk, mechanism and limits instead of
  guarantees the code does not give.
- `rullst-supervision` documents responsible use (consented, transparent
  scenarios; no covert mode), `rullst-iot` documents which modules are working
  implementations and which are models or fixtures, and the self-hosted
  gateway (M39) is abandoned in favour of generated Caddy/nginx configuration.

### Documentation and CLI help review

- The book, crate READMEs, `AGENTS.md`, the spec and the `cargo rullst ai`
  primer were checked against the code. The CLI reference documents every
  command, including `academy:doctor`, and the real `db:*`, `studio`, `pkg`
  and `update` behaviour; feature tables, counts, admission statuses and the
  removed Academy, supervision generator and Labs runner pieces are corrected.
- CLI help no longer mentions a `RullstPackage` trait or "v12" in the
  `--hot-reload` error, and `make:billing` names Stripe and Paddle.
- Remove two orphaned supervision browser scripts that drove the removed
  generator, and drop its path from the quality-scorecard evidence.
- Fix the `rullst-iot` test that called `to_string` without `ToString` in
  `no_std` builds, and mount the generated live component in the SaaS smoke
  so the strict build no longer rejects it as unused.

### `cargo rullst ai` review fixes

- `inspect` accepts only routes, models or schema, so the assistant can no
  longer read `.env`, keys or files outside the project through it.
- `db:migrate` resolves the environment with the Server's precedence; command
  values and path-valued flags follow the path policy; Windows 8.3 aliases and
  HFS+-ignored names are refused; tests, targets and proc-macro code are
  flagged in review.
- Long answers no longer hit the 4,096-chunk limit, failed requests keep
  attachments and results without replaying the goal, new files follow the
  umask, commands finish when they exit and on Unix stop their whole process
  group with Ctrl+C forwarded, the display filter stays linear, usage totals
  keep total-only counts, and masked personal data is announced and flagged
  when written back.
- `rullst-ai`: the image-beacon guardrail reads CR/CRLF and whitespace-only
  lines as CommonMark does, honours escaped brackets in labels and case-folds
  the shortcut fallback of an invalid inline image; OpenAI-compatible streams
  reject `finish_reason` `length`/`content_filter`.

### Dashboard and CLI UX review fixes

- `cargo rullst dash` counts panics and the responses of the security,
  lifecycle and traffic layers, counts ORM operations inside
  `chunk`/`chunk_by_id` handlers individually, marks first-poll percentiles as
  sampled, measures its layout thresholds on the terminal, shows metrics only
  from the process the supervisor started, and refuses `r` while a migration
  or rebuild runs. The `/_rullst/dev-telemetry` endpoint refuses HTTP/1.0 and
  proxy-forwarded requests.
- Failed home-menu and palette commands are reported once and keep their exit
  status. Error reports mask every `*_KEY` value, quoted JSON/`Debug` keys,
  connection-string passwords containing `@` and Stripe secrets, and redact
  before truncating.
- `doctor` detects Kani without running its first-time setup, a non-UTF-8
  argument is a usage error (exit 2) instead of a panic, `new` refuses an
  invalid flag name before the first question, and choice screens fit short
  terminals.

### Direct 12.x → 13 upgrade parity

- Generated Redis model hashes of models without a tenant scope read the 12.x
  key `orm:<table>:<id>` while the namespaced hash is missing and move it on
  their next write; tenant models keep ignoring the shared key and have a
  documented one-time migration.
- The v13 migration guide covers 12.x data and rolling-deployment changes:
  queued mail attachments (upgrade workers before producers), MySQL/MariaDB
  outbox, chat-memory and audit tables, protected ORM values and
  `SecretString` serialization, audit log lines, unindexed 12.x Redis queue
  failures, tenant cache keys, feature bucket reassignment, and the
  generated-file fixes for projects from the 12.0 CLI.
- `rullst-upgrade-rules-v4` reports these as review findings, including the
  MSVC `/DEBUG:FASTLINK` flag, ignored `Cargo.lock` and unlocked Docker builds
  of projects generated by the 12.0 CLI (98 rules); the 12.0.0 and 12.1.2
  Blank and Blog starters upgrade to 13 without source edits.

### Assisted v12 → v13 upgrade

- `cargo rullst upgrade` reports v12 → v13 source findings
  (`rullst-upgrade-rules-v4`, 98 `syn`-based rules over sources, manifests and
  generated files) as MUST-CHANGE or REVIEW with `file:line` and the matching
  [v13 migration guide](docs/src/migration-v13.md) row. The
  `rullst.upgrade-plan.v1` JSON gains `kind`, `migration_row`,
  `migration_url`, `finding_counts`, `unscanned_sources` and
  `migration_guide`.
- New `cargo rullst ai upgrade` proposes reviewed fixes for those findings
  (diff, confirmation, git checkpoint, `cargo check`), grounded only in the
  migration rows the findings reference.
- `update project` refuses only must-change findings, and AI checkpoints no
  longer fail when `target/` is gitignored.

### `cargo rullst new` wizard and `cargo rullst tour`

- `cargo rullst new` runs an interactive wizard in a terminal: blueprint
  descriptions with file-tree previews from the real generators, database and
  optional-feature questions, and a review of the files and commands with
  create, back and cancel. Profile flags skip their questions and no longer
  need `--default`, and `new` never prompts without a terminal.
- `new --dry-run` previews a project without writing it, and creation ends
  with numbered next steps to the welcome page.
- New `cargo rullst tour`: an offline, skippable walkthrough of the main
  commands with optional read-only examples.

### CLI errors, doctor, completions and command palette

- Every CLI failure renders as one friendly report (title, what happened, how
  to fix, docs link) with secrets masked; `-v`/`--verbose` shows the causes.
  Unknown commands exit with status 2 and "did you mean" suggestions.
- `cargo rullst doctor` groups toolchain, project, config, database,
  migration, security and disk checks with fixes and docs links, adds `--json`
  (`rullst.cli-doctor.v1`) and exits 1 when a check fails.
- New `completions <shell>` and `info [--json]` commands, `--json` for
  `inspect routes` and `audit`, a fuzzy "Search All Commands" palette in the
  home menu, and next-step hints after generators.

### Live metrics in `cargo rullst dash`

- `cargo rullst dash` shows live requests/s, p50/p95 latency with a
  sparkline, 5xx errors, recent requests and, when the app reports them, ORM
  query and queue figures. They come from a loopback-only
  `/_rullst/dev-telemetry` endpoint that Rullst Core serves only in supervised
  debug Development processes and that never records bodies, headers, cookies,
  query strings or SQL; otherwise the dash shows a "telemetry not available"
  panel with enabling steps.
- `r` restarts the app, `?` opens help, `Server::with_dev_queue` reports queue
  depth, `cargo rullst dev` prints a one-line dash hint, and the dash log panes
  keep their newest wrapped lines visible.

### `cargo rullst ai` terminal assistant and `rullst-ai` usage and streaming

- `cargo rullst ai` is a terminal assistant that knows Rullst and the current
  project. `cargo rullst ai connect` stores a provider (OpenAI, Anthropic,
  Gemini, DeepSeek, Ollama or a local OpenAI-compatible server such as LM
  Studio, llama.cpp, vLLM, LocalAI or Jan) in a private user-level credentials
  file; environment variables take precedence.
- `cargo rullst ai` and `cargo rullst ai "<goal>"` answer through `rullst-ai`'s
  guarded clients and may propose only reviewed actions: file writes inside the
  project, allowlisted `cargo rullst` scaffolds and diagnostics, `cargo
  check`/`cargo test`, `cargo rullst new` outside a project and development
  `db:migrate`. Each action is shown as a diff or exact command and confirmed;
  a git checkpoint under `refs/rullst/ai-checkpoints/` precedes the first
  change, non-interactive runs only print the plan, and a deterministic
  offline assistant answers when no key is configured.
- Reported token usage is shown per answer and per session; a cost estimate
  appears only at prices the user configures (Rullst ships no price table).
- `rullst-ai` reports provider token usage (`TokenUsage`, `chat_with_usage`,
  `StreamSummary::usage`) and streams Anthropic and Gemini natively; Gemini
  rejects truncated or withheld replies. The image-beacon guardrail follows
  CommonMark for code and unmatched references, so Rust such as `vec![x]` next
  to a link is no longer blocked.

### Facade and examples second-round fixes

- The blog showcase registers `Post` with Nexus as tenant-scoped
  (`nexus_tenant_column`), so `/nexus` lists and changes only the request
  tenant's posts and never accepts a submitted `tenant_id`; its pricing,
  billing and checkout pages read provider credential presence once at start-up
  instead of re-reading `.env` on every request.
- The feature matrix lists the umbrella defaults correctly (`orm`,
  `drivers-all`, `queue-sqlite`), states that `orm` alone selects no SQLx
  driver and documents every umbrella feature; `check-feature-boundaries.sh`
  keeps that table in step with `rullst/Cargo.toml`.
- The facade server test asserts the real production stack (secure headers,
  CSRF, WAF), and the empty `jules_tests` were removed.

### CLI opening and context-aware home

- `cargo rullst` without a subcommand opens with the v13 wordmark (24-bit or
  256-colour gradient, a short animation on the first run of each day that any
  key skips) and the slogan `SECURE, FAST AND AI-NATIVE RUST FRAMEWORK`.
- Inside a Rullst project the home summarizes the package, `rullst` features,
  database type and source, migration files and Git branch, and leads with
  dev, dash, scaffolding, database, doctor and deploy. Outside a project it
  leads with project creation and the docs.
- `NO_COLOR`, `RULLST_REDUCED_MOTION`, `CI`, `TERM=dumb` and non-TTY streams
  get static or plain output; non-interactive runs print the equivalent
  commands and exit 0 instead of failing at the first prompt.

### LMS starter replaces the complete Academy scaffold

- `--blueprint lms` and the wizard generate the small LMS starter (catalog,
  modules, lessons, accessible player, enrollment, owner-bound progress, login
  and a Nexus admin); the complete Academy scaffold, its `--lms-modules`
  profiles and about 20,000 lines of templates are removed.
- Remove `make:supervision`, which targeted that scaffold; `make:privacy` and
  `make:age-gate` keep their SaaS target. Retire tutorials 46 and 47 and move
  the threat model to TM-13.0: `ACADEMY-02` maps to the starter's owner-boundary
  test and the removed Academy capabilities are recorded as retired.

### LMS starter hot reload

- The LMS starter generator can emit the reloadable `src/lib.rs` router
  library and a `src/main.rs` that loads it when `HOT_RELOAD` is set, matching
  the other blueprints. This layout is exercised by the generated-project
  tests; `cargo rullst new` still rejects `--hot-reload` for every blueprint,
  and `cargo rullst dev` reloads by restarting the process.

### CLI upgrade catalog v3

- Retire pre-v12 source migrations from the v13 CLI. `cargo rullst upgrade` and
  project preparation accept Rullst 12 and 13 sources and direct older
  applications (v5/v6 and their v11-era ecosystem crates) to upgrade to v12 with
  the v12 CLI first. The source-marker rules, which applied only to those
  origins, are removed while the symlinked-source guard stays; reports keep an
  empty `source_findings` array. The catalog becomes `rullst-upgrade-rules-v3`,
  so earlier preparations must be prepared again.

### CLI error messages

- `cargo rullst` and `rullst` print a failed command's message instead of its
  internal debug form (for example `Error: NotRullstProject`) and exit with
  status 1.

### CLI consumer and configuration-error cleanup

- `make:age-gate` and `make:privacy` no longer generate the unreachable LMS
  multi-school path (school selector, `TenantContext` extraction, optional
  tenant, `?school=` URLs). The tenant is a generated constant from the
  now-required `--tenant-ref`, and generated privacy routes still answer 403 to
  any query string or `x-school-id` header.
- `cargo rullst dev` and `foundry:deploy` no longer echo configuration content
  in parse errors: a malformed `Rullst.toml` or `Foundry.toml` reports only the
  file, line and column, and a malformed `.env` reports only the entry number.

### Release provenance and governance

- Preserve the original signed Sigstore bundle as a release asset and verify all
  attested artifacts against the exact publisher, workflow, tag and commit.
- Document public branch protection evidence, sole-maintainer responsibilities,
  testing requirements and the remaining OpenSSF/continuity limitations.
- Run a fast Linux gate on pull requests to `main` and move the macOS/Windows
  matrix, CLI profiles, feature boundaries, threat-model minimum, coverage,
  SemVer and CodeQL to the post-merge push, a nightly full-matrix run and weekly
  schedules. `v12` pull requests and release admission keep the complete set.

### Core security review fixes

- `mask_pii` and `pii_masking_middleware` scan card-like digit runs in linear
  time. Before, a digit run longer than 19 digits (including `1 1 1 …` or
  `1-1-1…` patterns) was rescanned from every position, so about 1 MB of
  digits in a masked response could stall a Tokio worker. Masked output is
  unchanged.
- Tenant-bound cache keys, realtime channels and presence rooms encode `%` and
  `:` in the tenant segment (`%25`, `%3A`), so `("a", "b:c")` and
  `("a:b", "c")` no longer share a namespace. Tenant IDs without `:` or `%`
  keep their existing keys; cached entries for IDs containing `:` miss once
  after upgrade. Tenant IDs made only of dots are rejected, including by upload
  admission, and `TenantStorage` returns `StorageError::PathTraversal` unless
  the tenant ID is one normal path segment. Before, tenant `.` resolved into
  another tenant's storage root.

### Core final-review fixes

- `csrf_middleware` handles `HEAD` like `GET`, so form pages extracting
  `CsrfToken` answer HEAD instead of returning 500.
- The development hot-reload server enforces `Server::with_machine_endpoints`
  authentication.
- JSON PII masking decodes string escapes before masking, so `\uXXXX` escapes
  are never corrupted into invalid JSON.
- `Storage::url` for an R2 driver returns `Unsupported`, because R2's S3 API
  endpoint never serves anonymous reads.
- The memory cache sizes its expiry-sweep interval to the store, keeping the
  cleanup cost per operation constant.
- `MemoryFeatureDriver` no longer reports A/B-split flags as enabled for every
  user.

### Core state review fixes

- The legacy `live_ws_handler` limits incoming WebSocket frames and messages
  to 64 KiB (previously the 64 MiB transport default) and closes the session on
  larger ones before parsing JSON, so one client can no longer exhaust memory.
- The queue worker no longer cancels an in-flight `pop`, so a job claimed while
  another finished or during shutdown no longer sits in `processing` until
  stalled recovery. Graceful shutdown requeues such a claim.
- `BroadcastManager` no longer keeps channels without subscribers (publishing
  no longer creates one) and `PresenceTracker` removes empty rooms, fixing
  unbounded memory growth. A released channel name gets a new `Channel`.
- The Redis cache and queue drivers share one lazily opened multiplexed
  connection per driver and reconnect after failures, instead of opening a TCP
  connection per operation.
- `RateLimiter` keys IPv6 peers per /64 and caps its bucket map at 100,000
  keys, dropping refilled buckets and evicting the least recently used ones.
  Clients in one IPv6 /64 now share a limit.

### Core queue and cache hardening

- SQLite and Redis fence lease transitions on the claimed attempt number, so a
  stale worker can no longer complete, fail or requeue a job that was recovered
  and claimed again. New `QueueDriver::*_attempt` methods default to the
  unfenced behaviour for custom drivers.
- A worker without a handler for a job hands it back with a five-second delay
  instead of failing it, so mixed handler sets and rolling deploys no longer
  fail each other's jobs.
- Workers record a handler's own result when it finishes as a timeout or
  graceful shutdown is processed; a success is no longer failed as timed out or
  requeued.
- `WorkerHandle` and `SchedulerHandle` buffer at most 256 undrained errors;
  overflow is dropped, counted by the new `dropped_errors()` and logged.
- The Redis queue retains at most 10,000 failed jobs and 10,000 dead letters by
  default, evicting the oldest atomically (`RedisDriver::try_with_failure_retention`
  sets 1 to 100,000). The Redis driver also implements `list_all_jobs` (at most
  1,000 rows), `retry_failed_job` and `purge_failed_jobs`.
- `Cache::memory()` no longer panics on a TTL too large for the monotonic clock
  (such entries never expire), and expiry on read no longer deletes a value
  written concurrently.

### ORM derive final-review fixes

- `only_trashed()` on a model without soft deletes fails with `Validation`
  instead of treating every live row as trashed, so an "empty trash"
  `only_trashed().delete_all()` can no longer delete the whole table.
- Soft-delete `delete_all()` rejects `with_trashed()`/`only_trashed()` instead
  of resetting the deletion time of rows already trashed.
- The generated tenant and soft-delete predicates and the `chunk_by_id` cursor
  are qualified with the model's table, so lazy `belongs_to_many` loads and
  joins no longer fail with ambiguous columns.
- `chunk()`/`chunk_by_id()` (and `_with_tx`) honour an explicit `limit(n)` as
  a total cap and `offset(k)` as the start.
- Eager `belongs_to_many` keeps the related query's order.
- Relations keyed by nullable foreign keys (`Option<i32>`) compile and load,
  with `None` matching no row.
- Struct-level `#[sqlx(...)]` options other than `default` (for example
  `rename_all`) fail compilation instead of letting `FromRow` drift from the
  generated SQL.

### Portfolio blueprint escaping

- The generated portfolio page escapes CMS values and renders only `http(s)`
  URLs as links. Project, experience and skill fields were inserted as raw
  HTML, so anyone with Nexus write access could store script in the public
  page. The generated page ships a test for this contract. Previously
  generated applications are copied code and must apply the same change.
- The portfolio blueprint's generated files move into template files under
  `blueprints/portfolio/src/`; their output is otherwise unchanged.

### ORM runtime final-review fixes

- Remote Turso blob cells decode the unpadded base64 that libSQL server sends,
  and Turso `rollback_last` refuses migrations whose recorded digest changed.
- The Redis query-cache table index is a sorted set scored by entry expiry
  (keys move to `rullst:orm:cache:v4:`); expired members are pruned and no
  longer count toward the 10,000-key `PostCommit` cap.
- On PostgreSQL, `Schema::create` and `drop_if_exists` lower-case the quoted
  table name to match generated SQL.
- Pre-v12 `SecretString` ciphertext also decrypts through
  `RULLST_ENCRYPTION_KEYRING`.
- The offline Redis mock breaks score ties like `ZREVRANGE`, SQLite file
  preparation percent-decodes the DSN path, and auto-healing no longer suggests
  `CREATE TABLE` for constraint or "already exists" errors.
- New in v13: `deserialize_plaintext_secret` and
  `deserialize_optional_plaintext_secret` reject serde envelopes in client
  input, and `Migration::within_transaction()` applies a migration and its
  record atomically where the database supports transactional DDL.

### Storage, uploads and macro hardening

- `Storage::url` and `LocalDriver::url` percent-encode key segments, and the
  Local `Storage::url` returns `/storage/<key>` instead of the filesystem base
  path; serve the base directory at `/storage` to use it.
- PlainText upload admission denies any leading markup after whitespace,
  byte-order marks or zero-width characters, closing BOM, XML-prolog and
  comment bypasses of the active-text gate. Plain text that starts with a tag
  is now rejected too.
- The global `#[memoize]` store is bounded (4,096 entries, 32 MiB, 256 KiB per
  entry) with oldest-first eviction, and `#[memoize]` runs uncached while
  `#[island]` renders empty `data-props` instead of panicking when arguments
  cannot be serialized to JSON.
- `#[live_component]` dispatches only from the explicit `rullst_event`,
  `action` or `event` field; other payload keys and values no longer trigger
  handlers.
- `html!` renders `#` for dynamic URL attributes whose value is a `javascript:`
  or `vbscript:` URL, or a `data:` URL outside media elements.
- **Breaking:** `html!` rejects dynamic `on*` and `hx-on*` attribute values at
  compile time; attach data-driven handlers from a nonce'd script instead.

### Security crate review fixes

- `LoginGuard` keeps jailing when its failure or jail map is full: it evicts the
  least recently failed counter or the soonest-expiring jail instead of
  dropping the new identity, removes expired state on every call through
  time-ordered indexes, and emits `LOGIN_JAIL_TRIGGERED` only for a jail it
  created. Before, 100,000 failed logins for random usernames disabled the
  jail for real accounts.
- DLP response masking and `redact_secrets` run in linear time. A database URL
  password is searched only within the URL's host part (up to 2,048 bytes),
  and the last `@` there ends the credentials.
- Honeypot ban checks look up only the requesting peer instead of scanning
  every ban under the global lock. Expired bans are pruned in expiry order,
  and a full list evicts the soonest-expiring ban.
- `verify_totp_code` accepts a replayed code for about 90 seconds; its docs now
  explain how to reject reuse by storing the last accepted step. New
  `verify_totp_step` returns the matched step, and `verify_totp_step_after`
  rejects any step not newer than the last accepted one (RFC 6238 §5.2).
- Deserializing `SentinelObservation` applies `try_new` validation, and
  `ThreatClassifier::assess` no longer panics on a zero window or zero requests.
- The global `is_rate_limited` helper keeps a separate budget per key and
  policy, so a short-window caller no longer resets a longer policy's counter.
  Keys in `global_rate_limit_store()` now include the policy.

### Core runtime and storage review fixes

- Artisan `db:*` and `studio` pick the database exactly like `Server`: the
  process `DATABASE_URL`, then `./.env` (never overriding the process), then
  `[database].url` parsed as TOML. Database commands with no configured
  database, configuration errors and `Orm::init` failures exit with status 1
  instead of silently migrating `db.sqlite`, `rullst.db` or another database.
- `LocalDriver::put` replaces objects atomically (a unique same-directory
  temporary file, `sync_all`, then rename), so concurrent writers and readers
  see one complete version and a failed overwrite keeps the previous object.
- `#[memoize]` cache keys include the module path, function name and attribute
  location, so same-named functions in different modules, crates or `impl`
  blocks no longer share cached results.
- S3/R2 SigV4 request paths percent-encode the bucket and every key segment
  with AWS `UriEncode`, fixing `SignatureDoesNotMatch` for keys or tenant IDs
  that contain characters such as `:`, `=`, `+`, `(`, `)` or `$`.

### Core and Security range-response follow-ups

- Core PII masking replaces a `206 Partial Content` response that masking
  would change with a no-store `502`, instead of a 206 without
  `Content-Range`; clean ranges pass through unchanged.
- Core PII masking and `DlpResponseLayer` inspect `multipart/byteranges`
  responses part by part and withhold them with a no-store `502` when a
  textual part would be masked or the body cannot be read within bounds
  (256 parts, 8 KiB of headers per part).
- `DbFeatureDriver::enabled` is false for an A/B split flag, as in the Env,
  TOML and Memory drivers; a SQLite-backed contract test covers all four and
  now runs in CI.

### Trusted-proxy client resolution

- Add `rullst_core::security::TrustedProxyLayer` and
  `Server::trusted_proxies(TrustedProxyConfig)`, or `[security]`
  `trusted_proxies`, `trusted_proxy_header` and `trust_forwarded_proto` in
  `Rullst.toml`. Only a socket peer inside at most 64 validated networks may
  report the client, through `X-Forwarded-For` (default) or RFC 7239
  `Forwarded`, never both; `/0`, host bits and duplicates are rejected.
- The chain is walked right to left, examining at most 4 KiB and 32 entries,
  and text left of the client entry is never parsed. Missing or malformed
  chains keep the peer and log without header contents.
- On success `ConnectInfo` becomes the client IP with port 0, so the Core and
  Security rate limiters, honeypots, the error console and the Nexus lockout
  isolate clients behind a proxy without application middleware. A
  `ClientAddr` extension records the client, the original peer and the opt-in
  forwarded scheme.
- The layer is mounted outside the security baseline, lifecycle, Traffic
  Shield and rate limiter, and health probes keep their exemption behind it.
  The hot-reload server now also supplies `ConnectInfo`.
- Nexus Basic Auth accepts a trusted proxy's HTTPS report as TLS evidence, and
  `deploy:doctor` reviews configured networks (threat case `CORE-03`).

### Capital and Messaging final-review fixes

- MySQL/MariaDB quota tables compare tenant IDs, features and event keys
  case-sensitively (`ascii_bin`); legacy tables fail closed until the
  documented `ALTER TABLE` migration runs.
- Live Razorpay pause sends `pause_at: "now"` and checks that the response is
  the paused subscription; subscription IDs made only of dots are rejected; a
  zero tier allowance returns `LimitExceeded`; Wise's
  `waiting_recipient_input_to_proceed` state is accepted as in-flight
  (`WaitingRecipientInput`). The default webhook replay store's 10,000-proof,
  24-hour bound is documented.
- The ORM outbox relay scopes broker idempotency keys by stream, so streams
  sharing a topic no longer collide.
- Encrypted SQLite messaging startup verifies prior storage key bytes, not
  just IDs.
- Redis Streams delivers messages available at the same time in publication
  order (namespace format v2).

### Connect and messaging low-severity review fixes

- Connect: with `retry`, single-use token, device-poll and revocation POSTs are
  retried only on HTTP 429, never after timeouts, resets or 5xx.
- Connect: OAuth errors returned with HTTP 200 (GitHub token and device poll)
  are `ConnectError::ProviderApiError { code, message }`, so pollers can match
  `authorization_pending` and `slow_down`; code that matched the old `Token`
  text must switch variants.
- Connect: OIDC discovery accepts IdPs without `userinfo_endpoint`, and
  `OidcProvider::discover_with_client` routes discovery through an explicit
  proxy client.
- Connect: Discord profiles without an id are rejected, `ConnectUser`
  round-trips through serde, provider `email_verified` claims are parsed, OIDC
  spans no longer record the nonce and the SQLite token store rejects
  in-memory, `vfs` and `immutable` URLs.
- Messaging: durable SQLite rejects every in-memory spelling plus
  `vfs`/`immutable`, a plaintext reopen no longer loads all headers and
  `InMemoryBroker` samples time after taking its lock.
- Messaging webhooks and recurring publications: control records and bindings
  follow the primary storage key, the webhook binding layout no longer depends
  on serde_json features, configuration or keyring drift returns
  `Configuration`, one short lease no longer fails a claim batch and
  `retry_failed` reports a committed reset as success.

### Generated starter second-round fixes

- The SaaS `User.password_hash` is hidden from model JSON. SaaS, LMS and
  `make:auth` registration and generated billing rows store real UTC
  timestamps; registration counts the name and minimum password length like
  the form and keeps the 72-byte hashing maximum.
- The Blank home page probes one database row instead of the whole users
  table. Portfolio shows the first profile, or 404/503, instead of a
  hard-coded placeholder person.
- LMS progress saves claim their idempotency key first, so double submissions
  replay instead of returning 503, and lesson media/caption fields accept
  same-origin paths in Nexus.
- Blog `robots.txt`/`sitemap.xml` use absolute URLs from
  `RULLST_PUBLIC_ORIGIN` and list posts; Blog and ERP answer out-of-range
  pages with 404, and ERP text limits count like the browser form.
- `deploy --platform vps` pins its Caddy proxy and trusts it in `Rullst.toml`,
  so clients no longer share one rate-limit bucket.

### Generated starter low-severity fixes

- LMS progress idempotency keys are unique per learner, and ERP orders reserve
  stock atomically in one transaction and report 404/409/422/503 instead of
  redirecting.
- Blog and ERP page their reads and compute ERP totals in SQL instead of
  loading `Model::all()`, and every starter mounts `/health` and `/ready`.
- Blank and ERP pages declare `lang="en"`, and the LMS dashboard no longer
  mentions a demo school.
- Strict-database projects disable `rullst-orm`'s default drivers, and the
  interactive wizard keeps `--api`.
- `.dockerignore` mirrors `.gitignore`, the Kubernetes Ingress has a TLS
  section, and k8s and Buildah names are lowercase RFC 1123 labels.
- `cargo rullst dev` removes outdated `.br`/`.zst` siblings, and Omni prints
  and detects its launch line, streams the app's output and runs Cargo for its
  backend only in debug builds.

### Facade and examples low-severity fixes

- The `rullst` facade guards its native-only re-exports on wasm32, and the
  wasm matrix checks the default and generated-app feature sets.
- The blog showcase selects its database like `Server` and Artisan, scopes
  posts with fail-closed `tenant_column` and `TenantContext`, bounds story
  writes and listings, seeds without deleting visitor posts, and renders every
  page under the unrelaxed production CSP with same-origin, vendored HTMX and
  Pico.css assets.
- The blog's non-working Wasm island page, stale Tauri shell and Dioxus
  `omni-app` were removed, double HTML escaping was fixed and the examples
  guide no longer claims Tera.
- The SaaS example answers 422 for note bodies with control characters, and
  its membership command rejects dot-only tenants.

### CLI generator low-severity fixes

- `make:live`, `make:scalar` and `eject` import async-trait and Axum through the
  `rullst` facade, so they compile in generated projects; `eject` also applies
  the configured security baseline.
- `make:controller --api` extracts `Json` bodies, `generate:ts` supports axum
  0.8 `{id}`/`{*rest}` captures with URL encoding and scans `src/lib.rs`, and
  `generate:openapi` matches exact handler names.
- `make:model` and `make:migration` reject names that would corrupt module
  files, and `make:migration` no longer strips leading `m` characters.
- `make:migration:auto` reads `table_name` and qualified `Orm` derives, ignores
  framework tables and no longer writes comment-only migrations.
- `inspect schema` derives the ORM model schema.
- `foundry:deploy` stages uploads in a private per-app directory and verifies
  owner and SHA-256 before installing, and `foundry:init` always ignores a
  private (0600) `Foundry.toml`.
- `hook:install` accepts Git merge, revert and fixup subjects and refuses an
  overriding `core.hooksPath`.
- Generated workers no longer log payloads, and fixture billing no longer
  returns database error text.

### CLI audit and operations second-round fixes

- `audit --idor`/`--network` skip only the item each top-level `#[cfg(test)]`
  annotates instead of the rest of the file, check every route path on a line
  and across comment lines inside `.route(`, ignore guard names in comments and
  test items (evidence is crate-wide), and scan workspace member `src` trees
  from a package directory; four Studio row-mutation routes this surfaced are
  classified `admin`.
- `cargo rullst upgrade` refuses to downgrade requirements or the lockfile.
- `foundry:deploy` passes `PORT` and a loopback `HOST` to the service and
  uploads the executable Cargo actually built.
- `dev`/`dash` stop the application on SIGTERM/SIGHUP, `dev --ts-sync`
  regenerates the SDK after each rebuild, and process supervision uses
  `waitid` instead of `ps` outside Linux.
- `dockerize`/`generate:buildah` parse the package name, the dashboard audit
  requests Geiger only when installed, `pkg add` supports virtual workspaces,
  and project updates accept the SELinux label.

### CLI operations low-severity fixes

- Scaffold refreshes and `generate:diagram` no longer overwrite a hand-written
  `diagram.md`.
- `audit` no longer writes reports through symlinks, its source scans are
  bounded and no longer follow symlinks, `--network` fails when the `ss`
  listener inventory is unavailable, and the SBOM emits source-aware purls.
  Audit docs match the real report and SBOM.
- Invalid `pkg` invocations exit non-zero, `deploy` validates `--platform`
  before writing, and `make:k8s` and Fly manifests use RFC 1123 names.
- The dashboard's gRPC and model-introspection items collect their required
  arguments, and its tagline shows the installed version instead of "v12".
- `sync-badges` escapes prerelease versions and is no longer installed by
  `cargo install` (new `maintainer-tools` feature).

### CLI generator second-round fixes

- `generate:models` reads PostgreSQL 12+ and MySQL 8 metadata (cast and
  aliased columns) and reports bad metadata as an error instead of panicking.
- `make:migration:auto` derives column types from the Rust field type:
  new-table fields are `NOT NULL` unless `Option`, required columns added to
  existing tables get a typed default, and unmappable types are refused.
- `cargo rullst auth` and `make:mfa` use the `rullst::orm` facade and refuse
  projects without a migration runner.
- `inspect routes` no longer follows symlinks; `generate:ts` clients send
  `X-CSRF-Token` from the `rullst_csrf` cookie; `make:live`,
  `make:controller` and `make:middleware` validate names.
- Generated `.gitignore` files ignore DuckDB databases and SQLite journals,
  and `omni android|ios` no longer leaves the backend running when the Tauri
  CLI is missing.

### CLI generator and operations review fixes

- CLI generators no longer overwrite application files: `make:k8s`,
  `dockerize`, `nixify`, `generate:buildah`, `generate:models` and
  `cargo rullst auth` fail before writing when a target already exists, never
  write through a symlink, and `generate:models` adds to an existing `mod.rs`
  instead of replacing it.
- `make:model -m` and `make:resource` no longer add a second create-table
  migration, and `make:migration:auto` output compiles again.
- `cargo rullst auth` enables the `auth` feature, registers its modules and
  rejects Turso-primary projects.
- `make:mfa` keeps TOTP secrets on the server, ties them to the signed-in
  account and accepts each code only once.
- `deploy` exits non-zero when `flyctl deploy` or `railway up` fails, and
  `update project verify` keeps unrelated `Cargo.lock` pins.
- Project-copy commands ignore a project's `rust-toolchain` file.
- Foundry runs services as a dedicated sandboxed system user instead of root.

### Generated starter review fixes

- Blog, ERP and Portfolio migrations no longer use SQLite-only
  `datetime('now')`, and starter migrations that seed explicit ids advance
  their PostgreSQL sequences.
- SaaS, LMS, `make:auth` and SQLx `make:billing` index bounded `VARCHAR`
  columns, so they migrate on PostgreSQL, MySQL and MariaDB.
- The ERP dashboard requires the same administrator access as Nexus.
- LMS progress uses a fresh idempotency key per render, so later saves no
  longer return 409.
- Generated login and registration bound concurrent Argon2 work and
  rate-limit credential submissions per client.
- Blog and Portfolio pages keep their styling under the production CSP.
- The host-specific `.cargo/config.toml` linker selection is excluded from Git
  and Docker builds.

### Mail final-review fixes

- Attachment inspection classifies markup the way browsers parse it (root
  element after any prologue or DOCTYPE, namespace prefixes, SVG/XHTML
  namespace URIs including character-reference spellings, DTD entities,
  UTF-16), so namespaced SVG or XHTML labelled `application/xml` is rejected.
- The homograph check resolves links with WHATWG URL parsing (tab/newline
  removal, backslashes, `https:host`, scheme-relative, percent-encoded and
  A-label hosts), and click tracking checks each destination as one link.
- The `Mail` facade reuses its configured driver while settings are unchanged,
  so managed-identity tokens and connection pools are shared, and an invalid
  `MAIL_PORT` is a `ConfigError`.
- SES requests carry 7-bit ASCII addresses (IDNA A-labels, RFC 2047 sender
  names), and direct Resend schedules beyond 30 days fail before any request.
- Tracking tokens sign the bare recipient address, and the derived plain-text
  part keeps HTTP(S) link targets as `label <URL>`.

### CLI starter templates

- The Blog, SaaS and LMS starter sources live in template files under
  `cargo-rullst/src/blueprints/{blog,saas,lms}/` that mirror the generated
  project's layout, as Portfolio, ERP and Blank already do; their output is
  byte-identical (610 variants, 12,922 files compared).

### Large module splits

- Ten oversized production modules are split into focused submodules under the
  ~500-line target: rullst-auth `auth`, rullst-core `server::builder` and
  `resilience`, rullst-connect `extractors` and the Auth0 provider, rullst-orm
  `privacy` and pool placeholders, rullst-capital `webhook` and its SQL replay
  store, and rullst-messaging `model`. Public paths, signatures and behaviour
  are unchanged; the `TM-AUTH-01` evidence source now points to
  `rullst-auth/src/auth/tests.rs`.
### Project settings, queue previews and review follow-ups

- `rullst::config::project_setting` reads one application setting from the
  process environment and then `./.env`, without loading `.env` into the
  process. Nexus `basic_from_env` and generated billing code (`BILLING_*`) use
  it; Nexus reports a malformed or unreadable `.env` as
  `NexusBuildError::InvalidDotenv` and no longer depends on `dotenvy`.
- Generated billing treats the server's resolved environment, including
  `.env` and `[app].env`, as authoritative for production checks.
- `QueueDriver::list_job_previews` / `Queue::list_job_previews` return
  `QueuedJobPreview` rows whose payload and error SQLite and Redis cut to a
  byte budget in SQL or Lua; Studio's queue monitor loads at most 2 KiB per
  field.
- The threat-model release minimum includes CORE-03 and NEXUS-03, and its
  TENANT-04 evidence path is fixed.

### Education candidates final-review fixes

- `rullst-supervision` limits one learner (tenant and subject) to 4096
  unexpired events across sessions, or the store-wide event limit when lower,
  and adds `Limits::subject_events`.
- `rullst-media` maps SQLite lock and connection-pool timeouts to
  `MediaError::Busy` instead of `Storage`, and its upload module accepts a
  maximum-length grant when the browser clock is up to 300 seconds behind the
  server.
- `rullst-labs` adds the optional `StoreConfig::tenant_exercises` quota for
  shared stores. Its bring-your-own-runner controller example abandons and
  reconciles the attempt on clock and signing failures, and the controller
  contract says when withdrawn running jobs reach `cleanup_candidates`.

### Labs: bring your own runner

- The unpublished experimental `rullst-labs-runner` candidate (a Linux
  Rust-to-Wasm/Wasmi executor) was removed from the 13.0 workspace; its source
  remains in git history. Its isolation acceptance job, coverage measurement,
  Wasm fixture and helper scripts were removed, and release admission no longer
  requires "Isolated Labs acceptance (Linux)".
- `rullst-labs` is unchanged and still never executes learner code. The new
  controller contract (`docs/src/labs-runner-contract.md`) describes how an
  application-owned, separately deployed runner claims leased jobs, reports
  Ed25519-signed receipts and handles cancellation, recovery and retention, and
  the non-executing `byo_runner_controller` example demonstrates that flow.
- The Labs boundary check rejects any runner crate and any workspace dependency
  on an execution engine.

### Core state low-severity review fixes

- SQLite queue claims follow due-time order, so due scheduled or handed-back
  jobs are no longer starved by later immediate jobs; `retry_failed_job` keeps
  the attempt counter so stale workers stay fenced; claims made without a
  lease are never recovered before `stalled_after`.
- Redis queue lease age uses Redis server time, and queue commands wait up to
  10 s for a reply instead of 500 ms.
- A job no worker can handle fails with `HandlerNotFound` at its 720th claim
  attempt, `dispatch`/`dispatch_at` reject empty or over-256-byte names, and
  `Worker::run` and `Scheduler::start` reject zero timeouts
  (`SchedulerError::InvalidConfiguration`).
- Redis cache: a zero TTL removes the key, and a TTL beyond Redis's range is
  stored without expiry, matching the memory driver.
- `PresenceTracker` counts connections per user, and `Channel::new` clamps
  capacity to 1–65,536.
- The Traffic Shield database probe gives up at `max_db_latency`, Live
  recovery no longer counts its own callback time as peer silence, and the
  legacy `init_telemetry` sends 64-span batches, honours the proxy variables
  and reports dropped batches.

### Nexus and Studio final-review fixes

- The Nexus list no longer sorts by hidden columns, and a search on a model
  without a visible text-like field lists no rows instead of every row.
- The debug loopback policies of Nexus, Studio and the Core error console
  accept IPv4-mapped loopback peers. Nexus accepts `Origin: null` only with
  `Sec-Fetch-Site: same-origin` and stamps `Referrer-Policy: same-origin` when
  the app sets none.
- Nexus validation errors are plain text, and the panel shows HTML error
  bodies as text. Required audit records the primary key an administrator
  entered on create. Local date-times are stored in the `CURRENT_TIMESTAMP`
  text form.
- The new `FieldKind::Integer { min, max }`, which `#[derive(Nexus)]` emits for
  Rust integer fields, rejects fractions and out-of-range values; `FieldKind`
  is now `#[non_exhaustive]`.
- AI assistant replies can no longer contain resource-loading elements such
  as `img`.
- Studio's table view marks values it cannot decode as `unreadable` instead of
  `NULL`.

### Core runtime low-severity review fixes

- Validated extractors return 413 or 415 for oversized or wrongly typed bodies,
  report nested errors as `address.zip` and `items[0].name`, and
  `ValidationError` formatting no longer includes submitted values.
- The development panic console shows the real panic location, works under the
  default nonce CSP without external fonts and shows details only to loopback
  clients on the hot-reload path too.
- TOML feature flags are read with a real TOML parser, users outside an A/B
  split get `"disabled"`, weight sums cannot overflow and a negative database
  rollout means 0%; `FeatureManager::overrides()` exposes the memory override
  layer.
- Security configuration rejects empty User-Agent blocklist entries and CORS
  origins a browser never sends, and `ReplicationError` and `Inject` failures
  no longer expose URLs or type paths.
- `HOST` accepts bare IPv6 and `localhost`, uptime starts at server start,
  `RullstConfig::environment()` matches the environment the Server enforces,
  and dev-reload polls are neither logged nor rate limited.
- Traffic Shield logs at most one line per second under overload, long
  rate-limit keys are stored as digests and `.zst` assets are never served as
  `application/octet-stream`.
- htmx headers keep non-ASCII text, Wasm RPC works without a CSRF cookie in
  development and marks 429/503/`Retry-After` responses retryable, and
  `render_page_with_lang` and `EdgeRequest::query` are new.
- `studio` exits 1 when its port is taken, and
  `error_console::handle_run_migrations` no longer reports a fake success.

### Connect and core second-pass review fixes

- Connect keeps a rotated refresh token when a refresh response is rejected or
  its profile or ID-token step fails; the new `ConnectError::RefreshIncomplete`
  carries the issued tokens.
- Connect requests JSON from the token endpoint on refresh, so GitHub refresh
  works, and X and basic-only OIDC providers authenticate token requests with
  HTTP Basic.
- `GoogleProvider::try_with_authorized_presenters` accepts native Android and
  iOS presenters in `verify_id_token`; `aud` must still be the server client ID.
- `/health` and `/ready` are exempt from the Server rate limiter and Traffic
  Shield, so a database incident no longer fails liveness probes.
- `Scheduler::task` uses POSIX weekday numbering (0 and 7 are Sunday) and the
  day-of-month OR day-of-week rule, evaluated in UTC. Numeric weekdays in
  existing schedules change meaning; messaging's durable schedules keep their
  documented numbering.
- Request-path console output no longer panics when stdout or stderr is
  closed.
- `DbFeatureDriver` caches missing and failed lookups for the TTL and serves the
  last known value on error.
- HTMX validation fragments are sent with 200 and
  `X-Rullst-Validation-Status`, so htmx swaps them; other clients keep 400/422.
- Queue workers record their own stalled-lease threshold with each claim
  (`QueueDriver::pop_with_lease`), and a job whose lease stalls 5 times fails
  instead of being requeued forever (`try_with_max_stalled_leases`).
- The Server logs scheduler task failures and no longer turns a past task
  failure into a failed shutdown.

### Core runtime hardening

- `ValidatedForm` and `ValidatedJson` no longer echo deserializer errors:
  extraction failures return a fixed message (the detail is logged at `debug`),
  and every value in the HTMX error fragment is HTML-escaped.
- `Server` mounts the panic console and `/_rullst/explain` and `/_rullst/autofix`
  only in debug builds running in Development, and the panic console shows
  details only to loopback peers.
- `Server::run` exits with status 1 for `db:*` commands when the application
  never called `rullst::artisan!`, instead of reporting success against an
  empty registry.
- `ws::WebSocket::recv` skips Ping and Pong frames, so client and proxy
  keepalives no longer end Live sessions.
- The edge emulator rejects oversized (413) or unreadable (400) bodies instead
  of passing an empty body, serves `/`, and binds 127.0.0.1 unless `HOST` or
  `RULLST_HOST` is set.
- Feature rollout buckets use a versioned, length-prefixed SHA-256 hash that is
  stable across toolchains; upgrading reassigns buckets once.
  `TomlFeatureDriver::reload` swaps flags atomically.
- Server-function failures for rejected envelopes echo the client
  `request_id`, so `rpc.version_unsupported` and `rpc.request_invalid` reach
  the caller.
- `zstd_static_middleware` honours `zstd;q=0`, probes only plain paths under
  `static/`, and sets `Content-Encoding` only on 2xx and 304 responses.
- Radar reads Linux RSS from `VmRSS` and scales CPU by the host CPU count.
- `Debug` for `DatabaseConfig`, `RullstConfig` and `db::ReplicationConfig`
  redacts database URLs and auth tokens.

### Security low-severity review fixes

- `AuditChain::try_resume` lets a restarted writer continue its persisted audit
  trail, and `StdoutAuditLogger` lines can no longer be forged through CR/LF
  in field values.
- RASP and the Core WAF inspect obs-text header values and the decoded request
  path (traversal only), and the WAF inspects cookies pair by pair, ending the
  lockout caused by cookies named `ls*`.
- CSWSH matches the HTTP/2 `:authority` and, when known, the request scheme;
  session fingerprints bind IPv4-mapped peers per /24.
- The AI firewall catches word joiners, bidi isolates and tag characters and
  attributes blocks to the peer; CEF export normalizes events and gives
  `XSS_SANITIZED` severity 7; DLP and log redaction cover `rediss://`,
  `apiKey` and JSON embedded in a string.
- Global rate-limit entries expire per policy, the Redis offline mock is
  bounded, sub-millisecond Redis windows are rejected and
  `generate_totp_at_counter` never returns `000000` for short secrets.
- Core CSRF accepts `_token` in multipart forms and honours the global
  `csrf_same_site`; machine bearer tokens need 8 distinct bytes.
- Subdomain tenant selection works over HTTP/2, ignores `www` and gains
  `TenantConfig::with_base_domain`; local `TenantStorage` refuses case-variant
  or trailing-dot aliases.
- PII masking keeps JSON numbers valid and leaves versioned CDN URLs and `@2x`
  asset names alone.

### Security and Connect final-review fixes

- `DlpResponseLayer` masks XML (`application/xml`, `+xml`), YAML and
  `application/javascript` responses, and withholds a `206 Partial Content`
  response that would need masking with a `no-store` 502 instead of emitting a
  206 without `Content-Range`.
- `redact_secrets` counts masked log records only as log redactions, so they no
  longer inflate "DLP Leaks Blocked" or flood the live event feed.
- RASP no longer rejects the stock PowerShell `User-Agent` product token, while
  PowerShell execution syntax still blocks.
- Honeypot bans with a TTL beyond the monotonic clock are enforced, and
  honeypot telemetry records only bans that were stored, keyed by the
  configured trap path.
- `OidcProvider` accepts ID tokens and userinfo responses without the optional
  `name` claim (falling back to `given_name`/`family_name`,
  `preferred_username` or `nickname`), and verifies ID tokens without `kid`
  when the issuer's JWK Set holds exactly one key that fits the token's
  asymmetric algorithm.

### Security second-pass review fixes

- `rate_limit_middleware` keys IPv6 peers per /64 (IPv4 per address,
  IPv4-mapped IPv6 as IPv4), so rotating addresses inside one prefix no longer
  yields fresh budgets or fills the identity table.
- The shared PostgreSQL passkey ceremony store tolerates up to 5 s of
  cross-host clock skew instead of reporting `Corrupt`; larger regressions fail
  closed with `Configuration`.
- `redact_secrets` redacts compound key names such as `DB_PASSWORD`,
  `access_token`, `client_secret`, `SECRET_KEY` and `X-API-Key`, and redacts
  unquoted Authorization/Cookie values to the end of the line, keeping only a
  recognized auth scheme.
- `TenantService` calls the inner service instance it readied, fixing panics
  with `ConcurrencyLimit`, `RateLimit` or `Buffer` inside `tenant_layer`.
- `RedisRateLimiter` reuses one lazily opened multiplexed connection, shared by
  clones and reopened after connection failures, instead of connecting per
  check.
- The CSRF middleware finds `rullst_csrf` even when another cookie contains
  non-ASCII bytes, instead of rejecting every POST and rotating the token.
- DLP and `redact_secrets` mask EC, DSA, encrypted PKCS#8 and OpenPGP PEM
  private-key blocks.
- WAF, RASP, schema guard, DLP, PII and AI-firewall checks classify JSON, XML
  and form media types case-insensitively and by suffix or prefix, like axum's
  extractors, closing a body-inspection bypass.
- The honeypot refuses but no longer bans requests that a page initiated
  (cross-site or same-site subresource loads and navigations), so lure pages
  cannot ban visitors or shared NAT addresses.

### Omni dependency compatibility maintenance

- Keep generated Omni shells on a compatible Tauri runtime/macro/build family
  so fresh desktop, Android and iOS builds cannot mix incompatible internal
  releases. Select Tauri 2.11.6 for its upstream channel IPC isolation fix;
  existing shells require an explicit application-owned dependency update.

### AI final-review fixes

- The Markdown image-beacon guardrail inspects every image even without a
  literal `http(s)://` in the text, reads inline and reference images (with
  their definitions anywhere in the text) the way CommonMark renders them,
  including backslash escapes and character references, and treats
  unclassifiable images as remote.
- `RagPipeline` rejects a cross-tenant document even after the context budget
  is used up.
- `AnthropicProvider` requests up to 16,000 output tokens (configurable with
  the new `with_max_tokens`) and reports a reply stopped by `max_tokens`,
  `model_context_window_exceeded` or `refusal` as an error instead of returning
  partial text. `OpenAiProvider` no longer caps vision replies at 1,024 tokens
  and reports `finish_reason` `length` or `content_filter` as an error.
- `OllamaProvider`/`AiClient::auto()` accept Ollama's scheme-less
  `OLLAMA_HOST` form (`127.0.0.1:11434` means `http`, default port 11434).

### Auth, AI and IoT low-severity review fixes

- Auth: the SQLite passkey and JWT revocation stores reject every in-memory or
  URI-selected target, and passkey usage and revocation survive a backward
  clock step.
- Auth: session cookie extraction ignores unrelated malformed cookies, JWT
  lifetimes under one second are rejected, and concurrent first calls to
  `get_app_key` in development agree on one key.
- Auth: duplicate registrations return `InvalidAction`, delivered or failed
  outbox rows no longer block sign-ups or silently drop resets, and API-token
  and email-login state tolerate up to 5 s of cross-host clock skew.
- AI: `FallbackProvider` never switches embedding models after a failure, a
  relative Markdown image next to an unrelated link no longer blocks a RAG
  prompt, and blocks caused by the combined context are audited as
  `ContextRejected`.
- AI: a tool approval survives an audit failure before the tool runs; chat
  memory keeps in-memory SQLite stable, accepts fully expired histories and
  reports invalid model responses as generation failures; padded `mock_*` keys
  are labelled offline.
- IoT: CoAP rejects `.`/`..` Uri-Path segments and checks the datagram ceiling
  with exact option sizes; OTA lost-acknowledgement reconciliation applies
  only when the same manifest is retried.

### Auth review fixes

- `SqlRecoveryStore` rejects passwords over 72 bytes with `InvalidInput` before
  the account lookup in `authenticate`, registration and reset. Before, a 73 to
  1024-byte password revealed whether an email was registered through the
  result and its timing.
- `SqlRecoveryStore::connect` requires `sslmode=verify-full` for remote
  PostgreSQL hosts and accepts only connection and TLS query options, like the
  email-login and API-token services. Pass `sslrootcert` for a private CA.
- Email-login redemption charges only failed attempts, per browser binding, and
  an exhausted binding gets `RecoveryError::Throttled`. Before, 60 bad links
  from any client blocked every user's sign-in for a minute.
- `complete_password_reset` checks the token before any Argon2 work and budgets
  attempts per reset token (10 per minute, including attempts in flight), so
  one client can no longer block other members' password resets.
- `PasskeyAuth::new` rejects challenge TTLs above 86,400 seconds, and challenge
  expiry uses checked arithmetic, so a huge TTL can no longer panic and disable
  passkeys until restart.
- Malformed `.env` and `Rullst.toml` errors, in rullst-auth and at server
  startup, report only a position, never file contents such as `APP_KEY` or
  connection strings, and the cookie helpers skip `.env` when `RULLST_ENV` or
  `APP_ENV` is set.
- JWT revocation stores cap token rows per subject and keep a reserve for
  subject revocations, falling back to a subject issue-time cutoff, so one
  subject can no longer block logout for everyone. The SQLite store adds two
  backward-compatible columns; upgrade every process that shares a store file.

### OAuth authorization-code request maintenance

- Explicitly request `response_type=code` in the built-in Google, Microsoft,
  Discord, LinkedIn, GitHub, Facebook, X and Cognito authorization URLs.
- Preserve Apple/Auth0/OIDC response types, encoded state/PKCE, mock redirects,
  and downstream generic helper/macro behavior. Thirteen offline contract tests
  cover all eleven providers without claiming live account interoperability.
  This is a compatible stable correction, with no new provider or public API.

### Connect review fixes

- Provider error responses with localized text no longer panic:
  `error_for_status` cuts messages (512 bytes) and OAuth error codes (128
  bytes) on a UTF-8 character boundary, and OAuth errors returned with a
  success status are bounded the same way.
- `Oauth2TokenResponse`, `ExchangeParams`, `AuthCallback` and
  `DeviceAuthorizationResponse` redact tokens, authorization codes, CSRF state,
  PKCE verifiers, nonces and device codes from `Debug` output.
- `OidcProvider` validates ID tokens against the issuer exactly as discovered,
  so Auth0 issuers ending in `/` work; `OidcProvider::issuer` now holds the
  published value.
- JWKS caches reject malformed `kid` values before any I/O, let an unknown
  `kid` force at most one refresh per 30 seconds per URL, and make refreshes
  single-flight, so a client can no longer force a fetch per request.
- `Provider::get_user_from_token` is documented as not authenticating tokens
  supplied by native or mobile clients. New `GoogleProvider::verify_id_token`
  and `OidcProvider::verify_id_token` verify a client-supplied ID token against
  this client ID and a server-issued nonce.
- Sign in with Apple guidance is corrected: the query-string `AuthSession` flow
  cannot receive Apple's `form_post` callback. New `AuthSessionForm` consumes
  the same stored challenge from a bounded form POST, and tutorial 42 explains
  the `SameSite=None; Secure` challenge cookie it needs.

### Mail low-severity review fixes and configured sender

- The Mail facade reads a default sender from `MAIL_FROM` or `[mail] from`
  (`Mail::default_sender()` validates it). Real transports require an explicit
  or configured sender instead of sending as `noreply@rullst.dev`, and new
  projects list `MAIL_FROM` and `MAIL_DRIVER` in `.env`.
- Mail settings and provider credentials resolve from the process environment,
  then `./.env`, then `Rullst.toml`, like `DATABASE_URL`, through a hidden Core
  `ProjectSettings` helper. `Mail` no longer silently logs mail in staging or
  production when no driver is set.
- Link checks read `href` values the way browsers do (any case, spacing or
  quoting, entities decoded), security errors no longer echo the link, and the
  secret filter covers every PEM private-key type and `ASIA` keys without
  corrupting base64 content.
- Click tracking rewrites only `<a>` links, signs the decoded destination,
  escapes the tracker URL and leaves links that pre-flight would reject visible
  to it; the plain-text fallback decodes entities exactly once.
- Display-name senders are split for providers that need a bare address,
  List-Unsubscribe values cannot inject extra entries and one-click unsubscribe
  is declared only for HTTPS URLs.
- Suppression, inspection and queue outages are retryable (`Transient`),
  `FailoverDriver` stops at a permanent fallback error and keeps rate-limit
  delays, Azure identity tokens are reused and throttling is retryable, and
  native SES errors keep only the error code.
- The worker tolerates 300 s of clock lag, SendGrid schedules beyond 72 h are
  rejected up front, `TenantMailResolver` forwards the tenant and `.`/`..`
  tenant IDs are rejected.
- The attachment inspector rejects Outlook Level-1 extensions, active PDF forms
  and actions and universal Mach-O binaries; suppression keys IDN domains by
  A-label; the offline mock and `Attachment::from_file` are bounded; and
  `MailFeedbackError::UnsupportedEvent` reports authentic but unhandled Resend
  events.

### Mail, capital and messaging second-pass review fixes

- Azure Communication Services sends work again: the driver no longer builds
  `emails:send` as a URL scheme, which made every real delivery fail. The
  `http://localhost:<port>` managed-identity endpoint that Azure Container Apps
  injects is accepted and pinned to loopback addresses.
- The homograph check compares scripts per host label and ignores the query,
  so single-script Greek or Cyrillic IDN links and non-Latin query text no
  longer block delivery, while Latin-lookalike labels are still rejected.
- `PaidInvoiceDelivery::from` sets a verified sender.
- Queued attachment bytes are stored as base64 (legacy integer arrays are still
  accepted), cutting enqueue and worker memory from about 32x to about 1.3x the
  attachment size. Upgrade workers before producers.
- Strict attachment inspection again rejects unrecognized declared types such
  as `text/html` behind a benign extension.
- `FailoverDriver` forwards tenant context to its primary and fallbacks.
- Wise status reads no longer report bounced, charged-back, unknown or
  mismatched transfers as Processing; `get_transfer_state` returns the typed
  state and `with_sandbox_api()` targets the sandbox.
- MySQL/MariaDB webhook replay claims inside a caller transaction reject an
  event claimed concurrently after the transaction's snapshot.
- Recurring publication instances tolerate up to 5 s of cross-host clock skew
  instead of failing with `Clock`.

### Capital low-severity review fixes

- PicPay live callbacks fail closed, Coinbase charge events no longer invent
  plans, identities or access periods, and offline checkout and portal
  fixtures use reserved `.invalid` hosts without the customer's email.
- Invoices bind zero- and three-decimal currencies (JPY, KWD) with their real
  minor units.
- Local input and offline-key mistakes return `ConfigurationError` or
  `UnsupportedOperation` instead of provider contract failures, and Lemon
  Squeezy pause and cancel send the JSON:API headers.
- In-memory SQLite replay and quota stores keep their data, a concurrent
  duplicate quota release returns `Ok(false)`, and the in-memory replay store's
  `Debug` output no longer prints its ledger.
- NFS-e: a real SEFIN authorization carrying the signed DPS validates and is
  bound to the signed DPS Id and environment; schema checks require a DPS root
  and redact personal data from errors; the legacy DPS preview is escaped and
  uses the official codes.
- Fiscal journal: HTTP 500 answers stay pending, space is reserved for answers,
  new journals are durable on Unix and partial-write recovery works on
  Windows.
- New: `try_init_provider`, `try_init_payout_provider`,
  `verify_checkpoint_prefix`,
  `NfseIssueRequest::try_from_dps_xml_gzip_base64` and the journal errors
  `EnvironmentMismatch`, `ClockRegression` and `IndeterminateResponse`.

### Capital review fixes

- `WiseProvider::parse_webhook_payload` performs no signature check and now
  works only with an explicit `mock_*` token; an empty token is a configuration
  error and a live token is unsupported. New `with_webhook_public_key_pem` and
  `verify_transfer_state_change` verify Wise's `X-Signature-SHA256`
  RSA-SHA256 signature before returning a typed `WiseTransferStateChange`.
- The Wise webhook fixture scales exact decimal amounts to ISO 4217 minor units
  without floats and rejects missing fields instead of inventing values, and
  the Wise offline mock issues hashed `wise_tr_mock_` IDs and no longer reports
  other transfer IDs as sent.
- Paddle's legacy `handle_webhook` accepts only documented `subscription.*`
  events with a matching status and `sub_`/`ctm_`/`pri_` IDs; transaction,
  adjustment and other signed events are rejected.
- Razorpay `subscription.completed` maps to the non-entitled `Canceled` status,
  and live Razorpay checkout requires `with_subscription_total_count` instead of
  a fixed 12 billing cycles.

### HTML macro caller bindings

- Keep generated `html!` buffers hygienically separate from caller variables.
  A caller named `s` retains its value in text, dynamic attributes, fragments,
  nested elements and closures, avoiding compilation failures or silently
  rendering the buffer's contents. Preserve escaping, explicit `RawHtml`,
  evaluation order and Rust 1.96.0 MSRV.
- Add macro/facade regressions and an archive-only consumer compile probe.
  This forward-ports the compatible stable maintenance correction; it adds no
  new macro syntax or v13-only rendering behavior.

### ORM macros low-severity review fixes (models, test harness, Nexus derive)

- `save()`, `delete()` and `force_delete()` return `RecordNotFound` when the row
  no longer exists instead of succeeding and running observers, audit and
  effects, and a failed COMMIT restores the model's `id`.
- Soft `delete()` affects only live rows and `restore()` only trashed rows, so
  repeated deletes no longer re-stamp `deleted_at` and restoring a missing or
  live row is a no-op, also on tenant models.
- Auditable saves lock the row they diff, delete/force-delete/restore audits
  record the stored row, and in-transaction lookups and pivot loads respect
  `Orm::set_query_timeout`.
- `cascade_soft_delete` ignores the child's `global_scope`, models with only an
  `id` column can be inserted, and `#[sqlx(json)]` fields are written as JSON.
- Scout-backed `search()` returns results in the engine's relevance order
  unless `order_by` is set.
- `#[rullst_orm::test]` honours the test's `Result` and discards post-commit
  effects of the rolled-back sandbox.
- `PersonalData` reports actual encryption and the ORM table name, and
  `ComplianceModel::personal_fields()` is new.
- `#[derive(Nexus)]`: an annotated primary key beats `id`, non-integer keys can
  be entered on create and chrono date-time types get the date-time widget.

### ORM macros low-severity review fixes (builder, relations, parser)

- A `*_constrained` modifier's `or_where` can no longer return other parents'
  rows, eager `belongs_to_many` gives parents with no related rows
  `Some(vec![])`, `belongs_to` without `foreign_key` defaults to
  `<related model>_id`, and `local_key`/`related_key` on a relation that
  ignores them is a compile error.
- `count()` and `paginate()` totals count DISTINCT rows and GROUP BY groups, an
  uncapped `offset()` is valid SQL on SQLite and MySQL/MariaDB, and offset
  `chunk()` pages are ordered by primary key unless `order_by` is set.
- ORM calls on a transaction while one of its `stream()`s is open return
  `Validation` instead of hanging.
- `SecretString` columns are rejected in builder filters, ordering, grouping
  and `pluck_*`, and the skipped, encrypted and `SecretString` column guards
  ignore ASCII case.
- Non-array or undecryptable query-cache entries fall back to the database, and
  models without a `tenant_column` share one global cache partition that writes
  from any tenant scope invalidate.
- An explicit `#[orm(table)]` rescues struct names whose default table name is
  invalid, `searchable` models need a lowercase Scout-valid table name, and
  `#[orm(skip)]` and `#[sqlx(skip)]` can be combined.

### ORM low-severity review fixes

- An update whose audit restore patch would exceed its bounds is saved and
  audited as a non-restorable revision instead of being rolled back.
- Generated writes clear the Redis query cache of the tenant active at the
  write, even when that `with_tenant` scope ended before the commit.
- Generated migrations compile; `status` and `rollback` ignore `migrations`
  tables in other schemas; concurrent migrators are serialized on PostgreSQL
  and MySQL/MariaDB; `sail:install` needs `--force` to replace a compose file
  and binds ports to loopback.
- Every `Orm::init*` rejects placeholder DSNs, out-of-range pool options return
  an error instead of panicking, SQLite `mode=ro`/`mode=rw` never creates a
  file and in-memory SQLite databases survive idle periods.
- Outbox replays with reordered JSON keys count as the same event, conflict
  errors no longer echo the stream or key, and claim/ack/fail are refused
  inside `Orm::transaction`.
- PostgreSQL enums with mixed-case type names bind and decode correctly.
- Turso `None` filters match `IS NULL` and filtering or ordering on encrypted
  columns is an error (`TursoModel::opaque_columns`); SurrealDB stores
  all-digit document IDs as strings and `replace` no longer recreates a deleted
  document; `[::1]` works in every loopback-only mode.

### ORM second-pass review fixes

- Concurrent nested `Orm::transaction` calls take turns on the shared
  connection, and a savepoint left open rolls the transaction back instead of
  returning a pooled connection still inside `BEGIN`.
- `Outbox::enqueue` on MySQL/MariaDB reuses an idempotency key committed by a
  concurrent transaction instead of failing with `RecordNotFound`.
- New MySQL/MariaDB `rullst_audits` tables store payloads as `LONGTEXT` (`TEXT`
  capped them at 64 KiB); existing tables need the documented `ALTER TABLE`
  migration.
- `Blueprint::float` emits `DOUBLE PRECISION` on PostgreSQL and `DOUBLE` on
  MySQL/MariaDB, and `Blueprint::boolean` emits `BOOLEAN` on PostgreSQL with
  0/1 defaults rendered as `FALSE`/`TRUE` (new migrations only).
- PostgreSQL enum creation, drift checks and `Schema::drop_native_enum` run in
  the active transaction, so they roll back with it and no longer deadlock
  after `drop_if_exists`.
- Audit restore patches no longer store plaintext values of sensitive keys that
  an update adds or removes inside JSON fields.
- Generated query-cache invalidation follows a per-table Redis key index
  instead of scanning the whole keyspace, and a failed invalidation no longer
  suppresses `orm:events` publication.

### ORM macros second-pass review fixes

- Eager loading assigns shared related rows to every parent instead of only
  the first (`belongs_to`, `has_one`, `has_many`, `belongs_to_many`).
- Generated Redis and embedding APIs follow `rullst-orm`'s own `redis`/`ai`
  features instead of the application's; `rullst-orm` gains an `ai` feature.
- Redis model hashes are keyed by application namespace and tenant and fail
  closed outside the tenant scope. Hashes stored under the old
  `orm:<table>:<id>` keys are no longer read.
- Raw CTE and select fragments take explicit bindings through the new
  `with_raw_bindings`, `with_recursive_raw_bindings` and `select_raw_bindings`;
  bind markers in `with_raw`/`with_recursive_raw`/`select_raw` are rejected
  instead of consuming the tenant binding.
- `#[derive(Nexus)]` honours ORM `skip`, `hidden`, `masked`, `encrypted` and
  `SecretString` semantics: skipped fields are omitted and protected fields are
  hidden, read-only password widgets.
- `delete_all()` rejects limit, offset, order, join, group and CTE clauses
  instead of deleting every matching row.
- Builder filters work on PostgreSQL native enum columns.
- Partial updates and revision restores run `after_fetch` before re-saving.
- Scout search falls back to SQL when a shared index truncated results before
  tenant scoping (`scout::MAX_SEARCH_HITS`).
- `save()` no longer rewrites the soft-delete marker; only delete, restore and
  force delete change it.
- Tenant-scoped reads and bulk deletes reject a mistyped tenant context.

### ORM review fixes

- Typed subqueries in `where_exists`, `or_where_exists`, `with_cte` and
  `with_recursive` no longer shift PostgreSQL bindings. Before, a subquery with
  its own tenant scope made the outer mandatory tenant predicate bind to a
  caller-supplied value. `delete_all` no longer sends `$n` markers to MySQL.
- `#[orm(encrypted)]` and `#[orm(masked)]` values no longer reach audit rows,
  committed events, Redis `orm:events:*`, Scout documents or `save_to_redis`
  hashes in plaintext: projections write `"***"`, search documents omit them,
  and Redis hashes store the same encrypted envelope as SQL. A change to such a
  field is audited as `"***"` and makes that revision non-restorable. Existing
  audit rows and search indexes are not rewritten.
- `SecretString` serializes as an encrypted envelope (or `"***"` in generated
  projections), never plaintext; the query cache still round-trips the real
  value. Serializing it without a configured key now fails.
- The `Model::search()` SQL fallback no longer matches hidden, encrypted,
  masked or `SecretString` columns, treats LIKE wildcards literally and applies
  the Scout query limits.
- A nested `Orm::transaction` joins the active transaction through a
  savepoint: an inner error rolls back only the inner part, and an inner
  success commits with the outer transaction. The `Orm::transaction` future is
  now `Send`.
- `restore()` and `force_delete()` work on PostgreSQL (their placeholders are
  numbered) and run the mutation lifecycle in a savepoint: hooks, observers,
  audit (`force_deleted`/`restored`) and the post-commit cache, Redis,
  committed-event and Scout effects. On auditable models they now need an
  `AuditContext`.
- `delete_all()` and `cascade_soft_delete` keep `?` markers on MySQL, MariaDB
  and SQLite, now covered by tests and the live matrices.
- Eager loads fail with a `Validation` error naming the relation instead of
  silently truncating related rows at the global query limit.
- `paginate()` clamps `per_page` to the global query limit, and
  `PaginationResult` reports the effective page size.
- `Blueprint::timestamps()` and other TEXT/BLOB/JSON defaults emit the
  `DEFAULT (expr)` form on MySQL and MariaDB, so MySQL migrations no longer
  fail with error 1101.
- `migrate:rollback` removes each migration's tracking row as soon as its
  `down()` succeeds, so a later failing `down()` no longer leaves reverted
  migrations recorded as applied; the rollback DELETE also works on PostgreSQL.
- On MySQL and MariaDB, outbox streams, event keys and claim tokens compare
  case-sensitively (`ascii_bin`); run `Outbox::install()` once to convert an
  existing table.
- `Orm::driver()` reports `mariadb://` and uppercase-scheme DSNs by their real
  driver, restoring `FOR UPDATE` row locks and MySQL DDL for them, and
  `Orm::init` accepts bracketed IPv6 literal hosts.
- `ColumnDefault::Text` and `Blueprint::enum_col` values containing a backslash
  or control character fail schema building instead of breaking out of the
  quoted literal on MySQL and MariaDB.
- The PostgreSQL placeholder rewriter treats backslash as an escape only inside
  `E'...'` strings.
- `cascade_soft_delete` into a related model without soft deletes fails to
  compile instead of permanently deleting the children of a restorable parent.
- Non-auditable `save_with_tx()` and task-scoped `save()` run in a savepoint, so
  a failed hook, observer or policy rolls the write back and restores `id`.
- Models with columns named like builder helpers (`model`, `raw`, `desc`,
  `exists`, `column`, `col`, `similar`) compile: colliding helpers are not
  generated (use `where_eq`/`order_by`).
- `#[derive(Nexus)]` accepts models that use any `#[derive(Orm)]` option, reads
  `table_name` and omits relation fields.

### Mail review fixes

- The pre-flight pipeline rejects subjects over 2 KiB and HTML or text bodies
  over 2 MiB, and its DLP and URL scans run in linear time.
- Recipients are parsed to one bare address shared by the pipeline, the
  disposable check, feedback and suppression stores, so display-name
  recipients (`Name <a@b>`) can no longer bypass suppression. The public
  address validators are stricter.
- The AWS SES bearer-proxy transport sends attachments and inline CID assets
  instead of silently dropping them, and applies the native size limits.
- The local attachment inspector no longer trusts the declared MIME type: it
  combines extension and content sniffing to reject active PDF, SVG, HTML and
  script payloads.
- The PostgreSQL suppression store tolerates up to 300 seconds of cross-host
  clock skew instead of intermittently failing closed.
- A real SMTP host without credentials is a real relay, partial SMTP
  credentials are rejected, and the offline mock is used only for empty or
  `mock_*` settings. SMTP uses STARTTLS on every port except 465, so the common
  587 and 25 configurations deliver.

### Nexus low-severity review fixes

- Nexus create, update and batch work on PostgreSQL integer, numeric and
  Boolean columns, including Rullst's INTEGER Booleans, and text primary keys
  that look numeric are no longer bound as BIGINT.
- Record keys follow the registered key kind: non-canonical numeric spellings
  (`+1`, `01`, `1e3`) return 404, and the audit records the canonical key or,
  for a key it cannot store, no key.
- Tenant scope is byte-exact on MySQL/MariaDB; search treats `%` and `_`
  literally and is case-insensitive on PostgreSQL; pagination is stable.
- Bulk Delete and Deactivate work from the browser (CSRF `_token`), the
  `_token` body field is accepted on create and update, and a hidden
  `is_active` column is never batch-deactivated.
- The edit form returns 404 or 500 instead of an empty editable form, the list
  no longer shows NULL as `0`/`No`, readonly checkboxes and selects are
  disabled, and multi-line text is no longer silently collapsed.
- htmx no longer caches admin pages in `localStorage`, and Back or a cache miss
  reloads the full page.
- Live search keeps sort and pagination, records keyed `new`, `search` or
  `batch` are editable through `/table/{t}/record/{id}`, and telemetry shows
  the newest spans first with accurate wording.

### Nexus review fixes

- Nexus Basic Auth no longer counts credential-less 401 challenges, buckets
  failures per IPv4 address or IPv6 /64, and keeps previously authenticated
  browsers (a per-process known-client cookie) working during a shared-proxy
  lockout, so one client behind a TLS proxy can no longer lock out every
  administrator. Pruning is amortised.
- Nexus serves its stylesheet, script and a vendored htmx 2.0.4 (0BSD)
  same-origin under `/nexus/assets` and emits no inline code, handlers or style
  attributes, so the panel works under the default production nonce CSP. The
  external fonts are removed, and the Rullst logo and favicon are served
  same-origin from `/nexus/assets/rullst-logo.png`.
- Nexus never renders stored Password-kind values: list cells are masked and
  not selected or sortable, the edit input is empty, and an empty submission
  keeps the stored value. Nexus does not hash values; the docs describe the
  supported flow.
- Nexus edits submit only changed fields and no longer overwrite NULL,
  unregistered enum values or date-times with offsets; emptied typed fields
  become NULL instead of `''`, and date-times accept RFC 3339 offsets.

### Nexus stored-value escaping maintenance

- Forward-port unconditional escaping of stored Nexus table values, including
  numeric-entity prefixes, and preserve boolean labels as ordinary Unicode.
  SQLite/Chromium regressions cover 72 text fixtures and table structure.
- The correction is integrated on `main` and in 12.1.2 stable
  maintenance. JavaScript execution and production exploitation have not been
  established. See the [stable review plan](https://github.com/Rullst/Rullst/blob/v12/docs/src/v12-1-2-review.md)
  for the demonstrated defect, application actions and admission boundaries.

### Studio low-severity review fixes

- Studio table pages are ordered by primary key, the record count and search
  use the same predicate over the displayed columns, and PostgreSQL statements
  name the `public` schema so `search_path` cannot pick another table.
- Row actions: floating-point keys and keys that are NULL, undecodable or
  contain line breaks or NUL are read-only; empty text keys work; actions are
  offered only when their form fits the 64 KiB limit; row mutations work when
  the raw browser is nested under `/studio`; MySQL/MariaDB unsigned and
  zerofill integers are read-only.
- The PostgreSQL ER diagram lists each column once and pairs composite foreign
  keys correctly, and the ER and feature-flag pages connect to the configured
  database on first visit.
- Feature flags show migration DDL only for a missing table, and the Database
  Tools page reports an unavailable database.
- The environment viewer no longer panics on non-Unicode variables and hides
  credential-shaped values of allowlisted keys.
- Queue status counts, the Capital webhook badge and the dashboard database
  label describe what they actually measure, and queue previews no longer scan
  whole payloads.

### Studio, AI and IoT second-pass review fixes

- Studio serves `Referrer-Policy: same-origin` and accepts `Origin: null` only
  with `Sec-Fetch-Site: same-origin`, so browser form writes (row edit and
  delete, cache invalidation, queue retry and purge, feature-flag toggles) no
  longer fail with 403.
- Studio's table view, search, row edits and deletes and the ER diagram work on
  PostgreSQL with the default `sqlx::Any` build.
- MySQL/MariaDB `SqlChatMemory` compares tenant and conversation IDs
  case-sensitively; existing tables fail closed for IDs that differ only by
  case until the documented migration is applied.
- `OtaManager` keeps `current_partition` on commit, so an update verified
  before reboot never targets the running bank. The new
  `OtaManager::new_with_running_partition` states the bank the device booted
  from.

### Studio review fixes

- Data-browser row updates and deletes require the table's complete primary
  key and run in a transaction that commits only when exactly one row changed.
  Tables whose key includes a column outside Studio's identifier boundary are
  read-only, and rows with a NULL key show no actions.
- Studio selects its database with the resolver shared by Server and Artisan
  (process environment, then `.env`, then `[database].url`) and no longer
  falls back to creating `sqlite://db.sqlite`.
- Queue retry/purge and feature-flag toggles require the verified local Studio
  marker; the raw routers return 403 for them.
- `GET /studio/features` no longer creates `rullst_feature_flags`; a missing
  table is reported with the schema to add in a migration.
- The table view limits cell text to 256 characters in the database query and
  search terms to 256 bytes.

### Optional v13 WebGPU example

- Add a non-publishable wave-interference teaching application in `examples/webgpu`,
  served by Core's production security baseline with same-origin assets.
- Demonstrate browser WebGPU with a Canvas fallback, bounded resolution/frame
  submission, explicit animation controls and cleanup on device loss/navigation.
- Add HTTP contracts and Linux Chromium/software-GPU acceptance. No framework
  GPU dependency, real-device performance or universal browser support is implied.

### AI and IoT review fixes

- `rullst-ai` masks CPF and CNPJ numbers with valid check digits, formatted or
  unformatted, before provider dispatch.
- Anthropic and Gemini send every system message, joined in order, instead of
  only the last one.
- `StatefulChat` rejects and does not store a response that the guardrail would
  block on replay, so one answer can no longer lock a conversation.
- OpenAI-compatible transport errors no longer include the configured endpoint
  URL, and the SSE decoder runs in linear time however the stream is chunked.
- Offline structured-output fixtures are capped at 4,096 generated values.
- The prompt guardrail blocks tag characters, VS17-256, invisible operators and
  Hangul fillers, and ignores soft hyphens, bidi marks and variation selectors
  when matching phrases.
- Calls to invalid tool names are denied and durably audited under a digest
  placeholder instead of reporting an audit outage. The new
  `ToolExecutionError::OutcomeUnaudited` reports a tool that ran but whose
  outcome could not be audited.
- `VectorIndex::search` ranks with a total order and scores non-finite
  similarities as 0.0.
- `rullst-iot`: retrying a rollback-counter commit whose acknowledgement was
  lost now completes it; CoAP Uri-Path segments are limited to 255 bytes; and
  `I2cHelper::build_read_frame` returns an empty frame for reserved or
  non-7-bit addresses and reads above 8,192 bytes, with the new
  `try_build_read_frame` reporting why.

### v13 Paddle customer portal

- Add `create_bound_customer_portal`: verify active customer ownership and the
  original provisioning attempt before creating a fresh customer-wide portal
  session, without email lookup, caching or automatic retries.
- Bind responses to the requested customer and selected environment's HTTPS
  portal. Return a redacted, non-serializable receipt with an owned URL zeroized
  on drop; offline credentials return explicitly mock `example.invalid` URLs.
- Add loopback tests for ownership, malformed responses, environment confusion,
  provider failures and credential redaction, plus an archive-only facade
  consumer. Live Paddle interoperability remains unvalidated; the generated
  durable candidate is described below. Published v12 packages are unchanged.

### v13 generated Paddle billing candidate

- Add an opt-in Paddle branch to generated billing with scoped customer and
  checkout persistence, bound portal access, signed lifecycle reconciliation and
  plan-gated reports. Reuse transactional storage and preserve Stripe's existing
  account verification and retry rules.
- Persist one-way dispatch claims before customer/transaction creation. Uncertain
  results require bound read-only recovery; requests and restarts never release
  a claim or invent provider idempotency. Fence stale reconciliation and commit
  event receipts atomically with state and namespaced editable projections.
- Add materialized SQLite and Turso-local contracts for lost responses, owner
  isolation, replay, rollback, concurrent requests, replacement and restart.
  Hosted-provider and payment-page interoperability remain unvalidated.
- Highlight the limited Stripe/Paddle scope and application responsibilities
  in the root README, without claiming published v13 availability.

### Stable maintenance test forward-port

- Add regression tests for independent Argon2 rehash-policy changes, the
  inclusive application-key entropy threshold and session-cookie bounds.
- Verify idempotent HTTP draining, terminal transitions, wait limits and prompt
  wakeup on the last request release; bound test orchestration under mutations.
- Exercise SQLite lease abandonment without old-worker intervention, scoped
  recovery, attempt ceilings, exact retry limits, epoch-zero replay, retained
  subscription history and rollback after damaged delivery transitions.
- Cover cancellation before HTTP response headers, simultaneous drain waiters,
  readiness withdrawal, cross-account password-reset isolation, atomic receive
  batches, partial-consumer retention and fencing of every stale lease operation.
- Forward-port the v12 maintenance regressions. Published 12.1.1 artifacts,
  runtime APIs, dependency versions and Rust 1.96.0 MSRV remain unchanged.

### v13 regression verification

- Verify that rejected age-proof signatures do not consume memory or durable
  replay capacity before a valid one-use assessment.
- Exercise independent Media and Labs lifecycles for identical identifiers in
  separately authorized tenants/courses, and independent Supervision exam state
  for identical learner names across tenants. Provider fixtures stay on loopback;
  these tests do not establish live-provider or production isolation certification.

### Auth maintenance forward-port

- Carry the application-key correction from the published v12.1.1 fix in PR #259
  into v13: reject public scaffold/documentation placeholders and select only
  exact legacy TOML key fields. Preserve the historical effective key bytes
  for values containing `=` so existing valid sessions remain readable.
  Regression tests cover field collisions, session continuity and rejection
  before session/JWT processing. The v13 forward-port remains unpublished.
- Carry the repaired Auth/configuration/tenant/realtime fuzz harnesses and their
  deterministic contracts from PR #259. These now exercise production APIs;
  earlier no-op or weak-fixture runs cannot establish their coverage. This
  port does not import the v12-specific fuzz equivalence profile or claim a
  completed v13 campaign; `ws_payload` exercises tenant-scoped realtime payloads,
  not TCP/WebSocket frame decoding.

### v13 package preparation

- Include standalone Supervision and Media in the 19-package publication
  candidate, with their extracted consumers and LMS supervision journey in the
  ordinary archive checks. Labs and its runner remain outside publication.
- Let the stable CLI generate a pinned registry Supervision dependency;
  prerelease evaluation still requires explicitly supplied matching source.
  Include Supervision and Media in the CLI upgrade inventory.
- Highlight Rullst Academy in the framework README and document alpha
  evaluation, immutable prereleases and recovery of the selected package set.
- Integrate the new Dependabot candidates for SES 1.136.0, its compatible AWS
  runtime dependencies, tokio-rustls 0.26.5 and pinned install-action 2.87.16.
  Combined hosted verification and publication remain pending.

### Dependency refresh candidate

- Update the workspace and affected fuzz locks for jsonwebtoken 11.1.0,
  syn 3.0.6, rustix 1.1.5, ammonia 4.2.0 and the compatible pinned
  aws-smithy-types 1.6.4. Preserve the Rust 1.96 MSRV, SES feature boundary
  and historical SemVer baseline constraint. Actual Labs isolation and the
  full hosted campaign must pass before this candidate is admitted.
- Refresh immutable CodeQL, Rust toolchain installer, tool installer,
  TruffleHog wrapper and Codecov Action references together across v13 workflows.
- Update jsonschema to 0.57.0 in the workspace and the four fuzz locks that
  resolve it (`rullst`, `rullst-nexus`, `rullst-security`, `rullst-studio`).
- Replace the exact aws-smithy-types 1.6.4 pin with a 1.8.1 floor: the
  incompatible 1.7.0 release was yanked and 1.8 compiles with Smithy JSON 0.63.
  v12 keeps its exact 1.6.4 pin.
- Update Studio's API playground to utoipa 6.0.0 and utoipa-swagger-ui 10.0.1
  together, including the `rullst` and `rullst-studio` fuzz locks.
  `Studio::with_openapi` now accepts a utoipa 6 `OpenApi` (breaking for v13).
- Update OpenTelemetry (API, SDK, OTLP, HTTP and proto) to 0.33 together with
  tracing-opentelemetry 0.34. OTLP 0.33 retries exports by default; both
  exporters now disable retries explicitly to keep the documented
  single-attempt contract. No OpenTelemetry type is part of Rullst's public API.

### Unpublished v13 privacy foundation

- Make age verification and replay claims asynchronous, with trusted server-clock
  checks before and after storage. Deny expiry, rollback, cancellation and
  uncertain storage outcomes; production still rejects mocks and local memory.
- Add optional shared-local SQLite and authoritative PostgreSQL replay state
  with serialized claim/quota/expiry transactions, persisted configuration and
  clock metadata, and nonce digests. Retain no photos or birth dates. Live age
  providers, verified guardianship and automatic global privacy compliance
  remain outside the unpublished package; see the v13 source inventory below.

### Privacy, supervision, labs, media, macros and storage low-severity fixes

- Privacy rejects small-order and non-canonical Ed25519 issuer keys, and a
  consent or replay operation that lost the lock to a request from the next
  second retries with a fresh clock sample instead of failing with
  `ClockRollback`.
- Supervision retains at most 64 sessions per learner (configurable with
  `Limits::subject_sessions`), rows past retention no longer block admission,
  and the latest-session lookup ignores rows that have left retention.
- Labs adds a per-learner job quota (default 100, `StoreConfig::learner_jobs`),
  shows a store-keyed exercise digest, reports another learner's job as
  `NotFound`, refuses submissions that could never be claimed and documents the
  receipt timing contract.
- Media adds an optional per-tenant asset quota (`StoreConfig::tenant_assets`),
  and tombstones no longer keep a digest of the deleted title and description.
- The media, labs and supervision exact-schema checks no longer skip user
  objects named `sqlite<X>...`.
- `#[memoize]` no longer mixes up NaN, infinite or `Some(())` arguments or
  caches such results, and `#[live_component]` dispatches path-qualified
  `#[live_event]` handlers.
- S3 public URLs work for China regions and dotted bucket names, local storage
  treats directories and paths below files as not found, and upload names
  reject bidi and invisible format characters.

### Media review fixes

- `rullst-media` playback no longer takes the asset's exclusive 45-second
  lease: concurrent viewers are served in parallel, and a failed, timed-out or
  dropped playback request no longer blocks other learners.
- A create or metadata update that fails for a non-transient reason stops with
  `Asset::failure` (`OperationFailure`) instead of staying pending forever; the
  new `MediaService::retry_failed` and `discard_failed` resolve it explicitly.
- Metadata updates verify the same Bunny `description` meta tag they write, not
  the separate top-level Description, so a generated or unmirrored description
  no longer leaves an update permanently uncertain.

### Private object storage candidate

- Prepare an opt-in `storage-s3` Core/facade adapter for private S3/R2 files,
  explicit credentials, bounded transfers, tenant namespaces and signed GET
  grants. Add deterministic offline mode, protocol failure tests, a disposable
  S3 service with restart/signature checks and an extracted-package consumer.
  Hosted source/release admission and real provider-account interoperability
  remain pending; see the [storage contract](docs/src/private-object-storage.md).

### Remote messaging candidate

- Add optional `redis-streams` Messaging and facade `messaging-redis` profiles:
  canonical Redis log, Rullst-owned bounded groups and expiring ACK capabilities,
  exact publication replay, retry/DLQ, explicit retention and server-time fencing.
  Validate TLS, partial-write quarantine, timeout replay, an ORM outbox and actual
  AOF restart against a disposable service. Hosted source/package admission is
  pending; [the contract](docs/src/redis-messaging.md) states deployment limits.

### Active-session management candidate

- Extend opt-in Auth recovery stores with account-owned session inventory,
  selective/all-other logout, bounded explicit labels, additive metadata and
  expired-session retention. Preserve the current token while fencing stale
  authentication proofs during logout of siblings. Add session-only facade
  features, independent-process HTTP checks, PostgreSQL restart/deadline tests
  and an extracted-package consumer. Hosted source/release admission remains
  pending; see the [session contract](docs/src/session-management.md).

### Recoverable Live UI candidate

- Add explicit Core/facade `live::recovery` with mandatory authorization,
  complete snapshots, transactional revision conflicts and bounded WebSocket
  admission, operations and lifetimes. Its same-origin browser module recovers
  state without replaying uncertain mutations. Actual protocol and Chromium
  tests include revocation, disconnect and process restart. Legacy components
  and scaffolds remain separate; hosted source/package admission is pending.
  The adoption and limits guide (`docs/src/live-recovery.md`) was removed with
  the API in 13.0.0-alpha.5.

### Distributed tracing candidate

- Add opt-in Core/facade `telemetry::distributed` with explicit parent trust,
  operation-label approval, minimized OTLP protobuf export, bounded transport
  and an owned flush/shutdown lifecycle. Validate separate Messaging processes
  against a standard TLS collector, including ancestry, failures and queue
  pressure. Repair legacy initialization's async-client/threaded-processor
  mismatch and OTLP/HTTP endpoint handling. Hosted source/package admission
  remains pending; see [the profile and migration](docs/src/distributed-tracing.md).

### Transactional partial-update candidate

- Merge selected values into the current tenant-bound row within a savepoint,
  reuse the full save lifecycle and expose explicit `save_with_tx`.
- Preserve caller state on rejected operations and include audit/post-commit
  effects. Full-row SQL, object refresh and audit-context migration are documented
  in [the candidate guide](docs/src/transactional-partial-updates.md).
- Local native database, cancellation, cache/Scout and extracted-consumer
  checks passed; full hosted admission remains pending.

### CI tooling

- Internal CI and release-tooling hardening only: test isolation, fuzz and
  threat-evidence scheduling, archive and release-line admission for v13,
  and timing reports. Release requirements and evidence are unchanged; see
  [WORKFLOWS.md](WORKFLOWS.md) and the commit history for details.

### Documentation

- Sequence verification efficiency before a compatible opt-in 12.1.0 updater,
  then concentrated v13 development. Require artifact verification, project
  acceptance and bounded recovery; future-major migrations need their own rules.
- Define v13 API documentation acceptance criteria for connected Rust reference
  pages and tested REST journeys, using Qt's organization as inspiration.
  These documentation and expanded-updater programmes remain planned.
- Version landing CSS and JavaScript by content hash, including the organization
  privacy page, with a real stale-browser-cache regression. Restore the earlier
  examples presentation and describe Rullst as a suite for bringing ideas to life.
- Correct the nextest scope: coverage uses nextest, while ordinary CI's existing
  eight shards still use Cargo's test runner.

### Development checkpoint of 20 September 2026

Recorded as an unpublished source checkpoint; later sections supersede it
(the separate Labs runner was removed, see "Labs: bring your own runner").

- Set the existing sixteen release packages and internal requirements to the
  explicit development version. Migration catalog v2 admits reviewed 12.1→13
  dependency preparation, rejects stale inputs and retains apply/recovery checks.
- Preserve an endpoint's explicit `Referrer-Policy: no-referrer` through Core and
  Security header composition, with duplicate-header and layer-order regressions.
- Require a public application certificate and trusted SDK verifier for Android
  release builds. Reject stale, ambiguous, changed or incorrectly signed APKs;
  emit a bounded digest receipt and withhold signing-tool diagnostics/secrets.
- Prepare the seventeenth package, `rullst-privacy`, for the unpublished candidate:
  explicit optional facade features, registry/local CLI consumers, archive-only
  acceptance and coordinated upgrade inventory. Its runtime scope includes native
  proportional declarations,
  authenticated challenge transport, SQLite/PostgreSQL replay state, optional
  versioned consent/withdrawal, and opt-in generated SaaS/LMS profile journeys.
  No facial engine, live age provider or automatic global legal-compliance claim.
- Add the unpublished `rullst-supervision` candidate with explicit collection
  acknowledgement, scoped/revocable authority, shared-local SQLite state and
  an opt-in generated LMS journey. Typed browser/capture observations and bounded
  camera-presence/audio-activity adapter contracts support human review; no media
  model, device-wide surveillance or automatic misconduct verdict is included.
- Add optional PostgreSQL passkey ceremonies with tenant/account/session/RP
  binding, single use, bounded durable state, database/process recovery and
  Chromium virtual-authenticator evidence. Credential ownership, revocation and
  counter updates remain explicit application responsibilities.
- Retain HTTP requests through response-body completion during graceful drain.
  Exercise readiness, draining, shared budgets and browser/proxy boundaries with
  two real application processes behind Caddy and Redis. Add the bounded offline
  `deploy:doctor` and reject the public example application-key placeholder.
  These controls do not certify or automatically modify a cloud/VPS deployment.
- Add the unpublished `rullst-media` candidate for Bunny Stream asset lifecycle,
  resumable upload, processing reconciliation, private playback and deletion,
  with SQLite recovery and authenticated HTTP/browser consumers. Real provider
  and CDN interoperability remain unvalidated; existing LMS fields do not enable
  this opt-in service automatically.
- Add unpublished `rullst-labs` orchestration and a separate experimental Linux
  Rust/Wasmi runner for bounded pure-function exercises. Encrypted durable jobs,
  signed receipts, exact grading, cancellation, recovery and retention have
  automated execution/consumer evidence. The application never executes learner
  code. Independent isolation review and final release admission remain pending;
  neither a general Rust/Rullst hosting service nor production readiness is claimed.
- Gate generated SaaS billing reports on current reconciled subscription state,
  authenticated ownership and explicit paid plans. Reject mock, stale, expired,
  revoked or mismatched state; retain application-owned billing reconciliation.
- Replace copied project source with a bounded deterministic context inventory,
  key names without values and a read-only freshness check. Preserve existing
  `AGENTS.md` instructions and generate the inventory for all six blueprints.
- Generate Rust operation codecs and a strict TypeScript HTTP client from one
  bounded explicit OpenAPI 3.1 profile. Reject unsupported shapes, preserve
  optional/null semantics and validate request/response data and typed statuses;
  authentication and ownership remain explicit application responsibilities.
- Add a manual Verus pilot for the existing age-policy method predicate, with
  production syntax linkage, pinned tooling, mandatory failing controls and
  resource/source receipts. Preserve production dependencies and the broader
  runtime, integration and release verification requirements.

## [12.1.1] - 2026-09-24

Published on September 24 UTC (September 23 in Brasília), after all 28 required
source controls and the protected artifact/publication workflow passed. The
[release record](https://github.com/Rullst/Rullst/blob/v12/docs/src/v12.md#1211-published-maintenance-release)
retains the sixteen verified registry checksums and immutable source identity.
The [review plan](https://github.com/Rullst/Rullst/blob/v12/docs/src/v12-1-1-review.md)
records scope and acceptance boundaries.

### Fixed

- Reject every public scaffold/documentation application-key placeholder
  consistently in Auth, and require exact `app_key` or legacy `key` names when
  reading `Rullst.toml` so prefix-colliding fields cannot become session keys.
  Exact legacy fields retain their historical value extraction, including keys
  containing `=`, so existing sessions stay readable. Replacing an example key
  requires application-controlled session renewal.
- Hold Core lifecycle admission through ordinary HTTP body completion, error
  or cancellation, including streaming data/trailers. Drain remains bounded;
  upgraded connections and detached work need separate supervision.
- Evaluate SQLite Messaging publication/lease/retry timestamps after write-lock
  admission so contention cannot authorize an expired ACK, retry or dead-letter.
- Correct strict-Clippy diagnostics in generated LMS code while preserving its
  existing public signatures and response behavior.

### Maintenance

- Use absolute, versioned source/documentation links in all packaged READMEs;
  distinguish stable v12 documentation and CI badges from v13 development, and
  correct historical release wording without asserting a registry publication.
- Refine fuzz evidence selection with a reviewed Auth dependency profile,
  preserving full-duration campaigns, provenance, expiry and fail-closed
  handling of unknown source consumers. Replace inert config/tenant/realtime
  harnesses and exercise authenticated session decoding with a valid fixture
  key, deterministic regression contracts and retained seed inputs.
- Keep exact coverage thresholds for private security validation while storing
  its reports only in private GitHub artifacts rather than sending them to
  Codecov.

- Make executable update-discovery cache fixtures follow the current CLI version
  and verify both entry points report that version. Preserve downgrade rejection
  and all cache validity, offline, no-write and authority assertions.

- Highlight Rullst Academy in the README navigation and a dedicated section: a
  learning platform built with Rullst to teach Rust, Rullst and other technologies.
- Carry the compatible dependency/tool updates already reviewed in PR #240 and
  include Dependabot #252 (SES 1.136.0 and compatible AWS dependencies) and #255
  (immutable `taiki-e/install-action` 2.87.16 pins). Preserve the Smithy types
  1.6.4 constraint and Rust 1.96.0 MSRV.
- Set all sixteen packages/internal requirements to 12.1.1 and synchronize all
  ten fuzz locks. Existing 12.1.0 publication receipts remain unchanged.
- Fetch the complete graph for offline package consumers, release canceled
  observational scorecards and add an archive-only CI diagnostic without
  replacing the full matrix, native artifacts or publication gates.

## [12.1.0] - 2026-09-20

Published on September 20 UTC (September 19 in Brasília); see the
[publication record](docs/src/v12.md#1210-published-maintenance-release).

This compatible maintenance release corrects billing contracts, generated
application behavior and CLI update/recovery flows. Existing applications must
review the [12.1 migration guide](docs/src/migration-v12-1.md); updating packages
does not rewrite their controllers, migrate databases or deploy them.

Stripe test-mode acceptance covers hosted Checkout, signed events and isolated
generated SQLite persistence. Other provider adapters retain the explicit
capabilities and account-acceptance requirements in the Capital provider matrix.
Privacy, age assurance and untrusted exercise execution remain v13 roadmap work.

### Account mail

- Add native SendPulse, Mailjet and Mailtrap transports with explicit Mailjet
  validation/Mailtrap sandbox selection, offline credentials and protocol tests.
  Omit provider error bodies while preserving status and retry metadata.

- Fix MAIL-001/RULLST-005: preserve safe opaque reset links through mandatory
  secret sanitization and generated HTML/plain-text messages; minimize Debug and
  log output. Add deterministic English/Portuguese/Spanish lifecycle templates.
- Add opt-in PostgreSQL/SQLite authoritative recovery with 20-minute single-use
  digested tokens, atomic password/session invalidation and encrypted outbox.
  Compose Auth/Mail through facade features with bounded leased delivery retries.
- Propagate delivery identities through transport wrappers; add Resend native
  idempotency and signed Svix feedback for suppression, plus a bounded ACS Email
  Managed Identity driver. Provider acceptance and application migration remain
  explicit; see the [account-mail guide](docs/src/account-mail-v12-1.md).
- Identify the production SaaS founding-member certificate offer as a real-money
  purchase in the README and keep the staging link separate. Generated live
  billing additionally requires an explicit real-charge acknowledgement.

### SaaS maintenance

- Add exact authenticated machine endpoints retaining the browser CSRF/WAF/header
  baseline; propagate strict backend choices through Core, Studio, Nexus and the
  facade, with separate standalone dependency-graph checks.
- Add a separate fixed-price Stripe one-time checkout/receipt/event contract.
  This SDK foundation requires application-owned durable entitlements and new
  sandbox acceptance; existing generated billing remains subscription-only.

- Add the exact Stripe hosted-checkout origin to the SaaS starter's CSP so its
  POST/303 handoff works in Chromium. Preserve Core's strict default; document
  explicit provider changes, server-side URL binding and open-attempt recovery.
  `make:billing` reports the policy requirement without rewriting existing CSP.
  Add an intercepted Chromium policy regression without provider credentials.
- Allow ordinary curl, Wget, Python and Go clients through the default WAF
  User-Agent policy, fixing deployment health probes (RULLST-003). Preserve
  configurable crawler filtering, payload inspection, CSRF and secure headers.
  Existing explicitly configured blocklists remain application-owned.
- Validate Lemon Squeezy store/variant configuration; replace obsolete Paddle
  and Polar checkout with typed provider-specific contracts. Their legacy
  email/price-only methods and incomplete Wise email-transfer flows fail explicitly.
  Accept any valid bounded Stripe webhook signature during secret rotation.
- Accept any matching Paddle `h1` signature within bounded headers and reject
  duplicate timestamps, retaining raw-body verification and freshness checks.
- Preserve Polar RFC3339 billing periods and current customer contact fields.
  Reject non-subscription events, ambiguous identities and inconsistent states;
  distinguish scheduled cancellation from final revocation. Retain bounded
  legacy identity/period compatibility without treating orders as subscriptions.
- Add Polar product checkout with opaque external customer identity, explicit
  sandbox selection, optional typed trusted client IP, bound response and signed
  subscription events. Do not retry creation without provider evidence.
- Add Paddle customer provisioning, recurring transaction checkout through an
  approved Paddle.js payment page, read-only customer/transaction recovery and
  owner/attempt-bound signed subscription events. Reconcile current subscriptions
  and validate cancellation/pause responses on the selected sandbox/live API.
  Attempt metadata is not a provider idempotency guarantee; no blind retry or
  email-based customer claim is introduced.
- Require Razorpay subscription events to match their entity state and carry
  subscription/customer/plan IDs; stop treating authentication or standalone
  payments as active subscriptions. Handle charged, resumed and paused events.
- Require Lemon Squeezy subscription objects, lifecycle event/state agreement,
  numeric IDs, configured store binding and consistent test-mode fields.
  Correct `on_trial` normalization, preserve cancellation expiry, and reject
  invoice/payment events or malformed data as subscription snapshots.
- Reject InfinitePay's unreviewed live body-only webhook contract explicitly.
  Preserve explicit offline fixtures; require authenticated payment lookup and
  merchant/order/amount binding before enabling real callback processing.
- Read Stripe Basil billing periods from the subscription item, retaining the
  legacy period fallback. Require supported subscription events, bounded IDs,
  one complete price item and valid subscription states; reject ambiguous
  periods and stop accepting payment-status aliases as subscription status.
- Add an immutable verified Stripe subscription envelope retaining event/scope
  metadata and separate mutation/payload digests, without consuming replay
  admission before the caller's transaction. Production callers must reject
  mock mode and bind account/customer/owner before committing an inbox claim.
- Add customer-bound Stripe subscription checkout with explicit retry identity,
  immutable request digests, response/line-item binding and distinct offline
  receipts. Preserve legitimate Stripe hosted-URL fragments. Generated modules
  now persist customer ownership, attempts and session IDs before handoff.
- Add explicit Stripe customer creation with opaque owner metadata, optional
  contact data, immutable request digests and provider idempotency. Validate
  returned identity/mode and distinguish deterministic mocks; durable intent
  and customer binding remain required before checkout.
- Add a bound Stripe subscription read for reconciliation, validating the
  subscription/customer/owner/price/mode against persisted expectations.
  Preserve exact provider status and reject mocks as real state; callers must
  serialize reads with domain updates and handle invoice settlement separately.
- Generate HTTP 303 checkout redirects and a customer-ID-bound Stripe portal,
  retained application lockfiles, locked Docker builds and supported MSVC flags.
- Generate durable Stripe SaaS/`make:billing` integration on SQLx and Turso:
  account/mode-scoped provisioning, immutable checkout attempts, session recovery,
  signed Checkout/subscription events without email ownership, and current-state
  reconciliation under database revision fencing. Mixed credentials and other
  generated real providers remain unavailable. Existing application controllers
  and migrations require reviewed adoption; dependency updates do not rewrite them.
- Share SaaS billing models with `make:billing`, replacing the subscription
  lookup's hardcoded PostgreSQL placeholder with the ORM's parameterized query
  builder. Keep the SaaS Nexus metadata while avoiding backend-specific drift.
- Commit generated event receipts and billing customer/subscription changes
  atomically on SQLx and Turso, with conditional customer binding, bounded retired
  attempts, stale-read rejection, process-restart and rollback/retry fixtures.
- Add `SqlStripeEventInbox` under `webhook-sql`: retain scoped event/mutation
  identity and terminal outcomes in the same transaction as domain SQL.
  Reject conflicting content and mock/wrong-scope events, preserve exact retries
  at capacity, and roll back failures/cancellation before commit. Retention,
  authorized customer bindings, ordering and generated integration remain explicit.
- Share AI configuration resolution between Nexus and the client, including
  explicitly configured Groq and OpenAI-compatible models.
- Make standalone ORM strict profiles select only their SQLx backend when
  defaults are disabled. Preserve default convenience through `drivers-all`
  and document additive dependency edges that can broaden a consumer graph.
- Generate native enum codecs through the ORM's selected drivers, fixing
  backend-exclusive and no-driver compilation. Exercise enums in each isolated
  consumer; retain the macro crate's default expansion for the 12.0 runtime.

### Omni icons and Android signing

- Embed the existing Rullst logo as the default square icon source and regenerate
  platform icons after mobile initialization. Refuse to overwrite an existing
  application-owned shell; document reviewed migration instead.
- Add `cargo rullst omni android --release` without changing the public v12
  command enum. New Android shells configure application-owned release signing
  from four environment variables and fail when credentials are missing. Debug
  builds retain development signing; no shared keys, passwords in generated
  files, store publication or physical-device compatibility claims are added.
- Cover tool ordering, failure propagation and secret-free diagnostics. Extend
  hosted Android evidence with disposable-key release/certificate checks.
- Fix Windows strict-lint compilation and macOS root-alias handling in upgrade
  backup creation/restoration, preserving rejection of descendant symlinks.

### Mobile Nexus and Portfolio

- Fix the Nexus mobile drawer trapping navigation: provide a close button,
  backdrop dismissal, Escape/link dismissal, focus containment/return and
  synchronized expanded state. Preserve visible navigation without JavaScript
  and reset inert state across the desktop breakpoint.
- Make generated Portfolio views fluid below 900/640px, wrap long text and URLs,
  bound the project grid and respect reduced motion without hiding overflowing
  content. Previously generated applications need a reviewed CSS update.
- Exercise both real renderers in Chromium in the existing Linux workspace and
  generated-product shards; retain the full existing generated-project matrix.
  Document removal of the showcase's temporary Nexus HTML-rewriting middleware.

### Studio browser composition

- Serve the embedded CSS and request-stream client from raw and `/studio`-nested
  data-browser routers, fixing the unstyled embedded Portfolio/LMS shell.
- Resolve the browser's Cache navigation with an explicit unconnected state,
  without invented telemetry or cache mutation routes. Preserve the full local
  builder's explicitly supplied cache and verified-loopback access checks.
- Add HTTP regression contracts for root/nested assets, full/partial cache
  visits, caller-owned access layers and the complete local builder. Document
  removal of application-level workaround routes before upgrading existing
  showcases; dependency updates do not rewrite generated source or redeploy it.

### CLI updates and recovery

- Add explicit local native-artifact verification through certificate-bound
  GitHub attestation policy and bounded manifest/binary digest checks. It never
  executes or installs candidates, rejects offline before I/O, and requires a
  caller-installed verifier. Reports are not reusable installation authority.
- Explicitly unlock advisory cache writers on every return path, including
  errors, rather than relying on the last duplicate file handle closing. This
  addresses a macOS CI lock-contention failure during concurrent subprocesses.

- Prepare native CLI artifacts for Linux x64, Windows x64 and macOS x64/ARM64,
  with version smoke checks and bounded source/platform/digest inventories.
  Ordinary CI candidates carry no release tag. The admitted tag pipeline
  attests the files in a separate job without executing source and includes
  them in GitHub release assets. Candidate binaries cannot substitute for the
  admitted release's provenance, verification and installation policy.

- Pin managed upgrade requirements to the exact selected release and use
  `--locked` for the final Cargo check, preventing silent patch/minor drift.

- Add explicit advisory `cargo rullst update check` with an exact target,
  separate major/prerelease opt-ins, MSRV/platform presentation and a versioned
  JSON report. Offline mode refuses network access. Reuse bounded HTTPS discovery
  without changing the public v12 command enum; discovery grants no artifact,
  installation, project execution or deployment authority.

- Cache explicit discovery for six hours on Unix using a private, owner-checked
  directory, bounded single-link files, no-follow opens, a non-blocking writer
  lock and staged replacement. Offline reads revalidate the catalog and current
  selection policy; JSON includes metadata source/age. `--refresh` skips reads
  and `--no-cache` disables persistence. Dashboard notices remain process-local.
  Windows persistence now checks ownership, DACLs, path components, reparse
  points and hardlinks; native Windows cache contracts passed.
  This is not verified CLI installation.

- Add opt-in `update project prepare` with bounded private before/candidate
  copies of Git working contents, including dirty/untracked/deleted inputs and
  a legacy ignored root lockfile. Reuse the exact dependency editor and source
  catalog without compiling or applying changes; reject ambiguous requirements,
  downgrades, unsafe files and excessive findings. Emit versioned review JSON
  with no execution/application authority.

- Add explicit `update project verify` with a command preview, operation lock,
  source/plan revalidation and separate trusted-code consent. Resolve the exact
  target and run locked workspace checks/tests in a fresh private copy, with
  bounded commands/logs and supervised cancellation. Reject stale inputs,
  failed tests and unexpected source writes; reports grant no apply authority.
  Native and application/recovery fault checks remain mandatory release gates.

- Add explicit authenticated native CLI staging with a fresh non-yanked release
  selection, fixed official URLs, bounded HTTPS redirects and downloads,
  attestation before executable retrieval, and exact size/hash checks. Failed
  private stages are discarded. Staging executes and installs nothing; native
  and published-release acceptance remain required.

- Add authenticated installation preview for a new or receipt-owned private destination, binding
  exact source/files/root to a review digest and showing version probes and a
  pinned Cargo fallback without executing either. Reauthenticate prior manifest
  bytes, bind the prior receipt, reject altered/hardlinked/nonprivate binaries
  and refuse unknown files/package-manager takeover. Use the installed version
  to reject stale-CLI downgrades.

- Add digest-approved private CLI installation and explicit predecessor recovery,
  with destination-local locking, authenticated staged copies, bounded version
  probes, strict receipts and a persisted replacement intent. Preserve old
  executable entries, reject divergent recovery state and bound evidence
  retention. First-install recovery removes only recorded entries. Native
  interruption, filesystem-fault and full user-journey acceptance remain gates.

- Add opt-in `update guided` for CLI/project/both flows using the same checked
  commands, exact paths and separate review digests. Default-no prompts separate
  downloading, installation, trusted project execution/network and file
  application. Reject piped approval and unsupported project major jumps;
  report per-stage elapsed time and retain recovery instructions.

- Add explicit candidate review with revalidated command logs, source/file
  digests, a bounded full dependency diff and a review digest, without executing
  or applying the candidate. Normalize and deduplicate Cargo metadata paths
  before checking workspace membership, including Windows verbatim prefixes;
  preserve executable bits in both private copies to avoid false mode diffs.

- Add digest-approved application and recovery of the isolated candidate's
  manifests/root lockfile, with evidence/access-policy revalidation, shared
  source locks, staged directory-entry replacements and a persisted intent.
  Refuse divergent edits, avoid clobbering newly created lockfiles, and preserve
  unrelated files and hardlink aliases. Platform/fault acceptance is mandatory;
  unsupported extended metadata requires manual handling.

- Preflight the complete legacy upgrade backup before restoring any original.
  Bound index and snapshot sizes, reject duplicate/ambiguous paths and linked
  sources/targets, stage all replacements first, and replace directory entries
  without truncating hardlinked files. Automatic and persisted recovery share
  these checks. An interrupted apply reports partial progress and retains its
  backup; this is per-file replacement, not an all-files atomic transaction.

- Include `rullst-messaging` and an application's optional `cargo-rullst`
  dependency in workspace upgrades. Check the managed package allowlist against
  the publication inventory and test alias/workspace inheritance without
  rewriting similarly named third-party packages.

- Restrict advisory update discovery to interactive dashboard startup; ordinary
  commands, help and noninteractive use do not start the check. Respect offline,
  CI and notification opt-out flags. Retire the shared temporary version file
  in favor of a validated process-local result.
- Bound registry responses and total network/body duration, deny redirects and
  select only newer non-yanked stable versions in the current major. Add offline
  selection and loopback HTTP regressions, including a continuously trickling
  response. Advisory discovery remains separate from the explicit guided
  installation and project-acceptance commands above.

### CI tooling

- Reuse version-pinned prebuilt mdBook tooling in documentation and Pages jobs;
  retain the book, local-link, static-site and browser assertions.
- Resolve all ten locked fuzz dependency graphs before Clippy and campaign
  preparation. Reject stale locks early instead of relying on the ineffective
  metadata `--no-deps` check; retain the complete forty-target inventory.
- Limit single-target fuzz diagnostic preparation to its exact requested target
  with fail-closed package selection. Retain every release preflight target,
  sanitizer setting and campaign duration; add scheduling/failure regressions.
- Validate the complete threat manifest before builds, remove repeated Cargo
  target listings, and require exact non-ignored execution. Preserve all 59
  unique tests and every threat mapping.
- Materialize only the LMS for its eight threat mappings with the original
  application-test helper. Keep all eight normal project configurations,
  including ERP release builds; exclude only the redundant exact-name LMS
  wrapper there. Bound hosted nested compilation to two jobs.
- Add a read-only CI timing reporter with provenance/inventory validation.
  Skipped jobs stay visible but have no execution duration; malformed or reversed
  timing in executed jobs still fails. Measurements are not release admission,
  billing estimates or proof of security.
### Dependency maintenance

- Integrate Dependabot PRs #207–#212 into the 12.1 candidate: Clap 4.6.7,
  p12-keystore 0.3.2, SeaORM 2.0.3 and tinyvec 1.13.3, plus the reviewed
  installer, Python setup, spellcheck, benchmark and coverage Actions. Refresh
  the four ORM-dependent fuzz locks and retain immutable Action commit pins.
- Integrate the reviewed grouped Rust updates, zstd 0.14 and jsonschema 0.56
  into the compatible maintenance candidate; align manifest minimums and all
  independent fuzz lockfiles. Candidate-wide compatibility and release checks
  remain required before publication.
- Align pinned CodeQL sub-actions, update the installer and Rust setup Action
  with explicit warning behavior, and independently digest-pin the secret
  scanner container. Do not skip existing verification jobs.

### Native SES dependency compatibility

- Constrain optional `aws-ses` resolution to Smithy types 1.6.3: types 1.7
  changed `Document` while the current SDK still uses incompatible JSON 0.63.
  The root lockfile previously masked this fresh-consumer compilation failure.
  Apply the same resolver-only bound to the published 12.0.0 mail API baseline;
  retain AWS feature coverage and normal SemVer comparisons. Remove the bound
  only after upgrading the SDK/JSON train together and validating its public
  re-exports. Already published crate archives are unchanged.

### Documentation

- Connect versioned Rust references and HTTP/REST learning paths in the API
  index. Clarify that complete REST walkthroughs and reference audits remain
  follow-up work rather than claiming the index finishes the documentation.
- Document first-visit CSRF token extraction, ordinary/HTMX forms, safe error
  presentation and cookie/header troubleshooting; keep public AI chat protected.
  Add production-baseline HTTP regressions for valid submissions, preserved
  form data and denials before the handler. Keep the simple read-only HTMX search
  on GET instead of demonstrating a POST without its required token.
- Record the 12.1.0 delivery boundaries and updater/release acceptance evidence
  without presenting advisory discovery as installation or migration.
- Replace the completed v12 development program with a concise English release
  record and immutable publication receipts. Retire the CLI handoff and preserve
  older audits through archive links.
- Reconcile coverage, quality, migration commands, branch guidance and v13
  priorities with the published v12 source. Preserve the 190 historical claim
  classifications in a compact, validated dataset.
- Shorten and reorder the README without removing its verification dashboard;
  replace the framework comparison with focused Rullst capability links. Add
  Showcase, LMS and Portfolio links to the landing page, with responsive
  illustrated cards, finite animations and reduced-motion support.
- Make safe verification-efficiency improvements a shared v12 maintenance and
  v13 priority, with explicit inventory, cache-trust and release-evidence gates.

## [12.0.0] - 2026-09-15 🚀

> **Stable scope:** version 12 stabilizes the bounded public contracts described
> in `docs/src/spec.md`. It does not turn roadmap foundations, offline fixtures,
> provider protocol tests, physical-device builds, or fiscal preparation into
> production certification. Applications remain responsible for their own
> authorization, deployment, provider acceptance, operations, and recovery.

### Release closeout

- Promoted the `12.0.0-rc.1` release lineage without adding a new product
  feature. The stable candidate includes the bounded post-RC correctness and
  hardening changes listed below; its exact SHA must earn fresh local and
  hosted evidence rather than inheriting the RC result.
- Made Core's CSRF middleware request-idempotent when an explicitly protected
  application router is wrapped by the production `Server` security baseline.
  Nested layers now emit one token/cookie pair and accept the matching form
  submission instead of generating two divergent cookies; a two-layer GET/POST
  regression preserves the fail-closed double-submit contract.
- Hardened encrypted-session cookie extraction against empty, oversized,
  malformed and duplicate values across multiple Cookie fields, and made the
  logout cookie fail secure when the environment cannot be resolved.
- Made generated registration transactional. The complete LMS starter now
  creates the user and its explicit default demo-school membership atomically;
  detached identity-only profiles retain no school dependency. Generated
  logout, checkout and customer-portal mutations use CSRF-protected POST forms,
  and billing plan identifiers remain server-allowlisted.
- Hardened generated containers with the exact Rust toolchain, a non-root
  runtime user, CA certificates, explicit production/bind settings, secret-free
  build context defaults, copied static/config assets and a documented
  one-writer migration-job boundary.
- Removed third-party browser runtime dependencies from Studio's operator
  surfaces. Its compiled stylesheet and bounded request-stream client are now
  same-origin assets, while navigation and mutations work as ordinary links
  and forms without HTMX, Mermaid, remote fonts or a browser-side CSS compiler.
- Corrected the Omni Tauri scaffold's Windows MSVC PDB collision by giving its
  library and binary distinct target names. The `html!` parser now accepts and
  strips source-only HTML comments, and Core keeps strict `require-corp` COEP
  by default while validating explicit `credentialless` or `unsafe-none`
  application choices for reviewed cross-origin media boundaries.
- Reconciled package READMEs, installation examples, migration tutorials, the
  website, and the mdBook with the stable `12.0.0` release train. Crate-package
  links now use absolute public documentation or repository URLs so they remain
  useful when rendered by crates.io.
- Kept all sixteen crates on one atomic version and topological publication
  order. Their owner-configured GitHub Actions Trusted Publishers use the
  protected `crates-io` environment and short-lived OIDC credentials.
- The tag workflow derives these GitHub release notes from this exact changelog
  section, marks semantic prereleases explicitly, publishes verified package
  checksums, and uses GitHub's SHA-pinned build-provenance attestation. No named
  project-wide SLSA level or independent security certification is claimed.
- Historical RC evidence and limitations remain visible in the release audit.
  The exact `v12.0.0` tag repeated the required package, consumer, CLI,
  security, coverage, and release verification gates before all sixteen
  packages were published.

## [12.0.0-rc.1] - 2026-09-12 🚀

> **Release-candidate scope:** entries below describe an evaluation prerelease,
> not a stable-production guarantee, certification, benchmark, or exhaustive test
> claim. The current capability contract is `docs/src/spec.md`; CI artifacts tied
> to the immutable tag are authoritative for tests and provenance. Absolute
> wording in older development notes must not be
> interpreted as a guarantee. In particular, live NFS-e, MQTT transport/HSM/PQC, Alipay
> RSA2, Connect message-broker adapters, S3/R2 storage, and database replication
> remain fail-closed or roadmap capabilities as documented by the SST.
>
> **Correction convention:** an extraordinary historical claim is preserved in
> its original release section. An adjacent **v12 audited scope** note states
> what can be asserted now and, when useful, which part remains a worthwhile
> ambition. This makes corrections visible instead of silently rewriting the
> project's history.

### Release summary by user impact

#### Upgrade and compatibility

- Synchronized all 16 publishable packages and their internal requirements at
  `12.0.0-rc.1`. Release preflight now reads the locked graph; extracted
  package builds cap native parallelism and omit bundled DuckDB debug symbols
  so verification remains viable on bounded runners.
- Package auditing now rejects runtime SQLite state. Named in-memory SQLite
  DSNs no longer touch a backing file, the three historical zero-byte test
  artifacts were removed, and `rullst-messaging` now ships the workspace MIT
  license. The yanked transitive `wnaf 0.14.0` lock entry was replaced by
  `0.14.1`.
- The umbrella `rullst` facade now has a dedicated shared-local SQLite
  composition gate spanning Auth revocation, Capital quota, encrypted Connect
  tokens, Mail suppression, encrypted Messaging, Core queueing and aggregate
  lifecycle readiness. It proves restart/idempotent recovery, secret plaintext
  absence and isolated fail-closed corruption. It does not claim a
  cross-subsystem transaction, online backup, key management or multi-host
  coordination.
- `rullst-orm` advances its exact transitive `tinyvec` resolver guard from the
  broken 1.13.0 edge to the verified 1.13.2 fix. The alloc-only profile and the
  complete all-feature workspace suite now compile successfully while fresh
  published-package and SemVer baseline resolutions remain deterministic.
- The release dependency refresh adopts Argon2 0.6, JSON Schema 0.53,
  `roxmltree` 0.21 and Brotli 9 plus the current reviewed GitHub Action pins.
  Authentication uses Argon2 0.6's internally generated cryptographic salt;
  a fixed Argon2id v19 PHC regression proves existing password hashes remain
  verifiable without retaining the old crate or its API.
- JWT verification and newly scaffolded JWT middleware now use
  `jsonwebtoken`'s AWS-LC backend. This preserves the tested RS256 Google,
  Apple and generic OIDC paths while removing the vulnerable `rsa` crate and
  `RUSTSEC-2023-0071` from the production and all ten fuzz dependency graphs.
  Cargo Audit and the release workflow therefore run with no configured
  advisory exceptions.
- `rullst-connect/sqlite` adds a bounded shared-local lifecycle for encrypted
  OAuth token generations. The fixed schema stores only a pseudonymous binding
  digest, generation/key metadata and the existing account-bound AES-256-GCM
  envelope; it persists a 1–1,000,000 row ceiling and uses serialized
  transactions plus exact-successor compare-and-swap/conditional deletion.
  Restart, two-instance contention, stale writer, quota/configuration drift,
  key/tamper/corruption, plaintext-absence, symlink, public API and umbrella
  `oauth-sqlite` evidence fail closed. The host still owns the lease around a
  remote provider refresh, losing-call reconciliation, account authorization,
  key-manager/directory/backup operations, retries, revocation and multi-host
  replication.
- `rullst-orm` adds a separate identifier-preserving `DocumentInventory<T>`
  extension and bounded encrypted recovery for portable MongoDB, SurrealDB and
  deterministic-store documents. AES-256-GCM snapshots bind key-rotation ID,
  application namespace and collection, cap pagination/count/bytes, require two
  equal export scans and restore only into an empty or exact matching subset.
  Restore never replaces or deletes, supports retry after partial insertion and
  verifies the final inventory; a live matrix crosses
  MongoDB→SurrealDB→MongoDB. Applications still quiesce writers and own key
  custody, snapshot durability, retention and vendor backup/replication.
- `rullst-core` adds an opt-in `ApplicationLifecycle` shared by Server request
  admission and lifecycle-aware health probes. It has monotonic process phases,
  at most 32 immutable required-component bits, aggregate-only readiness JSON,
  fail-closed startup/dependency/drain behavior and a bounded wait for accepted
  requests. `Server::run_with_shutdown` accepts an explicit supervisor future;
  the default still handles OS signals. Tests cover a real ephemeral listener,
  startup failure, hot-swap admission, in-flight drain, timeout and poisoned
  component state. Dependency probes, authorization, replica/load-balancer
  coordination and deployment termination deadlines remain host concerns.
- `cargo-rullst` now backs project generation with all 18 public v12 structural
  profiles, an eight-case generated-test matrix crossing every blueprint plus
  hot/non-hot and release boundaries, and seven cases invoking the public CLI
  across primary database, AI, Redis and polyglot axes. Version 12 fixes
  database-backed scaffolds to Active Record and HTML applications to
  server-rendered `html!`/HTMX; the prerelease ORM/frontend selectors were
  removed because their implementations were not equivalent across blueprints.
  The optional storage multi-select and deterministic add-on flags remain. Hot
  profiles
  construct their generated routers with offline-safe defaults; the CLI-level
  polyglot case compiles while dedicated ORM matrices retain adapter runtime
  ownership. Upgrade process fixtures select v5/v6/v11 rules, prove atomic
  multi-member rollback and explicit keep/restore behavior, and reject
  symlinked Rust sources before a transaction. Provider accounts, production
  deployment and application acceptance remain external evidence.
- Source-built pre-release CLIs now retain the exact matching framework
  checkout when invoked outside the repository, instead of generating
  unavailable registry requirements. The interactive wizard labels optional
  persistence as a zero-or-more selection, removes capabilities already chosen
  by the primary profile or flags, and no longer offers Turso-primary to
  SQLx-specific blueprints. Failed initial migrations keep the generated files
  and print an actionable retry command with their exit status; the progress
  text now identifies the potentially multi-minute clean first build.
- The manual fuzz campaign now compiles its ORM parser target against the
  current edition, `syn` API and modular parser source, while the DLP target
  exercises the public byte-oriented masking boundary. This repairs two stale
  harnesses that failed during target construction before fuzz input ran.
- A follow-up security fuzz run found and fixed a stale sanitizer harness plus
  a real UTF-8 boundary panic in database-URL redaction. The DLP cursor now
  follows the shortened `*****` replacement rather than the pre-redaction `@`
  offset. A Unicode regression corpus seed and unit test preserve the failing
  shape; the repaired ORM parser, log-redactor and HTML/text-sanitizer targets
  each passed 100,000 local libFuzzer/AddressSanitizer executions.
- Fuzz and corpus workflows now pass an explicit
  `x86_64-unknown-linux-gnu` build target to every `cargo-fuzz` invocation.
  This prevents a statically linked install-action binary from implicitly
  selecting musl, whose static libc is incompatible with the AddressSanitizer
  preflight. The shared inventory validator rejects future commands that omit
  the target; a local GNU/ASan build exercised a real three-target fuzz package.
- Long-form verification now fails fast before consuming the release window:
  fuzzing compiles all 40 targets in ten package preflights before starting the
  5.5-hour campaigns, and offers a strict five-minute single-target diagnostic
  that the summary explicitly rejects as RC evidence. Weekly corpus work and
  the release campaign share content-addressed compiler outputs while retaining
  separate per-target corpora and exact failure reproducers. Every fuzz package
  now carries a validated lockfile, and preflight, campaign and corpus jobs
  reject unresolved or silently changed dependency graphs before accepting
  their evidence. The daily Cargo Audit gate scans the root plus all ten fuzz
  locks from one advisory-database fetch.
- The complete 40-target RC fuzz campaigns and focused follow-ups exposed
  compile-time denial-of-service paths in ORM derive rejection: model-wide
  `syn::Error::new_spanned` diagnostics and an unconditional `Field::span()`
  validation rendered pathological but parseable syntax trees. Diagnostics now
  point at bounded model, relation or field identifiers, regression corpus
  seeds retain all three discovered shapes, and the parser campaign enforces a
  ten-second per-input ceiling in addition to its existing 2 KiB input and 2
  GiB RSS limits. The latest exact ASan reproducer fell from a repeatable
  timeout (about 12.1 seconds) to about 30 milliseconds locally. A fresh
  five-minute local ASan campaign completed 1,740,804 executions with no
  finding, and hosted diagnostic run 34495340300 completed another 1,541,970
  executions in 301 seconds on `40c1b083`. The subsequent complete 40-target
  hosted campaign passed on `7697fb8a` in run `34642351302`; that evidence may
  be carried only across the final bounded CLI migration/workflow delta, which
  does not change a fuzz target or runtime parser.
- Restored the project's `🌐🦀📜 Rullst 📜🦀🌐` README identity and its broader
  “Intelligent, Security-Conscious, and Designed for Effortless Productivity —
  Because With Rullst, We Rule!” design intent across repository and
  landing-page metadata. General descriptions now call Rullst a framework
  suite rather than reducing the complete ecosystem to a web framework. The
  offline site validator now prevents the title, slogan and computed README
  workflow count from silently drifting again.
- The manual mutation campaign now divides its measured 14,391-mutant
  all-feature workspace inventory into 80 lossless shards of at most about 180
  candidates. The earlier 16-way attempt both exceeded the slowest jobs'
  5h30 runner bound and used an invalid default-feature baseline. The hosted
  command and `.cargo/mutants.toml` now agree on `all-features`; survived and
  timed-out mutants remain explicit informational evidence. A cheap exact-list
  preflight rejects inventory drift before the expensive matrix starts, and a
  strict aggregate binds the classified candidates to that reviewed list while
  rejecting absent, incomplete, overlapping, version-drifted or
  inventory-drifted artifacts and reports a conservative percentage without
  counting timeouts as caught. A validated tracked-production-file mode
  shortens correction feedback, while baseline, invocation and internal tool
  failures can no longer be hidden by the informational finding policy.
- `cargo rullst make:migration:auto` now treats SQLite schema metadata as
  untrusted input. It rejects non-portable bounded table and column identifiers
  before writing source, binds the table name in its metadata lookup, and has
  regressions proving newline-bearing identifiers cannot enter a generated Rust
  migration.
- Multi-platform CI now partitions the long public CLI and generated-blueprint
  contracts into eight total test shards, and deterministically fans feature
  boundaries and release-negative threat tests into four strict jobs each.
  Each threat-model shard primes the reviewed Cargo lock before deliberately
  offline generated-project checks, removing their former accidental reliance
  on another case having downloaded a transitive crate first.
  Generated profile/blueprint commands retain a single compiler job locally but
  use two on hosted CI, coverage, property and tag-verification runners.
  Manual diagnostics can select one operating system and shard, but only the
  complete matrix emits the SHA-bound quality scorecard. Same-repository pull
  requests reuse only their isolated compiler-cache scope; forks remain
  read-only and cannot populate the trusted main namespace. The tag verifier
  consumes that trusted namespace read-only while still executing every release
  assertion and package audit. Coverage remains one merge-safe report. Its
  second default-feature pass targets ORM, Studio, Nexus and the public facade,
  whose real SQLite tests are excluded by mutually exclusive all-feature
  profiles. An exact local gate independently rejects either the complete
  repository or framework-library path set below 90% before Codecov upload.
- `rullst-orm-macros` now parses model, relation, and SQLx attributes as
  structured nested metadata and fails closed on unknown, duplicate, orphaned,
  or conflicting options. Persisted `id`, tenant, soft-delete, and embedding
  targets are validated before generation; SQL identifiers and Rust callback
  names are bounded; unsupported SQLx shape mappings are explicit compile
  errors. Twenty-four compile-fail fixtures plus the `rullst-orm` runtime
  matrices exercise the derive/runtime boundary.
- `#[server_function]` now generates a bounded end-to-end transport instead of
  a default-on-error Wasm stub. Concrete async functions return
  `rullst::rpc::RpcResult<T>`; owned Serde arguments and results travel through
  the versioned `rullst.client` v1 envelope to an explicit generated Axum
  router. The 256 KiB codec, same-origin path grammar, correlation, JSON/version
  rejection, message-free failures, CSRF composition test, two-target Wasm
  compile proof and generated blank-project verification are executable.
  Authentication, authorization, tenant scope, application idempotency and
  browser/network interoperability beyond CI remain host or external evidence.
- `rullst-ai` adds `OpenAiCompatibleProvider` for explicit local and cloud
  endpoints implementing bounded OpenAI request shapes. Local HTTP is
  restricted to literal loopback IPs, with optional explicit Bearer
  authentication; cloud endpoints require HTTPS/Bearer or select deterministic
  mock mode from empty/`mock_*` keys. Optional embeddings, vision, JSON, and
  schema paths are declared per configuration; redirects/proxies are disabled
  and image/response sizes are bounded.
- `rullst-ai` adds a static-dispatch `StreamingAiClient<P>` and cloneable
  `AiCancellation`. Exact OpenAI-compatible configurations can opt into strict
  `text/event-stream` chat deltas with bounded raw bytes, chunk size/count,
  aggregate output, required `[DONE]`, guarded input and cancellation raced
  against both request and body reads. It does not claim that cancellation
  stops upstream billing, and non-compatible provider streaming remains explicit
  roadmap work.
- `rullst-ai` vision now has explicit guarded byte, local-file and remote-URL
  entry points. Local files require canonical exact-root admission and a byte
  budget; URLs require the deny-by-default `EgressFetcher`. Both paths check
  declared vision capability before I/O, cap input at 10 MiB, recognize JPEG
  SOI, full PNG, RIFF-WebP and GIF signatures and reject a contradictory remote
  media type. Host path trust, source authorization, decoder safety and exact
  model behavior remain external boundaries.
- `rullst-ai` adds `DurableRagAuditTrail` and `DurableToolAuditTrail` for
  bounded synchronous local evidence. Distinct versioned streams enforce byte
  and record ceilings, validate semantic events and SHA-256-framed records on
  restart, and fail closed on corruption, unsafe targets, competing-writer
  growth and uncertain durability. The streams are single-process and not
  authenticated; hosts retain permissions, rotation, retention, backup and
  external-delivery responsibility.
- `rullst-ai` adds an opt-in `AuditDeliveryClient` for bounded authenticated
  export of application-minimized audit events. It signs the exact JSON
  envelope with HMAC-SHA256 and key/timestamp metadata, preserves a stable
  event ID across bounded transient retries, supports explicit cancellation,
  disables redirects/proxies and requires a size-limited closed
  acknowledgement bound to that event. HTTPS is mandatory outside literal
  loopback development; empty/`mock_*` keys are offline. Receiver freshness,
  deduplication, authorization, persistence, retention, key operations and
  SIEM availability remain deployment contracts.
- `rullst-ai` adds `AdaptiveAiEvaluator<P>` for bounded application-defined
  multi-turn evaluations through static provider dispatch. Strategies can use
  one bounded response to construct the next prompt; independent turn,
  prompt/response, deadline and cancellation limits apply, provider failures
  stay low-cardinality, and the versioned JSON report retains no raw prompt,
  response or provider error. Deterministic tests validate orchestration and
  redaction, while every exact live model/configuration and domain corpus still
  requires operator execution and review.
- `rullst-auth` adds the opt-in `sqlite` profile for durable shared local auth
  state. `SqliteJwtRevocationStore` transactionally persists bounded JTI and
  monotonic session-version revocation for `verify_async`, while
  `SqlitePasskeyStore` supplies bounded device registration, inventory, rename,
  revocation and signature-counter CAS. Restart, two-instance contention,
  replay, quota and configuration-drift regressions are executable. Challenge
  state remains process-local, and multi-host replication, database encryption,
  refresh workflows and normative WebAuthn conformance remain external.
- `rullst-connect` adds storage-neutral `EncryptedTokenSnapshot` envelopes for
  refresh state. AES-256-GCM authenticates the version, rotation key ID,
  provider and trusted local-account binding; decryption revalidates every
  token/lifetime field and preserves the refresh generation. The application
  still owns durable writes, key custody/rotation, account authorization and
  cross-process compare-and-set or leases.
- Rullst v12 coordinates 16 publishable packages in one release train. Upgrade
  direct `rullst-*` dependencies together and review the
  [migration guides](docs/src/migration-v12.md),
  [feature matrix](docs/src/feature-matrix.md), and
  [compatibility policy](docs/src/compatibility-policy.md).
- Added the first-class `rullst-messaging` crate and umbrella `messaging`
  feature. Its bounded broker contract provides a versioned envelope,
  topic-scoped idempotency, consumer-group fan-out, expiring single-use ACK
  leases, retry, dead-letter inspection, explicit purge, deterministic time,
  redacted diagnostics, and concurrent contract tests. The opt-in
  `messaging-sqlite` profile adds a fixed-schema durable local adapter whose
  publications, claims, ACK/retry/DLQ transitions and purge use serialized
  SQLite transactions; restart, multi-instance contention, configuration drift
  and corrupt-row repair have executable regressions. It remains at least once,
  stores payloads unencrypted and does not claim Kafka, RabbitMQ, Redis Streams,
  NATS/JetStream, SQS/SNS, Google Pub/Sub, or Pulsar interoperability. A
  canonical bounded v1 envelope codec now freezes one deterministic byte
  fixture and rejects unknown/non-canonical/truncated frames; W3C version-00
  trace context propagates through an explicit `traceparent`/`tracestate`
  allowlist without baggage. Neither addition is a remote transport or tracing
  exporter. SQLite can now select an immutable explicit AES-256-GCM profile:
  randomized envelopes authenticate immutable row metadata and protect header
  values plus payloads, while a bounded primary/prior-key ring prevents unsafe
  retirement before old records are purged. Raw-state, restart, wrong-key,
  tamper, ciphertext-swap, profile-conflict, symlink and two-instance tests are
  executable. Routing/idempotency/delivery metadata remains visible, and key
  custody, protected backup/rollback handling and profile migration remain host
  responsibilities. The optional `orm-outbox` bridge binds one relational
  outbox stream to one broker topic, validates claimed JSON, publishes the
  durable event key as broker idempotency and ACKs the exact ORM lease second.
  Its crash-window regression reclaims after publish-before-ACK and proves an
  exact broker replay with one message. It does not claim a cross-system atomic
  transaction; worker supervision, cleanup, authorization and destination
  idempotency remain application work.
- Hardened the shared mail attachment contract: messages now fail closed above
  32 attachments, 20 MiB per item or 25 MiB aggregate; unsafe basenames,
  ambiguous MIME values, duplicate/unreferenced inline CIDs and inline assets
  without HTML are rejected. SMTP now emits the proper mixed/alternative/related
  MIME tree with attachments and inline Content-ID parts, bringing the named
  REST, native SES and SMTP transports onto the same bounded owned-byte model.
  Encoding may copy data, provider limits can be lower, and opaque file bytes
  are not malware- or DLP-inspected.
- Added opt-in Mail safety/operations wrappers using static dispatch. A bounded
  local attachment inspector rejects executable magic, spoofed known types,
  active PDF/SVG and recognized secrets/unsafe links before transport. A
  provider-neutral suppression guard offers process-local state or an opt-in
  file-backed SQLite store with immutable quotas, exact replay conflicts,
  monotonic bounce/complaint state and restart/two-instance evidence. A
  non-failing observer records only low-cardinality terminal outcomes. Provider
  webhook authentication, authoritative malware/CDR inspection, multi-host
  replication, external telemetry and inbox acceptance remain explicit host or
  provider responsibilities.
- Added a compact canonical capability-status view and a SHA-bound CI quality
  scorecard artifact for every main push/PR. The score evaluates engineering
  evidence and explicitly excludes feature completeness and certification.
- Nexus now supports opt-in tenant-scoped registered models. A declared text
  tenant column is hidden/read-only, is injected from a trusted Core
  `TenantContext` on create, and constrains every built-in list, search, edit,
  update, delete and batch path. Missing context fails closed. An independent
  opt-in required-audit policy writes a minimized actor/tenant/action/key/count/
  outcome/correlation/timestamp record in the same relational transaction and
  rolls the mutation back when audit storage is unavailable. The fixed table is
  same-database mutable evidence, not append-only/tamper-evident storage; host
  identity/membership, global/custom-route authorization, retention, backup,
  replication and immutable export remain external.
- Raised the v12 RC quality gate to A (90) for every publishable crate except
  the approved IoT floor of B (80). All 15 active non-IoT crates have reached
  their bounded audited local ceilings, totaling 1,509/1,509 campaign points;
  IoT remains the approved 83/B exception. Exact-SHA gates still condition each
  score. Policy values may move only with real implementation and evidence,
  never to make the release table look greener.
- Added a `no_std` OTA rollback-counter adapter to `rullst-iot`. The manager can
  load durable state and require an exact, strictly increasing compare-and-set
  before changing local state; public tests cover restart/replay, transient
  retry, corrupt load and stale-writer conflict. The trait does not implement or
  certify flash/HSM persistence, bootloader atomicity or power-loss recovery.
- Replaced the staged 80% framework-coverage threshold with one blocking 90%
  minimum for the whole repository, framework libraries, and changed lines.
  The README again exposes
  dynamic Codecov and OpenSSF values, the declared Rust 1.96.0 MSRV, and the
  tag-only release-provenance workflow while explicitly avoiding a project-wide
  SLSA Level 3 certification claim.
- Expanded honest whole-repository coverage with isolated process-level CLI
  contracts. The suite asserts generated files and repeat/failure behavior for
  scaffolds, inspection, packaging, controlled provider/deployment tools,
  database forwarding, real SQLite introspection and schema diff, Wasm/Omni,
  Academy evidence, mail/chat, and forced ejection recovery. Coverage CI now
  retains the exact JSON and text line summaries for 30 days alongside LCOV;
  Codecov measured candidate `27e81152` at 90.06% whole-repository coverage
  (74,219/82,408) and 91.33% for framework libraries (56,119/61,446). The same
  zero-tolerance
  gates must still pass on the exact frozen RC SHA.
- Aligned `cargo rullst audit` with governed RustSec release exceptions through
  a repeatable, strictly validated `--audit-ignore RUSTSEC-YYYY-NNNN` option.
  Successful excepted scans are reported as `NO FINDINGS OUTSIDE EXCEPTIONS` and retain
  every unresolved advisory in the evidence report; the release workflow still
  validates its exception IDs, owners and expiry before invoking the CLI.
- Added category-aware OAuth token revocation. `Provider::revoke_token` and
  `revoke_refresh_token` reject malformed/oversized values before transport;
  bounded protocol fixtures cover Google, GitHub, Discord, Apple, Auth0 and
  Cognito with their provider-specific authentication and token-type rules.
  `HttpRequest` and `HttpResponse` debug output now redacts credentials and
  payloads, revocation errors omit provider bodies, arbitrary invalid HTTP
  methods fail closed, and mock credentials stay network-free. Other
  providers still report unsupported, and remote revocation does not clear the
  host application's sessions or durable token state.
- `cargo rullst upgrade` is now a transactional, version-aware assistant. It
  offers human or versioned JSON dry runs, updates the exact Cargo workspace
  release train while preserving TOML formatting, recognizes renamed
  dependencies, scans known v5 source risks, snapshots manifests/lock/Rust
  sources, applies compiler fixes, validates with Cargo, and rolls back on
  failure. Path/git-only dependencies and application-owned data/security work
  remain explicit review items; the command never declares production
  readiness.
- The declared v12 MSRV is Rust 1.96.0. The default umbrella dependency enables
  ORM and the SQLite queue; Nexus, Studio, AI, auth, security, and other domain
  crates remain opt-in features.
- Rullst Omni now generates an application-identified, web-first Tauri shell.
  Product/version metadata inherit the host package or accept validated CLI
  overrides; mobile generation requires an application-owned reverse-DNS
  identifier. The packaged bootstrap has an exact-origin CSP, exposes no remote
  Tauri IPC and installs a native navigation policy that rejects cross-origin
  destinations. Managed localhost desktop startup now refuses a pre-used port,
  early backend exit and timeout instead of attaching to an unknown process or
  launching anyway. New path-aware workflows cover desktop crate checks on
  Linux/macOS/Windows and an Android debug APK alongside the existing iOS
  simulator compile gate; all three passed on the implementation SHA. The new
  portable `rullst.client` v1 boundary adds bounded positive-version
  negotiation, typed request/success/failure JSON, correlation/idempotency
  tokens, server time and stable message-free failure codes while excluding
  client authority. The new opt-in native `offline-sync` feature adds bounded
  account state, FIFO idempotent proposals, server revision/cursor application,
  explicit conflicts/full resync/recovery/logical erasure and randomized
  account-bound AES-256-GCM snapshots with revalidated quotas and closed schema.
  A static-dispatch coordinator adds bounded push/pull requests, mandatory
  per-request timeout, cursor-stall detection and typed run reports over an
  application-owned authenticated transport. It does not automatically mount
  persistence or HTTP/background networking: Keychain/Keystore, atomic platform
  storage, browser offline state, retry/backoff/background policy, future-schema
  migrations, physical devices, signing and store review remain explicit
  evidence boundaries.
- The generated Academy/LMS lesson boundary now distinguishes video and audio,
  accepts only HTTPS or absolute same-origin media sources, requires WebVTT
  captions for video, requires bounded transcript/language metadata for every
  lesson and keeps playback opt-in. Its materialized SQLite test verifies
  escaping, CSP nonce identity and fail-closed invalid-source/metadata cases.
  Rullst still does not claim media hosting/transcoding, caption quality,
  speech recognition, browser/device conformance or a complete learning
  product.
- Academy's generic activity contract no longer exposes a validator that can be
  handed client-authored points. `evaluate_activity` accepts only an evaluator's
  submission and uses static dispatch to build a result after owner, kind,
  attempt/ruleset, object-shaped state, time, score bounds and canonical
  SHA-256 evidence checks. The built-in `SingleChoiceEvaluator` computes
  correct/incorrect points, while the bounded `MatchingEvaluator` validates a
  complete permutation of at most eight server-owned pairs, scores it without
  trusting the client and canonicalizes order for exact replay. The
  complete-starter persistence and HTTP verticals are described immediately
  below; listening/game evaluator kinds remain open.
- The complete Academy starter now closes that first activity path with an
  owner-only `POST /activities/{id}/attempts` boundary. Its JSON accepts only an
  idempotency key and selected option; server state supplies identity, answer,
  policy, points, digest and time. The same transaction persists a bounded
  read-only activity attempt, `ScoreEvent` v2, leaderboard and outbox after
  revalidating the exact evaluator configuration under its policy lock. Identical
  retries are no-ops, while a changed option under the same key fails closed;
  attempt/event deduplication is server-scoped by learner and activity so one
  learner cannot reserve another learner's client key.
  Listening/game evaluators and quiz-path unification remain open.
- Academy now also generates owner-only
  `POST /activities/{id}/attempts/matching`. It accepts only bounded pair IDs and
  an attempt key, rejects missing/unknown/duplicate IDs, derives the answer map
  and score from the locked activity policy, and shares the same durable
  attempt/score/leaderboard/outbox transaction. Materialized tests cover order
  independence, partial server scoring, malformed input, exact retry and a
  changed pairing under the same key.
- Academy now generates owner-only `POST /activities/{id}/attempts/typed` with
  closed server-side accepted answers, a 512-byte/control-character boundary,
  trim plus optional Unicode lowercase comparison and exact policy binding. The
  durable replay key is a policy-bound SHA-256 digest, not the raw learner text;
  normalized-equivalent retries are no-ops and changed text under the same key
  conflicts. NFC/accent/fuzzy-language normalization remains application work.
- Academy activities can now opt into durable deterministic spaced review with
  the versioned `rullst-box-v1` policy. A newly applied authoritative score
  updates the learner/activity schedule inside the score transaction, while an
  exact replay cannot advance it. Owner-only `GET /reviews/due` derives learner
  and time server-side and rechecks school membership, course scope and active
  enrollment before returning a bounded queue. This inspectable algorithm is a
  foundation, not FSRS/SM-2 compatibility, efficacy evidence, speech learning
  or AI-personalized pedagogy; real PostgreSQL/MySQL contention remains open.
- Score automation now treats a globally valid achievement threshold above one
  activity's maximum as a valid non-match instead of poisoning that activity's
  outbox event. The generated regression covers the 70/80 boundary.
- `rullst-security::sha256_hex` now provides canonical lowercase SHA-256 for
  integrity identifiers without forcing an extra direct dependency into every
  LMS profile; its docs explicitly prohibit password/MAC misuse.
- `rullst-capital` now provides a bounded National NFS-e 1.01 preparation
  pipeline: checksum-pinned official production/restricted artifact manifests,
  strict ordinary-service DPS construction with integer money/rates, closed-
  catalogue validation of checksum-pinned official XSD sources (including one
  exact documented production regex compatibility normalization), protected
  PKCS#12 handling, enveloped inclusive-C14N/RSA-SHA256 XMLDSig with independent
  local verification, and bounded rustls mTLS client construction. The opt-in
  offline protocol codec now emits deterministic GZip/Base64 in the exact
  `dpsXmlGZipB64` request object and strictly separates bounded HTTP 201
  authorization from 400/403/500 rejection. It binds environment, DPS ID,
  50-digit access key, `infNFSe/@Id` and the embedded XMLDSig, rejecting unknown,
  malformed, mismatched, tampered and decompression-amplified input. Durable
  local command evidence now binds the selected environment to the signed
  `infDPS/tpAmb` and uses a named 256-bit HMAC chain to synchronize bounded
  prepared/authorized/rejected digests, suppress exact replay, reject conflicts,
  recover minimized pending descriptors across restart and expose an externally
  retainable exact-tip checkpoint. It stores no fiscal XML, access key,
  processing messages, response body or certificate data. ICP-Brasil/emitter
  trust, authoritative request/outbox storage, reconciliation, real A1
  restricted-environment evidence, independent review and SEFIN homologation
  remain open; live modes still perform no network I/O.
- Capital's reviewed live provider methods now use one fail-closed outbound
  contract with finite connect/request timeouts, disabled redirects and
  ambient proxies, one-MiB JSON limits, and bounded credential-free HTTPS
  checkout locations. `ProviderFailure` classifies request, transport, HTTP,
  rate-limit, oversized, malformed, and response-binding failures without
  retaining URLs, credentials, raw bodies, or transport diagnostics. Rullst
  performs no automatic billing mutation retry; idempotency, backoff and
  reconciliation remain application-owned.
- Capital's signed-webhook boundary now exposes both Axum and feature-gated
  Actix Web middleware over one canonical verifier. Both paths cap raw bodies
  at two megabytes, verify before dispatch, restore the exact payload, attach a
  normalized event and reject replay. The local store fails closed at capacity
  instead of evicting an active proof. The opt-in `webhook-sql` feature adds
  immutable bounded shared payload/event claims over SQLite, PostgreSQL, MySQL,
  and MariaDB, using the database transaction clock and including
  restart/contention/drift/live-protocol evidence plus a caller-transaction path
  that can bind a stable event ID to one relational
  mutation. Middleware admission is not exactly-once delivery; cross-system
  effects and reconciliation remain application-owned.
- `cargo rullst make:mail-invoice [Name]` and `make:mail-dunning [Name]`
  complete the bounded transactional-mail scaffold set. The fiscal template
  consumes typed Capital provenance and always labels `OfflineMock` as
  `[PREVIEW — NOT AUTHORIZED]`; the dunning template exposes explicit
  D+1/D+3/D+7 stages without inferring billing state, scheduling delivery, or
  mutating access. Both generated build paths run the mandatory mail pre-flight,
  and the materialized generator contract covers all seven variants, hostile
  markup/links, feature registration, collisions, Clippy, and runtime behavior.
- `cargo rullst make:billing --model` now generates backend-specific SQLx or
  Turso-primary models and reversible migrations, enables the exact facade
  features once, registers every module and refuses existing outputs. Its
  materialized two-backend contract runs Clippy, migrations and normalized
  webhook persistence, including a negative proving cross-owner subscription
  reuse is denied before the conflicting customer can be bound. Stripe and
  LemonSqueezy are the bounded scaffold choices; route mounting, plan policy,
  live provider validation and distributed reconciliation remain host-owned.
- Capital now exposes `SubscriptionHandle<P>` for validated, redacted,
  provider-bound `cancel()` and `pause()` operations. The explicit-provider path
  uses static dispatch; the global provider remains a compatibility path.
  `GracePeriod` adds a fallible half-open window capped at 366 days, and
  `#[derive(Billable)]` supports a complete optional start/end field pair while
  rejecting an incomplete pair. Persistence, authorization, trusted time,
  entitlement enforcement and provider scheduling remain application-owned.
- `TenantMailResolver` now accepts the trusted Core `TenantContext` directly
  for registration and delivery, validates every registry key, and returns a
  typed failure instead of treating an unavailable registry lock as a missing
  tenant. Its regression contract proves that two membership-derived contexts
  select separate drivers. Credential persistence, encryption, rotation, and
  distribution between processes remain application/deployment concerns.
- Mail failover is now disposition-aware. Provider HTTP responses, transport
  failures, rate limits with bounded delta `Retry-After`, SMTP transient replies,
  validation and configuration errors have typed classes; only transient or
  rate-limited primary failures reach a fallback or open the process-local
  circuit. Provider error bodies are bounded/redacted, telemetry uses structured
  low-cardinality fields, and circuit-state lock failures are typed instead of
  silently failing open. Distributed breaker coordination and alert operations
  remain deployment concerns.
- Mail scheduling is now durable through the built-in SQLite and Redis queues.
  `Queue::dispatch_at` and `Mail::enqueue` preserve a bounded UTC due time;
  workers cannot claim it early, consume the scheduling field before transport,
  and the Redis contract runs against the digest-pinned live service in CI and
  release verification. Direct Resend/SendGrid delivery retains provider-native
  scheduling, while real SMTP, Postmark, Log and SES-proxy paths fail closed for
  future direct delivery; offline fixtures may retain the metadata for assertions.
  Execution remains poll-dependent and at-least-once,
  not an exactly-once or provider-acceptance guarantee.
- SQLite queues now offer explicit bounded completed-job retention through
  `Queue::sqlite_with_completed_history`. Successes are still deleted by
  default; opt-in completion and pruning are atomic, retained payloads are
  visible to the real Studio snapshot, and a separate purge removes that
  history. Redis/custom inspection and host access/retention policy remain
  explicit boundaries.
- Studio's SQLx data browser now supports bounded primitive row updates and
  confirmed single-row deletion across SQLite, PostgreSQL, MySQL and MariaDB.
  The database supplies allowlisted table/column/complete-primary-key metadata,
  every value is typed and bound, unsupported codecs remain read-only, bodies
  are capped and affected-row count must equal one. Mutation handlers require
  the crate-private proof installed by the debug-loopback/same-origin access
  middleware, so importing the raw browser router cannot expose writes.
  Application tenant/RBAC, durable audit, rollback and shared production access
  remain outside Studio's local developer contract.
- Security's Schema Guard now compiles a bounded JSON Schema 2020-12 document
  or one explicit OpenAPI 3.1 component into reusable route-scoped Axum
  middleware. It preserves the exact media-type/syntax/duplicate-key/body/depth
  checks, rejects external references, disables network and filesystem schema
  retrieval, uses linear-time regexes and returns a value-free `422` on shape
  mismatch. Authentication, ownership, domain validation and non-JSON
  parameters remain separate application controls.
- Security now includes a deterministic aggregate `ThreatClassifier` and an
  opt-in proof-of-work gate. Challenges are OS-random, HMAC-authenticated,
  subject-bound, expiring, capacity-limited and atomically one-shot within one
  process. This does not claim AI/botnet attribution, traffic collection,
  autonomous blocking, distributed replay protection or DDoS prevention.
- `rullst-ai` now exposes static-dispatch `ChatMemory` and `StatefulChat`
  contracts. The bounded tenant-partitioned in-memory implementation supports
  deterministic offline work; opt-in `sql-memory` atomically persists each
  user/assistant exchange on SQLite, PostgreSQL, MySQL, or MariaDB. An even
  monotonic revision and transactional compare-and-swap reject stale
  cross-process writers without automatically repeating a provider call. Raw
  message encryption/retention, ownership within a tenant, provider audit,
  backups, migrations and conflict UX remain application concerns.
- Added an opt-in Polyglot persistence boundary to `rullst-orm`: typed document
  CRUD for MongoDB and SurrealDB, parameterized bounded OLAP queries for
  DuckDB, parameterized Turso/libSQL edge SQL with transactions and checksummed
  migrations, and bounded read-only ISO GQL for SurrealDB. The SQL Active
  Record API remains unchanged. Remote adapters support explicit deterministic
  offline modes; SurrealDB uses its public HTTP protocol rather than adding the
  BSL-licensed SDK. Umbrella `orm-mongodb`, `orm-duckdb`, `orm-turso`,
  `orm-surrealdb`, and `orm-polyglot` features mirror the lower-level flags.
- Added bounded native relational enum mapping to `rullst-orm`.
  `#[derive(Enum)]` now generates one validated label contract shared by
  string/Serde/`RullstValue` conversion and SQLx codecs;
  `Blueprint::native_enum` creates and exact-drift-checks named PostgreSQL
  types under `strict-postgres`, emits inline MySQL/MariaDB `ENUM`, and emits a
  SQLite `TEXT CHECK`. PostgreSQL through SQLx Any fails before DDL because it
  cannot decode custom types. Variant evolution and dependent-type cleanup
  remain explicit migration operations.
- Added bounded specialized datastore contracts to `rullst-orm`. `qdrant`
  provides validated dense-cosine collection/upsert/delete/query operations,
  deterministic fallback, authenticated protocol fixtures and a digest-pinned
  live lifecycle; `cargo rullst new --qdrant` scaffolds its features and safe
  environment boundary. `redis` now additionally provides namespaced Hash, Set
  and Sorted Set operations with bounded inputs/reads, TLS-required remote
  configuration, redacted ACL credentials, deterministic fallback and a pinned
  live lifecycle. These APIs do not claim arbitrary Qdrant search, Redis
  Lists/Streams, cluster/failover, tenant authorization or cross-store
  transactions.
- Added structured ORM telemetry for generated/raw queries, generated streams,
  managed transaction outcomes and Rullst-owned pool acquisitions. Rullst span
  fields omit SQL, bindings, model values, DSNs and error strings; the existing
  opt-in Core OpenTelemetry layer exports them when the host initializes it and
  remains responsible for filters, sampling and collector policy.
- Added a lockfile-pinned Criterion comparison for Rullst ORM, Diesel and
  SeaORM. Each gets one typed SQLite connection, an equivalent indexed schema,
  100 rows and the same SQLite policy; the suite measures find, filtered read,
  count, list-ten and insert/delete and publishes all results under one CI
  commit/runner. The first local smoke contradicted the historical “negligible
  overhead versus Diesel” wording, so no superiority claim is made.
- SQLite tests generated by `#[rullst_orm::test]` now serialize their sandbox
  transaction within each test process, preventing nondeterministic schema-lock
  failures while retaining parallel execution for server databases.
- The opt-in Axum `rullst-connect::mock_idp` is now a bounded signed OIDC
  fixture: validated HTTP-loopback issuer/callback, exact registered client,
  one-shot expiring authorization codes, S256 PKCE, nonce-bound EdDSA ID tokens,
  JWKS discovery and issued-bearer userinfo. Its deterministic key and
  credentials are public test material; it is neither a production IdP nor an
  OIDC conformance claim.
- Nexus semantic forms now fail closed against their registered metadata.
  Startup bounds and validates model/field identifiers, primary keys, labels,
  relations and enum options; mutation forms cap pair/value sizes, reject
  unknown or protected fields and duplicate non-Boolean inputs, normalize
  checkbox values, and validate enum, JSON, number, date, e-mail and HTTP(S)
  URL values before executing bound SQL. Boolean inference remains automatic;
  enum variants and multiline intent remain explicit metadata because Rust
  field types alone do not expose those semantics to the model derive.
- `rullst-connect::ReqwestClient` now has first-class explicit HTTP(S)
  corporate-proxy constructors with separately supplied Basic credentials,
  bounded endpoint syntax, HTTPS-required remote authentication, no ambient
  system-proxy fallback and a local protocol-level routing/auth contract.
  PAC/WPAD, SOCKS, proxy mTLS and production network certification are not
  claimed.
- `rullst-connect` now offers an opt-in Axum/tower-sessions authorization
  transaction. `begin_oauth_session` stores state + PKCE for ten minutes,
  `begin_oidc_session` also stores nonce, and `AuthSession` removes and
  immediately saves the sole active challenge before constant-time state
  validation, then exposes
  the exact typed exchange parameters. Expiry, mismatch, missing state, replay,
  replacement and debug redaction are regression-tested. Durable session
  storage, cookie/TLS configuration, account linking/recovery and live-provider
  conformance remain application and deployment boundaries. The generic
  tower-sessions store contract is not a distributed compare-and-delete;
  simultaneous already-loaded callbacks still require idempotent account/login
  effects or an application-owned atomic challenge store. Managed redirects
  also reject non-HTTPS/non-loopback destinations, URL credentials, fragments,
  and conflicting/duplicated state, nonce or PKCE parameters.
- Studio feature-flag toggles now invalidate every already-warm
  `DbFeatureDriver` cache in the same process immediately after the database
  update succeeds. The signal is a constant-size process epoch rather than an
  unbounded flag registry. Other processes and direct database writers still
  converge through their configured TTL unless the application distributes an
  invalidation signal.
- Replaced Turso's remote `libsql` SDK dependency with a direct, bounded Hrana
  HTTP v3 transport over the workspace Rustls client. Typed parameters, remote
  CRUD, checked migrations and conditional atomic batches retain live libSQL
  conformance, including rollback evidence. This removes the obsolete
  Hyper/Rustls chain responsible for the five RustSec failures without adding
  audit exceptions.
- Auditable SQLx models now require a validated user/service/system
  `AuditContext`, derive active-tenant metadata, retain optional correlation,
  and persist recursively redacted bounded create/update/delete records in the
  model savepoint. The v2 audit schema upgrades legacy tables while retaining
  legacy version identity. Eligible update revisions expose compensating
  restore with reason/source linkage, exact model/ID/tenant binding, stale-state
  checks, PostgreSQL/MySQL row locking, and fail-closed refusal for redacted,
  legacy, create/delete, malformed, or oversized revisions. Audit failure still
  rolls back the model mutation even when an outer caller catches it. Bulk
  per-row history, disaster recovery, trusted host identity derivation, and
  durable external export remain outside this contract.
- Hardened generated `.remember(seconds)` Redis query caching with versioned
  SHA-256 keys bound to an explicit application namespace, opaque tenant scope,
  table, SQL and typed bindings. Explicit and task-scoped transactions bypass
  cache, zero TTL is rejected, missing Redis configuration fails closed, and
  Redis transport/corrupt-entry failures fall back to the database. Generated
  model saves/deletes now invalidate active-tenant/table cache keys through a
  bounded scan after commit; rollback preserves the cache. CI and release gates exercise
  hits, TTL, corrupt-entry recovery, invalidation and both transaction APIs
  against a pinned live Redis service. Raw/bulk writes and Redis
  cluster/failover remain outside this contract.
- Added a bounded post-commit contract to `rullst-orm`: `after_commit` and the
  generated `committed` observer defer process-local effects until a direct
  generated save/delete or `Orm::transaction` has committed. Redis pub/sub and
  Scout projections use the same boundary, rollback discards callbacks, all
  queued callbacks are attempted, and `PostCommit` distinguishes effect failure
  after durable persistence. These generated callbacks remain process-local,
  and caller-owned raw SQLx transactions cannot expose their eventual commit.
  Nested generated savepoints now promote callbacks only after their own
  mutation succeeds, so a caught audit/savepoint failure cannot emit a later
  committed event when the outer transaction continues.
- Added an explicit database-backed transactional outbox to `rullst-orm`.
  Enqueue participates in the domain transaction, deduplicates exact payloads
  by stream/event key, rejects conflicting key reuse, and exposes bounded
  lease/token claiming, retry and dead-letter transitions. SQLite plus live
  PostgreSQL, MySQL and MariaDB contracts cover atomic commit/rollback and
  delivery state. Delivery remains at least once: consumers own idempotency,
  production migrations and the external dispatcher.
- Added feature-gated Scout adapters for Meilisearch, Elasticsearch and
  Algolia. They share bounded index/query/document/response rules, explicit
  offline fallbacks, fail-closed one-time configuration and visible search
  errors. Meilisearch runs against a digest-pinned live container; Elastic and
  Algolia protocol fixtures verify request/response contracts without claiming
  hosted-provider or cluster conformance.
- Added an opt-in typed `pgvector` contract. Vector and distance inputs now use
  SQL bindings, ORDER BY bindings retain SQL-position order regardless of
  builder call order, and a digest-pinned PostgreSQL + pgvector matrix covers
  extension setup, typed inserts, L2 thresholds and cosine ordering. Full RAG
  policy, provider/model evaluation and production index tuning remain outside
  this bounded query contract.
- Query-builder execution now assembles CTE, JOIN, WHERE/HAVING and ORDER BY
  bindings in emitted SQL-clause order rather than method-call order. An SQLite
  regression calls those builders in reverse order and exercises `get`,
  `count`, and `paginate`.
- Added a bounded Turso-primary ORM profile for blank/API applications.
  `#[derive(Orm)] #[orm(backend = "turso")]` generates typed CRUD, equality
  filters, ordering, pagination and count methods. `TursoOrm` initializes the
  configured local or remote store; generated projects support persistent
  offline development plus checked `db:migrate`, `db:status`, and
  `db:rollback`. `make:model --migration` and `make:migration` retain the
  selected libSQL backend. SQLx-specific non-blank blueprints, relation/hook
  parity, schema auto-diff, seed generation, and transparent replication remain
  outside this bounded profile.
- The project wizard now distinguishes the primary relational ORM database
  (SQLite, PostgreSQL, MySQL, or separately contract-tested MariaDB) from
  optional Turso, MongoDB, DuckDB, SurrealDB, and Qdrant capabilities. Deterministic
  `--database`, `--turso`, `--mongodb`, `--duckdb`, `--surrealdb`, and `--qdrant` flags
  generate the corresponding feature and environment configuration. This
  supersedes the earlier v12 sidecar-only Turso scaffold claim; transparent
  replication is not implied.
- Clarified SQLite, PostgreSQL, MySQL, and MariaDB as SQLx Active Record
  primaries and Turso/libSQL as a separate typed primary for the bounded
  blank/API profile. Turso is relational, but the framework does not imply
  universal SQLx feature parity or transparent replica synchronization.

#### Safer application and administration boundaries

- The manual OWASP ZAP workflow now materializes fresh blank REST API and
  complete LMS applications through the release CLI, builds and migrates them
  in production mode, and treats every ZAP warning/failure as blocking while
  retaining informational findings. The deliberately CDN-backed blog showcase
  is reported separately as informational. This work also made Core dynamic
  responses default to `Cache-Control: no-store` unless a handler provides an
  explicit policy, and stopped the blank/API database status from returning
  internal SQL diagnostics; details remain server-side logs. The scan exposed
  missing CSRF fields in the blog showcase, which now renders the exact
  request-scoped token and rejects missing or mismatched submissions. The same
  audited contract now protects the state-changing Blank and ERP generated
  forms, including their HTMX requests, in development as well as production.
- Fixed the DAST build selector so `cargo-rullst` and the release blog binary
  are built as explicit targets and asserted executable before any server is
  started. A package-wide `--bin cargo-rullst` filter previously skipped the
  blog executable while still returning a successful Cargo build.
- Pass each DAST rule file explicitly to `zap-baseline.py`. The pinned baseline
  action forwards its `rules_file_name` input only when at least one rule is
  `IGNORE`; Rullst intentionally uses auditable `INFO` explanations instead,
  so the former input silently left those configs inactive. Unlisted warnings
  remain blocking for the generated REST and LMS surfaces.
- Corrected the Capital Actix guide URL to the deployed mdBook path and excluded
  intentional localhost tutorial endpoints from the external-link probe; local
  repository links remain covered by the blocking offline fragment check.
- Added native AWS SES v2 delivery behind `rullst-mail/aws-ses` and umbrella
  `mail-aws-ses`. `AwsSesDriver` delegates regional SigV4 and transport to the
  official AWS SDK, accepts static/temporary credentials, caller-owned rotating
  providers or a complete SDK config, serializes HTML/text, attachments/CID and
  RFC 8058 headers, rejects SES field/40 MiB encoded limits before network,
  preserves bounded rate-limit metadata and requires a non-empty SES
  `MessageId` on success. A loopback contract verifies the signed
  `ses/aws4_request`, session token, payload and typed/redacted rejection
  without contacting AWS. The facade uses
  native mode only when both standard AWS credential variables are present;
  the old constructor remains a deterministic mock or explicit trusted bearer
  proxy and can never send an unsigned AWS request. Account identity/domain
  verification, sandbox exit, IAM policy, quotas, reputation, suppression,
  live acceptance and inbox delivery remain external evidence.
- `rullst-connect::UniversalProfile` now provides the credential-free normalized
  OAuth identity projection. `ConnectUser` serialization no longer emits access
  or refresh tokens; applications must store credentials through an explicit
  encrypted lifecycle.
- `rullst-connect::AutoRefreshingSession<P>` now turns provider `expires_in`
  into a bounded process-local refresh boundary. Token state is user-bound and
  redacted, provider calls cannot overlap, waiting callers reuse a successful
  refresh, rotated credentials replace prior state only after validation, and
  failure preserves the old generation. Encrypted persistence, cross-process
  leasing, retry/backoff, local-session logout/reconciliation, reauthentication
  and revocation outside the named adapter set remain application policy.
- `#[derive(rullst::Billable)]` is now exported by the umbrella facade,
  preserves generic model parameters, and emits a focused compile error when a
  named e-mail field is absent. Invoice HTML escapes all application-supplied
  text fields before rendering.
- `Billable::charge_with` and the global-provider `charge` helper now provide a
  bounded immediate-charge contract instead of the unsafe historical
  `charge(amount)` shorthand. Requests use integer minor units and require
  currency, provider customer/payment-method IDs and an application idempotency
  key. Stripe Payment Intents forwards that key, confirms off-session, binds the
  response to amount/currency and accepts only successful/processing states;
  exact mock retries are deterministic with a distinct non-success `Mock` status
  and sensitive identifiers are redacted. Other adapters fail explicitly until
  their direct-charge path is reviewed.
- Added opt-in bounded paid-invoice delivery. `invoice-pdf` validates legacy
  invoice money into exact minor units and renders paginated A4 PDF with an
  embedded WinAnsi font or checked caller font. `PaidInvoice` requires final
  `Succeeded` evidence matching e-mail, amount and currency; the downstream
  `rullst-mail/capital-invoice` bridge attaches HTML/PDF, applies pre-flight and
  sends through the facade or a static driver. Its stable key supports a
  caller-owned durable outbox; webhook orchestration and exactly-once delivery
  are not claimed.
- Replaced live use of the ambiguous legacy metered-usage method with the
  static-dispatch `MeteredBillingProvider` boundary. `StripeMeterEvent` now
  emits the current Meter Events form contract and binds customer, meter name,
  value, timestamp and identifier; `LemonSqueezyUsageRecord` emits the current
  JSON:API subscription-item relationship and binds quantity/action. Responses
  are capped at one MiB, identities are redacted and offline mocks are
  deterministic/non-live. Stripe exposes rolling provider deduplication, while
  Lemon explicitly requires a caller-owned durable outbox key; live account
  acceptance, reconciliation and entitlement policy are not claimed.
- Completed the bounded coupon/trial contract. `CouponCode` validates and
  redacts identifiers; Stripe now sends `discounts[0][coupon]`, expands the
  resulting discount and binds both subscription and coupon. Lemon Squeezy and
  unreviewed adapters fail explicitly for post-checkout live coupon mutation.
  `Billable`/`SubscriptionHandle::extend_trial(15)` now means 15 bounded days;
  the explicit-clock variant gives stable retries, while Stripe form and Lemon
  JSON:API fixtures bind the returned trial expiration. Authorization,
  command serialization, webhook reconciliation, provider billing effects and
  real-account acceptance remain host/release work.
- Added shared Team/Workspace resource quotas. `BillingSubject::from_tenant`
  binds accounting to trusted tenant state and `Billable::quota_request`
  derives the limit from the subscription owner. `QuotaGate` reserves before
  executing, suppresses exact replay and compensates ordinary operation
  failures. The opt-in `quota-sql` store uses an idempotent claim plus atomic
  conditional counter on SQLite, PostgreSQL, MySQL and MariaDB, and exposes a
  caller-owned transaction path so the quota and domain insert can commit or
  roll back together. Local and live-container concurrency tests prove the
  shared limit. SQLite fixtures use normalized repository-relative URLs so the
  same file-backed concurrency contract runs on Windows. Membership, tier/webhook
  reconciliation, migrations, abandoned standalone reservation policy and
  Turso/NoSQL stores remain host boundaries.
- `cargo rullst make:iot` now validates device identifiers, refuses traversal
  and collisions, enables the umbrella `iot` feature, registers generated
  modules, and is checked by compiling a materialized application. IoT HTML
  cards escape untrusted labels and report `SNAPSHOT` instead of inventing an
  online state; anomaly evaluation fails closed for non-finite inputs and
  Digital Twin serialization exposes a fallible API with a safe JSON fallback.
  These changes do not add hardware, network, firmware or realtime drivers.
- `rullst-iot` now provides bounded `no_std` MQTT 5 PUBLISH and RFC 7252 CoAP
  base-request encoders with typed failures, official-format vectors, public API
  and deterministic robustness tests. MQTT topic/QoS/packet-ID/length rules and
  CoAP token/option/payload ordering fail closed under local 1 MiB/1152-byte
  ceilings. This is packet construction only: connections, TLS/DTLS, broker
  negotiation, acknowledgements, retries, LwM2M and interoperability remain
  outside the implemented scope.
- `rullst-security` now provides `DurableSiemSpool`, a bounded single-process
  local persistence boundary for normalized unsigned security-event v1 frames.
  Exact byte/record quotas, a version/length/SHA-256 frame, `sync_data`, restart,
  quota, corruption, symlink and external-change tests make local failure
  observable. SHA-256 is not source authentication, and directory trust,
  rotation, retention, multi-process exclusion, retry, acknowledgement,
  dead-letter handling and external SIEM delivery remain operator work.
- `rullst-security` now also provides an opt-in `AuthenticatedSiemSpool` whose
  domain-separated HMAC-SHA256 frames bind sequence, named rotation key,
  predecessor and exact normalized event bytes. One active and at most seven
  historical keys are held in zeroizing storage; restart rejects forgery,
  wrong/missing keys, reordering and removed interior frames. Valid-tail
  rollback still requires a separately trusted checkpoint, and external SIEM
  transport, retry, acknowledgement and dead-letter policy remain outside the
  bounded local journal.
- `cargo rullst make:mail` now generates all five exposed variants through the
  public facade, enables `mailer`, validates identifiers, refuses traversal and
  collisions, registers modules and escapes dynamic HTML. A materialized
  application passes strict Clippy and adversarial rendering. `MailFactory`
  fixtures use the same escaping primitive. The former unsigned AWS SES path
  fails closed; native SES v2 is now a separate opt-in path signed by the
  official AWS SDK, while deterministic offline mode and the explicit
  HTTPS/loopback bearer proxy remain available. Tracking tokens are documented
  as authenticated but not encrypted, and provider-specific
  scheduling/attachment limits stay explicit.
- Nexus fails closed unless an access policy is selected. Its local convenience
  policy is limited to debug builds and a verified loopback peer; generated
  release applications require valid credentials. `#[derive(Nexus)]` now has
  compile-checked model/field metadata for labels, icons, primary keys and
  explicit semantic widgets. Registered views escape model metadata, and
  bounded parameterized batch actions support deletion plus deactivation only
  for writable Boolean `is_active`/`active` fields.
- Generated projects use explicit CORS allowlists, exact CSRF webhook
  exemptions, ownership checks on parameterized data routes, and bounded WAF
  body inspection. Existing generated applications must apply the
  [CORS migration advisory](docs/src/cors-scaffold-security-advisory.md)
  manually.
- Session, webhook, audit-chain, OTA, DLP, RASP, Login Jail, and secret-handling
  paths received fail-closed validation and negative-path tests. The canonical
  [security claims ledger](docs/src/v12-security-claims.md) links each announced
  behavior to code, tests, and a known limit. These controls are defense in
  depth, not certification or universal attack prevention.
- `rullst-security` now rejects weak fingerprint keys, invalid client networks,
  unsafe deception paths, malformed/duplicate-key JSON and nested unsafe LLM
  prompts. Log redaction handles repeated Bearer and assignment values. MFA uses
  OS randomness for 160-bit TOTP secrets and can render an actual bounded SVG
  QR; Login Jail offers an async API that applies its progressive delay.
- Security CLI evidence was made fail-closed: an explicitly requested Geiger or
  SBOM check can no longer silently fail, the doctor parses the installed Rust
  version against MSRV and verifies autofix results, the managed hook runs
  all-feature Clippy plus bounded unsafe/IDOR checks, and the CycloneDX 1.5 SBOM
  uses parsed Cargo metadata, a valid UUID serial and unique component refs.
- Audited all 45 unique historical ORM `[x]` claims and removed a duplicated
  roadmap body. The current ledger records 26 bounded integral contracts or
  reproducible evidence items and 19 partial foundations; 100% means
  classified, not fully implemented, and the comparative benchmark refuted the
  old performance conclusion instead of confirming it.
- SQLx models declaring `tenant_column` now fail closed outside
  `with_tenant(...)`, validate the tenant field/type during macro expansion,
  inject scoped reads and reject cross-tenant full/partial updates and instance
  mutations. Reviewed global maintenance paths use explicit `unscoped()`.
- Hardened ORM structural/value boundaries: join builders reject invalid tables,
  columns and operators (including constrained joins); pgvector helpers reject
  empty/non-finite vectors and invalid distances; pagination/chunking reject
  zero sizes. Partial updates can no longer bypass model policies.
- Added fallible SQLx `chunk_by_id` and `chunk_by_id_with_tx` keyset traversal
  for generated `i32` primary keys. A SQLite regression deletes processed rows
  while proving that later IDs are not skipped by offset drift.
- Made implicit model deletes with marked direct soft-delete cascades atomic.
  Generated code reuses active transactions or creates its own transaction;
  a forced child-trigger failure proves that the parent mutation rolls back.
- Bound generated magic filters for `String`, `i32`, `f64` and `bool` fields to
  their persisted Rust value types. Dynamic column/raw query APIs remain
  explicit runtime-checked escape hatches.
- Added explicit typed inverse `morph_to` relations with macro-validated
  persisted ID/discriminator fields, lazy target discrimination, constrained
  loading and batched eager loading. `morph_name` now matches the documented
  syntax and morph foreign-key overrides are honored.
- SQLx migration tracking is written after each successful migration, so a later
  failure cannot make earlier DDL appear pending; PostgreSQL rollback uses native
  placeholders. Transaction regressions now assert database rollback state
  rather than merely checking that an error value was returned.

#### AI contracts

- Every built-in provider exposes machine-readable capabilities for text, chat,
  embeddings, vision, JSON/schema, streaming, tools, deadlines, retries, and
  cancellation. Unsupported capabilities remain explicit in the
  [provider matrix](docs/src/ai-provider-capabilities.md).
- Guardrail results now use `passed_heuristics`; the former `is_safe` name is a
  deprecated compatibility alias. Passing a filter or schema does not authorize
  tools or make model output trustworthy.
- Local `ToolRegistry` dispatch now requires an exact allowlist, authenticated
  principal authorization supplied by the application, closed bounded JSON, a
  call budget, and a mandatory audit sink. Destructive/financial approvals are
  one-use and bound to the exact payload; durable production auditing and domain
  authorization remain application responsibilities.
- Added a bounded tenant-aware `RagPipeline` that performs guarded embedding,
  static-dispatch retrieval, Unicode-safe context budgeting, guarded generation,
  source reporting, and mandatory secret-minimized audit in one operation. A
  tenant-partitioned process-local cosine retriever supports offline contracts;
  authoritative datastore authorization, durable external adapters, ingestion,
  output policy, and live-model evaluation remain application boundaries.

#### Local development and observability

- Studio now accepts bounded distributed diagnostics through separately
  mounted push-only routers, each bound to one producer name/key. Exact
  body/source/timestamp/nonce HMAC-SHA256,
  60-second freshness, atomic replay rejection, closed v1 spans and a bounded
  idempotent store feed slow-SQL and repeated-label heuristics without
  accepting SQL, bindings, attributes, headers, bodies or errors. The viewer
  remains debug-loopback-only; TLS, key rotation, clock sync, durability and
  producer authorization remain deployment work.
- Core memory and Redis caches now expose an opt-in, at-most-200-entry
  metadata-only inspection contract, with a digest-pinned live Redis gate.
  Studio displays at most 100 entries as process-bound HMAC identifiers with
  size/TTL and allows only individual verified-local invalidation. Cache
  values, exact logical keys and bulk flush stay out of the browser; custom
  drivers fail explicitly until they implement inspection.
- `cargo rullst new --default` can now pin the ORM architecture, frontend
  profile, hot-reload boundary, AI and Redis capabilities, or an explicit
  database-free blank starter. Generated SQLx applications disable umbrella
  defaults and select exactly one strict primary backend instead of allowing an
  implicit SQLite profile to mask PostgreSQL/MySQL/MariaDB choices. A public-CLI
  materialization gate crosses the distinct blueprint, backend, frontend, ORM,
  API, hot-reload, AI, Redis and polyglot axes and compiles the generated
  applications with a memory-conscious single-job native dependency build.
- Rebuilt `cargo rullst dash` as a bounded, responsive development control
  surface. It now probes the application and Studio ports, monitors the owned
  child exit state, reports database configuration rather than inventing a
  connection, runs migrations asynchronously with their real result, supports
  pane focus/search/level filtering and restores terminal/process state on
  failures. The command interface and dashboard add adaptive neon animation and
  a robot/crab/gear/scroll terminal mascot; `RULLST_REDUCED_MOTION=1` and
  `NO_COLOR=1` provide static and color-free modes, and non-terminal `dash`
  invocation fails with guidance to use `dev`.
- Hardened the opt-in development hot-reload boundary. The CLI now activates
  hot mode only for a generated `cdylib`/initializer profile, coalesces every
  notified path, captures bounded asynchronous build diagnostics, checks the
  reload HTTP status and reports measured duration. A fresh 256-bit per-session
  token authenticates the internal swap in constant time, swaps are serialized,
  retained libraries have a 64-generation ceiling, and the browser client is a
  same-origin offline asset with bounded reconnect backoff. Failed builds/swaps
  leave the prior router serving; browser updates are reliable full-page
  refreshes rather than an unverified DOM-state-preserving claim.
- Expanded the umbrella boundary matrix to compile all 45 public features in
  isolation and fail when its rows drift from the manifest. The tag-only
  packaged consumer now derives and enables the full feature set from the
  extracted `.crate` manifest instead of relying on a partial static list.
- Restored `rullst-iot` test compilation without default features by importing
  the required `alloc` vector macro and string-conversion trait explicitly.
- Made durable messaging SQLite fixtures portable across Unix and Windows by
  generating slash-normalized relative file URLs instead of verbatim
  canonical Windows paths.
- Reworked the public landing page into a self-contained, responsive product
  and contribution entry point while preserving the v5 EOL/v12 NO-GO warning
  and the dedication at both boundaries. The benchmark root is now a central
  hub for all eight published groups and explains why other crates use
  risk-appropriate evidence instead of decorative microbenchmarks. Pages and
  documentation CI validate semantic HTML, local assets, CSP, JavaScript
  syntax, links and accessibility text before deployment.
- Added an English [Why Rullst?](docs/src/why-Rullst.md) guide that summarizes
  the framework's implemented technical differentiators, suitable use cases,
  explicit limits, and evaluation path without presenting roadmap work as a
  stable capability.

- Dependabot now targets the active `main` line for both Cargo and GitHub Actions;
  the frozen `v5` branch receives no routine dependency maintenance. The v12
  dependency baseline incorporates the open Cargo update set, including the
  `jsonwebtoken`, `aes-gcm`, `p256`, `tokio-tungstenite`, `syn`, `tera`,
  `base64`, and `validator` major trains; the lockfile no longer contains
  yanked packages. The remaining RSA advisory has no fixed upstream release
  and stays bounded by the documented exception policy.
- `rullst-auth` now declares the `rand_core/getrandom` capability used by
  Argon2 salt generation directly, so isolated generated applications no longer
  depend on accidental workspace feature unification.
- SemVer CI resolves the exact latest non-yanked crates.io baseline for every
  supported, already-published library target. Packages awaiting their first
  publication and proc-macro/binary API surfaces unsupported by the checker are
  reported explicitly instead of being presented as verified.
- The README keeps a compact v12 preview quick start and links to the complete
  cross-platform Zero-to-Hero tutorial, including typed startup error
  propagation and an explicit warning against deploying from mutable `main`.
- Repository governance now uses protected `main` as the active v12 integration
  and future release source, short-lived reviewed branches for normal work, and
  a frozen `v5` branch for the exact legacy source baseline. This branch move
  does not publish or certify v12.
- Coverage uploads now use GitHub OIDC instead of a long-lived Codecov upload
  secret; LCOV generation and upload failures remain blocking.
- README performance language now distinguishes compile-time expansion from
  runtime dispatch, identifies benchmark scope and historical comparison data,
  and replaces the unsupported ecosystem scorecard with a source-linked
  architectural positioning guide.
- Added working `#[orm(encrypted)]` persistence for `String` and
  `Option<String>` fields. Generated writes use authenticated AES-256-GCM
  `RULLST:v2` envelopes, generated reads decrypt before hooks, Redis query
  caches retain ciphertext, keyrings support rotation, and unsafe query-builder
  operations on randomized fields fail explicitly. Added end-to-end rotation,
  tamper, nullable-field, pluck, and query-boundary coverage.
- Aligned `FieldEncryptor` writes with the specified `RULLST:v2` envelope while
  retaining migration reads for the development-era `ENC:v2` prefix. Corrected
  Vault documentation to describe zeroization as bounded memory hygiene rather
  than heap-dump prevention.
- Hardened `make:models-from-db`: metadata lookups now bind table names for all
  three supported drivers, table module identifiers are normalized, SQL
  identifiers are allowlisted, and collisions or columns requiring unsupported
  ORM remapping fail before files are written.
- Studio Radar reports real process CPU on Windows after a sampling interval,
  refreshes KPIs from `/api/radar`, and keeps unavailable probes visibly
  unavailable.
- Audited all seven historical Studio roadmap claims. The data browser now
  rejects non-ASCII dynamic identifiers, reports query failures instead of
  rendering fake empty success and casts inspected values portably through
  SQLx Any. ER metadata lookups are parameterized for SQLite, PostgreSQL,
  MySQL/MariaDB; Mermaid identifiers are normalized under strict rendering.
  Request-log markup is escaped, completed queue records are counted only when
  a backend retains them, and the environment page adds a secret-free typed
  configuration projection. SQLite now provides an explicit bounded retained
  history while keeping deletion as the default. The later bounded primitive
  write contract supersedes this audit checkpoint's read-only browser state;
  automatic OpenAPI inference, secret-bearing request capture and Redis queue
  inspection remain explicitly outside the current contract.
- Studio's debug-only local capability now verifies the direct loopback peer and
  local `Host`, and requires same-origin `Origin` on unsafe methods. This closes
  the supported local browser boundary against direct remote access, DNS
  rebinding and cross-origin mutation without claiming production
  authentication.
- Studio no longer infers an active security guard, AI-provider reachability,
  revenue, worker state or migration success from environment variables, event
  names or empty registries. Unsupported queue operations propagate typed
  errors; migration compatibility handlers return `501`; application revenue
  snapshots and webhook inspection remain explicitly supplied and process-local.
- Removed the legacy Studio `/tools/*` aliases; supported pages use the clean
  `/studio/*` route contract.
- Queue drivers now fail explicitly when Studio-style list/retry/purge
  operations are unsupported. `purge_failed_jobs` is the canonical API; the
  misleading legacy `purge_completed_jobs` facade alias remains deprecated for
  source migration.
- Scalar uses a pinned reference asset, escapes the configured OpenAPI URL,
  returns `503` when the configured specification is missing or malformed, and
  keeps the no-script fallback status-only. The Wasm build helper now fails
  closed on missing tools, merges `cdylib` into an existing `[lib]` table,
  resolves the artifact from parsed package/library metadata and writes a
  separate hydrator that awaits generated binding initialization.
- Foundry configuration is parsed as section-aware TOML and validated through
  typed errors. The SSH flow requires reviewed, preinstalled `curl`, systemd and
  Caddy executables instead of installing packages or piping a network script
  into a remote shell. Application data, secrets and binaries are isolated under
  `/opt/rullst/<app>`; Caddy failures are blocking, plain-HTTP proxying uses port
  80, replaced files receive `.previous` copies, and a successful local
  `/health` probe is reported as a candidate deployment rather than proof of
  public DNS/TLS reachability. The current pipeline replaces the global
  Caddyfile, requires root or passwordless sudo, and leaves rollback to the
  operator.
- The blog showcase's security controls execute instrumented local primitives.
  Prompt inspections are counted once, unsigned events are not labeled HMAC
  verified, and detector results are not presented as production guarantees.
- Local security telemetry now has a frozen `LiveSecurityEvent` v1 envelope, a
  packaged JSON Schema, bounded normalized fields, and CEF extension escaping.
  `DurableSiemSpool` can persist that envelope locally; neither API claims
  external SIEM delivery.
- Newly generated `.env`, Kubernetes and Foundry configurations now use
  `RULLST_ENV`; generated billing follows the same canonical-first precedence.
  Existing `APP_ENV` configurations remain supported as a legacy fallback.
- Generated JWT middleware now follows the workspace's `jsonwebtoken` 11
  baseline, and the Tera profile follows the CLI's `tera` 2.2 baseline, so
  fresh offline scaffold checks do not request stale dependency trains.
  Upgrade reports and storage object keys also use portable forward slashes on
  Windows.
- Generated blueprints and representative release builds are exercised by
  compile tests. The exact RC still requires multi-OS CI, packaged crates-only
  reproduction, and release-tag evidence before publication.
- The packaged-distribution gate now installs `cargo-rullst` offline from the
  extracted release train, including crates not yet present in the registry,
  before generating and checking all six supported blueprints.
- The philosophy chapter restores the reported Rust elevator inspiration and
  records founder Venelouis's path from a Moodle VPS through a Laravel-and-AI
  education platform to Rullst. It keeps the anecdote qualified, distinguishes
  inspiration from technical guarantees, and preserves the framework's
  evidence-before-claims boundary.
- The two static landing entry points gain finite local-only ambient, hero,
  terminal-workflow and scroll-reveal motion with explicit reduced-motion and
  no-JavaScript fallbacks. The dedication now appears once in the footer, and
  the browser smoke gate verifies both progressive animation paths without
  adding analytics, remote resources, cookies or browser storage.
- The real-Chromium documentation gate keeps its navigation and CDP assertions
  strict while allowing a bounded 45-second one-time startup window. This
  prevents a loaded hosted runner from being mislabeled as a site regression
  merely because DevTools initialization exceeded the former 15-second limit.
- The release audit now points to the authoritative scorecard and records the
  conditional 94/A repository assessment without presenting it as release
  approval, feature completeness, certification or independent review.

### Detailed technical inventory (preserved)

The entries below retain the development-level inventory for traceability. The
summary above is the curated user-facing release view; this inventory must not
be read as proof that an external integration, certification, benchmark, or
release gate has completed.

- Made Nexus fail closed without an explicit access policy and added server-side
  role, field, batch, TLS-boundary, constant-time credential, and rate-limit
  controls.
- Replaced simulated Vault encryption with versioned authenticated AES-256-GCM.
- Added Ed25519 OTA manifest verification and isolated IoT simulators behind an
  explicit experimental feature; hardware and transport integrations remain
  roadmap work.
- Contained NFS-e to unmistakable offline fixtures and typed `Unsupported` errors
  for homologation/production until official integration is independently
  validated.
- Hardened webhook secrets, signatures, freshness, replay protection, request
  reconstruction, exact CSRF exemptions, trusted peer/tenant identity, and
  production startup configuration.
- Corrected Studio telemetry to display `Unavailable` for unconnected probes and
  aligned README, audit, compliance, example, and roadmap language with actual
  implementation boundaries.
- Added delta-based Windows process CPU sampling and two-second Radar KPI refresh
  through the local JSON endpoint; unsupported probes still remain visibly
  unavailable.
- Corrected prompt-inspection telemetry to count each prompt once and stopped
  Nexus from presenting unsigned local events or an unconnected audit source as
  HMAC verified.
- Replaced the blog security sandbox's display-only RASP, Login Jail, and
  honeypot actions with instrumented local primitives and tests; corrected the
  page copy so a detector decision is not presented as a production HTTP block,
  provider call, universal side-channel guarantee, or scanner grade.
- Published the v12 compatibility policy covering Rust 1.96.0 MSRV changes,
  SemVer, deprecation, prereleases, and the supported release window.
- Published the v12 Cargo feature matrix for the umbrella package and every
  independently released crate, including defaults and compatibility boundaries.
- Added evidence-scoped v5, v6, and v11-era migration guides and rebuilt
  `cargo rullst upgrade` around the versioned `rullst-upgrade-rules-v1` catalog
  and `rullst.upgrade-plan.v1` JSON schema. The CLI scopes edits through Cargo
  metadata, preserves TOML comments/order, updates normal/renamed/workspace and
  target-specific release-train dependencies, reports unversioned path/git
  entries, stores review artifacts under `target/rullst-upgrades`, restores
  automatically after failed Cargo gates, and exposes a path-validated
  `--restore` recovery command. Process-level fixtures prove dry-run, JSON,
  successful apply and rollback; databases, secrets, authorization and runtime
  compatibility remain outside the automatic boundary.
- Added machine-readable AI provider capabilities plus a public provider matrix
  covering JSON/schema, vision, embeddings, streaming, tools, deadlines,
  retries, and cancellation without promoting unsupported paths.
- Replaced the misleading `GuardrailReport::is_safe` recommendation with
  `passed_heuristics` and rewrote the AI integration guide around the guarded
  v12 client, explicit capability/error handling, and untrusted-output limits.
- Published a [CORS scaffold migration advisory](docs/src/cors-scaffold-security-advisory.md)
  for applications generated before the fail-closed origin allowlist. Updating
  the CLI alone does not rewrite middleware already copied into an application.
- Added one-click local Nexus access to generated applications through a
  debug-build-only, peer-verified loopback policy. Release builds require valid
  Basic Auth credentials from the environment, and generated Studio servers run
  only in debug builds on `127.0.0.1:5555`.
- Allowed SemVer prerelease tags such as `v12.0.0-rc.1` through the same
  package-before-publish release validation used by stable tags.

- **Enterprise Resilience, Memory Safety & Cryptographic Hardening (`rullst-core`, `rullst-security`, `rullst-capital`, `rullst-auth`, `rullst-mail`, `rullst-connect`, `rullst-orm`)**:
  - **Signed Firmware Gate & IoT Claim Containment (`rullst-iot`)**: Replaced permissive OTA signature stubs with strict Ed25519 verification over a target/version/counter/length/SHA-256 manifest, enforced commit-after-verification and monotonic anti-rollback state, and moved deterministic MQTT/HSM/PQC fixtures behind the explicit `experimental-simulators` feature with `Simulated*` names. Firmware flashing, bootloader control, a concrete hardware-backed persistent counter, real MQTT transport, HSM backends, and ML-KEM remain unimplemented.
  - **Graceful Shutdown & Zero-Downtime Deploys (`rullst-core::server::builder`)**: Implemented cross-platform termination signal handling (`SIGINT`, `SIGTERM`, `Ctrl+C`) via `shutdown_signal()` and `.with_graceful_shutdown()`, cleanly draining in-flight requests before process shutdown.
  - **Async Cancellation & Drop Safety (`rullst-core::resilience`)**: Implemented RAII `ActiveRequestGuard` for the backpressure middleware, ensuring `active_requests` counters are never leaked when client futures are dropped or timed out.
  - **Zero-Allocation RASP Request Inspector (`rullst-security::rasp`)**: Replaced per-header heap string allocations with zero-allocation ASCII case-insensitive pattern matching (`contains_ignore_ascii_case`) and static attack pattern tables.
  - **Bounded DLP Secret Masking (`rullst-security::dlp`)**: Converted AWS-key and database-DSN redaction to iterative scanning for supported textual responses, with explicit content-type, encoding, streaming, and size boundaries.
  - **In-Memory Rate Limiting & Login Guard Leak Prevention (`rullst-security::rate_limit`, `rullst-security::login_guard`)**: Added periodic asynchronous background janitors pruning expired IP sliding windows and failed login records to prevent memory growth under IP spoofing.
  - **HTTP Connection Pool Reuse (`rullst-capital::providers`)**: Centralized `reqwest::Client` singleton across all 11 billing and payout providers (`stripe`, `mercadopago`, `paddle`, `lemonsqueezy`, etc.), enabling HTTP Keep-Alive and eliminating socket storms.
  - **DoS & OOM Payload Buffering Shields (`rullst-capital::webhook`, `rullst-core::server_middleware`)**: Enforced strict 2 MB payload limit on payment webhooks returning `StatusCode::PAYLOAD_TOO_LARGE` and 10 MB limit on HMR script injection.
  - **Cipher Key Schedule Caching (`rullst-auth::auth`)**: Added `OnceLock` caching for derived `Aes256Gcm` cipher instances, eliminating repeated SHA-256 key hashing on every session encryption and decryption.
  - **Zero-Copy Outbound Email Link Scanner & Anti-CRLF Guards (`rullst-mail::security`)**: Eliminated full-body string cloning in `extract_urls` and added `is_crlf_safe` header validation preventing SMTP header injection attacks.
  - **Constant-Time PKCE Verification (`rullst-connect::pkce`)**: Added `verify_pkce_challenge` using `subtle::ConstantTimeEq` to prevent side-channel timing attacks in OAuth2 / OIDC code exchange flows.
  - **Resilient Database Pool Defaults (`rullst-orm::pool`)**: Added default `acquire_timeout` (10s), `idle_timeout` (300s), and `max_lifetime` (1800s) on global ORM connection pool initializers.
  - **O(1) Circular Telemetry Spans (`rullst-core::telemetry_spans`)**: Migrated `SpanCollector` circular buffer to `VecDeque` with `pop_front`, eliminating $O(N)$ memory moves on trace recordings.

- **Engineering Governance, Tokio Concurrency Shielding & SemVer Integrity**: Hardened framework runtime predictability, Git history discipline, and build pipeline integrity:
  - **Git Governance & Conventional Commits Policy (`.githooks/commit-msg`, `CONTRIBUTING.md`, `AGENTS.md`)**: Enforced strict Conventional Commits validation (`<type>(<scope>): <description>`) via automated Git hook, banning verbose AI-generated marketing essays and maintaining clean, audit-friendly commit histories.
  - **CLI Pre-Commit Hook Suite (`cargo rullst hook:install`)**: Upgraded `cargo rullst hook:install` to automatically configure both `.git/hooks/pre-commit` (fmt, Clippy with zero-warnings, IDOR scan) and `.git/hooks/commit-msg`.
  - **Tokio Runtime Concurrency Shielding (`rullst-auth`)**: Added non-blocking asynchronous Argon2id password hashing and verification primitives (`hash_password_async`, `verify_password_async`) utilizing `tokio::task::spawn_blocking` to prevent CPU-intensive cryptographic operations from stalling Tokio event loop worker threads.
  - **Strict SemVer CI Verification (`.github/workflows/semver.yml`)**: Removed arbitrary crate exclusions from `cargo-semver-checks`, ensuring all public library crates (`rullst-core`, `rullst-orm`, `rullst-auth`, `rullst-security`, `rullst-connect`, etc.) are continuously checked against breaking API changes.
  - **Metapackage Build Bloat Mitigation (`rullst/Cargo.toml`)**: Cleaned unconditional `sqlx` dependency from `rullst`, making SQL compilation completely optional and significantly reducing compile times for lightweight REST APIs.
  - **Axum First-Class Escape Hatches & Macro Diagnostics (`rullst-core`, `rullst-orm-macros`, `rullst-macros` - Milestone 32)**: Implemented bidirectional `From`/`Into` conversions between `rullst::Router` and `axum::Router`, `Deref`/`DerefMut` passthrough, `.as_axum()` / `.as_axum_mut()`, custom Tower fallback handlers (`.fallback()`, `.fallback_service()`), and upgraded proc-macro error diagnostics with `syn::Error::new_spanned` providing precision compiler spans and actionable suggestion hints.
  - **Trybuild Proc-Macro Compiler UI Test Suite (`rullst-macros`, `rullst-orm-macros`)**: Added automated `trybuild` compiler UI test harness validating exact compile-time error spans and user-facing suggestion messages on malformed HTML tags and invalid struct/model attributes.
  - **W3C `Server-Timing` Header Middleware (`rullst-core::server`)**: Implemented `server_timing_middleware` injecting standard W3C `Server-Timing` headers into HTTP responses for instant sub-millisecond route latency inspection directly in browser DevTools.
  - **Multi-Tenant Isolation Guard (`rullst-core::security::tenant_guard`)**: Added membership-validated tenant selection. Headers/subdomains/parameters are untrusted selectors and are accepted only against a `TenantMembership` inserted by authentication middleware.
  - **Rate Limiter Capability Boundary (`rullst-security::rate_limit`)**: Added the in-memory limiter and made unimplemented distributed backends return an explicit unsupported/configuration error instead of behaving as a no-op.
  - **CLI Auto-Repair (`cargo rullst doctor --fix`)**: Added `--fix` flag to `cargo rullst doctor` allowing automatic remediation of missing toolchain linters and dependencies.
  - **CI Continuous Benchmark Automation (`.github/workflows/bench.yml`)**: Added automated pull request benchmarks tracking sub-millisecond routing and HTML macro rendering throughput.

- **Enterprise Security Sentinels, Toolchain Doctor & Concurrency Suite (`cargo-rullst` & `rullst-security`)**: Expanded developer tooling and runtime security verification across the 6 Pillars of Verification:
  - **CycloneDX 1.5 JSON SBOM Exporter (`cargo rullst audit --sbom`)**: Generates dependency inventory artifacts with versions and package identifiers. An SBOM supports review but does not confer SOC 2, ISO 27001, or FedRAMP certification.
  - **Local Network Surface Scanner (`cargo rullst audit --network`)**: High-speed port and interface binding scanner (inspired by *RustScan*) inspecting local listeners (ports 3000, 5555, 8080, 5432, 3306, 6379, 1883, 9092) and preventing insecure `0.0.0.0` bindings.
  - **DevSecOps Git Pre-Commit Hook Installer (`cargo rullst hook:install`)**: Automated `.git/hooks/pre-commit` installer enforcing `cargo fmt -- --check`, strict Clippy (`-D warnings`), and static IDOR route audit on every commit.
  - **System & Security Toolchain Doctor (`cargo rullst doctor`)**: Unified diagnostics scanner verifying Rust MSRV (>= 1.96.0), `rustfmt`, `clippy`, `cargo-llvm-cov`, `cargo-audit`, `cargo-geiger`, `cargo-deny`, `cargo-mutants`, `kani-verifier`, and Docker Engine with instant auto-fix suggestions.
  - **High-Contention Concurrency Test Suite (`rullst-security/tests/concurrency_tests.rs`)**: Multi-threaded stress tests exercise `LoginGuard`, rate limiters, `AuditChain`, and honeypot state within bounded scenarios; they do not prove absence of every race.
  - **Transport Inventory**: Documented Rustls-backed paths and deployment responsibilities. The repository makes no formal “100% Pure-Rustls” certification claim.
- **Next-Gen CI/CD Automation & Verification Pipelines (`.github/workflows/`)**: Expanded the continuous testing infrastructure to 32 dedicated GitHub Action workflows:
  - **WebAssembly & Edge Matrix (`wasm-matrix.yml`)**: Continuous multi-target verification across `wasm32-unknown-unknown` and `wasm32-wasip1` for client Wasm Islands (`rullst-island`).
  - **Continuous Fuzzing Seed Corpus Synchronization (`corpus-sync.yml`)**: Weekly automated `cargo fuzz cmin` compacting and persisting seed discovery corpora across all 33 fuzzing targets.
  - **AI Security Sentinel & Automated PR Reviewer (`ai-sentinel-pr.yml`)**: Automated pull request security analysis running IDOR static route checks, compliance reviews, and CycloneDX SBOM validation.
  - **Unused Dependencies & Feature Flags Scanner (`udeps.yml`)**: Weekly `cargo-udeps` compilation AST analysis pruning dead optional features and bloated dependencies.
  - **Cryptographic Release Attestation (`release.yml`)**: Integrated GitHub build-provenance attestations for release artifacts. The changelog does not claim a SLSA level without an independently evaluated build platform and release.

- **Pre-Flight Deliverability, Disposable Email Filtering & Zero-Cookie Tracking (`rullst-mail`)**: Expanded `rullst-mail` with production-grade deliverability, privacy-preserving tracking, and transactional test fixtures:
  - **`DisposableEmailFilter` & Pre-Flight Deliverability (`rullst-mail::validator`)**: High-speed in-memory syntax validation (`validate_email_syntax`, `validate_email_deliverability`) and disposable domain filter blocking 150+ temporary email providers (`mailinator.com`, `tempmail.com`, `guerrillamail.com`, etc.) directly on `Message` (`.validate_deliverability()`, `.is_disposable()`).
  - **Zero-Cookie Privacy Tracking Engine (`rullst-mail::tracking`)**: Cryptographic HMAC-SHA256 open/click tracking token generator and verifier (`TrackingEngine::generate_open_token`, `verify_open_token`, `generate_click_token`, `verify_click_token`), 43-byte static transparent GIF slice (`PIXEL_1X1_GIF`), open pixel injection, and fluent link rewriting with IP privacy preservation (`.with_open_tracking()`, `.with_click_tracking()`).
  - **Transactional Test Fixtures & Mail Factory (`rullst-mail::factory`)**: Pre-built transactional email blueprints on `MailFactory` (`fake_welcome`, `fake_password_reset`, `fake_otp`, `fake_invoice`, `fake_security_alert`) for local dev, load testing, and fixture generation.
  - **v12 audited scope:** “deliverability” here means bounded syntax plus a
    static disposable-domain list, not DNS/mailbox/inbox verification. Tracking
    uses no cookie and authenticates its payload, but does not encrypt the
    base64-readable email/target URL or establish privacy-law compliance.
- **Sub-Module Modularization & Architectural Refactoring (`rullst-orm` & `rullst-core::security`)**: Continued framework-wide modularization decomposing monolithic files into clean, decoupled sub-modules conforming to Rullst's strict standard (< 500 lines target per file):
  - **v12 audited interpretation of the pass-rate claims below:** The recorded
    test counts and “100% test pass rate” phrases describe development runs at
    the time of each refactor. They are not coverage percentages or evidence for
    the future v12 tag; only CI artifacts tied to an exact commit can establish
    that run's result. The refactors remain useful independently of the claim.
  - **`rullst-orm` Pool & Value Sub-Modules**: Decomposed `rullst-orm/src/lib.rs` (816 lines) into `src/pool.rs` (385 lines), `src/value.rs` (150 lines), and `src/tests.rs` (165 lines), reducing root `lib.rs` to ~115 lines of clean re-exports with 100% test pass rate (91 unit tests + 20 integration tests) *(historical run claim; exact commit/CI artifact not retained in this entry)*.
  - **`rullst-core::security`**: Modularized monolithic `security.rs` (689 lines) into `src/security/` (`mod.rs`, `csrf.rs`, `headers.rs`, `waf.rs`, `pii.rs`, `tests.rs`, `kani_proofs.rs`), isolating CSRF tokens, OWASP secure headers, WAF injection scanners, PII masking algorithms, and formal Kani verification proofs into focused files under 210 lines each with 100% test pass rate (145 unit tests) *(historical run claim; exact commit/CI artifact not retained in this entry)*.

- **Sub-Module Modularization & Architectural Refactoring (`rullst-core` & `rullst-studio`)**: Continued framework-wide modularization decomposing monolithic files into clean, decoupled sub-modules conforming to Rullst's strict standard (< 500 lines target per file):
  - **`rullst-core::feature`**: Modularized `feature.rs` (891 lines) into `src/feature/` (`mod.rs`, `resolvers.rs`, `driver.rs`, `memory.rs`, `env.rs`, `toml.rs`, `db.rs`, `manager.rs`, `tests.rs`), isolating deterministic hash-bucket resolvers, the `FeatureDriver` trait, four independent flag drivers (Memory, Env, TOML, Database TTL-cache), the composable `FeatureManager` pipeline, and the static facade (`init`, `manager`, `enabled`, `enabled_for`, `variant`) into focused files under 230 lines each with 100% test pass rate *(historical run claim; exact commit/CI artifact not retained in this entry)*.
  - **`rullst-studio::data_browser::handlers`**: Modularized `handlers.rs` (830 lines) into `src/data_browser/handlers/` (`mod.rs`, `dashboard.rs`, `table.rs`, `migrations.rs`, `ai.rs`, `security.rs`, `telemetry.rs`), isolating the Studio Control Center index page, paginated table browser with multi-driver schema inspection, migration manager delegate, AI playground delegate, Visual Threat Radar security dashboard with live SOC incident feed and AI provider detection, and telemetry/revenue/trace delegates into focused files under 310 lines each. 100% API compatibility maintained via `pub use` re-exports; `cargo check --workspace` passes clean with 0 errors.

- **Sub-Module Modularization & Architectural Refactoring (`rullst-connect` - Providers)**: Decomposed the two largest monolithic OAuth2 authentication providers into clean, decoupled sub-modules conforming to Rullst's strict standard (< 500 lines target per file):
  - **`rullst-connect::providers::apple`**: Modularized `apple.rs` (907 lines) into `src/providers/apple/` (`mod.rs`, `types.rs`, `provider.rs`, `traits.rs`, `tests.rs`), isolating `.p8` ES256 client secret generation, Apple OIDC JWKS caching/verification with nonce checks, and mock test suites into sub-modules under 600 lines with 100% test pass rate *(historical run claim; exact commit/CI artifact not retained in this entry)*.
  - **`rullst-connect::providers::google`**: Modularized `google.rs` (866 lines) into `src/providers/google/` (`mod.rs`, `types.rs`, `provider.rs`, `traits.rs`, `tests.rs`), isolating Google OAuth2 client builders, RS256 ID Token signature verification via Google JWKS, token revocation endpoints, and mock test suites into sub-modules under 580 lines with 100% test pass rate *(historical run claim; exact commit/CI artifact not retained in this entry)*.
- **Sub-Module Modularization & Architectural Refactoring (`rullst-core`)**: Continued framework-wide modularization decomposing monolithic files into clean, decoupled sub-modules conforming to Rullst's strict standard (< 500 lines target per file):
  - **`rullst-core::error_console`**: Modularized `error_console.rs` (956 lines) into `src/error_console/` (`mod.rs`, `parser.rs`, `middleware.rs`, `api.rs`, `renderer.rs`, `tests.rs`), isolating stack trace parsing, source context snippet extraction with path-traversal guards, panic unwind catch middleware, AI explain/autofix endpoints, and dark-glassmorphic HTML console views into sub-modules under 480 lines each with 100% test pass rate *(historical run claim; exact commit/CI artifact not retained in this entry)*.
  - **`rullst-core::artisan`**: Modularized `artisan.rs` (935 lines) into `src/artisan/` (`mod.rs`, `runner.rs`, `studio_server.rs`, `studio_views.rs`, `tests.rs`), isolating CLI command argument translation, database initialization/dispatching, Studio control center HTTP server on port 5555, and dark-theme dashboard HTML view templates into sub-modules under 480 lines each with 100% test pass rate *(historical run claim; exact commit/CI artifact not retained in this entry)*.
- **Sub-Module Modularization & Architectural Refactoring (`rullst-connect` & `rullst-nexus`)**: Continued framework-wide modularization decomposing monolithic files into clean, decoupled sub-modules conforming to Rullst's strict standard (< 500 lines target per file):
  - **`rullst-connect::provider`**: Modularized `provider.rs` (1,049 lines) into `src/provider/` (`mod.rs`, `traits.rs`, `types.rs`, `token_ops.rs`, `jwks.rs`, `tests.rs`), isolating OAuth2 asynchronous provider traits, DTO structs, parameter builders, token exchange helpers, JWKS memory caching, and mock test suites into sub-modules under 130 lines of production code each with 100% test pass rate (130 unit tests + 9 integration tests) *(historical run claim; exact commit/CI artifact not retained in this entry)*.
  - **`rullst-nexus::crud`**: Modularized `crud.rs` (1,046 lines) into `src/nexus/crud/` (`mod.rs`, `query.rs`, `views.rs`, `handlers.rs`, `proofs.rs`), isolating SQL query builders, identifier sanitization, HTML table and form view renderers, Axum CRUD route handlers, and formal Kani verification harnesses into sub-modules under 430 lines each with 100% test pass rate (7 unit tests + 4 integration tests) *(historical run claim; exact commit/CI artifact not retained in this entry)*.
- **Sub-Module Modularization & Architectural Refactoring (`rullst-orm-macros` & `rullst-core`)**: Continued framework-wide modularization decomposing monolithic files into clean, decoupled sub-modules conforming to Rullst's strict standard (< 500 lines target per file):
  - **`rullst-orm-macros::models`**: Modularized `models.rs` (1,089 lines) into `src/models/` (`mod.rs`, `column_enum.rs`, `json_ops.rs`, `crud_ops.rs`, `query_ops.rs`, `update_builder.rs`, `redis_ops.rs`, `ai_ops.rs`), isolating model code generation, `<Model>Column` enum definitions, JSON serializers, CRUD operations, query builders, Redis Hashes, and AI/RAG context schemas into focused files under 310 lines each with 100% test pass rate (20 unit tests, macro expansion, and trybuild UI suites) *(historical run claim; exact commit/CI artifact not retained in this entry)*.
  - **`rullst-core::server`**: Modularized `server.rs` (1,053 lines) into `src/server/` (`mod.rs`, `builder.rs`, `hotswap.rs`, `dylib_loader.rs`, `server_middleware.rs`, `tests.rs`), isolating fluent server bootstrapping, atomic hot-swappable Tower services, dynamic library loaders with UUID v4 temporary files, HMR WebSocket injectors, and Zstandard asset compression into sub-modules under 250 lines each with 100% test pass rate (145 unit tests and integration tests) *(historical run claim; exact commit/CI artifact not retained in this entry)*.
- **Sub-Module Modularization & Architectural Refactoring (`rullst-orm` & `rullst-auth`)**: Continued the framework-wide architectural refactoring decomposing monolithic files into clean, decoupled sub-modules conforming to Rullst's strict standard (< 500 lines target per file):
  - **`rullst-orm::schema`**: Modularized `schema.rs` (1,135 lines) into `src/schema/` (`mod.rs`, `validation.rs`, `column.rs`, `blueprint.rs`, `schema_builder.rs`, `migration.rs`, `join.rs`, `tests.rs`), isolating DDL blueprint generation, multi-database column abstractions, identifier validation, and artisan migrations into focused files under 340 lines each with 100% test pass rate (91 unit tests) *(historical run claim; exact commit/CI artifact not retained in this entry)*.
  - **`rullst-auth::auth::passkey`**: Modularized `passkey.rs` (1,090 lines) into `src/auth/passkey/` (`mod.rs`, `config.rs`, `types.rs`, `cbor.rs`, `service.rs`, `tests.rs`), isolating zero-dependency CBOR encoding/parsing, W3C WebAuthn ceremony registrations, and pure-Rust `ring` ECDSA P-256 cryptographic assertions into sub-modules under 360 lines each with 100% test pass rate (28 unit tests) *(historical run claim; exact commit/CI artifact not retained in this entry)*.
- **Sub-Module Modularization & Architectural Refactoring (`rullst-connect`)**: Decomposed monolithic files in `rullst-connect` into clean, decoupled sub-modules conforming to Rullst's strict standard (< 500 lines target per file):
  - **`rullst-connect::client`**: Modularized `client.rs` (1,244 lines) into `src/client/` (`traits.rs`, `request_builder.rs`, `reqwest_client.rs`, `tests.rs`, `mod.rs`) reducing production files to under 225 lines each while maintaining 100% API compatibility and full Wiremock test coverage.
  - **`rullst-connect::providers::oidc`**: Modularized `oidc.rs` (1,166 lines) into `src/providers/oidc/` (`discovery.rs`, `token.rs`, `tests.rs`, `mod.rs`) isolating OpenID Connect discovery, cryptographic JWKS signature verification, and mock IDP tests into focused sub-modules under 205 lines each.
- **Transactional Email vs Marketing Automation Platform Comparison Matrix (`docs/src/crates/mail.md` & `rullst-mail/README.md`)**: Added an objective, comprehensive comparative matrix and architectural decision guide comparing `rullst-mail` (native, sub-millisecond, zero-markup Rust delivery engine with DLP secrets scanning and anti-phishing) against commercial marketing platforms (RD Station, Mailchimp, ActiveCampaign).
- **Monorepo Documentation & Link Integrity Audit**: Verified and normalized all repository links, CI workflow triggers, badges, and cross-references across all crate `README.md` files, `SUPPORT.md`, `CONTRIBUTING.md`, root documentation, and `docs/src/` to official, absolute GitHub paths (`https://github.com/Rullst/Rullst/...`), eliminating broken URLs and cross-crate 404 links.
- **Resilient Multi-Driver Email Engine & Multi-Tenancy Resolver (`rullst-mail`)**: Expanded `rullst-mail` with production-grade delivery infrastructure and B2B SaaS tenancy:
  - **Zero-Copy Attachments & Inline CID Asset Embedding Engine (`Attachment`)**: High-throughput file attachments and inline media embedding (`.attach_file()`, `.attach_bytes()`, `.attach_cid()`) with automatic MIME detection and Base64 payloads across Resend, SendGrid, and Postmark.
  - **Precision Scheduled Delivery (`.send_at()`, `.send_in()`)**: Native UTC timestamp and relative duration scheduling passed through Tokio queue workers and downstream REST provider scheduling parameters.
  - **Outbound Phishing & Homograph URL Interceptor (`rullst-mail::security`)**: Pre-flight security scanner (`scan_content_security`, `.validate_security()`) detecting dangerous URI schemes (`javascript:`, `data:text/html`) and mixed-script Unicode IDN homograph domain spoofing (e.g. Cyrillic `а` in `pаypal.com`).
  - **Multi-Driver Circuit Breaker & Automatic Failover (`FailoverDriver`)**: Primary driver dispatch with automatic cascading failover across secondary backends, atomic failure counters (`AtomicUsize`), threshold triggering, cooldown circuit breakers, and telemetry warnings (`tracing::warn!`).
  - **Dynamic Multi-Tenancy Resolver (`TenantMailResolver`)**: Dynamic per-tenant email driver routing engine (`register`, `send_for_tenant`) enabling dedicated API keys, SMTP credentials, and custom domains per organization.
  - **Native REST Delivery Drivers for Postmark & AWS SES v2**: Native `PostmarkDriver` and `AwsSesDriver` implementations with zero C-bindings, full RFC 8058 One-Click List-Unsubscribe compliance, and runtime environment resolution.
  - **v12 audited scope:** attachments own/copy bytes and transports encode
    them as required; a shared pre-flight caps count/bytes and validates safe
    filenames, MIME and unique referenced CID metadata. Resend, SendGrid,
    Postmark, native SES and SMTP consume the bounded model, with SMTP emitting
    nested MIME and the REST paths Base64-encoding. Provider limits may be
    tighter and opaque bytes are not malware/DLP inspected. Scheduling fields
    are implemented only where the provider consumes them; tenant selection now has a direct, explicit
    authenticated `TenantContext` bridge and remains in-process. Failover now
    distinguishes permanent, transient and rate-limited outcomes rather than
    forwarding every error. The
    Postmark path is live. The former direct SES bearer request was invalid
    because AWS requires SigV4 and remains fail-closed; the new `aws-ses`
    transport delegates SigV4 to the official SDK and has a local protocol
    contract, without claiming live-account acceptance or inbox delivery.
- **Sovereign Modular Frontend Engines Matrix (`cargo-rullst` & `rullst-core::frontend`)**: Replaced third-party framework scaffolding wrappers with **5 clean, standalone, native frontend engines** in `cargo-rullst` wizard (`wizard.rs`) and `rullst-core`:
  - **1. Zero-Bundle HTMX + Tailwind SSR**: Declarative compile-time `rullst::html!` macro with 0 KB JavaScript bundle overhead.
  - **2. LiveView Server-Driven UI (`rullst::live`)**: Real-time state synchronization over persistent Tokio WebSockets (Phoenix & Dioxus pattern).
  - **3. Reactive Wasm Islands (`rullst::island` / `#[client_component]`)**: High-performance client WebAssembly micro-frontends (Leptos & Yew pattern).
  - **4. Zero-Build Semantic CSS (Pico.css v2)**: Modern classless semantic HTML5 styling with automatic OS dark/light mode detection, **0 Node.js / 0 NPM build dependencies** and instant styling for native HTML tags (`/pico-demo`).
  - **5. File-Based Classic Templates (Jinja2 / Tera)**: External `.html` templates located in `templates/` with full layout inheritance (Django, Rails & Loco.rs pattern — `/templates-demo`).
- **Comprehensive Framework Comparison Matrix (`README.md` & `docs/src/architecture-decisions.md`)**: Detailed breakdown contrasting Rullst's sovereign multi-engine architecture against Leptos (WASM/Signals), Dioxus (Virtual DOM), Loco.rs (Askama/Tera templates), and Topcoat Tokio (Transpiled micro-JS).
- **Anti-Timing Attack User Enumeration Guard (`rullst-security::timing_guard`)**: Response-time equalization helpers with jitter and synthetic password work reduce observable user-enumeration differences. Applications must still use equivalent query/control flow and measure the deployed endpoint.
- **LLM Security Firewall & Prompt Injection Shield v2 (`rullst-security::ai_firewall`)**: Zero-latency multi-vector prompt defense engine and middleware (`LlmFirewall`, `ai_firewall_middleware`) scrutinizing inputs across direct jailbreaks (`Ignore previous instructions`, `DAN mode`), system prompt exfiltration, tokenizer delimiter collisions (`<|im_start|>`, `[INST]`), Markdown image exfiltration beacons, and invisible zero-width unicode character poisoning.
  - **v12 audited scope:** This is a bounded heuristic text filter; it adds CPU
    work, can have false positives and false negatives, and does not guarantee
    prevention of prompt injection or exfiltration. The worthwhile remaining
    work is a versioned adversarial eval suite, provider-specific measurements,
    and authorization outside the model for every sensitive tool.
- **High-Assurance Security Architecture Guide (`docs/src/security-architecture.md`)**: Comprehensive architectural guide detailing Rullst's Defense-in-Depth model, complete OWASP Top 10 & API Security Top 10 matrix mapping, and core security subsystem deep-dives.
- **"The Sovereign SaaS Blog & Publisher" Reference Showcase (`examples/blog`)**: Expanded the development integration showcase. External services remain deterministic offline fixtures, fiscal output is unsigned and unauthorized, and the example is not a production template.
  - **All 3 Front-End Paradigms**: Zero-Bundle HTMX SSR (`/`), LiveView Server-Driven UI with Tokio WebSockets (`/live-feed`, `/_live`), and Reactive Wasm Island (`/editor`, `/wasm-counter`).
  - **Hybrid ORM & Intent-Based Modeling**: Active Record multi-tenant auto-scoping via task-local storage (`apply_tenant_scope`) and Data Mapper / Repository pattern with parameterized SQLx domain aggregations (`/posts/repository`).
  - **Capital SaaS Monetization & Fiscal Preview**: Interactive pricing tiers with `Billable::check_quota` enforcement and an unsigned, unauthorized offline DPS fixture (`/pricing`). Live NFS-e and XMLDSig remain fail-closed roadmap work.
  - **Security & RASP Sandbox**: Live interactive threat inspection for SQL Injection, Path Traversal, Login Jail tarpit simulator, DLP secret masking, and Honeypot crawler traps (`/security-demo`, `/wp-admin`).
  - **AI RAG & Vector Semantic Search**: Article semantic similarity search using local Cosine Similarity matching over vector embeddings, protected by built-in Prompt Injection filters (`/ai-assistant`).
  - **Strategic Email Engine Architecture Roadmap (`rullst-mail/ROADMAP.md`)**: Formulated a comprehensive, 6-phase masterclass roadmap elevating `rullst-mail` to the sovereign standard in Rust:
  - **AI Smart Dunning & Redaction**: Automated, empathetic sales recovery sequences for failed invoices connecting `rullst-mail`, `rullst-ai`, and `rullst-capital`.
  - **Zero-Bundle CSS Inliner (MJML-Free Engine)**: High-speed Rust AST CSS parser converting styles and Tailwind classes into inline attributes with universal email client normalizers (Outlook MSO & VML buttons).
  - **"Mail Radar" in Rullst Studio (`/studio/mail`)**: Live visual HTML template previews with hot-reloading, dead-letter queue inspection, and built-in in-memory `MailTrap` for testing.
  - **Outbound DLP Secret Scanner**: Deep email inspection masking AWS tokens, database credentials, and private keys prior to transport.
  - **Dynamic Multi-Tenancy & Fiscal Blueprints**: Tenant-specific domain and SMTP resolver (`TenantMailResolver`) with built-in NFS-e DPS receipts and RFC 8058 One-Click unsubscribe compliance.
- **Zero-Crash Fuzzing Hardening & UTF-8 Character Boundary Safety**:
  - `rullst-studio` & `rullst-nexus`: Hardened `sanitize_identifier` to safely count and limit UTF-8 bytes (`chars()` iteration up to 64 bytes), completely eliminating deadly crash signals from multi-byte unicode inputs (`fuzz_studio_db`).
  - `rullst-security::log_redactor`: Hardened `redact_secrets` with strict `is_char_boundary` validation and dynamic span adjustments, preventing character slicing panics on arbitrary malformed secret tokens (`fuzz_log_redactor`).
  - `rullst-orm`: Added defensive input length guards (`2048` bytes) in `fuzz_parser`, preventing memory exhaustion over multi-million iteration fuzzing runs.
  - **v12 audited scope:** These changes address identified byte-boundary and
    input-size cases. A successful bounded fuzz run cannot prove zero crashes or
    absence of every memory/CPU exhaustion path; retain the fixes and report
    future fuzz evidence with target, corpus, duration and commit.
- **Enterprise Code Coverage (> 80%) & Monorepo Test Suite Expansion**:
  - Added integration suites across Studio, Nexus, Capital, Mail, IoT, and Connect. Pass/fail status belongs to the exact CI run and is not frozen into this changelog.
- **Supply-Chain & CI Workflow Hardening**:
  - `.github/workflows/scorecards.yml`: Set `publish_results: false` to resolve Fulcio/Sigstore 403 Forbidden token errors while preserving SARIF upload to GitHub Code Scanning.
  - `Cargo.lock` & Advisories: Upgraded `h2` to `v0.4.16` and synchronized `RUSTSEC-2026-0258` exemptions in `osv-scanner.toml`, `deny.toml`, `.github/workflows/audit.yml`, and `.github/workflows/security-audit.yml`.
  - Added `workflow_dispatch` (manual execution) and push/PR triggers across security audit and sanitizer workflows.
- **CI & Supply-Chain Security Hardening**: Added Portuguese and fiscal standard terms to `.typos.toml`, registered `RUSTSEC-2026-0253` exemptions in `osv-scanner.toml` and `deny.toml`, and resolved embedded toolchain target dependencies in `no_std-build.yml` and `iot-integration.yml`.
- **Multi-Provider Payment Infrastructure Expansion (`rullst-capital::providers`)**: Decomposed `rullst-capital` into a decoupled, modular architecture under `src/providers/` (< 250 lines per module) supporting 11 payment and disbursement providers with constant-time HMAC-SHA256 signature verification (`subtle::ConstantTimeEq`), mock checkout fallbacks, and unified `WebhookEvent` mapping:
  - **`AlipayProvider` (China & APAC Cross-Border)**: Native Alipay (支付宝) and Alipay+ digital wallet integrations supporting fast cashier checkouts, RSA2/HMAC-SHA256 signature verification, and cross-border customs/VAT compliance for over 1.3 billion users.
    - **v12 audited scope:** A provider-shaped adapter and deterministic mock
      path exist, but Alipay RSA2 live verification and customs/VAT compliance
      are not implemented or homologated; unsupported live verification fails
      closed. This remains worthwhile only with official protocol fixtures,
      sandbox interoperability tests and specialist review.
  - **`InfinitePayProvider` (Brazil)**: Seamless Pix processing with **0.00% fee**, instant settlement (D+0/D+1), and domestic credit card rates (~0.75%-1.44%) with transparent installment interest pass-through.
  - **`PolarProvider` (Developer-First)**: Merchant of Record (MoR) for monetizing open-source repositories, GitHub backers, software licenses, and micro-SaaS subscriptions.
  - **`PaddleProvider` (Enterprise MoR)**: Global B2B SaaS quote-to-cash transactions with automated EU VAT and sales tax compliance.
  - **`RazorpayProvider` (India & Southeast Asia)**: Recurring UPI Autopay, Indian credit cards, net banking, and subscription orders.
  - **`MercadoPagoProvider` (LATAM)**: Regional subscriptions and payment preferences across Brazil, Argentina, Mexico, Chile, and Colombia.
  - **`CoinbaseCommerceProvider` (Web3 & Crypto)**: Borderless cryptocurrency charges (Bitcoin, Ethereum, Solana, USDC/USDT) with automated on-chain webhook verification.
  - **`PicPayProvider` (Brazil)**: Brazilian digital wallet and QR-code payments.
  - **`WiseProvider` (Global Payouts)**: High-speed, low-fee international B2B payouts and contractor disbursements across 40+ currencies.
- **Payment Gateways & Financial Infrastructure Guide (`docs/src/payment-gateways-guide.md`)**: Comprehensive architectural guide analyzing Direct Merchant vs Merchant of Record (MoR) vs Domestic Low-Fee vs Web3 Crypto vs International Payouts, complete fee comparison matrices, and step-by-step Rust configuration code.
- **Monorepo Examples & Reference Apps Guide (`docs/src/examples.md`)**: Dedicated official book chapter detailing the role of the `examples/` directory in Rullst, contrasting monorepo showcases (`rullst-blog-example`) with interactive CLI scaffolding blueprints (`cargo rullst new ... --blueprint blog`).
- **`examples/blog` Documentation (`examples/blog/README.md`)**: Complete architectural overview, local execution guide (`cargo run`), interactive route catalog (`/`, `/live-counter`, `/wasm-counter`), multi-tenant testing via `X-Tenant-ID` headers, and CI/CD integration details.
- **Bounded NFS-e Preparation (`rullst-capital::fiscal`)**: Retained the unmistakably unauthorized deterministic mock and added the pinned DPS/XSD/XMLDSig/protocol-codec/mTLS preparation pipeline described in the release summary. Homologation and production continue returning `Unsupported` until the remaining certificate-trust, durability and external homologation evidence is complete.
- **Secure Headers Suite (`rullst-security::headers`)**: Unified middleware for HSTS, dynamic CSP nonces, Permissions-Policy, COOP, COEP, and CORP. Scanner grades depend on the deployed page and infrastructure; no A+ result is guaranteed.
- **Anti-Bruteforce Tarpit & Login Jail Engine (`rullst-security::login_guard`)**: Bounded in-memory delay/jail engine; `record_login_failure_and_wait` applies the progressive async delay directly while the compatibility API returns the decision to the caller.
- **RASP Deep Request & Header Inspector (`rullst-security::rasp`)**: Enhanced runtime application self-protection with `inspect_text` and `inspect_headers` intercepting JNDI/Log4j, RCE, and advanced SQL injection vectors before handler dispatch.
- **HTTP Response DLP Interceptor (`rullst-security::dlp`)**: Data Loss Prevention middleware (`DlpResponseLayer`, `mask_response_payload`) intercepting outgoing HTTP response streams to neutralize accidental leakage of private keys, AWS credentials, and database passwords.
- **CLI IDOR / BOLA Static Audit Scanner (`cargo rullst audit --idor`)**: Static AST analyzer in `cargo-rullst` scanning parameterized routes (`/:id`, `/{id}`, `/users/:user_id`) to verify that ownership validation (`RbacGuard::authorize_owner_or_role`) is enforced.
- **Multi-Factor Authentication Engine (`rullst-security::mfa` & `cargo rullst make:mfa`)**: OS-random 160-bit secrets, RFC 6238 TOTP generation/constant-time verification, `otpauth://` enrollment, bounded SVG QR rendering and the `make:mfa` scaffold.
- **Dynamic Threat Deception Traps (`rullst-security::deception`)**: Dynamic decoy route registry (`register_deception_trap`, `deception_trap_middleware`) baiting automated scanners (`/api/v1/admin/debug`, `/graphql/v1`) and triggering instant WAF IP bans.
- **Cross-Site WebSocket Hijacking Guard (`rullst-security::cswsh`)**: WebSocket upgrade handshake validator (`cswsh_guard_middleware`) verifying Origin and Host headers to prevent unauthorized cross-origin WebSocket streams.
- **Sliding-Window Rate Limiter (`rullst-security::rate_limit`)**: In-memory sliding-window IP rate limiter (`rate_limit_middleware`, `is_rate_limited`) protecting sensitive login, password reset, and API endpoints from brute-force attacks.
- **SIEM Evidence Boundary (`rullst-security::siem`)**: `format_cef_event` safely escapes CEF fields and `dispatch_siem_alert` records process-local events. External Datadog, Splunk, Elastic, Slack and Syslog transports are not implemented.
- **Log & Secret Redaction Engine (`rullst-security::log_redactor`)**: Bounded best-effort sanitizer (`redact_secrets`) for recognized Authorization Bearer tokens, passwords, AWS access keys, and API-secret patterns. It is defense-in-depth, not a zero-leak guarantee.
- **Subresource Integrity (SRI) Signer (`rullst-security::sri`)**: SHA-384 hashes and escaped script/link tags can be generated from bytes or explicitly selected bounded local asset files.
- **Zero-Trust Client Fingerprinting (`rullst-security::zero_trust`)**: HMAC binding rejects weak keys/invalid IPs and normalizes IPv4/IPv6 subnets plus caller-supplied observations. TLS/JA3/JA4 collection and host session invalidation are not automatic.
- **Strict API Payload & JSON Bomb Guard (`rullst-security::schema_guard`)**: Middleware enforces exact JSON media types, syntax, recursive duplicate-key rejection, payload size and nesting depth; it is not OpenAPI/JSON Schema conformance.
- **Security Evidence Exporter (`cargo rullst audit --compliance`)**: Exports a Markdown record of executed, failed and unassessed checks without claiming OWASP, SOC 2, HIPAA or ISO certification.
  - **v12 audited scope:** The exporter creates a self-assessment/evidence
    worksheet. It neither evaluates every control nor grants OWASP, SOC 2 or ISO
    certification; external scope, operational evidence and an authorized
    assessor remain necessary.
- **Threat Radar UI Expansion (Studio & Nexus)**: Integrated counters emitted by installed security controls. Audit integrity and unavailable probes are no longer reported as healthy without a connected verifier/source.
- **Scoped Concurrency & Memory Sanitizers (`sanitizers.yml`)**: Added Nightly ThreadSanitizer (`TSan`) and AddressSanitizer (`ASan`) jobs for their declared package/target matrix. Results apply only to the exercised paths and CI run.
- **Cross-Platform Multi-OS CI Matrix (`ci.yml`)**: Expanded test suite to validate Ubuntu, macOS (Apple Silicon ARM64), and Windows MSVC runners.
- **Automated End-to-End Smoke Verification (`e2e-smoke.yml`)**: Automated production binary boot of `examples/blog`, live SSR HTML status 200 checks, security header validation, CSRF metadata exemption, and form submission database persistence.
- **Scoped Kani Model Checking (`kani.yml`)**: Model checks cover the explicitly defined harnesses. They do not constitute mathematical verification of every path in every crate.
- **30+ Production `libFuzzer` Targets & Google OSS-Fuzz Readiness (`fuzzing.yml` & `oss-fuzz/`)**: Added dedicated fuzz targets across all packages and complete Google OSS-Fuzz integration package (`project.yaml`, `Dockerfile`, `build.sh`) for 24/7 cloud cluster fuzzing.
  - **v12 audited scope:** Repository targets and OSS-Fuzz packaging exist. That
    does not by itself prove enrollment, uninterrupted 24/7 execution, adequate
    corpus quality or coverage of every parser. CI and OSS-Fuzz evidence must be
    linked to substantiate each of those narrower claims.
- **Miri Strict Provenance & Memory Safety Matrix (`miri.yml`)**: Expanded Miri interpreter coverage to 13 packages with randomized layouts.

- **Tool-Calling Automático para Agentes de IA (`rullst-ai::tools`)**: Added `ToolRegistry` and `AiTool` trait for exporting OpenAI, Anthropic, and Ollama compatible JSON Function Calling schemas and executing dynamic tools (Milestone 19).
- **Agentic DevOps & Infrastructure Tuning (`rullst-core::devops`)**: Introduced `DevOpsAgent` inspecting Tokio runtime tick latency and RAM memory from `rullst::radar` to calculate autonomous SQLx connection pool and thread scaling recommendations (Milestone 22).
- **Auto-Healing Database Migrations (`rullst-orm::auto_healing`)**: Added `SchemaErrorInterceptor` diagnosing SQLx missing table/column errors during development and generating corrective SQL migration scripts (Milestone 23).
- **One-Click PaaS Deploy (`cargo rullst deploy`)**: Added 1-click cloud deployment CLI supporting Fly.io, Railway, Render, and VPS Docker Compose + Caddy reverse proxy with automatic SSL certificates.
- **LiveView-Style Server-Driven UI (`rullst::live` & `cargo rullst make:live`)**: Added real-time WebSocket state synchronization engine and `make:live` component scaffolding for zero-JavaScript reactive interfaces.
- **Zero-Cost Compile-Time Dependency Injection (`rullst::di`)**: Introduced static dispatch DI container (`Container`), `Injectable` trait, and Axum `Inject<T>` extractor.
- **Microsserviços gRPC (`cargo rullst make:grpc`)**: Added `make:grpc` CLI generator scaffolding Protobuf `.proto` definitions and `tonic` gRPC service implementations.
- **Rullst Radar — Kernel-Level Telemetry (`rullst::radar` & `/studio/tools/radar`)**: Added real-time process RSS memory tracking, Tokio runtime tick latency measurement, and native Prometheus text-format exporter (`GET /metrics`).
- **Kubernetes-Native Infrastructure (`cargo rullst make:k8s` & Health Probes)**: Added `make:k8s` CLI generator for Cloud-Native manifests (`deployment.yaml`, `service.yaml`, `configmap.yaml`, `hpa.yaml`, `ingress.yaml`, `all-in-one.yaml`) and built-in Liveness (`GET /health`) and Readiness (`GET /ready`) HTTP probes.
- **Interactive Scalar API Docs (`cargo rullst make:scalar` & `/docs`)**: Added `make:scalar` CLI generator and zero-config Scalar OpenAPI reference page served at `/docs` with CDN loading and static offline fallback.
- **Rullst Capital Revenue Dashboard (`/studio/tools/revenue`)**: Added real-time MRR/ARR analytics metrics (`RevenueMetrics`), active subscriber stats, churn rate calculator, and live Stripe/LemonSqueezy Webhook Audit Inspector.
- **Interactive CLI Wizard Options (`cargo rullst new`)**: Added interactive selection prompts for ORM Architecture (Active Record, Data Mapper / Repository, Hybrid) and Frontend Engine (Zero-Bundle HTMX, Leptos SSR, Dioxus SSR).
- **3 New CI/CD Workflows:**
  - **`no_std-build.yml`:** Automated bare-metal compilation check for `rullst-iot` on 3 targets (STM32 Cortex-M4/M7, Cortex-M0, ESP32-C3 RISC-V).
  - **`iot-integration.yml`:** IoT host tests plus Cortex-M `no_std` cross-compilation; no hardware or QEMU execution claim.
  - **`pqc-compliance.yml`:** Scheduled signed-OTA and simulator-boundary checks; the workflow does not assert ML-KEM, HSM, or post-quantum compliance.
- **IoT Verification Badges (README.md):** Documents `no_std` builds, signed OTA tests, and simulator containment without asserting PQC or HSM compliance.
- **`rullst-iot` planned industrial integrations (Roadmap; not implemented or certified):**
  - **OPC-UA Protocol Driver (`rullst_iot::opcua`):** Industry 4.0 OPC-UA driver for SCADA/MES/ERP communication (ISA-95, IEC 62541).
  - **MQTT Sparkplug B Profile (`rullst_iot::sparkplug`):** IIoT-standard Sparkplug B over MQTT for Unified Namespace interoperability.
  - **IEC 61508 / IEC 62443 Safety Mode (`rullst_iot::safety`):** SIL 2/3 safety-critical deterministic execution with watchdog timer and memory protection.
- **Rullst Vault (`FieldEncryptor`)**: Added `Zeroize`-on-drop memory hygiene through `VaultSecret<T>` and versioned AES-256-GCM field encryption in `rullst-security`; no ChaCha20-Poly1305 implementation is claimed.
- **Intent-Based Modeling (`rullst-orm`)**: Added `IntentAnalyzer` in `rullst-orm` to auto-generate `CREATE INDEX` migrations directly from plain-text Rust doc comments (`/// @index(...)`).
- **IoT data and frame helpers (`rullst-iot`)**: Introduced a `no_std`-compatible helper crate; network transports and hardware drivers are not part of this release:
  - **GPIO state and I2C frame helpers (`rullst_iot::gpio`, `rullst_iot::i2c`)**: In-memory GPIO state plus I2C transaction byte construction; no register access claim.
  - **Modbus Frame Helper (`rullst_iot::modbus`)**: Modbus request frame construction with **CRC-16**; no serial/TCP transport claim.
  - **BLE GATT Data Structures (`rullst_iot::ble`)**: Service and characteristic models; no BLE server or radio integration claim.
  - **Anomaly Evaluator (`rullst_iot::anomaly`)**: Deterministic statistical threshold evaluation for `no_std` applications.
  - **Dashboard Renderer (`rullst_iot::ui`)**: HTMX sensor-card string rendering; no measured footprint claim.
  - **Mesh Topology Model (`rullst_iot::mesh`):** In-memory RSSI relay selection; no P2P transport or self-healing network claim.
  - **Signed OTA Manifest Gate (`rullst_iot::ota`):** Strict Ed25519 verification and monotonic rollback checks before inactive-partition selection; flashing, a concrete durable-counter backend, and bootloader integration are not implemented.
  - **Explicit HSM Fixtures (`rullst_iot::hsm`):** Deterministic `SimulatedHsmDevice` fixtures behind `experimental-simulators`; no hardware binding, protected key, or signature claim.
  - **Explicit PQC Fixtures (`rullst_iot::pqc`):** Deterministic `SimulatedPqcFixture` values behind `experimental-simulators`; no ML-KEM/Kyber or quantum-safety claim.
  - **Power Policy Helper (`rullst_iot::power`):** Calculates a recommended mode from supplied voltage values; it does not control sleep or power hardware.
  - **Digital Twin State Model (`rullst_iot::twin`):** In-memory telemetry snapshots and JSON serialization; no bidirectional network sync claim.
- **CLI IoT Generator (`cargo rullst make:iot <DeviceName>`)**: Added `make:iot` subcommand in `cargo-rullst` to scaffold IoT edge device modules in seconds.
- **Database Replication Boundary (`rullst::db::replica`)**: Configuration types remain available, but unimplemented synchronization returns `Unsupported` instead of logging simulated success.
- **RASP - Runtime Application Self-Protection (`rullst-security`)**: Introduced bounded heuristic inspection for common SQLi, traversal, SSRF, and RCE indicators; it is not a complete parser or authorization layer.
- **Distributed Tracing Visualizer (`rullst::studio::traces`)**: Added microsecond telemetry span collector (`SpanCollector`) and flamegraph visualizer interface in Rullst Studio (`http://localhost:5555/studio/tools/traces`).
- **Dylib Hot Reloading ABI Integrity Guard**: Integrated SHA-256 fingerprint verification during dynamic library hot-swapping in `rullst-core` dev mode.
- **Framework Escape Hatches (`cargo rullst eject`)**: Added `cargo rullst eject [--force] [--output <path>]` as a migration starting point for standard Axum/Tokio code; generated output requires review and verification.
- **Hybrid ORM Repository Pattern (`rullst-orm`)**: Added `Repository<T>` trait and `GenericRepository<T>` in `rullst-orm` to support Data Mapper / Repository pattern alongside Active Record models.
- **Hybrid Frontend SSR Adapters (`rullst-core/src/frontend.rs`)**: Introduced `LeptosAdapter` and `DioxusAdapter` for seamless rich-client SSR integration alongside the default 0KB HTMX bundle mode.
- **Native Real-Time Engine (`rullst::realtime`)**: Introduced `Channel`, `BroadcastManager` (pub/sub over `tokio::sync::broadcast`), and `PresenceTracker` in `rullst-core` for declarative WebSockets and SSE.
- **`rullst-security` Monorepo Crate**: Introduced dedicated security suite crate containing:
  - **`rullst-honey`**: Deception security engine deploying synthetic honeypot routes (`/.env`, `/admin.php`, `/.git/config`) and invisible form fields to fingerprint and ban malicious bots in memory (`DashMap`) and WAF.
  - **`rullst-sanitizer`**: XSS/SVG HTML sanitization engine powered by `ammonia`, plus `CspSecurityLayer` middleware generating dynamic per-request CSP nonces and Clickjacking headers (`X-Frame-Options: DENY`).
  - **`rullst-rbac`**: Declarative Role-Based Access Control (`UserContext`, `RbacGuard`) natively preventing BOLA / IDOR attacks via `authorize_owner_or_role`.
  - **`rullst-audit-log`**: Canonically encoded HMAC chain with sequence verification. It is tamper-evident when records and keys are protected, not tamper-proof.
- **Security Auditor (`cargo rullst audit --ai`)**: Added bounded `.env`, dependency, unsafe-source and IDOR checks plus deterministic remediation suggestions. The legacy `--ai` flag does not invoke an LLM or certify the project.
- **Automated TypeScript SDK Sync (`cargo rullst dev --ts-sync`)**: Added `--ts-sync` flag to `cargo rullst dev` to automatically regenerate `sdk.ts` on file changes during development.
- **Object Storage Boundary (`rullst::storage`)**: Added a contained local driver. Unimplemented S3/R2 and media operations fail with typed `Unsupported` errors rather than reporting success.
- **Dynamic Package Manager CLI (`cargo rullst pkg`)**: Added `cargo rullst pkg add <name>` and `cargo rullst pkg list` to inspect and inject `RullstPackage` community dependencies.
- **Visual Migration & Seeder Manager in Rullst Studio**: Added in-browser execution panel for `db:migrate`, `db:rollback`, and `db:seed` directly from `http://localhost:5555`.
- **AI & RAG Playground in Rullst Studio**: Integrated interactive prompt test bench and RAG context builder UI inside Rullst Studio (`http://localhost:5555`).
- **Full CRUD Resource Scaffolding (`cargo rullst make:resource <Name>`)**: Added `make:resource` command in `cargo-rullst` to scaffold Model, Migration, Controller, and HTMX Views in a single command.
- **Interactive Dev Error Console**: Enhanced `rullst-core/src/error_console.rs` with a Whoops/Ignition-style interactive in-browser error stack trace, source line preview, and HTTP request inspector under `cfg(debug_assertions)`.
- **Multiplatform Dev Build Tuning**: Enhanced `.cargo/config.toml` scaffolding in `cargo rullst new` with target-specific debug symbol splitting (`split-debuginfo = "unpacked"` for Linux/macOS) and FastLink support (`link-arg=/DEBUG:FASTLINK` for Windows MSVC).
- **Expressive & Borrow-Checker Safe Transactions**: Added `Orm::transaction(|tx| async move { ... })` closure helper in `rullst-orm` with automatic task-local scoping (`CURRENT_TX`), commit-on-success, and rollback-on-error behavior.
- **Fast-Linker Scaffolding**: Integrated pre-configured `.cargo/config.toml` in `cargo rullst new` for sub-second incremental recompilations via `mold` (Linux) and `lld` (macOS/Windows).
- **AST-Based Deterministic Codemods**: Upgraded module generation in `cargo-rullst` to use AST parsing (`syn::parse_file`) for `register_mod_ast`, eliminating regex code injection errors.
- **Actionable Proc-Macro Diagnostics**: Enhanced relation and model validation error messages in `rullst-orm-macros` with actionable resolution hints.
- **Reverse ORM Scaffolding (`cargo rullst make:models-from-db`)**: Added `make:models-from-db` alias in `cargo-rullst` for reverse-engineering Rust `struct` models from existing database schema tables.
- **CLI Inspection Tooling (`cargo rullst inspect`)**: Introduced `cargo rullst inspect [target]` to statically inspect active route tables (`route`), ORM struct models (`model`), and JSON structural schemas (`schema`) directly in the terminal, eliminating proc-macro opacity.
- **Zero Lock-In & Axum/SQLx Interoperability Guide**: Published [`docs/src/axum-sqlx-migration.md`](docs/src/axum-sqlx-migration.md) detailing 1:1 extractor equivalences and step-by-step escape-hatch refactoring instructions for developers using raw Axum or SQLx.
- **Community Extension Package Specification**: Published [`docs/src/packages-spec.md`](docs/src/packages-spec.md) establishing the `RullstPackage` trait and manifest standard for third-party community extensions.
- **Rullst-Studio Advanced Tooling**: Added three new interactive tools to the Studio dashboard:
  - **Environment Viewer**: Safely inspect all active environment variables (with auto-masking for sensitive keys like passwords and secrets).
  - **Feature Flags Manager**: A zero-config UI to list and toggle database-backed feature flags (`rullst_feature_flags`) in real-time.
  - **Visual ER Diagram Generator**: Automatically parses your active SQLite or Postgres database and renders a live Mermaid.js interactive Entity-Relationship diagram in the browser.
- **Rullst-Nexus Batch Actions**: The admin panel now supports performing bulk operations across multiple selected rows. Includes out-of-the-box support for `Delete Selected`, `Deactivate/Activate` (auto-detects active boolean columns), `Export to CSV/JSON`, and `Duplicate`. Fully compatible with SQLite and Postgres.
- **Redis Hash Mapping (Key-Value):** Added support for native Redis Hashes mapping to ORM models. Using the `redis` feature, models now automatically generate `.save_to_redis()`, `.get_from_redis(id)`, and `.increment_redis_field()` methods that serialize model structures into Redis Hashes.
- **Distributed Graph Traversal (CTEs):** Added support for native SQL Common Table Expressions (`WITH` and `WITH RECURSIVE`) directly in the `QueryBuilder`.
- **Auto-Embeddings Sync (`rullst-ai` + `rullst-orm`):** Introduce `#[orm(embedding_for="content")]` macro attribute. Whenever a model is saved via `.save_with_embedding(&client)`, it automatically calls the Embedding API and saves the resulting vector (`pgvector`) to the database.
- **RAG Context Trait:** Introduce `#[orm(rag_context)]` macro attribute to auto-generate the `RagContext` trait, gluing text fields together safely at compile time.
- **RAG Prompts:** Added `rullst_ai::ai::rag::build_rag_prompt` to prevent LLM hallucinations by injecting contexts explicitly.
- **Resilient AI Routing (`FallbackProvider`):** Introduced a high-availability AI router. The framework automatically scans for multiple keys (`OPENAI_API_KEY`, `GEMINI_API_KEY`, etc.) and seamlessly fails over to fallback models if the primary provider goes down or times out.
- **Zero-Boilerplate Vision API:** Added `prompt_with_image` to the `AiClient` with automatic *Magic Byte Inference*. Developers can pass any raw buffer (`&[u8]`) and the framework instantly detects if it's a PNG, JPEG, WEBP or GIF, encoding it without manual MIME type specification.
- **Chat Memory CLI:** `cargo rullst make:chat-session` now emits compiling
  SQLx or Turso-primary `ChatSession`/`ChatMessage` models, a reversible schema
  migration and a bounded `StatefulChat` service. The generator enables the
  required umbrella features, registers modules, serializes sends per service,
  propagates database/provider errors, rejects unknown stored roles and refuses
  to overwrite an existing scaffold. Materialized tests exercise migration and
  persistent mock-provider conversations on both backends.
- Auto Migration (`make:migration:auto`): Automatically generate SQL migration scripts by diffing `#[derive(Orm)]` structs against the database schema. Destructive operations (DROP COLUMN/TABLE) are generated as commented-out code by default for safety.
- Turso Integration: Added `--turso` flag to `cargo rullst new` wizard. Generates a Docker Compose configuration with an embedded LibSQL `sqld` replica sidecar that syncs with your Turso remote database, allowing standard `sqlite` macros and drivers to continue working normally via local loopback. 🚀

- **Buildah Support (SecOps)**: Added the `--buildah` flag to `cargo rullst new` which generates a `build_buildah.sh` script for daemonless and rootless OCI image building, catering to extreme enterprise security requirements.
- **Role-Based Access Control (RBAC)**: Added the fail-closed `HasRole` /
  `RequireRoleLayer` boundary. The umbrella facade now exports
  `#[rullst::require_role("Admin")]`; it validates async handler shape and role
  literals at compile time, preserves arguments/generics/where clauses and
  requires an explicit authenticated `user` binding before returning 403.
- **Declarative Policies (Gates)**: Added fail-closed named
  `Policy<User, Resource>` structs for calls such as
  `PostPolicy::can_edit(&user, &post)`, while retaining the legacy
  `Gate<Resource>` user-implemented trait for compatibility.
- **Background Mail Queues**: Integrated `rullst-mail` seamlessly with `rullst-core::queue`. Invoking `rullst::mail::init_queue()` now automatically configures `Mail::send()` to dispatch emails asynchronously via the background worker, preventing main-thread blocking. Added `Mail::send_now()` to bypass the queue when synchronous delivery is explicitly required.
- **Capital `Billable` Trait**: Added `#[derive(Billable)]` to `rullst-macros` enabling models to seamlessly integrate with `rullst-capital`'s payment engine via a global `BillingProvider` registry.
- **Capital Webhooks Middleware**: Introduced `verify_webhook` Axum middleware to intercept, cryptographically verify, and parse Stripe/LemonSqueezy webhooks automatically before they hit your handlers.
- **Capital Invoicing**: Added HTML invoice generation module to easily format and send beautiful invoices upon successful payment.
- **Nexus Auto-Generation**: Introduced `#[derive(Nexus)]` macro to automatically introspect models and generate full CRUD administrative panels with zero configuration.
- **Nexus Data Tables**: Upgraded the admin panel tables to support server-side column sorting and searching (`sort_by`, `order`, `q`).
- **Nexus Data Formatting**: Improved the HTML form generation to automatically render booleans as toggle switches and enums as `<select>` dropdowns based on struct field types.
- **Capital Advanced Subscriptions**: Added native methods to `Billable` trait to cancel, pause, and report metered usage seamlessly.
- **Capital Team Billing**: Added support for organization-level billing. You can now scaffold subscriptions for `Team` or `Workspace` models via `cargo rullst make:billing --model Team`.
- **Capital Resource Quotas**: Added `tier_limit` and `check_quota` to the `Billable` trait to natively enforce tier-based resource constraints.
- **Capital Coupons & Trials**: Added `apply_coupon` and `extend_trial` methods for programmatic discount and trial management.
- **Capital Entitlements**: Added `can_access` to effortlessly check if a user has access to a tier-based feature.
- **Capital Scaffold**: Added `cargo rullst make:billing` to generate a beautiful Pricing Page, Webhooks, Checkout, and Customer Portal logic instantly.
- **Global Secret Scanning**: Integrated Trufflehog across the entire monorepo to prevent credential leaks in any crate.
- **Testing Foundations**: Scaffolded base integration tests for newly integrated crates (`rullst-auth`, `rullst-core`, `rullst-mail`, `rullst-capital`, `rullst-ai`) to ensure CI stability.

### Fixed
- **Duplicate ORM Initialization in Server Runtime (`rullst-core::server`)**: Added an idempotency check (`if rullst_orm::Orm::try_pool().is_ok() { return; }`) in `Server::init_database` to prevent redundant connection pool initialization and eliminate warning logs when user code initializes `Orm::init` before starting the server.
- **CI/CD Workflow Actions & Supply-Chain Hardening**:
  - Replaced unresolvable `dtolnay/rust-toolchain` and `actions/cache` commit SHAs with pinned, verified commits across `no_std-build.yml` and `iot-integration.yml`.
  - Pinned `FROM gcr.io/oss-fuzz-base/base-builder-rust` to an immutable SHA256 digest in `oss-fuzz/projects/rullst/Dockerfile` (Scorecard Pinned-Dependencies #200).
  - Integrated 5 Dependabot dependency updates (`github/codeql-action`, `taiki-e/install-action`, `codecov/codecov-action`, `actions/upload-pages-artifact`).
  - Added browser User-Agent headers and double-submit CSRF cookie/header forwarding in `e2e-smoke.yml` to satisfy production WAF and CSRF middleware rules.
- **Absolute Local Path Sanitation**: Purged all absolute local machine path references across repository markdown files, book tutorials, and metadata in favor of clean relative links.
- **Formal Verification (Kani) & State-Space Explosion**: Resolved SAT solver job cancellation (`The operation was canceled`) in `rullst-core` by optimizing unwinding bounds from `25` to `6` on string escaping and `5` on PII masking. Re-added `rullst-macros` to the Kani CI matrix.
- **Fuzzing Target (`fuzz_parser`) Compilation Error**: Fixed `error: an inner attribute is not permitted in this context` in `rullst-orm-macros/src/parser.rs` when included in fuzz targets via `include!`. Replaced `#![...]` inner attribute with outer module attribute `#[cfg_attr(mutants, mutants::skip)]`.
- **Mutation Coverage (`cargo-mutants`)**: Added unit test assertions and `mutants::skip` annotations across `rullst-capital`, `rullst-ai`, `rullst-connect`, `rullst-core`, `rullst-nexus`, and `cargo-rullst` CLI generators.
- **GitHub Actions Node.js 20 Deprecation Warnings**: Added `FORCE_JAVASCRIPT_ACTIONS_TO_NODE24: true` across all 23 workflow files in `.github/workflows/` to suppress runner deprecation warnings.
- **CI Test Reliability**: Fixed a persistent SQLite connection timeout (`PoolTimedOut`) during `llvm-cov` and parallel CI test runs in `feature_tests.rs`. Switched the test database from a shared-cache in-memory instance to a single-connection private memory database (`sqlite::memory:`) to completely eliminate file locking and connection pooling deadlocks on single-threaded Tokio test runtimes.

### Changed
- **Lockstep Versioning (Monorepo)**: Brought the entire Rullst ecosystem (`rullst-orm`, `rullst-connect`, `rullst-core`, `rullst-ai`, `rullst-auth`, etc.) into a unified Cargo Workspace Monorepo. All ecosystem crates will now share the same version number (`12.x.x`) to guarantee API compatibility and remove the dependency resolution nightmare for users.
- **Enterprise CI Architecture**: Completely overhauled the GitHub Actions pipeline for the Monorepo structure. Heavy security tasks (Miri, Kani, Fuzzing, Mutants) are parallelized via dynamic matrices but restricted to manual triggers to respect GitHub limits. Standard CI checks use aggressive caching to test all crates in under 10 minutes.
- **Dependabot**: Reduced update frequency to weekly to minimize PR spam.
- **Docker BuildKit & Nix Crane Caching**: Brought back Docker BuildKit caching (`DOCKER_BUILDKIT=1` and `sccache`) and Nix `crane` dependencies caching for the generated projects, significantly reducing Docker and Nix build times.
- **Unified Native Github Pages Deploy**: Consolidated all ecosystem websites (`Rullst`, `Rullst-Connect`, `Rullst-ORM` VitePress) under a single GitHub Actions workflow (`pages.yml`), dropping the legacy `gh-pages` branch for a cleaner repository history.

## [5.1.0] - 2026-07-27

### Added
- **Interactive Scaffolding AI Prompt**: `cargo rullst new` now prompts the developer whether they need Artificial Intelligence features (`rullst-ai`). Skipping this keeps the generated project leaner and compiles faster.
- **Modular Workspace Architecture**: The core monolithic `rullst` crate has been split into independent sub-crates (`rullst-core`, `rullst-auth`, `rullst-ai`, `rullst-capital`, `rullst-mail`, `rullst-nexus`, `rullst-studio`).
- **Optional Domain Modules**: `auth`, `ai`, `capital`, `mail`, `nexus`, and `studio` are optional facade features. `rullst-core` remains foundational, while ORM is enabled by default and can be disabled.

### Fixed
- **CLI Database Migrations**: Fixed a bug where `cargo rullst dash` would block indefinitely on projects that didn't have a database, as it waited for a `db:migrate` command that didn't exist in the project.
- **Blueprint Scaffolding**: Fixed an HTML macro syntax error in the `Blank Starter` blueprint generator caused by unescaped quotes, which could break compilation.
- **Feature Propagation**: Fixed a bug in `rullst` where enabling optional features (like `studio`, `telemetry`, `queue-redis`) failed to pass the flags down to `rullst-core`, causing `could not find module` compilation errors in generated projects.

## [5.0.1] - 2026-07-26 🚀

### Added
- **Documentation**: Created a comprehensive "Rullst CLI - Full Command Reference" at `docs/src/cli_reference.md`, detailing all subcommands, flags, and generators in English.
- **Formal Verification (Kani)**: Added mathematical safety proofs to the core framework to guarantee panic-free execution under all circumstances. Proved the memory-safety and output bounds of `html::escape_str` (XSS protection) and `security::mask_pii` (PII masking).
  - **v12 audited scope:** Kani explores only the explicit harnesses and bounds
    configured for those two helpers. It does not prove every runtime path,
    dependency, allocation, I/O failure or production deployment panic-free.
    Expanding focused harnesses is worthwhile; a universal guarantee is not.

### Fixed
- **Project Scaffolding**: Added missing SQLite database files (`*.db`, `*.sqlite`, `*.sqlite3`, `*.db-shm`, `*.db-wal`), IDE folders (`.vscode/`, `.idea/`), OS files (`.DS_Store`), and `.direnv/` (for Nix environments) to the default `.gitignore` template.
- **Docker Scaffolding**: Added missing `.env`, `.env.*`, `Foundry.toml`, `.DS_Store`, and SQLite database extensions to the default `.dockerignore` template to prevent sensitive secrets and local database state from leaking into production Docker images.

## [5.0.0] - 2026-07-25 🚀

### Added
- **Rullst Dev Dashboard (`cargo rullst dash`)**: Transformed the development server experience with a real-time Ratatui-powered visual dashboard. Splits the terminal into immersive panels displaying application logs and hot-reload system events simultaneously, complete with interactive shortcuts (e.g., `m` to run migrations). The classic textual dev server remains available via `cargo rullst dev` for CI/CD compatibility.
- **Hybrid Hot-Reloading (Dynamic Linking + AST Parsing)**: The ultimate DX revolution. For business logic changes, Rullst uses dynamic library hot-swapping (`dylib` / `.so`) to update the backend instantly. For frontend views (`html!` macros), the CLI intercepts changes, parses the AST, and squirts new HTML fragments over WebSockets to morphdom. The result? Sub-millisecond layout updates (like Vite/Dioxus) with a stateful Rust backend.
  - **v12 audited scope:** The AST comparison classifies a change for diagnostics,
    but both view and logic changes require a real `cargo build --lib`. A
    successful, authenticated development request swaps the router, then the
    local browser client performs a full-page refresh. Duration is measured and
    machine/project dependent; sub-millisecond updates and arbitrary state
    preservation are not claimed. Production and a stable third-party plugin
    ABI remain out of scope.
- **Native Reactive SSR (Rullst Live)**: Introduced `#[live_component]` and `#[live_event]` declarative macros. Developers can now build highly interactive, real-time WebSocket UIs (LiveView style) without writing JavaScript or WebAssembly. The macro automatically handles DOM diffing events and state syncing via HTMX.
- **Documentation Hub**: A premium VitePress documentation portal in `docs/` with dark mode aesthetics.
- **TypeScript SDK Generator (`generate:ts`)**: AST-based CLI command to dynamically generate typed `rullst-client.ts`.
- **Database-First Introspection (`generate:models`)**: Integrated the ORM schema introspection engine into the `cargo-rullst` CLI. Developers can now reverse-engineer live PostgreSQL, MySQL, and SQLite databases to automatically generate idiomatic Rust `#[derive(Orm)]` structs via `cargo rullst generate:models`.
- **Schema Visualizer (`generate:diagram`)**: Added `cargo rullst generate:diagram` to the CLI. It uses regex-based AST introspection to scan `.rs` files and generate a beautiful Mermaid ER diagram (`diagram.md`) visually mapping all relationships (`HasMany`, `BelongsTo`, etc.).
- **Ultra-Lightweight OpenTelemetry Core**: Integrated OTLP exporter behind a `telemetry` feature flag, keeping the framework lightweight by default.

### Breaking Changes
- **Rullst Connect v11.0.0 API**: Upgraded `rullst-connect` to `11.0.0`. Since `rullst-connect` is re-exported via `rullst::auth::connect`, developers using the `oauth` feature must adapt to any breaking changes.
- **Major Version Bump**: Rullst was upgraded to `5.0.0` to respect SemVer due to the `rullst-connect` API breaking changes.

### Changed
- **Dependencies Upgrade**: Updated all dependencies in the workspace to their latest stable compatible versions.
- **OpenTelemetry v0.32 API Upgrade**: Migrated `telemetry.rs` to use the new `SdkTracerProvider` and `Resource` builder patterns mandated by the `0.32.1` release.
- **Dependency Cleanups**: Pruned unused packages across `cargo-rullst`, `test1`, and examples using `cargo machete` for a leaner workspace.
- **Rust 1.97.1 Upgrade**: Upgraded Rullst internal development to use Rust 1.97.1, while keeping Rust 1.96.0 as the minimum supported rust version (MSRV) para os usuários, and updated internal Dockerfile templates.

### Security
- **SSH/SCP Option & Command Injection Defense**: Hardened `cargo-rullst` deployment generator (`foundry.rs`) by adding POSIX option delimiters (`--`) before destination arguments in `ssh` and `scp` invocations, enforcing strict character validation on upload binary names (`bin_name`), and validating environment variable keys and values to prevent newline or argument injection during remote server provisioning.
- **Supply Chain Security**: Pinned `softprops/action-gh-release` and `rust-lang/crates-io-auth-action` to their absolute commit SHAs in the release workflow to resolve Scorecard Pinned-Dependencies alerts.
- **Windows Shell Injection Mitigation**: Replaced unsafe `cmd /C npm` invocations with direct `npm.cmd` and `npx.cmd` binary executions in the `cargo-rullst` desktop generator to prevent potential command injection on Windows environments.
- **Vite & Dependabot Vulnerability Patch**: Updated `vite`, `esbuild`, and `launch-editor` in the documentation hub (`docs/package.json`) to eliminate High and Moderate security alerts (path traversal and NTLMv2 hash disclosure bypasses).
- **Zero-Panic Enforcement in Server Router**: Replaced `unwrap()` calls with graceful error handling `unwrap_or_else` in `rullst/src/server.rs` HotSwapService to satisfy `-D clippy::unwrap_used` constraints.

### Refactoring & Code Quality
- **Server Router Readability**: Extracted `handle_oneshot_error` and `handle_panic_error` helper functions in `rullst/src/server.rs` to flatten deep nesting and improve maintainability of the `HotSwapService` response handler.

### Testing
- **Rate Limit Middleware Rejection Coverage**: Added integration test `test_rate_limit_middleware_rejection` in `rullst/src/resilience.rs` verifying that `rate_limit_middleware` properly intercepts requests exceeding the rate limit and returns HTTP `429 Too Many Requests` with the expected rejection text body.
- **Edge Cases & Builders Coverage**: Added rigorous unit tests for `HtmxResponse::refresh` builders, `ReplicationConfig` sync/auth token builders, memory cache `remember` error closures, and a crucial edge case testing empty Stripe webhook secrets in `capital.rs`.

## [4.0.2] - 2026-06-29

### Added
- **CLI**: Added the `cargo rullst nixify` command to generate a reproducible Nix development environment (`flake.nix` and `.envrc`).
- **CLI**: Added `--nix` flag to `cargo rullst new` for scaffolding Nix-enabled projects directly.
- **CLI**: Added missing `cargo rullst dev` command to the "View Help & Commands" list.
- **AI Directives**: Refined `AGENTS.md` and `docs/spec.md` with explicit instructions: "Static Dispatch over Dynamic", allowing `unwrap()` in test scenarios, explicit quotation of HTML macro attributes, and the strict prohibition of raw SQL macros within controllers in favor of ORM delegation.
- **Testing**: Added rigorous global facade coverage verifying the `Storage::put` and `feature::init` API capabilities, ensuring local disk storage defaults and singleton initialization work flawlessly across test environments.
- **Testing**: Increased edge-case test coverage for `htmx::render_page` (testing empty contents and unescaped HTML characters) and `MemoryFeatureDriver` manual override functionality.

### Refactoring & Code Quality
- **Job Queue Type Refactoring**: Extracted a complex tuple return type `Vec<(String, ...)>` into a dedicated `JobRow` structure in the SQLite queue driver (`queue.rs`), enhancing code readability and complying with strict `clippy::type_complexity` limits.
- **Codegen Optimization**: Simplified the self-healing AST codemod regex compilation (`build.rs`) to map patterns natively within the `OnceLock` initialization, eliminating redundant regex construction during `cargo-rullst` execution.
- **Nexus Panel Maintenance**: Eliminated unused dead code (`db_url`) within the internal `NexusState` and `Nexus` auto-CMS builder, streamlining the component struct architectures.
- **Blueprint Enterprise Architecture (MVC)**: Extensively refactored the generated blueprints (SaaS, ERP, and Uptime) to decouple database logic from controllers. All raw `sqlx::query` invocations inside controllers were systematically replaced with native Rullst Active Record (`.save()`, `.all()`, `.find()`) or explicitly delegated to `impl Model` repositories.
- **Studio Readability**: Significantly reduced cyclomatic complexity within `handle_table` (`studio.rs`) by extracting the SQL generation, schema introspection, and raw record fetching logic into concise independent functions.
- **Scheduler Complexity**: Addressed `clippy::type_complexity` warnings inside `scheduler.rs` by exporting a clean `ScheduledHandler` trait alias for the recurrent callback functions, removing the need for `#[allow]` suppression pragmas.

### Performance & CI
- **Benchmark Regression Testing**: Integrated a GitHub Actions pipeline (`bench.yml`) utilizing `github-action-benchmark` to enforce a maximum 30% latency degradation (`alert-threshold: '130%'`) on pull requests. The routing, HTML macros, and WAF middleware `Criterion` benchmarks now run with an expanded sample size (`sample_size(100)`) to mitigate false positives caused by noisy neighbor CPU throttling in shared environments.
- **Insta Snapshot Testing**: Adotada a biblioteca `insta` no ecossistema de testes para garantir precisão e ausência de regressões na renderização de macros HTML e em geradores de código. O primeiro teste de snapshot foi adicionado para a engine da macro `html!`.
- **Dead Code Extirpation**: Converted `field_kind_input_type` in `nexus.rs` strictly into a test-only `#[cfg(test)]` function since it is not utilized anywhere in the active production paths, decreasing build footprints.
- **Desktop Generator Reliability**: Removed synchronous `std::thread::sleep(3)` delays from the Tauri mobile initialization scripts inside `desktop.rs`, converting them into an active rapid polling mechanism against `127.0.0.1:3000`, making local mobile/desktop test runs faster and fail-fast capable.
- **Uptime Seeder Optimization (N+1 Elimination)**: Wrapped multiple sequential heartbeat inserts inside the Uptime Monitor generator within a single database transaction (`pool.begin()`) using a single batch insert query string, significantly optimizing startup time for new generated projects and eliminating all N+1 querying.
- **Generator Complexity**: Split the monolithic `generate_docker_files` function in `cargo-rullst/src/generators/project.rs` into smaller, focused helpers (`create_dockerfile`, `create_docker_compose`, `create_env_files`). Similarly modularized `run_build_client` in `cargo-rullst/src/generators/build.rs` to vastly improve readability and maintainability.

### Security
- **Nexus CSRF Hardening**: Enforced robust CSRF protection on the Rullst Nexus auto-CMS by applying the `csrf_middleware` directly to the Nexus router buildup. Additionally injected HTMX config event listeners in the `render_shell` to seamlessly attach the `X-CSRF-Token` header on all dynamic admin requests.
- **Timing Attack Mitigation (Auth Scaffolding)**: Resolved a user enumeration vector within the `cargo-rullst` authentication generator. Login attempts for nonexistent email addresses now dynamically trigger a dummy Argon2 hash verification to ensure constant-time execution against brute-force enumeration bots.
- **LMS Denial of Service (DoS) Mitigation**: Removed unsafe `unwrap()` invocations inside the `lms.rs` blueprint template. Unsafe access to non-existent courses or lessons could panic the Axum server process. The blueprint now safely delegates missing IDs to a `404 Not Found` response in accordance with the Zero-Panic policy.

### Testing & Code Coverage
- **Edge Server Emulation**: Added integration tests for `EdgeServer::run` in `tests/edge_tests.rs`, spawning the emulator on a background tokio thread and executing actual HTTP requests via `reqwest` to validate end-to-end edge router initialization.

### Fixed
- **Axum 0.8 Wildcard Syntax**: Updated the Edge emulation router (`EdgeServer::run`) to use the new `/{*path}` syntax mandated by Axum 0.8, fixing a startup panic when testing integration scenarios.
- **Console Style Invocation**: Fixed a compilation error in `cargo-rullst/src/generators/build.rs` where an invalid method `.dim()` was called instead of the correct `colored::Colorize::dimmed()`.


## [4.0.1]

### Testing & Code Coverage
- **Total Coverage 82% Milestone**: Reached and solidified over 81.60% test coverage across the entire framework workspace.
- **Passkey WebAuthn Edge Cases**: Extensively covered `auth/passkey.rs` parsing and assertion failures, pushing CBOR payload decoding coverage from 73% to 88.38%. Validated malformed attestation objects, truncated signatures, invalid base64, and origin mismatches.
- **Billing Webhook Resilience**: Fortified `capital.rs` test suites by simulating sophisticated Stripe and LemonSqueezy webhook attacks, including invalid HMAC signatures, payload tampering, unrecognized events, and missing headers. Coverage for the billing module reached 93.89%.
- **Feature Flags Robustness**: Added deep testing for `feature.rs` drivers, handling complex fallbacks like TOML parsing errors, missing database tables, uninitialized ORM states, and raw-string interpolation failures.

## [4.0.0] - 2026-06-19 🚀

### Breaking Changes
- **Rullst Connect v10.0.1 API**: Upgraded `rullst-connect` to `10.0.1`. Since `rullst-connect` is re-exported via `rullst::auth::connect`, developers using the `oauth` feature must adapt to any breaking changes.
- **Rullst ORM v6 API**: Upgraded `rullst-orm` to `=6.0.0` across the framework, scaffolding templates, and examples. Projects utilizing the ORM must adapt to the new `v6.0.0` API.

### Added
- **Auto-Migrations in Dev Server**: Automated the database migration workflow. The `cargo rullst dev` command now silently executes `cargo run -q -- db:migrate` behind the scenes to apply any pending migrations before starting the hot-reloader, vastly improving Developer Experience (DX).

### Changed
- **ERP Blueprint Translation**: Translated the entire ERP Pocket scaffolding blueprint (`erp.rs`) from Portuguese to English to standardize the framework's default language.
- **Nexus Panel Scaffolding UX**: Standardized the display of the Nexus CMS button across all blueprints (SaaS, LMS, ERP, Blog) to include a helper text `(login: admin / password)` perfectly aligned using flexbox layout.
- **Dependencies Upgrade**:
  - Upgraded `cron` from `0.16.0` to `0.17.0`.

### Security
- **Native Security Matrix (CI/CD)**: Expanded the CI pipeline with Rust-native security tooling. Each job has a bounded scope and does not certify the framework or a deployment.
  - Added **cargo-deny** to ban unapproved licenses and vulnerable dependencies.
  - Added **OSSF Scorecards** to establish a public, enterprise security score.
  - Added **OWASP ZAP** DAST pipeline to proactively attack generated SaaS blueprints in real-time.
    - Updated the `blank` blueprint generation to natively include `headers_middleware`, ensuring all new projects pass DAST scanning out-of-the-box.
  - Added **cargo-tarpaulin** for native, terminal-based code coverage reporting within PRs.
  - Showcased GitHub Actions badges in the `README.md`.
  - Added **cargo-mutants** to enforce test suite quality via deliberate mutation injections.
  - Added **cargo-fuzz** with an initial target (`mask_pii`) to guarantee DoS immunity against malformed byte sequences.
    - **v12 audited scope:** The target exercises `mask_pii` against generated
      inputs for the duration and corpus of a particular run. It can reveal
      crashes or pathological inputs but cannot guarantee DoS immunity. Keep and
      expand bounded fuzz targets with time, corpus and commit recorded.
- **URL Decoding Integrity (WAF Bypass Mitigation)**: Fixed the WebAssembly-compatible `url_decode` function in `rullst/src/security.rs` which was silently dropping invalid hex sequences (e.g. `%XY`). It now safely preserves the intact invalid sequences, preventing WAF bypass attacks where an attacker could construct malicious payloads that trick the firewall but execute on the backend.
- **Scaffolding Password Length Limits**: Integrated the strict 72-character maximum password length validation directly into the `cargo-rullst/src/blueprints/saas.rs` and `cargo-rullst/src/generators/auth.rs` scaffolding generators, providing immediate UI error feedback to the user and securing all newly generated Rullst projects out-of-the-box against Argon2 resource exhaustion DoS attacks.
- **Password Length Limits (DoS Mitigation)**: Enforced a strict maximum password length of 72 characters in `rullst/src/auth.rs` (`hash_password` and `verify_password`). This prevents Denial of Service (DoS) attacks where maliciously oversized inputs could exhaust CPU and memory resources during Argon2 hashing.
- **Timing Attack Mitigation (Dummy Hash Verification)**: Closed a subtle timing vulnerability in `verify_password` (`rullst/src/auth.rs`). Previously, passwords exceeding the 72-character limit returned `false` immediately, allowing an attacker to determine password length discrepancies through latency measurements. The system now utilizes "Dummy Hash Verification" to compute a valid Argon2 hash in the background for oversized inputs, masking the failure and equalizing the CPU execution time.
- **Path Traversal Mitigation (Workspace Bound)**: Strengthened the `rullst/src/error_console.rs` AI auto-fix and explain endpoints to mitigate path traversal bypasses. Previously, the endpoints unconditionally rejected all absolute paths, which inadvertently blocked legitimate internal file reads during error displays and caused panics. The `extract_source_context`, `handle_explain`, and `autofix` functions now correctly verify absolute paths against the `project_root`, safely permitting workspace-bound access while preventing directory traversal attacks.
- **Scaffolding Nexus Authentication**: Secured the generated Rullst projects by adding default `.with_auth("admin", "password")` credentials to the `Nexus::new()` builder in all `cargo-rullst` blueprints (`blog`, `erp`, `lms`, `saas`). Previously, the boilerplates instantiated the Nexus panel without authentication, leaving the admin interface completely exposed to the public upon deployment.
- **HTTP Security Headers Enhancement**: Fortified the `headers_middleware` in `rullst/src/security.rs` by adding a strict `Permissions-Policy` header (`geolocation=(), camera=(), microphone=()`) to proactively block access to sensitive browser APIs by default. Additionally, upgraded the `Strict-Transport-Security` header to include the `preload` directive for maximum HTTPS enforcement.
- **Strict CORS Origin Enforcement**: Fixed a vulnerability in `rullst/src/server.rs` where the server would apply an overly permissive `allow_origin(Any)` rule if the user populated the `cors_allow_origins` array in the config. The server now correctly maps and enforces the specific trusted origins provided by the user via `CorsLayer::new().allow_origin(origins)`.
- **Edge Server Memory Exhaustion (DoS)**: Resolved a critical vulnerability in the Edge emulator (`rullst/src/edge.rs`) where the request body was buffered into memory with a limit of `usize::MAX`. An attacker could exploit this to trigger an Out-Of-Memory (OOM) crash by sending an arbitrarily large payload. The buffer limit has been reduced to a secure default of 2MB to align with other framework middlewares.
- **CSRF Denial of Service (DoS) Mitigation**: Resolved a critical vulnerability in `handle_csrf_state_modifying` (`rullst/src/security.rs`) where an attacker could remotely crash the Axum server process by sending a CSRF token with a mismatched length. The panic occurred because the `ct_eq` function from the `subtle` crate requires byte slices to be identical in length. A strict length validation has been added prior to the constant-time equality check, securely dropping invalid lengths.
- **Nexus Admin Auth Timing Attack**: Fixed a timing attack vulnerability in `rullst/src/nexus.rs` where the Basic Authentication login used a standard string comparison (`==`) for verifying passwords. The verification logic was upgraded to use `subtle::ConstantTimeEq` to prevent attackers from guessing passwords byte by byte via timing discrepancies.
- **Insecure Stateless Session Management**: Patched a critical cryptographic design flaw in `rullst/src/auth.rs`. Previously, the stateless session cookie payload only encrypted the `user_id` without an expiration timestamp, meaning stolen session tokens would remain perpetually valid as long as the server's `APP_KEY` did not change. The `encrypt_session` algorithm now seamlessly embeds a 30-day expiration UNIX timestamp inside the encrypted payload (`user_id|timestamp`). The `decrypt_session` function cryptographically verifies this expiration date, while maintaining a smart fallback to prevent mass-logout of legacy active tokens during the rollout.
- **WAF Evading (Payload Obfuscation)**: Fixed a WAF bypass vulnerability in `rullst/src/security.rs`. The custom WebAssembly-compatible `url_decode` helper was failing to correctly convert `+` characters into spaces before pattern matching. Attackers could theoretically evade the malicious pattern scanner by replacing spaces with `+` in their payloads (e.g., `SELECT+*+FROM`). The decoder now properly handles `+` characters.
- **HTTP Desync in PII Middleware**: Addressed a severe protocol compliance issue in the `pii_masking_middleware` (`rullst/src/security.rs`). When the middleware redacted sensitive information (like substituting a credit card for `***`), the length of the HTTP body changed, but the `Content-Length` header remained unmodified. This could cause erratic browser behavior, truncated responses, or HTTP Desync attacks against intermediate proxies. The middleware now dynamically updates the `Content-Length` header with the exact byte size of the newly masked payload.
- **Zero-Allocation HTML Escaping**: Optimized the `HtmlEscape` trait in `rullst/src/html.rs` to return `std::borrow::Cow<'_, str>` instead of unconditionally allocating a new `String`. This ensures that strings without special HTML characters (like `<`, `>`, `&`, `"`, `'`) are passed as zero-cost `Cow::Borrowed(&str)` references, avoiding unnecessary heap allocations and memory copies during Server-Side Rendering (SSR).
- **HTML Escaping Performance**: Optimized the `escape_str` function in `rullst/src/html.rs` (the core of the `html!` macro) to use chunk-based slice pushing instead of iterating and escaping character by character. Furthermore, the internal string allocation now uses `String::with_capacity(0)` and `reserve_exact()` to prevent the memory allocator from unnecessarily over-provisioning space. These changes combined reduce `.push()` overhead and overall escape latency by up to 50%.
- **`html!` Macro Output Optimization**: Rewrote the attribute generation logic in `rullst-macros/src/html_parser.rs` to replace expensive `format_args!` and `std::fmt::Write::write_fmt` runtime invocations with direct `push_str()` calls. For static attributes, it now injects pre-formatted string literals at compile time, eliminating runtime formatting entirely.
- **WAF Panic/Malformed Strings Fix**: Fixed a panic and data corruption vulnerability in the WebAssembly-compatible `url_decode` helper (`rullst/src/security.rs`). The previous implementation pushed URL-decoded hexadecimal bytes directly as Rust `char` values, which creates invalid internal UTF-8 representations and triggers panics when encountering non-ASCII bytes (e.g., `%e2%98%ba`). It now buffers to a `Vec<u8>` and uses `String::from_utf8_lossy()` to ensure safe UTF-8 decoding.
- **WAF Middleware Hardening**: Upgraded the `waf_middleware` (`rullst/src/security.rs`) to detect and block OS command injection patterns (e.g., `; ls`, `| bash`, `&& cat`). Furthermore, expanded the malicious payload scanner to inspect HTTP headers (`Referer` and `Cookie`) in addition to URL query parameters, protecting against advanced header-based injection attacks while carefully avoiding body buffering to preserve high framework throughput.
- **Micro-UX and Accessibility**: Corrected all instances of JSX-style `htmlFor` attributes to the standard HTML `for` attribute in the `cargo-rullst` blueprints and example templates, ensuring proper native browser accessibility for form labels. Additionally, integrated explicit `aria-label` and `aria-busy="false"` accessibility states to all primary interactive buttons (`Sign In`, `Registrar`, `Publish`, etc.) across the SaaS, ERP, Auth, and Uptime boilerplates to better support screen readers and HTMX loading indicator implementations. Furthermore, applied `aria-hidden="true"` to all decorative inline SVG icons across the dashboard, horizon, and billing templates to ensure screen readers properly ignore purely aesthetic visual elements. Added `aria-label` to the AI Chat and table search inputs in the Rullst Nexus CMS (`rullst/src/nexus.rs`). Finally, improved keyboard navigation by adding `focus-visible` CSS outlines to primary buttons, and greatly enhanced form UX by adding the correct `autocomplete` tags (`email`, `current-password`, `new-password`) to the Auth and SaaS blueprint login/register forms.
- **Studio HTMX Parameter Escaping**: Enforced strict `urlencoding` on all dynamically generated database identifiers (table names) and search queries interpolated within `hx-get` attributes in `rullst/src/studio.rs`. This prevents potential Stored XSS or HTMX injection vectors caused by attributes breaking prematurely if an attacker managed to create a malicious table schema name containing quotes.

### Fixed
- **Gitignore Cleanup**: Removed duplicate and corrupted lines containing null bytes (`NUL`) from `.gitignore`.
- **HTML Escaping Reference Bug**: Fixed a compilation error and type mismatch in `rullst/src/error_console.rs` by correctly passing `&str` references instead of `String` ownership to the `escape_str` utility.

### Refactoring & Code Quality
- **URL Encoding Micro-Optimization**: Eliminated multiple heap allocations and intermediate string formatting in `url_encode` (`rullst/src/capital.rs`). It now pre-allocates `String::with_capacity(s.len())` and utilizes `std::fmt::Write::write_fmt` directly, drastically speeding up Stripe and LemonSqueezy checkout session generations.
- **Nexus HTML Generation Optimization**: Removed repetitive intermediate heap allocations when rendering dashboard statistics in the `nexus_dashboard` view (`rullst/src/nexus.rs`) by replacing `.push_str(&format!(...))` loops with `.fold()` iterators mapped directly to a pre-allocated `String::with_capacity` using `std::fmt::Write::write_fmt`.
- **Stripe HMAC Allocation Optimization**: Removed an unnecessary `String` heap allocation during Stripe webhook signature verification (`rullst/src/capital.rs`). Instead of converting the raw payload byte slice into a lossy UTF-8 string just to concatenate it with the timestamp, the HMAC-SHA256 signature is now computed natively using multi-step byte slice updates (`ctx.update`), eliminating a highly inefficient memory copy operation.
- **Hex Decoder Micro-Optimization**: Eliminated dynamic vector reallocation in the `hex::decode` utility (`rullst/src/capital.rs`) by using `Vec::with_capacity(s.len() / 2)` instead of `Vec::new()`, removing overhead in high-frequency cryptographic and webhook signature validation loops.
- **PII Masking Bottleneck Removal**: Disabled the `pii_masking_middleware` by default. Previously, this security layer was buffering and scanning up to 2MB of memory for every single outgoing text/json response in production, severely crippling the framework's maximum throughput (Req/s) compared to raw Axum. It is now strictly opt-in via `SecurityConfig::enable_pii_masking`. Additionally, removed a wasteful double-allocation (`Vec<char>` -> `String` -> `Vec<char>`) inside the internal `mask_pii` text iteration phase (`rullst/src/security.rs`).
- **Redis Cache Flushing Optimization**: Upgraded the `flush` and `forget` methods in the Redis cache driver (`rullst/src/cache.rs`) to use the non-blocking `UNLINK` command instead of `DEL`. This massively improves performance when invalidating large caches by deleting keys asynchronously on the server side, completely eliminating Redis event loop stalls.
- **Job Queue Performance**: Added a composite database index (`idx_rullst_jobs_status_created`) on `status` and `created_at` fields for the SQLite background queue driver (`rullst/src/queue.rs`), completely eliminating full table scans during job polling and massively improving worker throughput.
- **Studio HTML Generation Optimization**: Replaced `push_str(&format!(...))` anti-patterns with `.fold()`, `String::with_capacity()`, and the `write!` macro in `rullst/src/studio.rs` (`build_rows_html`, `build_headers_html`), `rullst/src/nexus.rs` (`render_table_view`, `render_table_rows`), and `rullst/src/error_console.rs` (`render_console_html`), completely eliminating intermediate string allocations in the critical rendering paths. Also replaced chained `.replace()` calls with the single-pass `crate::html::escape_str` utility in `error_console.rs` to eliminate further allocations.
- **Authentication Key Derivation**: Extracted duplicated `Aes256Gcm` cipher initialization into a centralized `derive_cipher` helper in `rullst/src/auth.rs`, improving code maintainability.
- **Task Scheduler Loop**: Decomposed the infinite polling loop in `rullst/src/scheduler.rs` into a standalone `run_task_loop` asynchronous function, significantly cleaning up the `start` method.
- **Nexus N+1 Query Elimination**: Optimized `render_form_fields_html` in `rullst/src/nexus.rs` by pre-fetching all `ForeignKey` relational options concurrently using `tokio::task::JoinSet`, eliminating the N+1 database query bottleneck during form rendering.
- **Clippy Optimization**: Removed an unnecessary `let out =` binding and return statement inside `rullst/src/nexus.rs` (identified by the `clippy::let_and_return` lint) to allow the `.fold()` expression to return implicitly.
- **HTML Escaping Performance**: Optimized the `escape_str` utility (`rullst/src/html.rs`) by introducing a fast-path byte scan. Strings without special HTML characters are now returned immediately without character-by-character iteration or intermediate reallocation, resulting in a massive execution speedup during `html!` macro rendering.
- **String Generation Micro-Optimization**: Eliminated multiple intermediate heap allocations and formatting bottlenecks by replacing remaining `push_str(&format!(...))` anti-patterns with `let _ = std::fmt::Write::write_fmt(&mut ..., format_args!(...));` across `rullst/src/nexus.rs` and `rullst/src/validation.rs`. This implements the framework's performance guidelines for rendering loops.
- **HTML Macro Attribute Allocation Elimination**: Re-architected the compile-time code emission of the `html!` macro inside `rullst-macros/src/html_parser.rs`. Previously, HTML attributes were dynamically interpolated into intermediate `String` instances at runtime before being pushed to the main buffer. The macro now emits direct zero-allocation `write_fmt!` invocations natively into the target HTML buffer. This dramatically slashes memory allocations globally across every single Rullst application using the `html!` macro.

## [3.0.0] - 2026-06-15 🚀

### Breaking Changes
- **Rullst Connect v8 API**: Upgraded `rullst-connect` from `7.0.2` to `8.0.0`. Since `rullst-connect` is directly re-exported via `rullst::auth::connect` under the `oauth` feature, developers integrating social logins will need to adapt to the new `v8.0.0` breaking changes in their own application code. 
- **OAuth Module Renamed**: Renamed the `rullst::auth::socialite` module to `rullst::auth::connect` to standardize nomenclature. Applications upgrading to `3.0.0` must update their `use` imports accordingly.

### Changed
- **Dependencies Upgrade**: 
  - `tower-http` bumped from `0.6` to `0.7.0`.
  - Upgraded `rullst-orm` to `=5.0.2`.
  - Updated scaffolding generator templates for `cargo rullst` to automatically wire new projects using the latest `rullst-orm` and `rullst-connect` versions.
  - Performed a workspace-wide `cargo update` which bumped 16 transitive crates (including `brotli`, `redis`, `time`, `wasm-bindgen`, and `libsqlite3-sys`) to their latest secure and performant patch versions.

## [2.0.10] - 2026-06-13 🚀

### Refactoring & Code Quality (Jules' suggestions)
- **Regex Compilation Optimization**: Optimized the `cargo-rullst` project dependency generator (`build.rs`) using `std::sync::OnceLock`. This completely avoids the expensive redundant compilation of Regex patterns inside hot loops during code generation.
- **Async I/O Safety**: Simplified the `TomlFeatureDriver` in `rullst/src/feature.rs` by removing the explicit synchronous `tokio::task::block_in_place` wrapper. This eliminates Tokio thread pool blocking warnings during configuration loading.
- **Secure Key Generation**: Strengthened the `generate_secure_app_key` function inside `cargo-rullst/src/generators/project.rs` by utilizing the robust `rand::rngs::OsRng` rather than the default `thread_rng`.
- **UI Blueprint Refactoring**: Decomposed the massive `dashboard_page` HTML macro inside `cargo-rullst/src/blueprints/erp.rs` and `cargo-rullst/src/blueprints/uptime.rs` into modular `< 100` line view functions (`render_kpi_cards`, `render_products_table`, `render_orders_table`, `render_forms`, `render_monitors_list`, `render_new_monitor_form`) for significantly better maintainability.
- **WASM Interop Serialization**: Implemented strict serialization for native ES6 `Set` and `Map` collections directly into the Rullst Wasm Island debug hydration logger (`rullst_blog_example.js`).
- **Server Boot Refactoring**: Extracted `run` logic in `rullst/src/server.rs` into smaller modular methods (`load_config`, `setup_tracing`, `resolve_storage`, etc.) to stay under the 100-line limit per function. Removed dead commented-out code block from `rullst/src/server.rs`.
- **Security Middleware Decoupling**: Split the monolithic `csrf_middleware` in `rullst/src/security.rs` into distinct GET and state-modifying handlers (`handle_csrf_get`, `handle_csrf_state_modifying`) for better clarity.
- **Nexus Admin Refactoring**: Decomposed complex HTML rendering macros in `rullst/src/nexus.rs` (`render_table_rows`, `render_record_form`) into smaller, focused internal helpers, ensuring no single function exceeds 100 lines.
- **Examples Cleanup**: Refactored the blog demo (`index` in `examples/blog/src/lib.rs`) and omni-app demo (`App` in `examples/blog/omni-app/src/main.rs`) to use modular helper functions and extracted components, keeping UI templates small and readable.
- **CLI Code Generators Refactoring**: Decomposed large generator functions in `cargo-rullst` (`run_upgrade` and `run_dev_server` in `build.rs`, `create_new_middleware` in `middleware.rs`) into private helper methods. Extracted large inline CSS strings from `login_page` and `register_page` in `auth.rs` into a shared helper function (`auth_styles`).
- **CLI UI and Blueprint Refactoring**: Decomposed large functions in `cargo-rullst` (`run_foundry_deploy` and `scaffold_foundry_config` in `foundry.rs`, `show_interactive_dashboard` and `show_help_reference` in `ui/components.rs`, `pricing_page` in `blueprints/saas.rs`, and `render` in `blueprints/portfolio.rs`) into smaller, focused private helper methods to adhere to the 100-line limit and improve maintainability.
- **Test Coverage Expansion**: Added comprehensive unit tests for `active_requests`, `db_latency`, `event_loop_lag`, `per_minute`, `per_second` and `per_hour` (RateLimiter/TrafficShield) in `rullst/src/resilience.rs`, `needs_rehash`, `get_app_key` and `extract_session_cookie` in `rullst/src/auth.rs`, uninitialized state checks for `safe_driver` in `rullst/src/db.rs`, router nesting and websockets (`test_nest_axum`, `test_ws_routing`) in `rullst/src/routing.rs`, and custom driver (`test_custom_cache_driver`) in `rullst/src/cache.rs`.
- **Security hardening**: 
  - Fixed a potential arbitrary file deletion vulnerability in `rullst/src/server.rs`. The background `.so`/`.dll` cleanup routine now strictly validates the exact dynamic library prefix using `starts_with(&format!("{}_active_", filename))` instead of loose `.contains()`, ensuring only active framework binaries are pruned.
  - Mitigated a Path Traversal risk in the AI Error Console (`rullst/src/error_console.rs`) by strictly rejecting paths containing parent directory (`../`) components prior to canonicalization.
  - Prevented potential Command Injection in the CLI scaffolding tools (`cargo-rullst/src/generators/project.rs`) by ensuring the binary name strictly contains only alphanumeric characters, dashes, or underscores before passing to `std::process::Command`.
### Changed
- **Ecosystem Diet**: Audited the entire workspace with `cargo-machete` and removed unused "ghost" dependencies from `cargo-rullst` and internal benchmark projects (`tower-http`, `tokio`, `async-trait`, `serde`), keeping the codebase as lightweight as possible.

## [2.0.9] - 2026-06-12 🚀

### Performance & Benchmarks
- **Criterion Fullstack Benchmarks Suite**: Integrated PR #80 by Jules with comprehensive benchmark tests comparing Rullst's zero-cost architecture against Axum, Loco, Leptos, and Dioxus.
- **SSR Rendering Dominance**: Confirmed that Rullst's compile-time `html!` macro executes at `~1.07 µs`, being significantly faster than Tera (2x), Dioxus Virtual DOM (4.2x) and Leptos (8.5x).
- **Zero-Cost Routing**: Validated that Rullst's high-level declarative router compiles down to near-identical Axum-level latency (`~974 ns` for Rullst vs `~946 ns` for raw Axum).
- **Website Redesign**: Overhauled the framework's website with a premium glassmorphism dark-mode design, showcasing dynamic visual elements and injecting the new official performance metrics.
- **Dependency Cleanups**: Pruned unused dependencies (including the `cookie` crate) across the framework workspace.

## [2.0.8] - 2026-06-12 🚀

### Added
- **Axum 0.8 Router Composition**: Added `Router::merge_axum` method in `rullst/src/routing.rs` allowing developers to merge raw `axum::Router` instances (e.g., from `utoipa_axum`) directly into the Rullst router at the root. (PR #78 by @mengyou658).

### Changed
- **Rust 1.96 Upgrade**: Upgraded all Rullst internal Dockerfile templates (used in `cargo rullst new` with `--docker` and all framework benchmarks) from `1.94`/`1.95` to use the newly released `rust:1.96-slim-bookworm` base image.
- **CLI Translation**: Translated the remaining Portuguese configuration comments inside the `.cargo/config.toml` linker performance hints scaffolding into English.

### Fixed
- **Ecosystem Crash Shielding (E0119)**: Pinned the `time` dependency strictly to `0.3.36` inside the framework's core `Cargo.toml`. This explicitly shields all newly scaffolded Rullst applications from a global ecosystem crash caused by `time 0.3.37` which broke the standard `cookie 0.18.1` crate.

## [2.0.7] - 2026-06-10 🚀

### Performance & Stability
- **Uptime Blueprint Window Functions**: Replaced an N+1 query vulnerability in the Uptime Monitor dashboard (`cargo-rullst/src/blueprints/uptime.rs`) by using SQLite Window Functions (`ROW_NUMBER() OVER`), massively improving dashboard load times.
- **ORM Dependency Bump**: Upgraded `rullst-orm` to `5.0.0` for latest database performance and macro improvements.

### Security & Testing
- **Hot-Reload Isolation**: Hard-disabled dynamic library (`.dll`/`.so`) hot-reloading router implementations (`Server::new_hot`) when compiled in `--release` profiles, aggressively mitigating Remote Code Execution (RCE) via `libloading` in production.
- **Foundry SCP Hardening**: Fixed a potential MITM vulnerability in `cargo-rullst`'s Web3 deployment scaffolding by replacing `StrictHostKeyChecking=no` with `accept-new`.
- **Passkey WebAuthn Tests**: Added unit testing coverage to the `rullst/src/auth/passkey.rs` manager to validate credential start/finish options.
- **Server Resilience Tests**: Added builder validation tests for `Server::shield` and `Server::rate_limit` modifiers.
- **AI Providers Tests**: Added API key and model builder test validations to OpenAI, Gemini, Anthropic, and Ollama core providers.
- **Wasm & Auth Test Coverages**: Expanded testing suites into `client.rs` (wasm_bindgen support), `config.rs`, `security.rs` (CSRF), and `resilience.rs`.

### Maintenance & Dependencies
- **Rand 0.10.1 Compatibility**: Upgraded `rand` dependency to `0.10.1` and migrated the internal `cargo-rullst` app key generator from `thread_rng().gen_range()` to the new `rng().random_range()` API.
- **Root Dependencies Update**: Safely bumped patch versions for multiple core dependencies (`regex` to 1.12.4, `uuid` to 1.23.3, `wasm-bindgen` to 0.2.123, `rullst-connect` to 7.0.2) following a pristine security audit with zero CVEs.

## [2.0.5] - 2026-06-10 🛠️

### Performance & Stability
- **Concurrent Uptime Monitoring**: Optimized the Uptime Monitor blueprint (`cargo-rullst/src/blueprints/uptime.rs`) by replacing blocking sequential HTTP requests and database inserts with concurrent `tokio::spawn` tasks, drastically improving throughput for multiple monitors.
- **Async I/O Safety**: Refactored `MailDriver` resolution (`rullst/src/mail.rs`) to strictly utilize asynchronous `tokio::fs::read_to_string` instead of `std::fs`, eliminating Tokio event-loop thread blocking during email dispatches.

### Security & Testing
- **Rust 1.80+ Test Compatibility**: Patched `auth.rs` tests failing on newer Rust compilers by wrapping the newly deprecated and unsafe `std::env::set_var` within an explicit `unsafe` block for local testing environments.
- **Test Coverage Expansion**: Added strict boundary condition tests for source code context extraction (`error_console.rs`) and session cookie parameter generation (`auth.rs`), resolving gaps in coverage.
- **Security Validation**: Reviewed reported CLI command-injection, hot-reload `unsafe`, and uptime-scaffold findings and recorded the resulting fixes or rationale. This was not a comprehensive security score.

### CLI & Tooling
- **Docker Cache Bugfix**: Fixed an issue in `cargo rullst dockerize` and `--docker` scaffolding where Docker's `mtime` caching behavior would cause Cargo to skip compilation of `.rs` files after building dependencies, resulting in empty binaries that exited with code 0.
- **Lean Core Refactor**: Completely removed the internal `rullst-press` SSG tool from the framework workspace and CLI menu. Rullst is now strictly focused on backend/fullstack productivity, and the main documentation has migrated to a dedicated modern SPA site.
- **Clippy Strict Compliance**: Re-audited and passed `cargo clippy --workspace --all-targets --all-features -- -D warnings`, resolving a stray `clippy::useless_vec` warning in the interactive menu.

## [2.0.4] - 2026-06-09 🔒

### Security & Stability

- **Zero-Panic Policy Enforcement (P1)**: Replaced an `unwrap()` call inside the Nexus Basic Auth middleware with a fallible response path. Repository policy checks, rather than this isolated fix, define the reviewed scope.
- **WASM Panic Elimination (P3)**: Fixed a panic vector in the `#[client_component]` proc-macro (`rullst-macros`). The generated WASM code now uses a `let Some(...) else { return String::new() }` pattern instead of `unwrap()` when accessing the DOM, making island components safe to use inside Web Worker contexts.
- **Basic Auth Strip Hardening**: Replaced the manual `starts_with("Basic ") + &auth_str[6..]` byte-index slice in the Nexus middleware with `.strip_prefix("Basic ")`, eliminating any risk of a byte-boundary panic on malformed `Authorization` headers.
- **ORM Alignment & Panic Safety**: Upgraded `rullst-orm` dependency version to `4.0.5` across the framework and scaffolding templates to resolve type-mismatch compile errors in derived macro implementations. Introduced panic-safe database guards `safe_pool()` and `safe_driver()` in `rullst::db` to cleanly query initialization status and handle offline database states without crashing the server.
- **Blueprint & Example Migration Alignment**: Updated `rullst-blog-example` and all scaffolding templates (`uptime`, `lms`, `erp`, `blog`) to align with `rullst-orm` 4.0.5's non-Result pool signature, removing obsolete `?` error propagation operators on pool retrieval.

### Code Quality

- **Clippy Clean Sweep (`-D warnings`)**: Resolved all 7 clippy lints found during the formal audit pass. `cargo clippy --workspace --all-targets --all-features -- -D warnings` now exits with **0 errors, 0 warnings** across the entire workspace:
  - `dead_code` — `NexusState::db_url` field suppressed with `#[allow(dead_code)]` and a reserved-for-future-use comment.
  - `dead_code` — `field_kind_input_type` is test-only; annotated with `#[cfg_attr(not(test), allow(dead_code))]`.
  - `clippy::manual_strip` — replaced manual prefix-strip with `.strip_prefix("Basic ")`.
  - `dead_code` — `CborValue::Array` CBOR variant suppressed with `#[allow(dead_code)]` and a spec-compliance comment.
  - `unused_imports` — removed unused `Response` import from `benches/rullst_bench.rs`.
  - `clippy::useless_vec` — replaced `vec!["Rust", "Go", "Python"]` with an array literal in `benches/rullst_bench.rs`.

### Testing

- **Storage Test Environment Isolation (P2)**: Added `#[allow(unsafe_code)]` with full SAFETY documentation to the `unsafe { std::env::set_var }` call in `storage.rs` tests. Added a matching `remove_var` call after the test to prevent environment state from leaking into parallel test threads.
- **CBOR Parser Spec Compliance**: The `CborValue::Array` variant in `auth/passkey.rs` is retained for future attestation format compatibility; annotated to suppress the `dead_code` lint without removing the spec-correct variant.

### Documentation

- **`AUDIT.md`**: Added a security and architecture review. The checked-in document is now a reproduction guide rather than a PASS certificate; current advisory exceptions are maintained with owners and expiry in `docs/src/security-advisory-exceptions.md`.

## [2.0.3] - 2026-06-07 🛠️

### Added
- **Nexus Live Database Mapping**: Integrated Rullst Nexus auto-CMS with the real database via `rullst-orm` to display and interact with actual records.
- **Nexus Live Search & Pagination**: Completed live search and database pagination for registered models.
- **Nexus Dynamic CRUD**: Implemented dynamic CRUD routes (`INSERT`, `UPDATE`, `DELETE`) mapping form payloads directly to database tables, including automatic table refresh on successful form submission.
- **Nexus Relationship Dropdowns**: Introduced `FieldKind::ForeignKey` to dynamically map database relations and render fully populated `<select>` dropdown inputs in creation/editing forms (e.g. choosing categories for courses and courses for lessons).
- **Security Middlewares Injection**: Configured automatic injection of WAF, CSRF, Secure Headers, and PII masking middlewares to production Axum routing.
- **CLI Workspace Path Resolution**: Upward-searching directory resolver for Rullst workspace path when generating projects from subdirectories.

### Changed
- **CLI Interactive Menu Reorganization**: Restructured the main `cargo rullst` dashboard. Extracted operations that depend on an existing project (Dev Server, Database, Auth, Scaffolding, Dockerize, Deploy, etc.) into a cleaner `Already have a project?` submenu. Adjusted emoji spacing and rigidly aligned descriptive help text.
- **Server Address Binding**: The server now respects the `HOST` environment variable to define the binding address, falling back to `127.0.0.1` for local development and `0.0.0.0` for production or Docker environments. This ensures full Docker compatibility out of the box.
- **Config-Driven Storage Root**: Restructured local storage root resolution to strictly use validated configuration (`Rullst.toml`) instead of direct env-variable lookups in production.
- **UNIX Hot Reload Shared Object Cleanup**: Instantly unlinks temporary dynamic library files after mapping is loaded on UNIX to prevent disk space leaks during active dev watch runs.

### Fixed
- **Nexus Unit Test Suite**: Converted all database-interactive Nexus unit tests to asynchronous `#[tokio::test]` runners. Implemented a thread-safe `tokio::sync::Mutex` initialization guard to prevent parallel test threads from panicking due to duplicate static database pool creation.
- **Nexus CRUD Form Actions**: Replaced the static "Save" button label with a dynamic one ("Create" for new records, "Save Changes" for edits) in the auto-CMS form renderer, correcting failing test assertions.
- **Nexus UI Cleanups**: Fixed duplicate navigation menu elements and repositioned the admin dashboard components.
- **Nexus Modal Alignment**: Centered the Create/Edit dialog modal in the middle of the screen instead of the top-right corner.
- **Nexus Record Creation**: Excluded empty primary key fields from SQL `INSERT` statements when creating new records, ensuring auto-increment generation works flawlessly for models like categories, courses, and lessons.
- **Tauri Desktop Config & Assets**: Fixed Tauri build issues by removing non-existent macOS configurations and resolving the corrupted IDAT chunk CRC bytes in mock 1x1 PNG generation within the desktop packager.
- **Dioxus Template Syntax**: Corrected an invalid semicolon syntax error inside the `rsx!` macro templates generated by the Omni scaffolder.
- **CLI Scaffolding Outputs**: Cleaned up log messages to remove "(Dioxus)" references, clarifying Omni/Hyper targeting.
- **Nexus SQL Injection Vulnerabilities**: Sanitized dynamic table, column search filters, updates, and order fields in all `UPDATE`, `DELETE`, and `SELECT` query builders inside the auto-CMS panel.
- **Zombie Process Prevention**: Integrated a `ChildGuard` drop wrapper inside the Omni CLI generator to ensure background development servers are killed immediately when the frontend exits.
- **Static Format Optimization**: Optimized interactive prompt text formatting by removing unnecessary format macros.

## [2.0.2] - 2026-06-03 🚀

### Added
- **Native Hot-Reloading**: Integrated `cargo-watch` natively into the `cargo rullst dev` command. Rullst now automatically tracks project files and intelligently recompiles and restarts the server with sub-second latency, providing an incredibly fast developer loop.
- **English Documentation Hub**: Rewrote and expanded the entire Rullst documentation ecosystem in English.
  - Added dedicated guides for **Rullst Nexus** (Auto-CMS), **Rullst Studio** (Telemetry), and **Rullst Capital** (Billing).
  - Enhanced the **AI Agents Manifesto** (`AGENTS.md`) guide to explicitly instruct LLMs on how to leverage Rullst's strict typing as an absolute validation layer.

### Changed
- **Lints Modernization**: Injected `[lints.rust] unexpected_cfgs = "allow"` into all new projects generated by the Rullst CLI. This preemptively handles the strict feature-flag checking introduced in Rust 1.80+ macros (like `rullst-orm`), guaranteeing that new user projects compile with absolutely zero false-positive warnings.
- **Formatting Standardization**: Enforced strict `cargo fmt` formatting guidelines across all raw string templates within the CLI (`erp.rs`, `lms.rs`, `saas.rs`, `portfolio.rs`, `uptime.rs`, `blank.rs`), ensuring generated code is beautiful right out of the box.

### Fixed
- **Clean Blueprints**: Removed stale and unused ORM imports (`Blueprint`, `RullstModel`, `sqlx`, etc.) across all starter Blueprints. Generated code is now warning-free, scoring 10/10 on `cargo clippy`.
- **Clippy Optimization**: Replaced a `useless_format` in the CLI's environment generator (`project.rs`) with a standard `.to_string()`.
- **Zero-Panic Stability**: Eliminated all occurrences of `.unwrap()` and `.expect()` throughout the Rullst core (`edge.rs`, `server.rs`, `security.rs`, `resilience.rs`, `error_console.rs`), utilizing safe `match` patterns.
- **Strict Linting Enforcement**: Injected `#![deny(clippy::unwrap_used)]` and `#![deny(clippy::expect_used)]` into `rullst/src/lib.rs` to enforce zero-panic code.
- **Documentation Coverage Baseline**: Enabled `#![warn(missing_docs)]` across the main library and seeded missing API documentation. The lint is a baseline, not proof that every document is complete or accurate.

## [2.0.1] - 2026-06-03 🐛

### Changed
- **CLI Upgrades**: Improved the `cargo rullst` CLI wizard hints and simplified the dev server startup message.
- **Blueprint Fixes**: Fixed `routes!` syntax (`get("/" => handler),`) and `html!` macro syntax (`required="true"`) that caused compilation errors in newly generated ERP and Uptime Monitor projects.
- **Blueprint Resilience**: Added a 3-second initialization delay to background workers to completely prevent SQLx `Orm must be initialized before querying` panics on startup.
- **Design Standardization**: Updated all 5 starter blueprints to strictly use the Rullst branding colors (Emerald Green `emerald-500` and Orange `orange-500`) instead of generic blues and purples.
- **RullstPress Engine**: Completely rewrote the Rullst documentation using the internal SSG Engine, providing accurate tutorials for the new interactive CLI.

## [2.0.0] - 2026-06-01 🚀

### Historical deep-audit milestone (superseded)
- **Audit Follow-Up**: Addressed the findings tracked by that historical review. Scores and absolute certification language are intentionally not carried forward; current CI artifacts and the SST define the supported state.
- **Studio SQL Security**: Hardened SQL identifier sanitization with strict 64-character length limits to prevent buffer exhaustion.
- **HTML Macro Zero-Allocation**: The `html!` compile-time macro now pre-computes static AST sizes and injects `String::with_capacity(STATIC_SIZE)` for maximum memory efficiency.
- **AI-Native Maintainability**: Created standard `AGENTS.md` and `.ai-rules` files to govern AI tooling workflows securely.
- **Async I/O Optimization**: Refactored `RedisDriver::flush` cache pruning to utilize a single batched `DEL` roundtrip, eliminating event-loop blocking from sequential iterators.
- **Complex View Engine Sanitization**: Added strict HTMX-safe validation and encoding checks for complex Javascript data types mapped to HTML strings.
- **AWS S3 Disablement**: Deactivated the `storage-s3` feature and removed its AWS SDK dependency path. This narrows the dependency graph but does not prove the entire workspace vulnerability-free.

### Added (Milestone 11: Real-World Business Blueprints)
- **ERP Pocket Starter Blueprint (ID 4)**:
  - Scaffolds a complete Dark & Neon styled inventory, product, and stock management system with auto-CMS and HTMX.
  - Features dynamic HTMX stock increments and order processing with strict transactional database logic to validate quantity and automatically decrement product stock.
- **Uptime Monitor Starter Blueprint (ID 5)**:
  - Scaffolds a stunning "Uptime Robot" replica dashboard using glassmorphic UI components, average latency metrics, and color-coded status history block bars.
  - Spawns a background ping worker loop (`tokio::spawn(ping_monitors)`) running concurrently to Axum's web routing thread, recording historic latency and response metrics.
  - Integrates reqwest TLS features automatically in `Cargo.toml` on demand.

### Added (Milestone 9 – Phase 5: Rullst Foundry CLI)
- **1-Click DevOps Deployment (`cargo rullst foundry:init` & `cargo rullst foundry:deploy`)**:
  - Implements declarative infrastructure configuration via `Foundry.toml`, automatically generated and tailored to the Rullst project context with native gitignore protection.
  - Supports 6 major cloud providers out of the box: **AWS**, **Hetzner Cloud**, **Google Cloud Platform**, **Microsoft Azure**, **Oracle Cloud Infrastructure**, and **DigitalOcean**.
  - Implements a resilient 5-stage deployment pipeline using system SSH/SCP integrations: compiles the production binary, provisions the remote server environment, uploads the compiled binary, configures environment variables, configures a Caddy HTTPS reverse proxy with automatic SSL certificate management, sets up a persistent `systemd` service, and performs a live application health check.

### Added (Milestone 9 – Phase 4: Dual-Engine Frontend (Hyper & Omni))
- **Tauri Desktop Packaging (`cargo rullst make:desktop`)**:
  - Automatically scaffolds the full Tauri configuration (`src-tauri/`) required to compile Rullst Hyper (HTMX + SSR) applications into native desktop executables.
  - Implements a high-reliability background server lifecycle orchestrator in Rust (`src/main.rs`) that starts the Rullst backend on a background thread, monitors and polls TCP port `3000` for binding, launches the webview interface, and gracefully terminates the backend when the window is closed.
  - Integrates a smart transparent 1x1 icon generator directly in the Rust CLI to build and write fully valid, structured binary PNG, `.ico`, and `.icns` file formats to prevent Tauri compilation errors due to missing assets.
- **Dioxus Multi-Platform Scaffolding (`cargo rullst make:omni`)**:
  - Scaffolds a complete monorepo template with a Dioxus v0.7 multi-platform frontend application (`omni-app/`) pre-wired to talk to the Rullst backend API.
  - Features a beautiful dark-mode glassmorphic user interface (`style.css` using modern gradients, ambient glows, responsive panels, beacons of status, and micro-animations) for high-impact visual aesthetics.
  - Integrates Dioxus v0.7 signals (`use_signal`, `use_future`) for async state fetching from the Rullst REST/WS backend with visual offline fallbacks.

### Added (Milestone 9 – Phase 1: Rullst Nexus Panel)
- **`rullst::nexus` Module**: Introduced the `Nexus` auto-generated CMS & AI Admin Panel. Developers register any struct that implements the `NexusModel` trait and instantly get a fully functional, dark-mode admin panel served at `/nexus` — zero templates or configuration required.
- **`NexusModel` Reflection Trait**: Added the core `NexusModel` trait for model schema reflection. Implement `nexus_table()`, `nexus_label()`, `nexus_icon()`, `nexus_fields()`, and `nexus_pk()` to expose any model to the panel. A future `#[derive(Nexus)]` macro will auto-generate this.
- **`FieldMeta` & `FieldKind`**: New types to describe model field schemas with semantic types (Text, Email, Number, Boolean, Date, DateTime, Password, Json, Textarea, Url), visibility (hidden), and editability (readonly) controls.
- **Dynamic CRUD via HTMX**: The Nexus router auto-generates full `GET/POST/PUT/DELETE` routes per registered model, with reactive HTMX-powered paginagtion, live search (300ms debounce), and create/edit/delete modals — all without additional handler code.
- **AI Query Assistant (`/nexus/chat`)**: Added an AI-powered chat interface at `/nexus/chat`. The system prompt is automatically populated with the full registered database schema. Connects to `rullst::ai::AiClient` for production deployments; includes a built-in smart mock responder for development.
- **Premium Dark-Mode UI**: The panel features a bespoke glassmorphism dark-mode design system (Inter + JetBrains Mono, CSS custom properties, smooth animations) embedded directly into the binary — no external CSS files required.
- **Re-exports**: `Nexus`, `NexusModel`, `FieldMeta`, and `FieldKind` are now available at the top-level `rullst::` namespace.


### Added (Milestone 10: Instant Incremental Compilation & Linker Hacking)
- **Dynamic Linker Hacking Detection**: Added runtime capability to detect fast modern linkers (`mold` on Linux/macOS and `lld` on Windows/Linux/macOS) in `cargo-rullst`.
- **Smart Scaffolding Optimization**: Automatically generates the `.cargo/` structure and `.cargo/config.toml` configuring high-performance linkers if they are found in the developer's system path. Prevents build breaks by elegantly generating them commented out with precise activation instructions if not installed.
- **Cranelift Compiling Integration**: Scaffolds new projects with a ready-to-use, well-documented `[profile.dev] codegen-backend = "cranelift"` block inside `Cargo.toml`, guiding users on how to achieve sub-100ms compilation times in development.
- **Interactive Performance Scaffold Banners**: Renders a beautiful tip banner at the end of the new project scaffolding wizard, recommending exact commands to install LLD or Mold based on the developer's operating system (e.g. `winget install LLVM.LLVM` for Windows).

### Dependency Updates & Modernization
- **Rullst-ORM v3.x Migration**: Migrated the core framework and project generation templates to `rullst-orm v3.x`, updating all occurrences of the renamed `EloquentModel` trait to `RullstModel`.
- **Cargo Dependency Upgrades**: Upgraded various key dependencies across the workspace to their latest versions (including `toml`, `redis`, `aws-sdk-s3`, `uuid`, `dashmap`, `walkdir`, `colored`, `tokio`, `pulldown-cmark`, `axum`, and `tower-http`) to guarantee the framework is running on the latest stable and secure releases.
  - **v12 audited scope:** This records the dependency update performed for that
    historical version. “Latest” is time-dependent and does not guarantee
    security; the current lockfile, advisory scan, source policy and governed
    exceptions define the evidence for a particular release commit.
- **Rng Stability & rand_core Resolution**: Resolved version conflicts between `rand_core` versions and removed the direct explicit dependency from the facade. Password hashing remains fallible and reports typed errors.

### Community Health
- **Community Standards**: Added `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md` (Contributor Covenant).
- **Issue Templates**: Added structured GitHub templates for Bug Reports and Feature Requests.
- **PR Checklists**: Added strict `PULL_REQUEST_TEMPLATE.md` to ensure code quality prior to review.

## [1.0.10] - 2026-05-29 🛡️

### Security & Quality Audits (10/10 Milestone)
- **Historical Audit Follow-Up**: Recorded the checks performed for that release. It is not a current certification; reproduce the present repository gates before relying on it.
- **Dynamic Local Secret Persistence**: Removed the last static hardcoded `DEV_APP_KEY` from memory. In development, keys are now generated securely and persisted automatically to `.rullst_dev_key`, preventing any false-positive security scans.
- **Massive Test Coverage Expansion**: Introduced comprehensive unit and integration test suites for `mail.rs`, `queue.rs`, `db.rs`, `live.rs`, `studio.rs`, `error_console.rs`, `edge.rs`, and `resilience.rs`, achieving flawless coverage.

- **Production Fail-Hard**: Added a strict enforcement in `auth.rs`. If `RULLST_ENV` or `APP_ENV` is set to `production` or `prod` and `APP_KEY` is missing, the server explicitly panics instead of generating an ephemeral key.
- **Removed Dummy Tests**: Replaced `assert!(true)` dummy tests inside `db.rs`, `mail.rs`, and `queue.rs` with functional assertions and proper struct validations to guarantee honest Code Coverage reports.
- **Passkey Linter Fixes**: Removed `dead_code` warnings from the WebAuthn lightweight CBOR parser.
- **Dependabot Updates**: Updated core transitive dependencies (`hyper`, `aws-sdk`, `redis`, etc.) to mitigate known downstream CVE vulnerabilities.

### Refactoring & Stability
- **CLI Refactoring**: Extracted the massive CLI command matching block inside `cargo-rullst/src/main.rs` into an isolated `run_cli_command()` function for optimal AI-maintainability.
- **Studio Dashboard Refactoring**: Extracted raw string generation inside the SQL-inspection tool `studio.rs` into pure `build_headers_html()` and `build_rows_html()` helpers, dramatically reducing the cognitive complexity of the HTTP handler.
- **Upgraded ORM**: Bumped `rullst-orm` to `1.1.13` for the latest critical fixes.
- **Queue Worker Stabilization**: Verified and locked the `Worker` polling logic inside `queue.rs` for frictionless background job processing without blocking the tokio event-loop.

## [1.0.8] - 2026-05-28 🚀

### Added (Production Readiness)
- **Rust-Socialite Native Support**: Integrates `rullst-connect` seamlessly into the framework under the `oauth` feature, exposing ready-to-use authentication endpoints in `rullst::auth::socialite`.
- **Rullst.toml Configuration Parsing**: Added strong typing and `toml` parsing directly in `Server::run` to read `Rullst.toml`, dynamically applying properties such as `database.url` and `security.csrf_same_site`. Defaults to SQLite `rwc` mode for zero-config persistence.
- **Dynamic SameSite & CORS**: Removed hardcoded `SameSite=Strict` CSRF cookies, supporting dynamic values (like `Lax`) configurable via `Rullst.toml`. Automatically injects optional `tower_http::cors::CorsLayer`.
- **Rehash on Login Pattern**: Added `needs_rehash` in `auth.rs` to allow safe migrations of existing user password hashes from unstable Argon2 parameters to current stable defaults seamlessly during authentication.
- **Stabilized Dependencies**: Downgraded RC dependencies (`dashmap 7.0.0-rc2`, `notify 9.0.0-rc.4`) to stable `6.1.1` tags to ensure solid production stability for applications relying on `rullst`.

## [1.0.7] - 2026-05-28 🛡️

### Security & Quality Audits
- **APP_KEY Hardcoded Fallback Removed**: Deleted the insecure static `DEFAULT_APP_KEY` from `auth.rs`. In development mode, the framework now generates an ephemeral, cryptographically secure random key in memory (using `rand::RngCore` and `OnceLock`), perfectly retaining the "Zero-Config" local DX while preventing predictable session secrets. Production environments still strictly require `APP_KEY` to be defined.
- **Local Network RCE Prevention**: Bound the development server's default port (`3000`) exclusively to the local loopback interface (`127.0.0.1`) instead of `0.0.0.0`. This hardens the Self-Healing Auto-Fix console from being exposed to the local network by default.
- **Test Isolation & Mutex Locks**: Added thread-safe `std::sync::Mutex` (`ENV_LOCK`) blocks to `feature_tests.rs` and `error_console_tests.rs`. This correctly isolates `unsafe { std::env::set_var }` calls, preventing flaky failures and race conditions when `cargo test` executes asynchronous runners in parallel.

### Performance & Stability
- **Non-Blocking Static Assets**: Upgraded the `serve_static_zst` middleware inside `server.rs` to use fully asynchronous `tokio::fs::metadata(path).await` instead of the synchronous `std::path::Path::exists()`, eliminating CPU I/O wait blocking on the Tokio thread pool.
- **Auto-Fix Regex Hardening**: Rewrote the AI Code Extraction parser in `error_console.rs` using robust string boundary searches (`rfind` and `find`), resolving uncompilable rust code crashes caused by hallucinated whitespace and markdown fence variations from LLMs.
- **Core Dependency Updates**: Ran `cargo update` on the workspace, pulling in upstream security patches for `hyper` (v1.10.0), `libsqlite3-sys` (v0.37.0), and other core dependencies.

## [1.0.6] - 2026-05-26 🌐

### Fixed
- **RullstPress GitHub Pages Paths**: Fixed a critical routing bug where all internal links and image sources used absolute paths (e.g. `/Rullst.png`, `/1-getting-started.html`) that resolved to the GitHub Pages root (`venelouis.github.io/`) instead of the repository sub-path (`venelouis.github.io/Rullst/`). All paths in `docs_generator.rs` have been converted to relative URLs, making the site work correctly regardless of deployment base path.
- **Broken Navigation Buttons**: The "Learn how to begin" CTA button and all Navbar links were directing users to 404 pages. Fixed by using relative paths (`1-getting-started.html` instead of `/1-getting-started.html`).
- **Broken Sidebar Links**: Sidebar navigation links used a leading slash that caused 404 errors on GitHub Pages. Now uses bare relative paths (e.g. `spec.html` instead of `/spec.html`).
- **Broken Logo & Favicon**: The `<img src="/Rullst.png">` and `<link rel="icon" href="/Rullst.png">` failed to load on GitHub Pages. Fixed to use relative path `Rullst.png`.

### Added
- **Rullst Edge Runtime (`rullst::edge`)**: Introduced native support for compiling and running Rullst applications on WebAssembly edge infrastructure (Cloudflare Workers, Fastly Compute, AWS Lambda@Edge) abstracting Tokio/WASI differences. Features an environment-agnostic task spawner `spawn` that maps to `tokio::spawn` natively and `wasm_bindgen_futures::spawn_local` on `wasm32`. Exposes portable, extensible `EdgeRequest` and `EdgeResponse` HTTP models, alongside an `EdgeServer` that emulates edge routing locally on native systems using Axum.
- **SQLite Replication Configuration Preview**: Added configuration types, but no real synchronization backend. The current manager returns `Unsupported` rather than reporting simulated success.
- **Non-Intrusive Background Version Checker**: Implemented a background crates.io version updater in the `cargo-rullst` CLI that runs on a spawned thread and caches version status under the OS temporary directory (`rullst_version_cache.txt`). The network fetch is limited to at most once per day, ensuring 0ms impact on developer terminal execution speeds.
- **Terminal Update Banner**: Visual, colored terminal banner rendered at CLI tool exit when a newer version is cached, prompting users to upgrade.
- **Self-Healing CLI `upgrade` Codemods**: Refactored the `cargo rullst upgrade` command into a full autonomous refactoring pipeline: automatically updates `Cargo.toml` dependency tags to the latest release, runs search-and-replace codemods across `src/**/*.rs` to patch legacy APIs and enforce dependency shielding automatically, and runs validation compilation checks (`cargo check`) as a final quality gate.
- **Dependency Shielding Abstraction cascades**: Encapsulated transitive external dependencies into secure modular namespaces within Rullst core's public API: `rullst::db` (wrapping `sqlx`, `rullst_orm`), `rullst::web` (wrapping `axum`, `tower`, `tower_http`), `rullst::async_runtime` (wrapping `tokio`), and `rullst::email_client` (wrapping `lettre`). This isolates downstream applications from external breaking changes.
- **Resilient Traffic Shielding & Adaptive Backpressure**: Introduced a router-level load shielding and backpressure system, now maintained in [`rullst-core/src/resilience.rs`](rullst-core/src/resilience.rs), that monitors Tokio event-loop lag, an optional low-frequency database probe, and active requests. The middleware returns `503 Service Unavailable` under configured critical thresholds and applies a bounded delay under moderate load; it reduces overload pressure but cannot guarantee prevention of resource exhaustion.
- **Token-Bucket Rate Limiter**: Added a thread-safe, atomic rate limiting system powered by a concurrent Shared-Memory (`DashMap`) engine. Features a highly customizable `RateLimitConfig` constructed with the Builder Pattern for strict backward-compatibility, and includes convenient factory builders (`per_second`, `per_minute`, `per_hour`). Seamlessly handles proxy environments by resolving client identifiers through standard headers (`X-Forwarded-For`, `X-Real-IP`) and peer addresses (`ConnectInfo`).
- **Edge-Optimized Assets & Pre-Compression (Brotli + Zstandard)**: Implemented an advanced high-performance pre-compression pipeline within the `cargo-rullst` CLI tool (`cargo rullst build [--debug]`) that recursively compiles the production binary and compresses all text-based static assets (HTML, CSS, JS, SVG, JSON, WASM, TXT, XML) in the `static/` directory using **Brotli (level 11)** and **Zstandard (level 19)** formats, saving `.br` and `.zst` files alongside their original sources. Upgraded the Rullst core library static asset serving (`ServeDir::new("static")`) inside `rullst/src/server.rs` to support pre-compressed Brotli served natively, and integrated a fast zero-overhead rewriting middleware `zstd_static_middleware` that intercepts client requests, checks for `Accept-Encoding: zstd`, rewrites the request URI to `.zst` zero-copy if the file is present, and overrides proper `Content-Encoding: zstd` and mime-specific `Content-Type` headers for blazing-fast edge-optimized transfers.
- **Native WebAuthn Building Blocks (Passkeys & Biometrics)**: Added WebAuthn ceremony parsing and signature verification (`rullst::auth::passkey`) backed by `ring`, plus negative invariant tests and CLI scaffolding for registration/sign-in flows. Deployments must persist challenges and counters atomically, configure origins/RP IDs correctly, and complete their own security review; this entry is not a WebAuthn certification.
- **Copy-to-Clipboard for Code Blocks**: All `<pre>` code blocks in the RullstPress documentation site now feature a floating "Copy" button (top-right corner). On click, the code is copied to the clipboard and the button changes to "✓ Copied!" with green feedback, reverting after 2 seconds. Includes a textarea-based fallback for older browsers without Clipboard API support.
- **One-Click Install Snippet**: The home page now features a clickable `cargo add rullst` snippet that copies the command to the clipboard on click, with animated ✓ Copied! feedback.
- **Crates.io Navigation Link**: Added a direct "Crates.io ↗" link in the home page hero and the navbar, pointing to https://crates.io/crates/rullst.
- **Spec Page Link**: Added "Spec" link to the homepage navbar for quick access to the framework specification page.
- **Floating Logo Animation**: The hero logo now uses a smooth CSS `float` keyframe animation for a more premium, dynamic first impression.

## [1.0.5] - 2026-05-26 🚀

### Fixed
- **Macro `html!` Self-Closing Bug**: Fixed a critical HTML parsing bug in `rullst-macros` where empty elements (like `<script src="..."></script>`) were incorrectly compiled into self-closing tags (`<script src="..." />`). Now the macro enforces self-closing tags *only* for valid HTML5 void elements (e.g. `<img>`, `<br>`, `<meta>`), preventing complete page collapse in web browsers.

### Added
- **Startup Diagnostic Links**: Added a friendly `🚀 Visit: http://localhost:3000 to see the result!` message to the `rullst::Server` boot logs.
- **RullstPress Tutorials**: Merged the advanced Developer Portfolio HTMX/Tailwind tutorial directly into the end of `1-getting-started.md` to streamline the onboarding experience for new users, removing the redundant blog tutorial.
- **Automated Documentation Deployment (`pages.yml`)**: Added a GitHub Actions workflow to automatically build and deploy the RullstPress documentation to GitHub Pages on every push to the `main` branch.
- **Official Links**: Added official Crates.io and GitHub Pages Documentation links to the project's English and Portuguese READMEs.
- **Pre-Release Technical Audit (`audit-report.md`)**: Conducted a rigorous technical audit covering security, performance, maintainability, and DX. Documented all active framework mitigations (Path Traversal, XSS, insecure APP_KEY hashing, queue worker polling latency, decoupled task scheduler, and memory-driver active cache janitor) and archived the official report at `docs/audit-report.md` for complete version transparency.

### Changed
- **Axum 0.8 Upgrade**: Fully migrated the core framework, `cargo-rullst` scaffolding templates, and internal examples to `axum = "0.8"` and `tower-http = "0.6"`.
- **WebSocket Updates**: Updated internal WebSocket message handling to use `Utf8Bytes` according to the new `axum 0.8` requirements.
- **Routing Syntax**: Updated Horizon dashboard route definitions from `:id` to `{id}` to match the new Axum 0.8 path parameter syntax.
- **Async Trait**: Removed `#[async_trait]` from `FromRequest` implementations as Axum 0.8 natively supports `async fn` in traits.

## [1.0.4] - 2026-05-26 🛠️

### Fixed
- **Conditional Scaffolding for Database-Disabled Apps**: Fixes a compilation error (`E0433: cannot find module or crate rullst_orm`) that occurred when creating a project with database support disabled ("no" database selected). The generation of the `src/migrations` folder, `pub mod migrations` module declaration, and `rullst::artisan!` macro call are now strictly conditional on enabling database support during `cargo rullst new`.

### Added
- **`sync-badges` Automation Tool**: A new internal binary (`cargo-rullst/src/bin/sync_badges.rs`) and cargo alias (`cargo sync`) that automatically reads the current version from `cargo-rullst/Cargo.toml` and updates the status badge in `README.md` and `README.pt.md`. This prevents version badges from becoming stale after releases.
- **Dependabot Configuration**: Added `.github/dependabot.yml` to automatically monitor and open Pull Requests for outdated Cargo dependencies every Monday at 08:00 (America/Sao_Paulo). PRs will be tested by CI before merging, ensuring dependencies are always up to date without breaking the build.
- **Automated Release Pipeline (`release.yml`)**: Added a dedicated GitHub Actions workflow that triggers exclusively when a version tag (e.g. `v1.0.5`) is pushed. It runs the full test suite as a mandatory gate before publishing `rullst-macros`, `rullst`, and `cargo-rullst` to crates.io in sequence. This prevents publishing broken releases.
- **CI Extended to `dev` Branch**: The existing CI workflow (`ci.yml`) now also runs on every push to `dev`, providing continuous feedback during active development — not just on `main`.

### Documentation
- **`RELEASE_GUIDE.md`**: Added a comprehensive guide documenting the official development and release workflow, including the `dev` → `main` branching strategy, step-by-step release instructions, CI/CD automation details, and the one-time GitHub Secret setup required for automatic crates.io publishing.

## [1.0.3] - 2026-05-26 🛠️

### Fixed
- **CLI wizard prompt restoration**: Restores and guarantees the advanced CLI prompts (no-spaces validation, Full-Stack App vs Headless API selection, Hot reloading toggle, Database configuration toggle, and MySQL/MariaDB provider option) that were reverted in the 1.0.2 release due to a translation sync conflict.

## [1.0.2] - 2026-05-26 🚀

### Added
- **Rullst CLI Interactive Wizard (`cargo rullst new`) Improvements**:
  - Restricts application names to contain "no spaces allowed".
  - Adds descriptive options to select application type ("What would you like to build?": Full-Stack Web App vs Headless REST API).
  - Prompts to enable/disable Hot Reloading by default during scaffolding.
  - Prompts to configure database support ("Will your project need a Data Base?").
  - Adds "MySQL/MariaDB" provider selection option alongside SQLite and PostgreSQL.
- **RullstPress General-Purpose SSG**:
  - Capitalized CLI command descriptions and help menus to correctly read "RullstPress".
  - Updated documentation tutorial in `docs/2-tutorial-rullstpress.md` to introduce RullstPress as a general-purpose, high-performance, and multi-purpose Static Site Generator perfect for SaaS landing pages, wikis, blogs, and personal portfolios, rather than just documentation.

### Documentation
- Updated `README.pt.md` and `README.md` to reflect the new interactive CLI wizard questions and choices.

## [1.0.1] - 2026-05-26 🛡️

### Added
- **RullstPress (Native SSG)**:
  - `cargo rullst docs build`: Compiles all `.md` files in the `docs/` folder into static HTML files inside `docs/dist/`.
  - `cargo rullst docs dev`: Starts a live-preview local server for your documentation powered by Axum.
  - Automatically parses Markdown (via `pulldown-cmark`) and renders a premium dark-mode sidebar layout.

### Security & Quality Fixes
- **Security Enhancements**:
  - Implemented SHA-256 key derivation in `auth.rs` to securely stretch `APP_KEY` for AES-256-GCM.
  - Added safe `serde_urlencoded` parser to `security.rs` to guarantee CSRF tokens are safely extracted and compared from deeply nested url-encoded forms.
  - Restored strict HTML template string sanitization via template literals inside `error_console.rs` to prevent JS injection vectors.
- **Stability & Performance Fixes**:
  - Eliminated `.unwrap()` calls in `server.rs`, migrating `HotSwapService` to use graceful fallbacks that prevent runtime panics when dylibs are missing or file handles are locked.
  - Migrated dynamic library historical handles to `Mutex<Vec<Library>>` to safely retain historical pointers, preventing `libloading` Drop implementations from immediately freeing hot-swapped memory boundaries resulting in Segmentation Faults.
  - Refactored `scheduler.rs` loop to use `tokio::spawn` instead of blocking `await` on cron jobs, avoiding scheduler deadlock.
  - Migrated `queue.rs` SQLite worker to decouple popping from the database driver and loop latency, removing sleep-based latency blocks.
  - Fixed TOML parser bug in `mail.rs` resolving arbitrary `.unwrap()` when casting integer ports to unsigned integers.
  - Enabled inline comment stripping for `feature.rs` file reads to support `#` comments inside `Rullst.toml`.
  - Added background Cache Janitor to `cache.rs` via `tokio::spawn` using interval loops to actively prune expired DashMap keys.

## [1.0.0] - 2026-05-25 🚀


### Added (The "Unfair Advantage" & Local AI Dev Tooling)
- **Hot Reloading via Dynamic Linking (`Server::new_hot`)**:
  - Implemented `HotSwapService` wrapping `Arc<RwLock<axum::Router>>` for atomic in-flight router replacement without restarting the server or dropping TCP connections.
  - `Server::new_hot(lib_path)` builder that loads the application router from a `cdylib` (`.dll` / `.so`) at runtime via `libloading`.
  - Background file-watcher thread (using `notify`) that monitors `src/` for changes, debounces events (300ms), triggers `cargo build --lib`, and hot-swaps the router on success.
  - Timestamp-based unique DLL naming (`_active_{nanos}.dll`) to prevent Windows OS error 32 (file-locked-by-process), with automatic cleanup of stale copies.
  - FFI entry point convention: libraries export `#[unsafe(no_mangle)] pub extern "C" fn rullst_router_init() -> *mut rullst::Router`.
  - Blog example refactored to demonstrate hot-reload mode: `HOT_RELOAD=1 cargo run` for live-editing, default `cargo run` for standard static compilation.
- **Declarative E2E Testing (`rullst::testing`)**:
  - Introduced a fluent, high-level testing framework for complete application workflows.
  - Added `TestClient` to mount and run HTTP routing logic over the Axum application without actual TCP binding.
  - Implemented standard HTTP builders with convenient `.await` execution via Rust's `IntoFuture` trait.
  - Provided extensive cookie-based assertions (`.assert_cookie()`) and structured payload assertions (`.assert_json_value()`).
- **Built-in Feature Flags (`rullst::feature`)**:
  - Implemented full-stack toggles and dynamic A/B test splits with zero external runtime dependencies.
  - Support for `EnvDriver`, `MemoryDriver`, `TomlDriver`, and `DatabaseDriver` (backed by SQLx with a thread-safe TTL Cache for near-zero latency DB lookups).
  - High-performance deterministic consistency hash utilizing a custom MurmurHash3 implementation for stable weighted rollouts.
- **AI-Powered "Self-Healing" Error Console (`rullst::error_console`)**:
  - Gorgeous interactive glassmorphic web dashboard (`rullst-ignition`) triggered on application panics.
  - Seamless tokio panic interception using a custom `std::panic::set_hook` implementation to isolate runtime worker thread crashes.
  - Direct local code-snippet lookup pointing to the exact file, module, and line index where the panic occurred.
  - Integrated local AI-healing assistant that resolves runtime errors and can patch files directly back to the physical disk on a single web interface click.

### Security & Quality Audit Fixes (Audit 2026-05-25)
- **Security Enhancements**:
  - SEC-1: Removed unsafe `std::env::set_var("RUST_BACKTRACE", "1")` in `server.rs` (unsound in multi-threaded environments) and replaced it with a safe warning prompting the user to set the env var.
  - SEC-2: Added strict path traversal protection to the `/_rullst/autofix` endpoint in `error_console.rs` (verifies paths are canonicalized and located within the project root, restricts edits to `.rs` and `.toml` files).
  - SEC-3: Added a startup warning in `auth.rs` when the default development `APP_KEY` is used.
  - H-3 (Path Traversal in Error Console): Secured the GET `/_rullst/explain` handler in `error_console.rs` with robust path traversal validation, restricting file reads to `.rs` and `.toml` files within the workspace root.
  - H-1 (Poisoned RwLock Recovery): Added poison-recovery safety logic to `RwLock` reads/writes in `server.rs`, preventing a single dynamic loading thread panic from cascading to crash all request tasks.
  - H-2 (Graceful Oneshot Error Handling): Gracefully handle `oneshot()` failures inside tower routing, returning an internal server error response instead of panicking.
- **Spec & API Alignments & Stability**:
  - Marked `Server`, `Router`, `HtmxRequest`, and `HtmxResponse` as `#[non_exhaustive]` per Rullst Spec §9.1 to ensure future-proof API stability.
  - Replaced a `panic!` in `Storage::disk()` with a graceful fallback `ErrorDriver` returning `StorageError::DriverError` on all methods when an unknown disk is requested.
  - M-2 (Stable Rollout Hashing): Replaced `DefaultHasher` in progressive rollouts (`feature.rs`) with deterministic `FnvHasher` (adding `fnv` to main dependencies) to guarantee bucket stability across Rust upgrades.
  - L-3 (TOML Path Isolation): Cached `Rullst.toml`'s path during construction in `TomlFeatureDriver` to prevent lookup failure if the runtime working directory changes.
  - L-4 (Removed Undocumented Tenancy Fallback): Removed the undocumented `"tenant"` parameter fallback in `multitenant.rs` to enforce explicit, predictable tenancy extraction.
- **Performance & Reliability**:
  - Migrated `LocalDriver` in `storage.rs` from blocking `std::fs` to fully asynchronous `tokio::fs` operations.
  - Optimized Redis `CacheDriver`'s `flush()` method to use a memory-efficient `SCAN` cursor loop instead of the blocking `KEYS *` pattern.
  - M-1 (Watcher Compilation Timeout): Implemented a `120s` timeout for background `cargo build --lib` compilation using std channel `recv_timeout` to prevent blocking the watcher indefinitely.
  - M-4 (Configurable Testing Limits): Made the E2E testing request body limit configurable in `TestApp` and `TestRequestBuilder`, and provided comprehensive panic error details if limits are exceeded.
  - L-1 (Guaranteed Temp DLL Uniqueness): Swapped timestamp suffixes with UUID v4 to completely rule out dynamic library path collision bugs under high concurrent loads.
- **UX & Diagnostics Improvements**:
  - I-2 (Hot-Reload Panic Capture Console): Wrapped `HotSwapService`'s execution future in a spawned task, intercepting panic unwinds to render the gorgeous glowing interactive Self-Healing Console during development.
  - L-2 (HTML Attribute Injection Guard): Implemented robust HTML attribute escaping to `ws_path` before mounting Live component tags inside `live.rs`.
- **Testing & CI/CD**:
  - Added full test coverage for the wrapper `Router` in `routing.rs`, the builder in `server.rs`, and argument translation in `artisan.rs`.
  - Created a GitHub Actions CI pipeline (`.github/workflows/ci.yml`) enforcing automated test suites, clippy lint checks, and rustfmt checks.


## [0.8.0] - 2026-05-25 🛡️

### Added (Self-Healing Upgrades & Architectures)
- **Architectural Guidelines (`docs/spec.md`)**:
  - Enforced the Builder Pattern and `#[non_exhaustive]` on public configurations to prevent struct instantiation breakages.
  - Formally integrated `#[deprecated]` lifecycle for smooth transition between APIs.
  - Implemented the "Sealed Traits" pattern for internal interfaces.
- **Automated CLI Upgrade Command (`cargo-rullst`)**:
  - Added `cargo rullst upgrade` command.
  - Safely updates dependencies via `cargo update -p rullst`.
  - Automatically runs codemods using `cargo fix --allow-no-vcs --allow-dirty` to apply Rust compiler suggestions based on Rullst's deprecation warnings.

## [0.7.0] - 2026-05-25 🤖

### Added (AI-Native Core Milestone)
- **Extensible AI Facade (`rullst::ai`):**
  - Introduced the `AiClient` facade and the `AiProvider` trait (similar to Rullst Storage and Mailer patterns) to build highly extensible AI applications.
  - Implemented automatic driver resolution via `AiClient::auto()`, which dynamically detects `OPENAI_API_KEY`, `GEMINI_API_KEY`, `ANTHROPIC_API_KEY`, or `OLLAMA_HOST` from environment variables.
- **Multi-Provider Drivers (`rullst::ai::providers`):**
  - `OpenAiProvider`: Integrates with OpenAI models (e.g. `gpt-4o-mini`) and text embeddings.
  - `GeminiProvider`: Full integration with Google Gemini models (e.g. `gemini-1.5-flash`), with native support for `systemInstruction` parameters.
  - `AnthropicProvider`: Claude integration utilizing the Messages API and top-level system prompts.
  - `OllamaProvider`: Local LLM execution supporting local completions (e.g. `llama3`) and vector embeddings (e.g. `nomic-embed-text`) via Ollama.
- **Fluent Chat Builder (`ChatBuilder`):**
  - Fluent builder for multi-turn conversational agents with simple `.system()`, `.user()`, and `.assistant()` methods.
  - Handles dynamic role mapping per provider transparently (e.g., mapping `assistant` role to `model` role in Gemini).
- **Strongly Typed Structured Prompts:**
  - Added `structured_prompt<T>` helper to parse LLM outputs into strongly typed Rust structs, automatically sanitizing markdown wraps (e.g., ` ```json ... ``` `).
- **In-Memory RAG Engine (`VectorIndex`):**
  - Zero-dependency, pure Rust in-memory `VectorIndex` for instant vector search.
  - Utilizes high-performance Cosine Similarity algorithms to let developers build light, instant RAG applications without external vector databases.

## [0.6.1] - 2026-05-25 🛠️

### Added (CLI Empowerment & Generators completions)
- **Interactive Project Scaffolding (`cargo rullst new`):**
  - Added a beautiful prompt-based wizard wizard asking for App Name, App Type (Fullstack SSR vs REST API), and Database Provider (SQLite, PostgreSQL, MySQL) using the `dialoguer` crate.
  - Automatically structures dependencies, configuration database connection strings (`Rullst.toml`), and generated boilerplate templates based on wizard choices.
- **Milestone 1 CLI Generators:**
  - `make:cors`: Generates a standard Axum CORS middleware in `src/middlewares/cors_middleware.rs` with OPTIONS preflight handling and safe owned string lifetime parameters.
  - `make:jwt`: Generates a token-based JWT authentication middleware in `src/middlewares/jwt_middleware.rs` with a `generate_token` helper, injecting `jsonwebtoken` and `chrono` into `Cargo.toml`.
  - `make:worker`: Generates background task worker modules and registers them inside `src/workers/mod.rs` for processing asynchronous queue tasks.
  - `generate:openapi`: Zero-magic static analysis OpenAPI generator that scans `src/main.rs` route patterns and `src/controllers/` actions' doc-comments (`///`) to output a high-performance `openapi.json` spec.

## [0.6.0] - 2026-05-25 🏢

### Added (Enterprise Features Milestone)
- **Declarative Validation (`rullst::validation`):**
  - Added `ValidatedForm<T>` and `ValidatedJson<T>` Axum extractors that automatically perform validations using the `validator` crate.
  - Generates beautiful HTMX validation error lists for frontend clients, or redirects, or returns standard `422 Unprocessable Entity` JSON responses automatically based on client negotiation.
- **Mailer System (`rullst::mail`):**
  - Added unified `Mail` facade and `MailDriver` trait.
  - Implemented `LogDriver` for local development, `SmtpDriver` for classic email setups, and highly optimized, async REST-based `ResendDriver` and `SendGridDriver` utilizing `reqwest` and `rustls` (zero-openssl dependency for maximum factory productivity).
- **Storage Abstraction (`rullst::storage`):**
  - Unified `Storage` facade and `StorageDriver` trait.
  - Implemented `LocalDriver` writing files locally under `storage/app`, and AWS-compliant `S3Driver` for cloud storage.
- **WebSockets & Real-Time (`rullst::ws`):**
  - High-level `WebSocket` wrapper for real-time messaging.
  - Seamlessly integrated with Axum, supporting high-level HTMX out-of-band swaps via `.send_html()`.
  - Added `.ws(path, handler)` and `.nest` routing methods to Rullst `Router` for modular setups.
- **Rullst Horizon (`rullst::horizon`):**
  - Gorgeous, premium, high-fidelity dark mode dashboard built entirely in Rust using raw `html!` templates and HTMX polling.
  - Real-time queue metrics (pending counts, failed jobs, active worker status), failed jobs detail lists, and instant one-click dashboard retries/purges!

---

## [0.5.0] - 2026-05-25 📦

### Added (Production Utilities Milestone)
- **Docker & Containerization (`cargo rullst new --docker`):**
  - Multi-stage `Dockerfile` using `rust:1.87-slim` builder → `gcr.io/distroless/cc-debian12` runtime (~20MB final image).
  - Auto-generated `docker-compose.yml` with App + PostgreSQL 16 + Redis 7 services, health checks, and persistent volumes.
  - `.dockerignore` to exclude build artifacts and dev files.
- **Queue & Background Workers (`rullst::queue`):**
  - `Queue` facade with `dispatch()` for pushing named jobs with JSON payloads.
  - `Worker` with `register()` for mapping job names to async handler closures and `run()` for background processing.
  - `SqliteDriver`: Uses auto-created `rullst_jobs` table, zero config, FIFO with atomic pop.
  - `RedisDriver` (optional, `queue-redis` feature): Uses Redis lists for high-throughput distributed workloads.
- **Caching Layer (`rullst::cache`):**
  - `Cache` facade with `get`/`put`/`forget`/`flush`/`has` and the `remember()` cache-aside pattern.
  - `MemoryDriver`: Lock-free `DashMap`-based concurrent store with lazy TTL expiration.
  - `RedisDriver` (optional, `cache-redis` feature): Redis-backed with `SETEX` TTL support and `rullst:cache:` key prefix.
- **Task Scheduler (`rullst::scheduler`):**
  - `Scheduler` with `.task("cron_expr", handler)` for registering recurring async jobs.
  - Standard 5-field cron expressions auto-converted to 7-field for the `cron` crate.
  - Integrated into `Server` via `.schedule(scheduler)` builder method — runs alongside HTTP server.

---

## [0.4.0] - 2026-05-25 ⚡

### Added (HTMX & Interactivity Milestone)
- **HTMX First-Class Support (`rullst::htmx`):**
  - Added `HtmxRequest` extractor to easily detect `HX-Request` and other HTMX headers in Axum routes.
  - Added `HtmxResponse` builder for setting HTMX-specific response headers (like `HX-Trigger`, `HX-Redirect`, `HX-Retarget`).
  - Added `render_page` macro/helper for hybrid SSR rendering, automatically serving partial fragments for HTMX requests or the full HTML layout for standard browser visits.
- **TailwindCSS Integration:**
  - `cargo rullst new` now automatically configures TailwindCSS via CDN in the generated templates.
  - Scaffolded projects include a reactive HTMX counter component to demonstrate immediate interactivity without writing JavaScript.
- **Hyphenated HTML Attributes (`rullst-macros`):**
  - Updated the `html!` procedural macro to fully support hyphenated attributes like `hx-post`, `hx-target`, and `hx-swap`.

---

## [0.3.0] - 2026-05-25 🛡️

### Added (Authentication & Security Milestone)
- **Local Authentication Primitives (`rullst::auth`):**
  - High-security password hashing and verification powered by **Argon2id**.
  - Secure **AES-256-GCM** client-side encrypted cookie sessions (`rullst_session`) valid for 30 days.
  - Automatic `APP_KEY` cryptographic key resolution from environment variables or `Rullst.toml`.
- **Double Submit CSRF Validation (`rullst::security::csrf_middleware`):**
  - Automatic injection of secure CSRF cookies on GET requests.
  - Validation of state-modifying requests (`POST`, `PUT`, `DELETE`) comparing cookie tokens with HTTP headers (`X-CSRF-Token`) or hidden `_token` fields.
  - Custom stream re-builder to safely buffer the request body during verification.
- **Production Security Headers (`rullst::security::headers_middleware`):**
  - Standard headers injected on all HTTP responses: HSTS, Content-Type-Options (nosniff), Frame-Options (DENY), XSS-Protection, and Referrer-Policy.
- ** CLI Auth Command (`cargo rullst auth`):**
  - Scaffold entire authentication systems (local register, login, logout, and GitHub social auth redirect and callback handlers via the dynamic `rullst-connect` sibling dependency).
  - Scaffold database migrations for `users`, the `User` Active Record model, and restricted route `AuthMiddleware`.
  - Scaffold beautiful responsive Dark Mode HTML templates (`login_page`, `register_page`, `dashboard_page`) using the procedurally compiled `html!` macro.

---

## [0.2.0] - 2026-05-25 🚀

### Added (Database Supremacy Milestone)
- **Artisan CLI Engine (`rullst::artisan!`):** A declarative macro that intercepts process execution to run database migrations, seeds, and status checks directly within the application binary before the server boots.
- **Rullst Dev CLI Migrations:** `cargo-rullst` now proxies artisan commands (`db:migrate`, `db:rollback`, `db:status`, `db:seed`) gracefully to the target workspace.
- **Database agnostic URL Injection:** Rullst `Server::new` now auto-parses `Rullst.toml` and automatically injects the `DATABASE_URL` into the `rullst-orm` connection pool during boot, supporting SQLite, PostgreSQL, and MySQL effortlessly.
- **Rust-DSL Migrations:** Scaffolding databases now uses pure Rust closures (`make:migration`) instead of raw SQL, giving developers strong typing and compile-time validation for schema building.

---

## [0.1.1] - 2026-05-25 ✨

### Added
- **AI-Native Engineering & AI-Friendliness** added to core pillars in `README.md` and `README.pt.md`.
- **Master Plan Roadmap update:** Introduced the AI-Native Design Pillar at the top of the development roadmap (`ROADMAP.md` and `ROADMAP.pt.md`).
- **CLI Code Generator:** Added the first code generator subcommand `cargo rullst make:controller <Name>` in `cargo-rullst`.
  - Normalizes controller name inputs (e.g. `UsersController` -> `users_controller`).
  - Scaffolds REST endpoints (`index`, `show`) pre-configured with the JSX-like `html!` macro.
  - Automatically manages mod declarations in `src/controllers/mod.rs` and injects `pub mod controllers;` in `src/main.rs`.
- **CLI Path Normalization:** Normalized workspace and package names when scaffolding projects using path expressions (e.g. `cargo rullst new ..\my_project`).

---

## [0.1.0] - 2026-05-24 🚀

### Added
- **Core Crate (`rullst`):** Wrapped Axum server, routing macro `routes!`, lifecycle DB injection, and response models.
- **Macros Engine (`rullst-macros`):** Built procedural compiler-level `html!` JSX macro with static memory-string concatenation and dynamic XSS protection.
- **Developer CLI (`cargo-rullst`):** Scaffolds complete starter workspaces with integrated sqlite in-memory testing out-of-the-box.
- **Manifestos:** Created rich English (`README.md`) and Portuguese (`README.pt.md`) project overviews.
