# Preparing an application for v13

**The current release of the v13 line is `13.1.1`.** The first stable v13
release, `13.0.0`, was published on December 4, 2026, and the first
prerelease, `13.0.0-alpha.1`, on October 11, 2026. An application on 13.0
reads [Upgrading a 13.0 application to 13.1](#upgrading-a-130-application-to-131).
The 12.x line, on the frozen `v12` branch, reached end of life on 16 October
2026 with 12.3.0 as its last release; `main` develops v13. All twenty packages
use the same v13 version and exact internal requirements. `rullst-privacy`,
`rullst-supervision`, `rullst-media` and `rullst-labs` joined the v13 package
inventory and were first published in 13.0.0-alpha.1. Privacy
has explicit `privacy-*` umbrella features; Supervision, Media and Labs remain
standalone opt-ins.
All twenty packages are published together on each synchronized v13 release.
For `13.1.1`, add `rullst` directly (or use an exact requirement if you want to
pin a specific patch/prerelease, as earlier `=13.0.0-alpha.N` / `=13.0.0-rc.N`
prereleases required). Since 13.0.0-alpha.3 `rullst` and
`rullst-orm` have no default features and compile no SQLx driver on their own,
so a hand-written manifest selects the database profile it uses, as
`cargo rullst new` does (see the Minimal default features row):

```toml
rullst = { version = "13.1.1", default-features = false, features = ["strict-postgres"] }
```

This inventory covers the `13.1.1` release source. Revisit it as the remaining
[delivery priorities](v13-delivery-plan.md) land. It does not promise that every
existing application, provider account or deployment works without review.

Install the CLI of the version you upgrade to before running
`cargo rullst upgrade`, and check what `rullst --version` prints: a CLI
already on `PATH` may be an older version, which targets its own version
by default and does not know the rules of later releases:

```bash
cargo install cargo-rullst --locked --force
rullst --version
```

To find the rows that affect an application, run `cargo rullst upgrade --dry-run`
with the v13 CLI: its `rullst-upgrade-rules-v4` catalog reports `MUST-CHANGE`
and `REVIEW` findings at `file:line`, each naming the first-column title of its
row below, with the guidance to apply by hand. The
[assisted upgrade tutorial](tutorials/36-assisted-framework-upgrades.md#v12-to-v13-source-findings)
describes the workflow and [classifies every row](tutorials/36-assisted-framework-upgrades.md#v12--v13-rule-classification).
Rows without rules still need a reading. An application already on a 13.0
prerelease gets only the rules introduced after its version, and the plan says
how many earlier rules it skipped; `--all-rules` applies every rule, and
`--from <VERSION>` the rules introduced after that version, for an application
that already pins the target version (whose plan warns that the target's own
rules did not run; since the 13.0.0-rc.1 CLI)
([rules by release](tutorials/36-assisted-framework-upgrades.md#rules-by-release)).
An application that already runs 13.0.0-rc.1 follows the
[rc.1 to rc.2 checklist](#upgrading-an-rc1-application-to-rc2); one on
13.0.0-alpha.6 follows the shorter
[alpha.6 to rc.1 checklist](#upgrading-an-alpha6-application-to-rc1) first; one on
13.0.0-alpha.5 follows the
[alpha.5 to alpha.6 checklist](#upgrading-an-alpha5-application-to-alpha6)
first; one on 13.0.0-alpha.4 follows the
[alpha.4 to alpha.5 checklist](#upgrading-an-alpha4-application-to-alpha5)
first, one on 13.0.0-alpha.3 the
[alpha.3 to alpha.4 checklist](#upgrading-an-alpha3-application-to-alpha4)
before that, and one on 13.0.0-alpha.2 the
[alpha.2 to alpha.3 checklist](#upgrading-an-alpha2-application-to-alpha3)
before those.

Three things outside the Rust code change with every upgrade:

- **Pinned CLIs.** Workflows and scripts that install a pinned CLI
  (`cargo install cargo-rullst --version =…`, often through a
  `RULLST_CLI_VERSION` variable) need the new version, whatever the workflow
  file is called: `grep -rn 'RULLST_CLI_VERSION\|cargo-rullst' .github/workflows`
  lists them. `cargo rullst upgrade` reports these pins on every upgrade
  (`V13-WORKFLOW-CLI-PIN`) without editing workflow files.
- **Other copies of the version.** After the upgrade, search the repository
  for the previous version string (`grep -rn <old-version> .`, skipping
  `target/`): CI files that install `cargo-rullst`, README badges,
  deployment documentation, and kits or generated projects that embed a
  Rullst manifest and lockfile keep the old one. Inside them, change the
  manifest pins and run `cargo update -p <a Rullst package the project
  depends on> --precise <version>`.
- **Lockfiles.** `cargo update -p rullst --precise <version>` (or the
  upgrade itself) can rewrite a large part of `Cargo.lock`: the new
  prerelease's requirements re-resolve shared dependencies, so dozens of
  packages may be added, removed or moved to another major (13.0.0-alpha.6
  brought `jsonwebtoken` 12 and `jiff`). That is expected; review it like any
  dependency update. A `Cargo.lock` the application ships as content, such
  as a starter kit or a course project, is updated with Cargo too: change
  the kit's `Cargo.toml` requirement, then run
  `cargo update --manifest-path <kit>/Cargo.toml -p rullst --precise <version>`.
  Never replace the version strings in the lockfile's text: its `checksum`
  lines would no longer match the registry, and Cargo refuses the file.

## Changes from the published 12.1.0 source

| Area | Application impact |
| :--- | :--- |
| Existing runtime APIs | Source preparation changes supported dependency requirements; it invents no Rust rewrites. Review the explicit account-session schema migration below even when existing Rust calls still compile. |
| CLI pins in workflows | From 13.1.0, every upgrade run reports workflow lines that pin `RULLST_CLI_VERSION`, `cargo install cargo-rullst --version …` or `cargo-rullst@…` to another version than the target (`V13-WORKFLOW-CLI-PIN`), regardless of the project's current release, so CI does not stay on an older CLI. Since 13.1.0-rc.2, `cargo rullst upgrade` itself rewrites a `RULLST_CLI_VERSION` in `.github/workflows/*.yml\|*.yaml` whose value is exactly the project's previous Rullst version, and lists each rewrite in the plan. Update the other pins to the target release, or mark an intentional pin with `rullst-upgrade: reviewed V13-WORKFLOW-CLI-PIN`. |
| `html!` values in `<script>`, `<style>` and `srcdoc` | From 13.1.0: a `{…}` value inside an `html!` `<script>` or `<style>` body that is not a `RawHtml` or `Markup`, or a dynamic `srcdoc` value that is not a `Markup`, raises a `deprecated` warning, and the CI that `cargo rullst new` writes builds with `-D warnings`. The SaaS `src/pages/auth.rs`, the `make:mfa` pages and the `make:controller` views generated by 13.0 write `<style nonce={…}>{STYLES}</style>`: wrap the application's own text as `{rullst::html::Markup::from_trusted(STYLES)}`, and never request data. `cargo rullst upgrade` reports each such value (`V13-HTML-RAW-TEXT-INTERPOLATION`). |
| Signed webhook bodies and the WAF | From 13.1.0: a route registered with `MachineEndpoint::signed_webhook` is authenticated in the WAF step and its verified body is not inspected; a path listed only in `[security] csrf_signed_webhook_paths`, as the 13.0 SaaS starter lists `/billing/webhook`, keeps its body inspected, so a payer-typed `ACME; cat food` refuses the event with `403` in staging and production on every delivery. Register the route as a `signed_webhook` machine endpoint, as the 13.1 SaaS starter does, or list the path in `waf_body_exempt_paths` too. `cargo rullst upgrade` reports each such path of `Rullst.toml` (`V13-SIGNED-WEBHOOK-WAF-BODY`). |
| Generated provider sign-in starts | From 13.1.0-rc.2, the shared flow that `cargo rullst make:oauth` writes bounds the starting of a sign-in: `start` passes a budget for all clients together and one for each IPv6 /48 before it stores a challenge (`429` beyond them, without using the database), and deletes the challenge the browser's cookie still names. Library defaults are unchanged. `cargo rullst upgrade` reports a flow generated earlier (`V13-OAUTH-START-LIMITS`); see [Code the 13.0 CLI generated](#code-the-130-cli-generated). |
| Generated credential limit per IPv6 /48 | From 13.1.0-rc.2, the `credential_rate_limit` that `cargo rullst auth` and the SaaS starter write takes an attempt from the client's budget (an IPv4 address or an IPv6 /64, ten a minute) and then from a share for the clients of each IPv6 /48 (`NETWORK_CREDENTIAL_ATTEMPTS_PER_MINUTE`, 120 a minute), and answers `429` beyond either. Library defaults are unchanged. `cargo rullst upgrade` reports a limit generated earlier (`V13-CREDENTIAL-NETWORK-LIMIT`); see [Code the 13.0 CLI generated](#code-the-130-cli-generated). |
| Generated second sign-in step | From 13.1.0-rc.2 (security fix), the limit of five codes in five minutes that `cargo rullst make:mfa` generates is exact for each account also under parallel requests and covers the form that turns the factor off, and a password change ends a sign-in that waits for its code. From 13.1.0, codes sent from sessions use at most two of the five, so they cannot delay the owner's sign-in. Projects that already ran `make:mfa` keep the earlier code. `cargo rullst upgrade` reports it (`V13-MFA-ATTEMPT-LIMIT`, `V13-MFA-STEP-UP-SHARE`); see [Code the 13.0 CLI generated](#code-the-130-cli-generated). |
| Generated password-reset cooldown | From 13.1.0-rc.2, the password reset that `cargo rullst auth` and the SaaS starter write issues one token for each account in its 60-second cooldown also under parallel requests on MySQL and MariaDB. `cargo rullst upgrade` reports a model generated earlier (`V13-PASSWORD-RESET-COOLDOWN`); see [Code the 13.0 CLI generated](#code-the-130-cli-generated). |
| Generated age declarations | From 13.1.0-rc.2, the controller that `cargo rullst make:age-gate` writes limits the declarations assessed for each signed-in account (`DECLARATIONS_PER_MINUTE`, `429` beyond it). `cargo rullst upgrade` reports a controller generated earlier (`V13-AGE-GATE-ACCOUNT-LIMIT`); see [Code the 13.0 CLI generated](#code-the-130-cli-generated). |
| SQLite advisory exception removed | From 13.1.0-rc.2, Rullst requires `sqlx` 0.9.1, which accepts the `libsqlite3-sys` release (0.39 and later) that fixes `RUSTSEC-2026-0459`, and the CI workflow that `cargo rullst new` writes runs `cargo audit` with no ignore. Cargo keeps the `libsqlite3-sys` that `Cargo.lock` names: run `cargo update -p libsqlite3-sys`, then remove `--ignore RUSTSEC-2026-0459` from the workflow an earlier CLI wrote. `cargo rullst upgrade` reports each workflow, `Makefile`, `justfile`, root shell script, `deny.toml` or `.cargo/audit.toml` line that still ignores the advisory (`V13-AUDIT-IGNORE-SQLITE-ADVISORY`), and a `Cargo.lock` entry or manifest requirement below 0.39 (`V13-LIBSQLITE3-SYS-UPDATE`). |
| `#[memoize]` keeps `unsafe` and `where` | From 13.1.0-rc.2, `#[memoize]` keeps the parts of a function that 13.0 dropped without a word, so two kinds of call no longer compile: a memoized `unsafe fn` called without `unsafe` (E0133; also when it is stored in a safe `fn` pointer), and a function called against its own `where` clause (E0277). Write `unsafe { .. }` where the call meets the function's safety contract, or remove an `unsafe` or a bound that the function does not need. A few very rare functions stop compiling too. 13.0 left out an `async` whose function awaits nothing, and a `self` or generic parameter that the function does not use. 13.1 still does, but it decides by reading the body, and keeps or refuses a part when the body, or a macro or nested item in it, holds an `.await`, a `self` or a name that could be the function's own, or when another attribute such as `#[tokio::main]` requires the `async`. This is always a compile error, never a changed result. Remove the unused `async`, `self` or parameter from the function, or move the nested item, macro, `async` block or closure that has the same name or word out of it. |
| Queue worker shutdown | The 13.0 `make:worker` printed `let _worker_handle = workers::start_workers(worker)?;`, which aborts the worker when `main` returns, and the 13.0 Mail guide ended `main` with `worker_handle.shutdown().await?`, which exits with an error after any earlier job failure. Keep the handle and log what `shutdown` returns, as the 13.1 CLI prints; see [Code the 13.0 CLI generated](#code-the-130-cli-generated). `cargo rullst upgrade` reports both (`V13-WORKER-HANDLE-DROPPED`). |
| Graceful shutdown signals | A `run_with_shutdown` future that waits only for `ctrl_c()`, as tutorial 34 showed in 13.0, replaces the `SIGTERM` handling of `Server::run`; wait for `rullst::server::builder::shutdown_signal()` instead. `cargo rullst upgrade` reports a `run_with_shutdown` call in a file that waits for `ctrl_c` and names neither `shutdown_signal` nor `SignalKind::terminate` (`V13-SHUTDOWN-CTRL-C-ONLY`). |
| AI guardrail images | From 13.1.0 (security fix), the `rullst-ai` guardrail refuses raw HTML image tags whose source is not certainly local and a Markdown image that text after it could turn into a link to a remote destination, with `AiError::BlockedByFirewall("data_exfiltration")`; the HTML inspection has no setting to turn it off. Conversations stored by an earlier version can hold such text: `StatefulChat` replaces it in the request, and a service generated by `make:chat-session` before 13.1.0-rc.2 needs an edit ([Stored conversations](#stored-conversations)). An application that passes each earlier message to `AiGuardrails::prepare` itself gets the refusal for a reply of the model too, and again on every later turn: drop or replace that message. See [`rullst-security` and the AI guardrail](#rullst-security-and-the-ai-guardrail). `cargo rullst upgrade` reports each file that names the AI client, guardrail or a built-in provider, once (`V13-AI-GUARDRAIL-IMAGES`). |
| AI truncated replies | From 13.1.0, `OpenAiCompatibleProvider` returns `AiError::ApiError` for a reply that is not streamed and stopped at the output token limit or was withheld by a content filter, where 13.0 returned the partial text. See [`rullst-ai`](#rullst-ai). `cargo rullst upgrade` reports each file that names `OpenAiCompatibleProvider` or calls `AiClient::auto`, once (`V13-AI-TRUNCATED-REPLIES`). |
| SMTP and SES mocks | From 13.1.0, Mail's SMTP mock and SES fixture run the checks of live delivery before recording a message, so a message without a sender or a body returns an error where 13.0 returned `Ok(())`. See [`rullst-mail`](#rullst-mail). `cargo rullst upgrade` reports each Rust file that names `SmtpDriver` or `AwsSesDriver` or sets `MAIL_DRIVER` to `smtp`, `ses` or `aws_ses`, once, and each such `MAIL_DRIVER` line of a root `.env` file and `[mail] driver` of `Rullst.toml` (`V13-MAIL-MOCK-CHECKS`). |
| Studio and Nexus local access errors | From 13.1.0, the local Studio boundary or a loopback Nexus policy built in a debug build whose environment is staging, production or invalid fails with `LocalAccessRequiresDevelopmentEnvironment`, and `LocalAccessRequiresDebugBuild` means a release build only. See [`rullst-studio` and `rullst-nexus`](#rullst-studio-and-rullst-nexus). `cargo rullst upgrade` reports `LocalAccessRequiresDebugBuild` in a file that does not name the new variant (`V13-LOCAL-ACCESS-ERRORS`). |
| Account/session registry | Before serving requests with the new Auth recovery store, explicitly run `SqlRecoveryStore::migrate()` to add session details and the expiry index. Existing opaque sessions remain valid with unknown historical metadata. Configure expired-session maintenance and authorize new inventory/logout routes; see [session management](session-management.md). The CLI manifest updater does not apply this SQL migration. |
| Server-side login sessions | Opt-in, since 13.0.0-alpha.6. A `make_login_cookie_with_epoch` cookie stays valid after sign-out until it expires; to make sign-out end every copy and to list and sign out devices, enable `auth-session-registry-sqlite`, `-postgres` or `-mysql` (the facade feature of your strict database profile), add a migration whose `up` calls `rullst::auth::session_registry::SessionRegistry::create_table(pool)` and whose `down` drops `rullst_auth_sessions`, then `SessionRegistry::connect` over your SQLx pool at startup (or `SessionRegistry::open`, which creates the table on first use instead), issue cookies with `sign_in` (or `create_session`), check them with `authenticate_request` in your authentication middleware (keep comparing the session epoch from `claims()`), sign out with `sign_out`, and call `revoke_all_sessions` where you bump the epoch (password change and reset, sign out everywhere, deactivation). Cookies issued before the switch are refused, so every user signs in once more; to avoid that, accept `decrypt_session_claims` cookies beside registry cookies for at most their remaining lifetime (30 days by default). Schedule `purge_expired`. For Server-Sent Events and WebSockets, pass `revalidation(session.current())` to `RealtimeSse::channel_revalidated` or `WebSocket::with_revalidation` so they end when the session does. Projects generated by `cargo rullst auth` or the SaaS starter before 13.0.0-alpha.6 keep epoch cookies; new ones use the registry, and `cargo rullst upgrade` reports each call that still issues or accepts an epoch cookie, in any file outside tests: while no manifest enables a registry feature (`V13-AUTH-SESSION-REGISTRY`), and, once one does, because the registry's middleware refuses those cookies at run time (`V13-AUTH-SESSION-EPOCH-CALLS`, since the 13.0.0-rc.1 CLI). See [session management](session-management.md#server-side-login-sessions). |
| Private object storage | The optional `storage-s3` candidate requires explicit signing credentials and production validation. Existing cloud constructors stay unconfigured; no bucket, IAM policy or credentials are inferred. See [private storage](private-object-storage.md). |
| R2 public URLs | `Storage::r2(...).url(key)` (and `TenantStorage::url` over R2) now returns `StorageError::Unsupported` instead of `https://<account>.r2.cloudflarestorage.com/<bucket>/<key>`. That S3 API endpoint requires a signature for every request, so the URL never loaded in a browser. Build public URLs from your `r2.dev` or custom domain in the application, or use a signed download with `storage-s3`. |
| Tenant local storage | `TenantStorage` reads, metadata and deletes on local storage return `StorageError::Io` when the tenant directory lies below a regular file (for example a file named `tenants` in the base path), on every platform. On Windows, 12.x and 13.0.0-alpha.1 returned `NotFound` there, as if the object were missing. |
| Distributed tracing | Opt in to `telemetry::distributed` with approved operation names, upstream trust, a collector and owned flush/shutdown. The legacy initializer now uses compatible threaded OTLP/HTTP export and defaults to `127.0.0.1:4318/v1/traces`; `OTEL_EXPORTER_OTLP_ENDPOINT` is a base URL, while `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT` is exact. Redirects and request bodies over 1 MiB are unsupported; the legacy initializer exports at most 64 spans per request (unless `OTEL_BSP_MAX_EXPORT_BATCH_SIZE` is set), honours `HTTP_PROXY`/`HTTPS_PROXY`/`NO_PROXY` and reports dropped batches on stderr, while the minimized profile ignores proxy variables. Review existing collector environment configuration; [the tracing guide](distributed-tracing.md) distinguishes both metadata policies. |
| Core queue | SQLite claims jobs in due-time order, so a due scheduled or handed-back job no longer waits behind later immediate jobs, and `retry_failed_job` keeps the attempt counter (it fences claims) instead of resetting it to 0. A job no worker has a handler for is failed with `HandlerNotFound` at its 720th claim attempt instead of being handed back forever. `dispatch`/`dispatch_at` reject empty names and names over 256 bytes, and `Worker::run` rejects `job_timeout(Duration::ZERO)`, all with `QueueError::InvalidConfiguration`. Redis queue commands wait up to 10 s for a reply instead of 500 ms. Stalled recovery of a claim made without a lease (SQLite `pop`) may now happen up to two seconds after `stalled_after`, never before. Failed jobs that a 12.x process records in a Redis queue, including 12.x workers during a rolling upgrade, are not in the new failed-job index: they are neither counted nor evicted by the 10,000-entry retention, so retry them with `retry_failed_job` or remove them with `purge_failed_jobs` once every worker runs 13. |
| Core scheduler, cache and realtime | `Scheduler::start` returns the new `SchedulerError::InvalidConfiguration` for a zero task timeout; exhaustive matches in other crates are unaffected because the enum is `#[non_exhaustive]`. The Redis cache treats a zero TTL as an already-expired value (the key is removed) and a TTL beyond Redis's expiry range as no expiry, as the memory driver does. `PresenceTracker` counts connections: call `user_left` once per `user_joined`, since a user stays online until the last leave. `Channel::new` clamps the capacity to 65,536. The Traffic Shield database probe gives up at `max_db_latency` and records at least that latency. A Live recovery session no longer counts its own callback and send time as peer silence. `TenantCache` now writes `%` as `%25` and `:` as `%3A` in the tenant segment of its keys (`tenants:a%3Ab:<key>`), so entries of tenant IDs containing those characters start cold, and while 12.x and 13 instances share the cache a `forget` on one version does not remove the other's entry for such a tenant; rely on TTLs or finish the rollout before depending on invalidation. |
| Core memory cache sweeps | `Cache::memory()` sweeps expired entries after a number of operations equal to a quarter of the entries the previous sweep kept (at least 256), instead of every 256 operations, so the sweep cost per request no longer grows with the cache. Reads still never return an expired value; unread expired entries may stay in memory longer in a large cache. |
| Studio queue monitor | Studio lists queue records with the new `QueueDriver::list_job_previews` (at most 2 KiB of each payload and error) instead of `list_all_jobs`. Custom drivers keep working through the default projection of `list_all_jobs`; override `list_job_previews` to cut values in the store. |
| Studio API playground | `Studio::with_openapi` took a utoipa 6 `OpenApi` from 13.0.0-alpha.1 to alpha.5; since 13.0.0-alpha.6 it takes any `serde::Serialize` document, so a document built with utoipa 5 works again (Studio OpenAPI documents row). Studio no longer embeds Swagger UI (its `utoipa-swagger-ui` build dependency needs a `zip` release that crates.io has yanked): `/studio/api` is now a server-rendered, read-only reference of the operations, `/studio/api/` redirects to it and `/studio/api/openapi.json` still serves the document. There is no in-page "Try it out"; send requests with an external client. |
| Studio local access and table view | `LocalStudioAccess::loopback_only()` now accepts an IPv4-mapped loopback peer (`::ffff:127.0.0.1`, reported by a dual-stack `HOST=::` listener) instead of returning 403; other mapped addresses stay rejected. The table view, and the public `get_any_value_as_string`, now report a present value that no text, integer, float or Boolean codec decodes (for example a non-UTF-8 BLOB) as `unreadable` instead of `NULL`, and a stored text `NULL` is no longer styled as SQL NULL. |
| LMS blueprint | `--blueprint lms` now generates a small starter: catalog, modules, lessons, an accessible player, enrollment, owner-bound progress, login and a Nexus admin. The complete Academy scaffold (schools, roles, quizzes, activities, scores, automation, notifications, publication, privacy lifecycle) and `--lms-modules` were removed; existing generated applications keep their code. Registration no longer generates the school-membership hook, and the learner dashboard no longer claims a default demo school: it points to the course catalog. Since 13.0.0-alpha.4 this starter is the `examples/lms` application instead (see "CLI starters moved to the examples"). |
| Consumer generators | `make:supervision` was removed with the complete Academy LMS it targeted; integrate `rullst-supervision` directly. `make:privacy` and `make:age-gate` now target only the SaaS starter (`--blueprint saas`, which requires `--tenant-ref`). |
| `html!` event handlers | A dynamic value in an `on*`, `hx-on` or `hx-on-*` attribute (for example `onclick={handler}`) no longer compiles, because escaping cannot make data safe inside JavaScript. Static handler strings still compile; move data-driven handlers into a nonce'd script with `addEventListener` and pass values through `data-*` attributes. The default CSP already blocked such inline handlers. **Breaking**, from 13.0.0-alpha.5: the same holds for Alpine.js directives (`x-data={state}`, `x-show?={open}`, also `data-x-*`), which Alpine runs as JavaScript, and for the `@*`, `:*` and `hx-on:*` names that alpha.5 accepts; write them as static strings and pass server values through `data-*` attributes (`$el.dataset` in Alpine) or a `<script type="application/json">` data block. `cargo rullst upgrade` reports dynamic `x-*` values (`V13-HTML-DYNAMIC-ALPINE-DIRECTIVE`). |
| `html!` returns `Markup` | Since 13.0.0-alpha.2, `html!` returns `rullst::html::Markup` (escaped HTML) instead of `String`. Interpolating a `Markup` inserts it as HTML, so a fragment built by another `html!` call is no longer shown as escaped text and needs no `RawHtml`; `String`, `&str` and numbers are still escaped. A function declared `-> String` that returns `html!` no longer compiles: declare it `-> Markup`. `RawHtml(html! { .. })` no longer compiles: interpolate the `Markup` directly. Collect lists with `.collect::<Markup>()` (collecting `Markup` into a `String` does not compile) and use `Option<Markup>` for optional parts. `render_page`/`render_page_with_lang` take `impl Into<Markup>` (wrap a `String` of trusted HTML with `Markup::from_trusted`). A handler can return `Markup` (`text/html; charset=utf-8`), `Html(html! { .. })` still compiles, `Markup` compares with and reads like a `&str`, and `.into_string()` returns the `String`. Studio's `data_browser::studio_layout` still takes and returns a `String`: pass it `markup.into_string()`, and wrap its page with `Markup::from_trusted` to insert it into `html!`. See [`html!` returns `Markup`](#html-returns-markup). |
| Core request validation | `ValidatedForm`/`ValidatedJson` return 413 for oversized bodies and 415 for a wrong content type (HTMX requests receive the same code in `X-Rullst-Validation-Status`); other read failures stay 400. Nested errors are keyed `address.zip` and `items[0].name`, and `ValidationError` formatting no longer includes submitted values. Update clients or tests that expected 400 for these cases. |
| Core feature flags and scheduler | A user outside a declared A/B split now resolves to `"disabled"` instead of falling through to the next driver, and a negative database `rollout_percentage` means 0%. `Scheduler::task` uses POSIX weekday numbering (0 and 7 are Sunday) with the day-of-month OR day-of-week rule in UTC; review numeric weekdays in existing schedules. `RullstConfig::environment()` now reports the environment the Server enforces, including a value read from `.env`. Percentage rollouts and A/B variants of the Env, TOML, Memory and DB drivers use a versioned SHA-256 bucket hash instead of `std`'s `DefaultHasher`, so upgrading reassigns users to buckets once (percentages and variant weights are kept). End experiments whose assignment must not change before upgrading, and keep the period in which 12.x and 13 replicas both serve short, because they assign the same user differently. |
| Memory feature-flag splits | A `MemoryFeatureDriver::override_variants` flag (including `FeatureManager::overrides()`) no longer reports `enabled`/`enabled_for` as true for everyone. Like the Env, TOML and DB drivers, `enabled_for` is true only for identifiers assigned a variant named `"enabled"`; like the Env and TOML drivers, `enabled` is false. Gate A/B code on `variant`. |
| Database feature-flag splits | A `rullst_feature_flags` row whose `variants` column holds an A/B split now makes `DbFeatureDriver::enabled` (and therefore `feature::enabled` when the DB driver answers) false, as in the Env, TOML and Memory drivers. It was true when `rollout_percentage` was empty. `enabled_for` and `variant` are unchanged; gate A/B code on `variant`. |
| Security headers | Core and both Security header layers preserve an endpoint's exact `Referrer-Policy: no-referrer`, including when it occurs among duplicate values. Other endpoint values still yield to `SecureHeadersLayer` and `CspSecurityLayer`; the Core baseline now keeps them (see Core security header precedence). Review handlers that intentionally set this more restrictive policy. |
| Core WAF signatures | `waf_middleware`, which `Server` mounts in staging and production, now refuses injection structure instead of SQL and shell keywords. Ordinary text such as "Please select an option", "Delete my account" or "curl the API with your token" in a query, `Referer`, cookie or body is no longer rejected with 403. A quote followed by `or`/`and` and a comparison or by a SQL comment, a `;` followed by a SQL statement, `union [all] select`, SQL probe functions (`sleep(`, `waitfor delay`, `information_schema`…) and a shell metacharacter (`;`, `\|`, `&&`, a backtick, `$(`) followed by a command name are still refused, also when `/* */` comments separate keywords; XSS and traversal signatures are unchanged. JSON bodies are inspected key by key and string by string after decoding, so a `\u003c` escape no longer hides `<script` and JSON quotes no longer join a signature. The WAF remains a coarse baseline: keep parameterized SQL and shell-free process APIs. |
| Core security header precedence | `headers_middleware` (the staging and production baseline in `Server`) now adds each security header only when the response has none, so an explicit value from a handler or an inner layer (`Content-Security-Policy`, `X-Frame-Options`, HSTS, `Referrer-Policy`, `Permissions-Policy`, COOP, CORP, COEP, `X-XSS-Protection`) wins over the baseline instead of being replaced. When `rullst_security::SecureHeadersLayer` ran inside it, which now marks its responses with the new `rullst::security::SecurityHeadersApplied` extension, the baseline leaves all of those headers alone, so the headers its `SecureHeadersConfig` omits (`None`) stay absent. `Cache-Control: no-store` for responses without a cache policy and the shared `CspNonce` are unchanged. Review handlers and layers that set a weaker value (for example `Referrer-Policy: unsafe-url` or a CSP with `'unsafe-inline'`) and relied on the baseline to replace it. |
| AI provider streaming and stop reasons | `AnthropicProvider` and `GeminiProvider` now implement `StreamingAiProvider`, and their `capabilities()` report `streaming: true` and `explicit_cancellation: true`; code that chose a transport from those flags now streams them. Gemini's non-streaming `chat`/`prompt` now fail with `AiError::ApiError` when the candidate's `finishReason` is `MAX_TOKENS` or a safety-class reason (`SAFETY`, `RECITATION`, `LANGUAGE`, `BLOCKLIST`, `PROHIBITED_CONTENT`, `SPII`, `IMAGE_SAFETY`) instead of returning the partial text, matching the Anthropic and OpenAI behaviour; raise the output limit or handle the error. The OpenAI-compatible stream (`OpenAiCompatibleProvider` with `with_streaming()`, used for OpenAI, DeepSeek, local servers and loopback Ollama) likewise fails with `AiError::ApiError` when a chunk reports `finish_reason` `length` or `content_filter` instead of completing with the text received so far. |
| AI image-beacon guardrail | The `data_exfiltration` check inspects every Markdown image even when the text contains no literal `http://` or `https://`: scheme-relative (`//host`), slash-less (`http:host`), backslash and reference-style beacons (with the definition anywhere in the text), unterminated destinations and labels containing a code span, raw HTML or an autolink that could hide a `]` (or a `<` followed by a bracket before the next `>`) are blocked; bracket-free constructs such as `Vec::<u8>` or `Box<dyn Fn()>` inside `vec![...]` no longer make a label ambiguous. It decodes CommonMark backslash escapes and entity or numeric character references in destinations, so `![x](https&#58;//host/c)` is blocked like the literal URL; an unrecognized named reference (for example `&eacute;`) makes that destination untrusted. Images and definitions inside code spans and closed fenced or indented code blocks are ignored, as CommonMark never renders them (code whose extent depends on an ambiguous layout is still read); lines end at LF, CRLF or a bare CR and only spaces and tabs make a line blank, so a bare CR or a no-break-space line can no longer turn a rendered image into apparent indented code. A reference image whose ASCII label matches no definition, such as `vec![x]` or `routes![...]` in Rust code, renders as literal text and is not blocked even next to a remote URL; a non-ASCII label, a label with a backslash-escaped bracket (read with its escapes, as `[a\]b]`) or an unterminated label is still blocked when the text names a remote URL, and a reference image whose definitions are all local is not blocked by an unrelated link. An inline image whose destination and title are not certainly valid (such as `![ß](x y)`) is also judged by the shortcut reference CommonMark falls back to, matched with Unicode case folding. |
| AI RAG tenant tags | `RagPipeline::answer` checks the tenant tag of every document the retriever returns, including those after the context budget is exhausted, and fails with `RagError::InvalidDocument` (audited as `ContextRejected`, no provider call) instead of answering when any of them belongs to another tenant. |
| Anthropic provider output | `AnthropicProvider` requests up to 16,000 output tokens instead of a fixed 1,024, and a reply whose `stop_reason` is `max_tokens`, `model_context_window_exceeded` or `refusal` now fails with `AiError::ApiError` instead of returning the partial text as a complete answer (so `StatefulChat` does not store it and `RagPipeline` audits `GenerationFailed`). Choose another limit with the new `with_max_tokens`; a longer reply can take longer than the 30-second default request deadline, so raise it with `with_request_timeout`. |
| OpenAI provider output | `OpenAiProvider` vision requests no longer send `max_tokens: 1024` (deprecated by OpenAI and rejected by reasoning models); like text requests they leave the output limit to the model. A chat, vision, JSON or structured-output reply whose `finish_reason` is `length` or `content_filter` now fails with `AiError::ApiError` instead of returning the partial text. DeepSeek and `OpenAiCompatibleProvider` are unchanged. |
| Ollama host | `OllamaProvider::new` (`OpenAiCompatibleProvider::ollama` since 13.0.0-alpha.5) and `AiClient::auto()` read `OLLAMA_HOST` the way Ollama does: a scheme-less value such as `127.0.0.1:11434`, `localhost` or `[::1]` now means `http` with port 11434 unless a valid port is named (`ollama.com` alone means `https://ollama.com:443`), instead of producing a URL every request rejected. Values with `http://` or `https://` are used as before. |
| AI chat memory keys on MySQL/MariaDB | `SqlChatMemory` tenant and conversation IDs compare case-sensitively on every backend; new MySQL/MariaDB tables use `ascii_bin` key columns, and `prepare_schema` never alters an existing table. On a table created by 12.x, an ID that differs from a stored one only by letter case fails closed (`ChatMemoryError::InvalidConfiguration`, `ConversationNotFound` or `RevisionConflict`). Stop chat-memory writers, back up both tables, review conversations that 12.x may have merged and apply the migration in the [AI README](https://github.com/Rullst/Rullst/blob/main/rullst-ai/README.md#upgrading-mysqlmariadb-chat-memory-tables). PostgreSQL and SQLite tables are unchanged. |
| Core CSRF on HEAD | `csrf_middleware` handles `HEAD` like `GET`: it installs the request-scoped `CsrfToken` and, when the request carries no CSRF cookie, sends the same `Set-Cookie` that GET would. A `get` route that extracts `Extension<CsrfToken>` now answers HEAD (monitors, crawlers, `curl -I`) with its GET status instead of 500. |
| Hot-reload machine endpoints | `Server::new_hot(...).with_machine_endpoints(policy)` now authenticates the policy's exact routes in the development hot-reload server, as the static server already did in every environment. Previously hot reload ignored the policy and those routes ran unauthenticated; development machine clients must now send the configured credentials. |
| Core JSON PII masking | With `enable_pii_masking`, JSON string escapes are decoded before masking, so `\uXXXX` hex digits never join a card-number run (which produced invalid JSON such as `\u****`), while escaped digits and `@` are masked like their literal characters. A masked character is written as a literal `*`; unmasked escapes keep their original spelling. |
| Core PII masking of range responses | With `enable_pii_masking`, a `206 Partial Content` response whose range would be masked now becomes `502` with `Cache-Control: no-store` instead of a rewritten 206 that kept its status but lost `Content-Range`. A range that needs no masking passes through unchanged. A `multipart/byteranges` response, previously passed through uninspected, is now checked part by part and withheld the same way when a textual part would be masked or when the body cannot be split exactly (invalid boundary or delimiter line, more than 256 parts, a part header block over 8 KiB, no close delimiter). |
| Security DLP, RASP and honeypot | `DlpResponseLayer` now also masks XML (`application/xml`, `+xml`), YAML and `application/javascript` responses, as it already did for text and JSON; review clients that compare such bodies byte for byte. A `206 Partial Content` response whose range contains a masked secret now becomes `502` with `Cache-Control: no-store` instead of a rewritten 206 without `Content-Range`. A `multipart/byteranges` response, previously passed through uninspected, is now checked part by part and withheld the same way when a textual part contains a secret or when the body cannot be split exactly (at most 256 parts and 8 KiB of headers per part). A honeypot ban TTL beyond the monotonic clock (for example `Duration::MAX` in `HoneypotState::try_with_limits`) now bans until the furthest representable deadline instead of never banning, and telemetry lists a ban only when one was stored. `redact_secrets` no longer increments `dlp_secrets_masked` or emits `DLP_SECRET_LEAK_PREVENTED` events (it counts only `log_redactions`), so dashboards stop reporting log lines as blocked responses. `RaspSecurityLayer` now serves requests whose `User-Agent` carries the stock PowerShell product token (`PowerShell/7.4.1`, `WindowsPowerShell/5.1…`) instead of returning 403; `powershell` elsewhere, or as execution syntax in that header, still blocks. `HoneypotLayer` telemetry (`honeypot_route_hits`, ban reasons and live events) names the configured trap path instead of the request's letter case, so case variants share one route counter. |
| Security audit log lines | `StdoutAuditLogger` writes `actor`, `action` and `resource` as quoted, escaped strings (`actor="bob" action="login"`) instead of raw text, so a value with spaces, `=` or a line break can no longer forge fields or lines. Update log parsers and alerts that match the unquoted 12.x form. |
| Connect generic OIDC | `OidcProvider` no longer rejects an ID token or userinfo response without the optional `name` claim (`Missing name in id_token`/`userinfo`); `ConnectUser::name` falls back to `given_name`/`family_name`, `preferred_username`, `nickname` and may be empty. Applications that relied on a non-empty name must handle the empty case. An ID token without a `kid` header is now verified when the issuer's JWK Set holds exactly one key that fits the token's asymmetric `alg`, instead of failing with `Missing 'kid' header`; other sets still fail closed, and a kid-less symmetric token now reports the algorithm error before any JWKS request. |
| Age assurance | Optional `rullst-privacy` APIs and `make:age-gate` add an authenticated native declaration journey. Existing apps acquire no age policy, verified age, guardian relationship, replay storage or camera capture by upgrading a dependency. |
| Optional consent and export | `make:privacy` adds explicit versioned choices, effective withdrawal of the demonstrated optional greeting and an authenticated own-account name/email export. It requires reviewed application installation and explicit consent-store initialization. It is not a complete export of all application data or automatic worldwide legal compliance. |
| Project context | New projects receive application instructions and a bounded metadata map. `generate:ai-context` replaces recognized legacy source-concatenation output, preserves existing `AGENTS.md`, and adds a non-writing `--check`. See the [context guide](project-context.md) for size/path/configuration limits. |
| Typed API generation | `generate:api` is an explicit additive OpenAPI profile with generated Rust codecs and a TypeScript client. Install/review the schema and application handlers; existing scanning generators and routes are not migrated automatically. See the [supported profile](typed-api.md). |
| CLI generator output | `make:migration:auto` reads `#[orm(table_name = "...")]`, qualified `#[derive(rullst_orm::Orm)]` and a `table` option written after other `#[orm(...)]` options, so it diffs the declared table instead of a guessed `<struct>s` table. `make:scalar` imports `rullst::web::axum::Router` instead of the undeclared `axum` crate. `eject` writes a template that compiles (Axum through `rullst::web::axum`) and wraps its placeholder routes in the configured security baseline; it still does not carry over application routes, so `--force` output needs the routes moved from `src/main.rs.rullst-backup`. `foundry:deploy` uploads the binary to `/opt/rullst/<app>/incoming/<bin>.upload` (created `0700` for the SSH user during provisioning) instead of `/tmp`, and the remote step requires `stat` and `sha256sum` to check its owner and digest. `foundry:init` creates a missing `.gitignore`, no longer treats a comment or `!Foundry.toml` as protection, and writes `Foundry.toml` with mode `0600`. `make:model` rejects names such as `Match` or `Type` whose module would be a Rust keyword, as `make:resource` already did. `make:migration` keeps leading `m` characters of the name (`modify_users` previously became `odify_users`) and rejects names that are not ASCII letters, digits, `_` or `-`; generators that refresh `src/migrations/mod.rs` now fail on an `m*.rs` file whose name is not a valid module name instead of writing an unparsable registry. `make:controller --api` and `make:resource --api` handlers extract `Json<CreateDto>`/`Json<UpdateDto>` instead of `Form`, so clients must send `application/json`; controllers generated earlier keep `Form` until edited. `generate:ts` also scans `src/lib.rs` and turns `{id}`/`{*path}` captures into URL-encoded method arguments; regenerate `rullst-client.ts`, whose parameterized methods change signature. Re-run `hook:install` to refresh a managed `commit-msg` hook: it now accepts Git's merge, revert and `fixup!`/`squash!`/`amend!` subjects. `generate:openapi` takes an operation summary only from the handler with the exact name, not from an earlier function whose name starts with it (`show_archived` for `show`). `make:worker` handlers no longer print the full job payload; existing workers keep their logging until edited. Fixture-mode `make:billing` (and SaaS starter) checkout/portal handlers answer a database failure with a generic `Billing identity is unavailable` 500 and log the error server-side. `make:migration:auto` ignores the ORM `migrations` table and `rullst_*` tables, and prints destructive-only differences instead of writing and registering a comment-only `auto_sync` migration on every run. `hook:install` fails when `core.hooksPath` selects another directory, instead of reporting success for wrappers Git never runs. `inspect schema` prints the ORM model schema derived from `#[derive(Orm)]` structs when no project-provided `rullst-schema.json` exists, instead of asking for a file that nothing generates. |
| CLI generator robustness | `generate:models` with `--driver postgres` or `--driver mysql` casts and aliases the `information_schema` columns it reads, so PostgreSQL 12+ and MySQL 8 schemas introspect instead of failing to decode `sql_identifier` or panicking on upper-case MySQL labels; unexpected metadata is now an `IntrospectionError` instead of a panic. `make:migration:auto` declares columns from the field's Rust type (`integer`, `big_integer`, `float`, `boolean` or `string`) instead of TEXT for every field, declares non-`Option` fields of a new table `NOT NULL`, adds a required column to an existing table as `NOT NULL DEFAULT 0`/`0.0`/`''`, and fails without writing when a field type has no mapping (for example `Vec<u8>`, `Uuid`, a tuple or an enum) or a required date/encrypted/JSON column would leave existing rows NULL; mark such fields `#[orm(skip)]` or add them with `make:migration`. `cargo rullst auth` and `make:mfa` refuse a project without a SQL migration runner (`pub mod migrations;` plus a `get_migrations()` call in `src/main.rs`/`src/lib.rs`), such as a `--no-database` starter, instead of writing a users or MFA migration nothing compiles or applies; the generated `User` model, users migration and auth controller name the ORM as `rullst::orm::Error` instead of the undeclared `rullst_orm` crate. `inspect routes` no longer follows symlinks under `src/` (a link cycle made it effectively hang, and a link out of the project listed routes from outside it); route files reached only through a symlink are no longer listed. `generate:ts` clients send the `rullst_csrf` cookie value as `X-CSRF-Token` on state-changing requests and set `credentials: 'same-origin'`, so they pass `csrf_middleware` instead of receiving 403; the constructor gains an optional `RullstClientOptions` argument (`csrfToken`, `credentials`). Regenerate `rullst-client.ts`. `make:live` now requires a Rullst project root, and `make:live`, `make:controller` and `make:middleware` reject names whose module or type is not a non-keyword Rust identifier (such as `../notes`, `self` or `Bad.Name`) instead of writing outside `src/live` or an unparsable `mod.rs`. New projects' `.gitignore` also lists `*.duckdb`, `*.duckdb.wal`, `*.sqlite-shm` and `*.sqlite-wal`, matching `.dockerignore`; add them to the `.gitignore` of an existing project, particularly one created with `--duckdb` (`DUCKDB_PATH=analytics.duckdb`). |
| ORM database-managed columns | `#[orm(skip)]` means "not a database column for the ORM": generated filters, ordering, grouping and `select` reject it with a `Validation` error that now says so and names `#[orm(db_default)]`. A column the table has that ORM writes must not touch (such as `users.is_admin` and `users.session_epoch`) is declared `#[orm(db_default)]`: read, filterable (`where_eq("is_admin", true)`), never written by `INSERT`, `save()` or `update_partial()`, and included in `to_json()`, audit and event payloads and query-cache entries (where the skipped field previously came back as `Default`). New SaaS, LMS and `cargo rullst auth` `User` models use it; in an application generated by 13.0.0-alpha.2 replace `#[orm(skip)]` with `#[orm(db_default)]` on those two fields (`cargo rullst upgrade` reports `V13-ORM-SKIP-MANAGED-COLUMNS`). |
| SQLite WAL journal | Opt-in, since 13.0.0-alpha.6; not Breaking. `Orm::init` and an existing `Rullst.toml` change nothing: a SQLite database keeps the journal mode recorded in its file, so its files and backups stay as they are. New projects that `cargo rullst new` generates with SQLite set `sqlite_journal_mode = "wal"` under `[database]` in `Rullst.toml`, which `Server` and the Artisan commands apply (`Orm::init_with_config` with `OrmConfig::with_sqlite_journal_mode(SqliteJournalMode::Wal)` in code that initializes the ORM itself). In WAL mode readers stop locking the file for every statement (2–7 % less server CPU per request on the SaaS starter's signed-in dashboard in CI calibration). To opt in, add the line to `Rullst.toml` and first change what touches the database file: keep `<file>-wal` and `<file>-shm` on the same volume, back up with `sqlite3 <file> ".backup <copy>"` or `VACUUM INTO` instead of copying the file, and restore with `sqlite3 <file> ".restore <copy>"` while the app is stopped ([VM guide, section 8](vm-deployment.md#8-back-up-the-database-volume)). Do not opt in for a database on a network filesystem (NFS, SMB, Azure Files): keep the rollback journal, or set `"delete"` to switch back. `synchronous` stays `FULL`. `cargo rullst upgrade` reports a SQLite project whose `Rullst.toml` has no `sqlite_journal_mode` (`V13-SQLITE-WAL-AVAILABLE`, informational). See [SQLite journal mode](crates/orm.md#sqlite-journal-mode-wal). |
| ORM dirty tracking | Opt-in: a model that declares `#[sqlx(skip)] pub snapshot: RowSnapshot` (`rullst_orm::RowSnapshot`, also `rullst::db::RowSnapshot`) makes `save()` of a loaded record write only the columns whose value changed and refresh the others from the stored row (`RETURNING *` on PostgreSQL and SQLite, a re-read on MySQL/MariaDB). An unchanged save runs no `UPDATE` and no `updating`/`updated`/`saved` observer, `after_save` hook, audit entry or event, and without a `before_save` hook, policy or observers opens no transaction. `update_partial()` on such a model writes only the patched columns that differ. Call `mark_all_dirty()` before `save()` where code relied on overwriting concurrent changes. `UPDATE OF <column>` triggers fire only for written columns, and a `before_save` hook that stamps `updated_at` on every call makes every save write (check `is_dirty()` first). Struct literals need `snapshot: RowSnapshot::default()`, and models deriving Serde need `#[serde(skip)]` on the field. `make:model` adds the field to new models; from 13.0.0-alpha.3 every SQLx model the CLI writes declares it (`generate:models`, `cargo rullst auth`, `make:billing`, `make:chat-session` and the Blank, Blog, ERP, Portfolio, SaaS and LMS starters), so new projects save only changed columns. Until 13.0.0-alpha.5 models without it, including those of projects generated earlier, kept full-row saves; since 13.0.0-alpha.6 such a model must declare `#[orm(full_row_save)]` to keep them (see ORM explicit save mode). |
| ORM partial updates | `update_partial()` now merges into a freshly loaded row and runs full-save policy/hooks/audit/post-commit behavior. It performs full-row SQL and refreshes the caller object; review audit identity, triggers, unsaved local fields and outer rollback. New `save_with_tx` is explicit. See [the migration contract](transactional-partial-updates.md). |
| ORM derive checks | Some models that compiled on 12.x now fail at compile time instead of misbehaving at runtime: `belongs_to` without `foreign_key` defaults to `<related model>_id` (it previously used `<this model>_id`, joining on the wrong column); `local_key` on `belongs_to`/`morph_to` and `related_key` on `has_one`/`has_many`/`morph_one`/`morph_many` are rejected because those relations ignore them; and `searchable` models need a lowercase, Scout-valid table name. Add an explicit `foreign_key`, remove the ignored option or set `#[orm(table = "...")]`. |
| ORM queries and cache | `count()`/`paginate()` totals count DISTINCT rows and GROUP BY groups; offset `chunk()` pages are ordered by primary key unless `order_by` is set; `SecretString` columns are rejected in filters, ordering, grouping and `pluck_*`. While a transactional `stream()` is open, other ORM calls on that transaction return `Validation` instead of waiting. Models without a `tenant_column` share one global query-cache partition, so cache keys built manually with `query_cache::query_key` inside `with_tenant` for such models no longer match generated keys. Scout-backed `search()` results follow the engine's ranking unless `order_by` is set. Generated writes now bind `#[sqlx(json)]` fields as SQLx `Json` (JSON on PostgreSQL/MySQL instead of the field's own SQL type), so such a field type needs `Serialize`; a type that implemented only `Encode` no longer compiles. |
| ORM query-cache index | Generated `.remember(...)` keys move to the `rullst:orm:cache:v4:` prefix, and each table index becomes a Redis sorted set (`<prefix>:index`) scored by entry expiry instead of the `<prefix>:keys` set. Entries written under the previous prefix are not read again and expire through their TTL, so caches start cold after the upgrade; during a rolling upgrade a write on an instance of the other version does not invalidate the new entries before their TTL. Index members of expired entries are pruned on each cache write and no longer count toward the 10,000-key `PostCommit` invalidation cap. Tools that inspected the old `:keys` set must read the sorted set. |
| ORM Redis model hashes | Generated `save_to_redis`/`get_from_redis`/`increment_redis_field` hashes move from the shared 12.0/12.1 key `orm:<table>:<id>` to namespaced keys (`rullst:orm:hash:v1:<namespace>:<scope>:table-<digest>:<id>`), and tenant models require `with_tenant(...)`. For a model without a tenant scope nothing has to be run: `get_from_redis` still reads the 12.x hash while the namespaced one is missing, and the next `save_to_redis` or `increment_redis_field` moves it to the namespaced key in one Redis script (an existing namespaced hash wins and the stale 12.x hash is removed); a 12.x hash with `#[orm(encrypted)]` fields holds them in plaintext and fails closed until `save_to_redis()` rewrites it. Tenant models never read the 12.x key, which every tenant shared: until you run the one-time procedure in [Model hashes stored by 12.0 and 12.1](redis-guide.md#model-hashes-stored-by-120-and-121), `get_from_redis` returns `None` and `increment_redis_field` starts from zero. A 12.x instance never reads a moved hash and a 13 instance ignores 12.x writes once the namespaced hash exists, so stop 12.x writers of these hashes before 13 instances write them instead of mixing versions. |
| ORM outbox keys on MySQL/MariaDB | Outbox streams, event keys and claim tokens compare case-sensitively on every backend; new MySQL/MariaDB `rullst_outbox` tables declare those columns `ascii_bin`. A table created by 12.x keeps the server's case-insensitive collation without any error, so keys that differ only by letter case still share idempotency and claims. Run `Outbox::install()` once, for example from a new migration (an `OutboxMigration` that already ran is not run again), to convert the table in place; it rebuilds the table, so schedule it like other DDL. See the [transactional outbox tutorial](tutorials/38-transactional-outbox.md). PostgreSQL and SQLite tables are unchanged. |
| ORM audit payloads on MySQL/MariaDB | New MySQL/MariaDB `rullst_audits` tables store `old_values`, `new_values` and `restore_patch` as `LONGTEXT`. A table created by 12.x keeps `TEXT` (64 KiB): `create_audit_table` only logs a warning, and an audited change with a larger payload still fails in strict SQL mode (or is truncated otherwise). Apply `ALTER TABLE rullst_audits MODIFY old_values LONGTEXT, MODIFY new_values LONGTEXT, MODIFY restore_patch LONGTEXT` in a maintenance window, as described in [auditable revisions](tutorials/50-auditable-revisions.md#1-mark-the-model-and-install-the-table). |
| Turso migrations | `TursoStore::rollback_last` and `TursoOrm::rollback_last` now refuse, with the same drift error as `migrate`, a latest migration whose digest (its up and down statements) differs from the recorded one, instead of running the changed down statements and deleting the history row. Restore the applied definition to roll it back. |
| Schema table names on PostgreSQL | `Schema::create` and `Schema::drop_if_exists` lower-case the quoted table name on PostgreSQL, matching the unquoted names generated model SQL uses, so `Schema::create("UserProfiles", ...)` now creates `userprofiles`. A table an earlier version created as `"UserProfiles"` is not dropped by `drop_if_exists("UserProfiles")` and stays unreachable by generated SQL; rename it with `ALTER TABLE "UserProfiles" RENAME TO userprofiles`. MySQL/MariaDB and SQLite are unchanged. |
| Legacy `SecretString` ciphertext | Pre-v12 `SecretString` values, which carry no key ID, now decrypt with the current key and then each `RULLST_ENCRYPTION_KEYRING` key (`default` first), so they stay readable after a documented rotation. When the current key does not match, a malformed keyring now fails the read with `PrivacyError::EnvError` instead of `DecryptionFailed`. |
| `SecretString` client input | `SecretString`'s `Deserialize` still decrypts any serde envelope under the configured key or keyring, and that envelope binds no model, field or owner. Review request types that deserialize a `SecretString` from client input, including models used directly as JSON bodies, and add `#[serde(deserialize_with = "rullst_orm::privacy::deserialize_plaintext_secret")]` (or `deserialize_optional_plaintext_secret`, v13 prerelease API), which rejects envelope-shaped values without decrypting them. |
| ORM protected values and `SecretString` serialization | New audit rows and committed events (including Redis `orm:events:*`) write `#[orm(encrypted)]` and `#[orm(masked)]` values as `"***"`, Scout documents omit them, and `save_to_redis` stores encrypted fields as the SQL envelope; a change to such a field makes its audit revision non-restorable. `SecretString` serializes as an encrypted `RULLST:v2` envelope (`"***"` in generated projections) instead of its plaintext, and serializing it without `RULLST_ENCRYPTION_KEY` fails. Audit rows, search documents and events written by 12.x are not rewritten: purge or reindex them if they may contain plaintext. A 12.x process that deserializes a `SecretString` serialized by 13 (queue jobs, caches, JSON exchanged between services) takes the envelope as the plaintext value, so upgrade every reader before the writers and do not exchange such payloads between versions. |
| Offline Redis mock | The offline `RedisDataStore` mock returns equal `sorted_set_top` scores in descending lexicographic member order, like Redis `ZREVRANGE`, instead of ascending order. Update tests that relied on the old tie order. |
| SQLite DSN paths | The missing-file preparation before connecting percent-decodes the SQLite DSN path as SQLx does, so `sqlite://data%20dir/app.db` creates `data dir/app.db`, the file SQLx opens, instead of a stray `data%20dir/app.db`. Stray encoded-name files left by earlier versions can be removed. |
| Auto-healing diagnostics | `SchemaErrorInterceptor::diagnose_sql_error` returns `None` for constraint violations, `already exists` errors, other messages that merely mention a relation, and names that are not plain identifiers. Missing-table suggestions use SQLite or MySQL DDL when the message comes from those drivers, and SQLite `no such column` and MySQL `Unknown column`/`Table ... doesn't exist` messages are recognized. |
| ORM migrations | The `Migration` trait gains `within_transaction()` (default `false`, v13 prerelease API). Returning `true` makes the runner apply `up()`/`down()` and its `migrations` record in one `Orm::transaction`; only statements that join it (`Schema`, `Orm::raw(..).execute()`, `execute_query!`, generated model methods) are covered, and MySQL/MariaDB DDL still commits implicitly. The template written by the ORM artisan `make:migration` now opts in, so such a migration that sends queries to `Orm::pool()` directly must return `false`. Existing migrations keep the separate statements. `db:seed` now fails, without running any seeder, while a migration registered with `artisan!` is not recorded in the `migrations` table; run `db:migrate` first. |
| ORM transactional migrations and the pool | Since 13.0.0-alpha.3, while the `up()`/`down()` of a migration that returns `true` from `within_transaction()` runs, `Orm::pool()`, `Orm::try_pool()`, `Orm::read_pool()`, `Orm::try_read_pool()` and `Orm::begin_transaction()` return `Error::Validation` naming the migration, instead of a connection outside the migration's transaction; the run then fails (`DatabaseError` with `Transaction failed: Validation error: ...`) and the migration rolls back unrecorded. Send that SQL with `Orm::raw(sql).execute()`, `execute_query!` or `Schema`, or return `false` from `within_transaction()`. Migrations that keep the default `false` are unaffected. |
| ORM instance mutations | `save()` of a row deleted after it was loaded, and `delete()`/`force_delete()` of a missing row, now fail with `RecordNotFound` (tenant models keep their tenant-scope `Validation` error) instead of returning `Ok` and running observers, audit and post-commit effects. A second soft `delete()` of a trashed row fails the same way instead of re-stamping its deletion time, and `restore()` of a missing or live row is a no-op on every model. `cascade_soft_delete` now also trashes children that the child model's `global_scope` hides. A model whose only persisted field is `id` can now be inserted. An auditable `save()` locks the row it diffs (`FOR UPDATE` on PostgreSQL/MySQL), `deleted`/`force_deleted`/`restored` audit entries record the persisted row instead of the in-memory handle, and that read, revision restores, `restore()` re-reads and `belongs_to_many` pivot loads now fail with the configured query timeout instead of waiting indefinitely. Callers that deleted idempotently must accept `RecordNotFound`. |
| ORM constraint errors | A unique or primary-key violation now returns `Error::UniqueViolation { constraint, .. }` and a foreign-key violation `Error::ForeignKeyViolation { constraint, .. }`, from generated writes, query builders and `Orm::raw`, instead of `Error::DatabaseError(String)`. Their message names only the constraint (PostgreSQL) instead of quoting the database's text, so code that matched `DatabaseError` or searched the message for `UNIQUE constraint failed`, `duplicate key` or `Duplicate entry` must match the variants instead. `Orm::transaction` returns them unchanged too (see ORM transaction errors). |
| ORM transaction errors | `Orm::transaction` returns `Result<R, E>`, where `E` is its closure's error type and must implement `From<rullst_orm::Error>` and `Display`, instead of `Result<R, rullst_orm::Error>` (13.0.0-alpha.3). After the rollback the closure's error reaches the caller unchanged instead of `Error::DatabaseError("Transaction failed: ...")`, so a `UniqueViolation`, `ForeignKeyViolation` or the application's own error keeps its type; begin, commit and post-commit failures arrive through `E::from`. A closure whose error type lacks `From<rullst_orm::Error>` (such as `String`) no longer compiles: return `rullst_orm::Error` or an application error that wraps it. Code that matched `DatabaseError` on the result must match the closure's own error instead; `cargo rullst upgrade` reports `Orm::transaction` calls in files that mention `DatabaseError` (`V13-ORM-TRANSACTION-ERRORS`). |
| ORM encryption key settings | `RULLST_ENCRYPTION_KEY`, `RULLST_ENCRYPTION_KEY_ID` and `RULLST_ENCRYPTION_KEYRING` are now also read from `.env` in the current working directory when the process environment does not set them, as `APP_KEY` already was; the process environment still wins and the file is never exported. A `.env` that sets them now takes effect for `#[orm(encrypted)]` fields and `SecretString`, so remove stale entries; a malformed `.env` now fails such a lookup when the process lacks the variable. |
| ORM query values | `RullstValue` is now `#[non_exhaustive]` and gains `I64(i64)` and `Null`, so a `match` on it outside the ORM needs a wildcard arm. `i64` and `u32` values now convert to `I64` (bound as `BIGINT`) and `Option<T>` to `T`'s value or `Null`, so `where_eq("lesson_id", Some(3))` and `BIGINT` filters compile. `Null` binds as a text-typed `NULL`; on PostgreSQL cast it for a column of another type, and filter missing values with `where_null`. Integer literals still convert to `Int` (`i32`). The ORM's date/time types `Timestamp`, `DateTime`, `Date` and `Time` convert to the new `Timestamp`, `CivilDateTime`, `CivilDate` and `CivilTime` variants (from 13.0.0-alpha.1 to alpha.5, `chrono`'s types converted to `DateTime`, `NaiveDateTime`, `Date` and `Time` variants; see the "`chrono` replaced by `jiff`" row); strict driver pools bind them natively and the SQLx `Any` pool as ISO-8601 text. |
| ORM date/time columns | With a strict driver feature (`strict-postgres`, `strict-mysql` or `strict-sqlite`, which generated projects use), `Blueprint::timestamps()` now creates `timestamp_tz()` columns instead of `TEXT DEFAULT CURRENT_TIMESTAMP`: `TIMESTAMPTZ DEFAULT CURRENT_TIMESTAMP` on PostgreSQL, `DATETIME(6) DEFAULT CURRENT_TIMESTAMP(6)` holding UTC on MySQL/MariaDB and RFC 3339 `TEXT` (`2026-10-15T09:30:00.123+00:00`) on SQLite. Read them as `rullst::orm::Timestamp` (`chrono::DateTime<Utc>` until 13.0.0-alpha.5), set with `Timestamp::now()`, or as `Option<Timestamp>` marked `#[orm(db_default)]` so inserts keep the database default; a `String` field no longer decodes them on PostgreSQL or MySQL/MariaDB (on SQLite it still does, but the default text changes from `YYYY-MM-DD HH:MM:SS` to the RFC 3339 form). Only tables created from now on change, including a fresh database built by an existing migration that calls `timestamps()`; existing `TEXT` columns stay until a reviewed migration converts them, for example `ALTER TABLE t ALTER COLUMN created_at TYPE TIMESTAMPTZ USING created_at::timestamptz` on PostgreSQL. The SQLx `Any` pool (the `drivers-all` default without a strict feature) cannot read date/time values, so there `timestamps()` keeps the `TEXT` columns and the new `date()`, `time()`, `timestamp()` and `timestamp_tz()` columns fail on PostgreSQL and MySQL/MariaDB with `Error::Validation` before any DDL runs. `make:migration:auto` declares date/time fields with those helpers instead of `string()`. Nexus now reads `Date`/`DateTime` fields as text on PostgreSQL and MySQL/MariaDB so native columns display, and writes them as typed values (see "Nexus dates and times"). `cargo rullst upgrade` reports `String` `created_at`/`updated_at` fields of SQLx models. |
| Schema builder constraints | `Column` gains the public field `is_unique` (set by `Column::unique()`), so building a `Column { .. }` with a struct literal needs it; use `Column::new`. `Schema::create` also runs the `CREATE INDEX` statements of `index()`/`unique_index()` on PostgreSQL and SQLite, and `Blueprint::build()` includes the table's unique, foreign-key and CHECK constraints. `Error` gains `UnsupportedSchemaChange { driver, change }`, returned by `Schema::table` for changes SQLite cannot make to an existing table; a `match` on `Error` outside the ORM already needs a wildcard arm. |
| ORM sandbox tests | `#[rullst_orm::test]` keeps the function's declared return type and returns the body's value after the rollback, so a test returning `Err` now fails instead of passing. A test whose declared type does not match its body, or is not a `Termination` type such as `Result<(), E: Debug>`, no longer compiles; fix the signature. Post-commit effects of sandboxed writes (`committed` observers, cache invalidation, Redis events, Scout) no longer run, because the sandbox never commits; assert them in a test that commits through `Orm::transaction`. |
| ORM model SQLx options | A struct-level `#[sqlx(...)]` option other than `default` on a `#[derive(Orm)]` model, such as `rename_all = "camelCase"`, no longer compiles: `FromRow` decoded the renamed columns while generated SQL used the field names, so writes or reads failed at runtime. Name the fields after their columns instead. |
| ORM trashed scopes | `only_trashed()` on a model without soft deletes now fails with `Validation` instead of returning, counting or bulk-deleting every live row as if it were trashed (an "empty trash" `only_trashed().delete_all()` deleted the whole table). Remove the call, or give the model a `deleted_at` field or `#[orm(soft_delete)]`. |
| ORM bulk soft deletes | On soft-delete models, `delete_all()` with `with_trashed()` or `only_trashed()` now fails with `Validation` instead of re-stamping the deletion time of rows that were already trashed, which kept age-based purges from ever seeing them expire. Bulk-delete live rows without these modifiers and purge trashed rows with `force_delete()`. |
| ORM joined scopes | Generated tenant and soft-delete predicates and the `chunk_by_id` keyset are now qualified with the model's table (`orders.tenant_id = ?`, `orders.deleted_at IS NULL`, `ORDER BY orders.id ASC`), so a lazy `belongs_to_many` load or a join with a table that has the same columns no longer fails with an ambiguous column. Update tests that compare generated SQL text; Redis query-cache entries are keyed by the new SQL and are rebuilt on the next read. |
| ORM chunk bounds | `chunk()`, `chunk_with_tx()`, `chunk_by_id()` and `chunk_by_id_with_tx()` now honour an explicit `limit(n)` as a cap on the total rows handed to the handler and an explicit `offset(k)` as the starting point, instead of silently walking every matching row from the first one. Remove `limit()`/`offset()` from chunked queries that relied on them being ignored. |
| ORM eager pivot order | An eager `belongs_to_many` load now orders each parent's related rows like the related query, so an `order_by` in `with_<relation>_constrained` applies, instead of following the order of the unordered pivot rows. Without an `order_by` the order remains unspecified. |
| PersonalData reports | `compliance_schema()` now reports the table `#[derive(Orm)]` uses (`#[orm(table)]` or the `<struct>s` default, previously the lowercased struct name) and lists in `encrypted_fields`/`has_encrypted_data` only `#[orm(encrypted)]` and `SecretString` columns; `#[privacy]` fields, which are not encrypted by the derive, are listed by the new `ComplianceModel::personal_fields()`. |
| Nexus derive | A field annotated `#[nexus(primary_key)]` is now the record key even when a later field is named `id` (previously the last of them won, and both were hidden and read-only). An annotation that contradicts the struct-level `#[nexus(primary_key = "...")]` no longer compiles; since alpha.2, several annotated fields declare a composite key (see "Nexus composite keys"). A non-integer derived key (a UUID or code) is now listed and entered in the create form instead of being hidden and read-only; mark it `#[nexus(readonly)]` or `#[nexus(hidden)]` to keep the previous behaviour for a database-generated key. Date-time fields (`rullst::orm::Timestamp` or `DateTime`; until 13.0.0-alpha.5 `chrono::DateTime<Utc>`, `DateTime<chrono::Utc>` or `NaiveDateTime`) now get the validated date-time widget instead of free text. Rust integer fields (`i8` to `i64`, `u8` to `u64`, `isize`, `usize`, also under `Option` or `kind = "number"`) now derive `FieldKind::Integer { min, max }` bounded by their type (`u64`/`usize` capped at `i64::MAX`) instead of `Number`, so Nexus rejects fractions, exponents and out-of-range values with `422`; code comparing derived metadata with `FieldKind::Number` must expect `Integer`. |
| Nexus composite keys | `NexusModel::nexus_pk_columns()` (default: `vec![nexus_pk()]`) declares a composite primary key, and `RegistryEntry` gains `pk_columns: Vec<&'static str>` (empty means the single `pk`): code that builds a `RegistryEntry` with a struct literal must add `pk_columns: Vec::new()`. In `#[derive(Nexus)]`, `#[nexus(primary_key = "a, b")]` or `#[nexus(primary_key)]` on several fields now declares a composite key (two annotated fields used to be a compile error); every column of a composite key is entered on create, even an integer one. A composite record is addressed by its values, each percent-encoded and joined by `,` (`7,intro`), in URLs, batch selections and the audit `record_key`. Registry validation rejects more than 8, repeated, unregistered or tenant key columns. |
| Nexus dates and times | Date and time fields are written as typed values instead of text, so native PostgreSQL `DATE`/`TIME`/`TIMESTAMP`/`TIMESTAMPTZ` columns accept edits (PostgreSQL writes go through a cast; a text column still stores text). `#[derive(Nexus)]` now maps a UTC instant (`rullst::orm::Timestamp`, `chrono::DateTime<Utc>` until 13.0.0-alpha.5) to the new `FieldKind::DateTimeUtc` (it was `DateTime`) and a time of day (`rullst::orm::Time`, formerly `NaiveTime`) to the new `FieldKind::Time`; `kind = "datetime_utc"` and `kind = "time"` select them. A `DateTimeUtc` field's `datetime-local` input shows and accepts wall times in the panel's time zone, UTC unless `Nexus::with_time_zone` selects another `NexusTimeZone` (13.0.0-alpha.3; IANA zones need the `nexus-tz` feature): a value without an offset is a wall time in that zone, one with `Z`, `±HH:MM` or `±HH` is converted, and a text column stores RFC 3339 (`2026-10-15T09:30:00+00:00`). The handlers `nexus_new_form`, `nexus_edit_form`, `nexus_create_record` and `nexus_update_record` take an extra `Option<Extension<NexusTimeZone>>` argument, which only code calling them directly sees. Code comparing derived metadata with `FieldKind::DateTime` for a UTC-instant field must expect `DateTimeUtc`. A `Date` (and the date of a date-time) with year `0000` is now a `422`. A local date-time or time with a fraction is stored with 3, 6 or 9 digits (`10:00:00.5` becomes `10:00:00.500`). Hand-written metadata keeps working; switch UTC-instant fields to `FieldKind::DateTimeUtc` for UTC handling, as the starters now do for `created_at`/`updated_at`. |
| Nexus access in the starters | New SaaS and LMS projects mount Nexus with `NexusAuthPolicy::local_development_or_application(middlewares::nexus_access::NexusAdmins)`: debug builds keep loopback access, and release builds admit the signed-in user whose new `users.is_admin` column (Boolean, default false, `#[orm(db_default)]` on `User`, editable in Nexus) is true, with no `NEXUS_ADMIN_*` credentials (their `.env` no longer lists them). Grant the first administrator with `UPDATE users SET is_admin = TRUE WHERE email = '…';`. To adopt this in an existing SaaS/LMS application, add a migration with `table.boolean("is_admin").not_null().default(ColumnDefault::Integer(0))` (through `Schema::table`), the `#[orm(db_default)] pub is_admin: bool` field, and copy `src/middlewares/nexus_access.rs` from a new project. `cargo rullst auth` users also get `is_admin`, and its controller now sets `is_admin: false` when registering: a regenerated controller needs the field in an older `User` model. New Blog, Portfolio and ERP projects without `NEXUS_ADMIN_*` in a release build now start without Nexus (the ERP without its back office, serving only `/health` and `/ready`) and print one line naming the variables, instead of refusing to start; a weak or placeholder credential still stops startup. |
| Nexus credentials | `NexusAuthPolicy::basic_from_env` (and release builds of `local_development_or_basic_from_env`) reads `NEXUS_ADMIN_USERNAME`/`NEXUS_ADMIN_PASSWORD` from the process environment, then `.env` in the working directory only, through `rullst::config::project_setting`. It no longer loads `.env` (or a parent directory's `.env`) into the process environment, so code that relied on that side effect must read its own settings; a malformed or unreadable `.env` now fails with the new `NexusBuildError::InvalidDotenv` instead of being ignored. |
| Nexus panel | A list `sort_by` naming a hidden column (for example a derived `password_hash`) now orders by the record key, as a `Password` column already did; bookmarked URLs that sorted by such a column show key order. A model without a visible text, textarea, e-mail or URL field shows no search box, and a `q` sent to it lists no rows instead of every row. With the debug loopback policy, an IPv4-mapped loopback peer (`::ffff:127.0.0.1`, reported by a dual-stack `HOST=::` listener) is now accepted as loopback instead of receiving 403; other mapped addresses stay rejected. That policy also accepts a mutation with `Origin: null` when it carries `Sec-Fetch-Site: same-origin` (what browsers send under `Referrer-Policy: no-referrer`) and stamps `Referrer-Policy: same-origin` on responses that set none. A create or update rejected by validation now answers `422` with a plain-text message (`Invalid <label> form: …`) instead of an htmx out-of-band toast fragment, and a create without writable values answers `400` in plain text; the panel shows these messages, and HTML error bodies, as text. With required audit, a create whose primary key the administrator entered (a text or UUID key) now records that key in `record_key` instead of NULL. A saved local date-time is now stored as `YYYY-MM-DD HH:MM:SS[.fraction]` (the `CURRENT_TIMESTAMP`/SQLx text form) instead of the browser's `YYYY-MM-DDTHH:MM`, and the space-separated form is accepted on input; values with an offset are stored as entered. Rows Nexus saved earlier keep their `T` form until edited again. `FieldKind` gains the `Integer { min, max }` variant and is now `#[non_exhaustive]`: a `match` on it outside Nexus needs a wildcard arm, and later kinds will not break it again. The AI assistant no longer renders `<img>` (or any other element outside a text-formatting allowlist) from a reply; images a model returns are dropped. |
| CLI migration catalog | `rullst-upgrade-rules-v4` recognizes source majors 12 and 13 and adds v12 → v13 source rules: `upgrade --dry-run` (and `--json`, whose v1 findings gain `kind`, `migration_row` and `migration_url`) reports `MUST-CHANGE` and `REVIEW` findings linked to the rows of this table. `update project verify`, `review` and `apply` refuse a preparation with must-change findings and accept one with only review findings. v5/v6 applications, including their v11-era ecosystem crates, first upgrade to v12 with the v12 CLI; the v13 CLI no longer carries their rules. The installed CLI must belong to the exact target major. Preparations from an earlier catalog must be prepared and verified again. Downgrades still fail. When `cargo fix` or `cargo check` fails, the error also repeats the guidance of `V13-CAPITAL-REMOVED` and `V13-MAIL-REMOVED` findings: they name removed APIs but are review findings. |
| CLI `upgrade` downgrades | `cargo rullst upgrade` (and the dashboard's Safe Upgrade) now fails, before writing anything, when its target (the installed CLI version or `--to`) is older than a managed requirement's lower bound or a Rullst package in `Cargo.lock`. It previously pinned every Rullst dependency to the older version and let `cargo fix` downgrade the lockfile. Install a CLI that is not older than the project. |
| CLI Foundry service environment | `foundry:deploy` adds `PORT="<[app] port>"` (default 3000) to the service environment unless `[env]` sets `PORT`, so the application listens where Caddy and the `/health` probe connect; previously a non-default `[app] port` produced a 502. An `[env] PORT` that differs from `[app] port` is now rejected; without `[app] port`, `[env] PORT` selects the proxied port. It also adds `HOST="127.0.0.1"` unless `[env]` sets `HOST` or `RULLST_HOST`, so the application no longer listens on every interface (`0.0.0.0`, the production default) beside Caddy; add `HOST` to `[env]` only if something other than the local Caddy must reach that port. |
| CLI Foundry build artifact | `foundry:deploy` uploads the executable that `cargo build --message-format=json-render-diagnostics` reports for the package instead of `target/<profile>/<package name>`, so `CARGO_TARGET_DIR`, `build.target-dir`, a workspace target directory and a configured `build.target` no longer upload a stale or missing binary. A package with several binaries needs `package.default-run` unless one is named after the package. |
| CLI generators | `make:model --migration` and `make:resource` skip the create-table migration when the model file or a `*_create_<table>.rs`/`*_create_<table>_table.rs` migration already exists, because its rollback would drop the live table; add schema changes with `make:migration`. `generate:models`/`make:models-from-db` refuse to replace an existing `<table>.rs` and append missing declarations to an existing `mod.rs` instead of rewriting it; move colliding files aside or use another `--output`. `make:k8s`, `dockerize`, `nixify` and `generate:buildah` no longer replace existing manifests, `Dockerfile`, `flake.nix`, `.envrc` or `build_buildah.sh`; move a file aside to regenerate it. `cargo rullst auth` rejects Turso-primary projects, refuses to replace existing user/auth files or to add a second users-table migration, enables the `orm` and `auth` features and registers its modules in the crate root. `make:mfa` now generates a server-side factor store (`user_mfa_factors` migration, replay-protected verification bound to the authenticated `Extension<i32>` user id) instead of a handler that verified a client-supplied secret; it enables `orm` and `security`, rejects Turso-primary projects and refuses to overwrite. Replace a previously generated `mfa.rs` that accepted a `secret` form field. |
| CLI operations | `deploy --platform fly` and `--platform railway` now exit non-zero when the installed `flyctl deploy` or `railway up` fails, instead of printing a hint and exiting 0; a missing provider CLI is still advisory. Update scripts that relied on the old exit status. `update project verify` resolves the candidate with `cargo update --workspace` instead of `cargo generate-lockfile`, so unrelated `Cargo.lock` pins are kept; verifications recorded with the old command no longer pass `review`/`apply` and must be run again. Project-copy Cargo/rustc commands pin `RUSTUP_TOOLCHAIN` to the caller's toolchain (inherited value, otherwise rustup's default) and ignore the project's `rust-toolchain(.toml)`; set `RUSTUP_TOOLCHAIN` to verify with a project-pinned channel. `foundry:deploy` runs the service as a dedicated `rullst-<app>` system account (it now requires `useradd`) in a sandboxed unit instead of root; existing `/opt/rullst/<app>/data` is re-owned, and the application can write only there, so move state written elsewhere (for example an absolute SQLite path) under that directory first. |
| CLI diagnostics and side effects | `generate:diagram` writes a marker comment at the top of `diagram.md` and refuses to replace a `diagram.md` it did not generate; the refresh after `make:controller`, `make:model`, `make:middleware`, `make:worker`, `auth`, `make:billing`, `make:cors` and `make:jwt` keeps such a file and prints a notice. A diagram from an earlier release (a single unmarked Mermaid block) is still replaced. Move a hand-written `diagram.md` aside to regenerate it. `audit --compliance` and `audit --sbom` fail instead of writing through a symlinked `SECURITY_COMPLIANCE.md` or `sbom-cyclonedx.json`. The `audit` source scans and `generate:diagram` no longer follow symlinked files or directories, so code reachable only through a link is not scanned; a source tree deeper than 64 levels or larger than 250,000 entries makes the audit fail as incomplete. `audit --network` now exits non-zero, with an `ERROR` network row in the report, when the TCP listener inventory (`ss -ltnH`, from Linux iproute2) cannot run, which is always the case on macOS and Windows; it previously reported a clean scan. In `sbom-cyclonedx.json`, only crates.io packages keep the plain `pkg:cargo/<name>@<version>` purl: git and other-registry packages gain a `vcs_url` or `repository_url` qualifier, path and workspace packages lose their purl, and these components carry a `rullst:cargo:source` property. Update SBOM consumers that matched those purls. `pkg add` without a package name and an unknown `pkg` action now exit non-zero instead of printing an error and exiting 0. `deploy` rejects an unknown `--platform` before scaffolding a missing `Dockerfile` and `.dockerignore`. `make:k8s` and the `fly.toml` written by `deploy --platform fly` derive names from the `[package]` name as a lowercase RFC 1123 label (`my_app` becomes `my-app`, the image `my-app:latest`, the host `my-app.local`); manifests generated earlier keep their names, so rename the resources or the image tag if you regenerate them. `cargo install cargo-rullst` no longer installs the internal `sync-badges` repository tool: it requires the new `maintainer-tools` feature, which the repository's `cargo sync-badges`/`cargo sync` aliases enable. |
| CLI home screen | `cargo rullst` without a subcommand shows the new opening (the RULLST wordmark and `v<version> · SECURE, FAST AND AI-NATIVE RUST FRAMEWORK`) instead of the `RULLST v… // SECURE • FAST • …` tagline and the `COMMAND INTERFACE READY` line, followed by a summary of the detected project. Inside a project the main menu starts with dev, dash, scaffolding, database, `doctor` and deploy; the former `Already have a project?` operations remain under `All Project Operations`. From a project subdirectory, menu commands run at the project root. When standard input, output or error is not a terminal, `CI` is set or `TERM=dumb`, it prints the plain home and exits 0 instead of failing at the first prompt; scripts that matched the old banner text or relied on that failure must change. The opening animates on every run; since 13.0.0-alpha.4 `RULLST_OPENING=daily` limits it to the first run of a day (the date is stored under the user cache directory, `rullst-ui-v1`) and `RULLST_OPENING=static` never animates. See the [CLI reference](cli_reference.md#cargo-rullst-no-arguments-home-screen). |
| CLI security audit | Run from a package directory, `audit` now also scans the `src` of every workspace member below it (from `cargo metadata`) for unsafe code and parameterized routes instead of only `./src`. `audit --idor` and `audit --network` skip each top-level `#[cfg(test)]` item on its own instead of ignoring the rest of the file after the first one, so routes and listeners declared after an early `#[cfg(test)] mod tests;` are now scanned and can report new findings. `audit --idor` also checks every quoted path on a route line, not only the first, so the later routes of a one-line `routes!` list are reported, and a comment between `.route(` and its path literal no longer hides that path from the check (place the marker on that comment line). Guard names in comments, doc comments or `#[cfg(test)]` items no longer satisfy an `owner`, `role` or `admin` classification. Classify such routes with an adjacent `// rullst-access:` marker. |
| CLI dashboard audit | The dashboard's security audit item adds `--geiger` only when `cargo geiger --version` succeeds, so it no longer fails on a machine without cargo-geiger. Run `cargo rullst audit --geiger` to require the dependency inventory. |
| Core deferrable jobs | New in 13.0, opt-in: `Queue::dispatch_deferred` and `dispatch_deferred_with` place a job by a deadline, daily `TimeWindow`s and an optional application-provided `CarbonIntensitySource` (deterministic `FixedIntensitySource` for tests; no network source in Core), and `Scheduler::deferrable_task` defers recurring runs into windows. Placement reuses `dispatch_at`, so SQLite/Redis need no schema change and 12.x rows keep working; custom drivers without durable scheduling reject future placements with `QueueError::Unsupported`. Existing `dispatch`, `dispatch_at` and `Scheduler::task` are unchanged. See [deferrable jobs](crates/core.md#deferrable-jobs-and-time-windows). |
| Core scheduler time zones | New in 13.0.0-alpha.2, opt-in with the `scheduler-tz` feature: `Scheduler::task_in_tz(expression, "America/Sao_Paulo", handler)` matches the cron fields against that zone's wall clock, so a task written in UTC to stand for a local time (`0 10 * * *` for 07:00 in São Paulo) can state the local time instead. `Scheduler::task` is unchanged and stays in UTC. 13.0.0-alpha.3 adds `Scheduler::deferrable_task_in_tz`, the zoned form of `deferrable_task`, whose windows are wall times of the zone. `SchedulerError` gains `InvalidTimeZone`; matches are unaffected because the enum is `#[non_exhaustive]`. See [time zones for scheduled tasks](crates/core.md#time-zones-for-scheduled-tasks). |
| Dash N+1 warning | New in 13.0, opt-in by running `cargo rullst dash`: the development telemetry's observed `database` object gains `repeated_threshold`, `repeated_queries_total` and `recent_repeated` (ORM operation fingerprints a single request repeated at least three times, by matched route), and the dash shows a **POSSIBLE N+1 QUERIES** panel. The `rullst.dev-telemetry.v1` schema stays compatible: older dashboards ignore the fields, and a newer dashboard shows "N+1 detection needs request-correlated ORM telemetry" for an older application. Studio's `N_PLUS_ONE_THRESHOLD` now re-exports `rullst_core::query_patterns::N_PLUS_ONE_THRESHOLD` (still 3). See [N+1 query warning](cli_reference.md#n1-query-warning). |
| CLI security report | New in 13.0: `cargo rullst audit --report` (`md` by default, or `html` or `json`, with optional `--output <path>`) writes `SECURITY_REPORT.<format>`, an evidence report mapped to OWASP ASVS 5.0.0 Level 1 with a personal-data inventory, accessibility heuristics and a `NOT EVALUATED` list, and exits 1 when a check reports `FINDINGS` or `ERROR`. No change for existing commands: `audit` without `--report` keeps its checks, output, `rullst.cli-audit.v1` JSON and exit status. See the [security report guide](security-report.md). |
| Generated security tests | New projects get `src/security_tests.rs`, declared under `#[cfg(test)]` (`all(test, debug_assertions)` for Nexus starters) in `src/main.rs`, which now builds its router in `fn router()` that `main` passes to `Server::new`. `cargo test` runs the checks offline against that router wrapped in the staging/production baseline: security headers, CSRF, WAF, plus the SaaS/LMS sign-in rate limit, the LMS lesson owner check and the Blank JSON API bearer token. Existing projects can copy the file from a new project and extract their router the same way; nothing changes at runtime. |
| Blank JSON API starter | The `--api` starter adds `POST /api/messages`, registered with `Server::with_machine_endpoints` as a bearer machine endpoint, and a random `API_TOKEN` in `.env` (empty in `.env.example`). JSON clients send `Authorization: Bearer <API_TOKEN>`; requests with cookies are refused, and startup fails when `API_TOKEN` is unset or weaker than 32 characters. Previously the starter had no write route, and the first one added was refused with 403 for JSON clients in staging and production because the baseline requires CSRF. Existing API projects keep their behavior; to adopt it, register each JSON write route as shown in `machine_endpoints()`. |
| CLI audit lockfile | `cargo rullst audit`, `audit --report` and `audit --sbom` in a workspace member, which has no `Cargo.lock`, now use the workspace root's lockfile found through `cargo metadata` (passed to `cargo audit` as `--file`) instead of failing the dependency check. The SBOM then lists every package of that lockfile. |
| RASP shell signatures | `RaspSecurityLayer` and `RaspInspector` match `\| sh` only when `sh` ends at a word boundary, and `; cat` only when a path-like argument follows (a path, dotfile, `~`, `$`, option or glob). Prose such as "Add it to the cart \| shopping list" or "dogs; cat food" is no longer refused with 403; `; cat /etc/passwd` still is, while `; cat` followed by a bare word no longer is. |
| CLI footprint report | New in 13.0.0-alpha.1, renamed `cargo rullst green` in 13.0.0-alpha.4 and `cargo rullst footprint` again, with another report, in 13.0.0-alpha.5 (see the CLI `ai` removed, `footprint` renamed `green` row and the CLI `green` renamed `footprint` row): `cargo rullst footprint` builds the release binary (or measures a loopback `--url`), runs a bounded closed-loop load and reports requests/s, latency p50/p95/p99, errors, process CPU time, peak and idle RSS, binary and Docker image size, energy from readable RAPL counters or a labelled `--cpu-watts` estimate, and an SCI figure (ISO/IEC 21031:2024) only from a user-provided `--grid-intensity`; `--json` prints `rullst.cli-footprint.v1`. Unavailable values are `NOT MEASURED` with the reason. No change for existing commands. See [resource figures for an app](footprint.md). |
| CLI `dev`/`dash` shutdown | SIGTERM and SIGHUP (and closing the console on Windows) now stop `dev` and `dash` like Ctrl+C: the supervised application and its process group are stopped and the `rullst-dev-*` snapshot removed. Previously the CLI died on the default signal action, leaving the application holding its port. Scripts that relied on the application outliving a terminated CLI must start it separately. |
| CLI `dev --ts-sync` | The flag now regenerates `rullst-client.ts` after the initial build and after every successful rebuild, and reports a failed generation in the dev log. It previously generated the SDK once before startup, ignored errors, and never refreshed it. |
| CLI `dash` live metrics | `dash` polls the application's loopback `GET /_rullst/dev-telemetry` once a second and shows requests/s, latency (p50/p95 and a sparkline), errors, recent requests and, when the application reports them, ORM query and queue figures. An application that does not serve the endpoint shows a "telemetry not available" panel with the steps to enable it instead of numbers, and figures from a process the dashboard did not start (another application on the same port) are never shown. `r` now restarts the application from the current build (refused while a migration or a rebuild runs) and `?` opens a help overlay that `Esc` closes before it quits the dashboard. The footer lists `r` and `?` and shows `d` and `Tab` only on terminals at least 120 columns wide. Both log panes now keep the newest line visible when earlier entries wrap; previously the newest rows could fall below the fold. `cargo rullst dev` prints one extra stderr line at startup suggesting `cargo rullst dash`; scripts that compare its exact output must allow it. See the [CLI reference](cli_reference.md#cargo-rullst-dash). |
| Core development telemetry | In a debug build running in Development under `cargo rullst dev`/`dash` (`RULLST_DEV_GENERATION` set), `Server` also mounts `GET /_rullst/dev-telemetry` for loopback peers with a loopback `Host` (HTTP/1.0 requests and requests with proxy forwarding headers receive `404`), records each request's method, path (no query string), status and duration in a bounded in-process recorder from an outermost layer (so panics answered by the development error console and the responses of the security, lifecycle and traffic layers are counted; development polls and `/static` files are not), and keeps that poll out of the access log, rate limiter and Traffic Shield. An application route at that path conflicts with it, as with the other `/_rullst/*` development routes. In debug builds `telemetry::init_telemetry` (called by `Server::run`) adds a passive layer that counts `rullst.orm.query` spans (a `chunk`/`chunk_by_id` traversal counts its page fetches and its handler's operations, not itself); it records nothing unless the endpoint is mounted. The new `Server::with_dev_queue(queue)` reports a queue's pending count to the dashboard. Release builds, Staging and Production are unchanged. See the [telemetry guide](telemetry-guide.md#development-dashboard-endpoint). |
| Core development error console | The development panic page (debug build, Development, loopback peer) replaces its AI panel with an "Ask your AI assistant" panel: a read-only prompt to copy into your own assistant (error message, location, the first project stack frames, request method and path) and, when the error is recorded, the path of its JSON context; the page no longer calls `/_rullst/explain` or `/_rullst/autofix` and makes no network request. Within `Server`'s development stack the console records each rendered panic (message, location, project backtrace frames, request method and path without query string; never headers, cookies or bodies) under a random 128-bit id, at most 32 entries for 30 minutes, in process memory, and `Server` mounts `GET /_rullst/errors/{id}` with the console, answered only to direct loopback requests with a loopback `Host` and no proxy forwarding headers (others receive `404`). `POST /_rullst/autofix` (`handle_autofix`, still exported) no longer validates a path or returns an AI-offline message: loopback peers receive `410 Gone` with `success: false`, a message that points to that panel and `context_url: "/_rullst/errors/<error-id>"`, other peers `403`. An application route at `/_rullst/errors/{id}` conflicts with it, as with the other `/_rullst/*` development routes. The hot-reload server shows the panel without a context path. Release builds, Staging and Production are unchanged. |
| CLI `ai fix` and `ai review` | Added by an earlier 13.0 prerelease and removed with `cargo rullst ai` in 13.0.0-alpha.4 (see the CLI `ai` removed, `footprint` renamed `green` row): `cargo rullst ai fix <error-id>` and `cargo rullst ai review` no longer exist. No 12.x command changes. |
| CLI project updates on SELinux | `update project review` and `apply` no longer reject a manifest or staged file whose only extended attribute is the SELinux label (`security.selinux`), so they work on Fedora/RHEL hosts; the replacement receives the label the policy assigns to a new file in that directory. ACLs, file capabilities and other attributes still require manual handling. |
| CLI `pkg` in a virtual workspace | In a `Cargo.toml` with `[workspace]` but no `[package]`, `pkg add` writes the dependency to `[workspace.dependencies]` instead of a top-level `[dependencies]` table that made every later Cargo command fail, and `pkg list` lists that table. Reference the entry from a member with `{ workspace = true }`. |
| CLI `new` repository | Like `cargo new`, `cargo rullst new` now runs `git init` in the new project when Git is installed and the destination is not already inside a Git work tree, and writes a `.gitignore` keeping `.env` and `/target` out when none exists. Pass `--vcs none` to skip it, for example when a script copies the generated folder into another repository. Without Git it warns and keeps the project. |
| CLI generated `validator` dependency | Generated manifests declare `validator = { version = "0.21", features = ["derive"] }`, because `#[derive(rullst::Validate)]` expands to `::validator` paths. In a project generated earlier, add that line before deriving `Validate` on a `ValidatedForm`/`ValidatedJson` DTO. |
| CLI `make:model` imports | SQLx models now start with `use rullst::db::{FromRow, Orm};` instead of also importing the unused `RullstModel` and `sqlx`, so a new model compiles under `-D warnings`. Existing model files are not touched. |
| CLI `dockerize` and `generate:buildah` | The binary path in the Dockerfile and the Buildah image name come from `[package].name` parsed as TOML, as in `deploy`, instead of the first line starting with `name = `. A `[lib]` or `[[bin]]` table before `[package]`, `name="x"` without spaces, single quotes or a trailing comment no longer produce a wrong name. Regenerate files written from such manifests. |
| CLI errors and exit codes | Failures are printed on standard error by one report (`error: <title>` with `What happened`, `How to fix` and `Docs`) instead of `Error: <message>`; the original message stays in `What happened`, with passwords, secret-like values and terminal control characters masked. Match the message text or `error: ` instead of `Error: `. Project commands run outside a project root (`make:model`, `make:controller`, `make:resource`, `make:middleware`, `make:worker`, `make:migration`, `make:migration:auto`, `make:cors`, `make:jwt`, `make:mfa`, `auth`, `db:*`, `studio`, `build`, `generate:openapi`, `generate:ts`) report this on standard error and exit 1 instead of printing to standard output and calling `process::exit(1)`; the public `generators::*` functions behind them now return an `Err` instead of terminating the calling process. An unknown command prints the closest commands and exits 2 (clap's usage status) with a new message. A command run from the home menu or the command palette that fails is reported once, by the command itself, and the CLI exits with its status; previously a second `dashboard command ... failed` error followed and the exit status was always 1. A panic prints a short report unless `RUST_BACKTRACE` or the new global `-v`/`--verbose` flag is set. An argument that is not valid UTF-8 is a usage error (exit 2) instead of a panic (exit 101). When standard output is not a terminal, or with `NO_COLOR`, `CI` or `TERM=dumb`, generator output is now plain text without ANSI colours. See [errors and exit codes](cli_reference.md#errors-and-exit-codes). |
| CLI `doctor` | `cargo rullst doctor` prints grouped ✓/!/✗/· checks with a fix and docs link per problem instead of `[OK]`/`[WARNING]`/`[NOT FOUND]` lines and `N checks passed, M warnings`, and adds project, configuration, database reachability, migration, security-baseline and disk-space checks. It now exits 1 when a check fails (a missing or pre-1.96 `rustc`, missing Cargo, an unreachable configured database, an unknown `RULLST_ENV`, an invalid `Rullst.toml`, a Git-tracked `.env`, less than 1 GiB free); it previously always exited 0, and the public `generators::doctor::run_doctor` now returns an `Err` in that case. Missing optional tools (cargo-deny, cargo-geiger, cargo-mutants, Kani, cargo-llvm-cov, Docker) are informational; Kani is detected by its `cargo-kani` executable without running it. `--fix` still runs `rustup component add rustfmt clippy`; its result reads `installed by --fix`. `--json` prints `rullst.cli-doctor.v1`. See [doctor](cli_reference.md#cargo-rullst-doctor). |
| CLI output additions | Successful generators end with a `Next steps` block of one to three commands on standard output (none for `new`, `auth`, `foundry:init`, `make:k8s` or `--json`). New `completions <shell>` and `info [--json]` (alias `version`) commands, and `--json` for `inspect routes` (`rullst.cli-routes.v1`) and `audit` (`rullst.cli-audit.v1`, progress on standard error). Both home menus gain `Search All Commands` before `View Help & Commands`, so the entries after it move down by one. `inspect routes` no longer appends the route call's closing parenthesis to the handler (`controllers::users::show` instead of `controllers::users::show)`). |
| SaaS plan gates | The generated `/reports/billing` route uses authenticated identity, fresh revision-fenced Stripe reconciliation and an explicit `BILLING_REPORT_PLAN_IDS` allowlist. Production requires live state; offline fixtures cannot grant access. The additive `rullst-capital::entitlements` API supports other trusted adapters. Existing applications must review/install the generated module and route; no new billing schema is needed. |
| Capital providers and NFS-e removed | `rullst-capital` keeps the provider-neutral contracts (`BillingProvider`, `MeteredBillingProvider`, checkout, subscription, entitlement, quota, charge, invoice and webhook verification/replay APIs), `StripeProvider` and `InfinitePayProvider`, whose live checkout and callbacks failed closed until 13.0.0-alpha.5 (see the Capital InfinitePay adapter row). Removed: `PaddleProvider` with its `Paddle*` customer, checkout, subscription and portal types; `LemonSqueezyProvider` with `LemonSqueezyUsageRecord` and `LemonSqueezyUsageAction`; `PolarProvider` with `PolarCheckoutRequest` and `PolarCheckoutSession`; `RazorpayProvider`; `MercadoPagoProvider`; `AlipayProvider`; `CoinbaseCommerceProvider`/`CoinbaseProvider`; `PicPayProvider`; the Wise payout adapter (`WiseProvider`, `WiseTransferState`, `WiseTransferStateChange`); and the payout contracts (`PayoutProvider`, `PayoutStatus`, `PayoutEvent`, `init_payout_provider`, `try_init_payout_provider`, `payout_provider`). The NFS-e module is removed too: `rullst_capital::fiscal` and its crate-root re-exports, the `nfse` feature, the facade's `capital-nfse` feature, `Invoice::to_dps` and `CapitalError::FiscalError`. It was never validated with a real municipality and may return as a separate product outside Rullst. These adapters stay in the 12.x line and in Git history. To keep another gateway, implement `BillingProvider` in application code as described in [Writing your own payment provider](capital-custom-provider.md). `make:billing` and the SaaS starter now generate Stripe only: `BILLING_PROVIDER` must be `stripe`, and the Paddle modules, the Lemon Squeezy fixture and the `BILLING_STORE_ID` and `BILLING_PADDLE_*` settings are gone; existing generated controllers are not rewritten. In one generated by 12.x (the SaaS starter or `make:billing`), delete the `lemonsqueezy` branches, `lemon_provider` and `BILLING_STORE_ID`, and keep `BILLING_PROVIDER=stripe`; the Stripe paths compile against v13 unchanged. `make:mail-invoice` now generates a receipt-only `PaymentReceiptEmail` that enables only `mailer`; delete `from_nfse_response` and the NFS-e variants from a mailable generated earlier. |
| Capital quota keys on MySQL/MariaDB | `SqlQuotaStore` keys (subject kind and ID, feature, event key) are case-sensitive on every backend. New MySQL/MariaDB tables use `ascii_bin` key columns. A quota table created by an earlier release, whose key columns fold case, makes `prepare_schema` and every reserve, release and usage call return `QuotaError::StorageUnavailable` until you run the `ALTER TABLE` migration in the [Capital README](https://github.com/Rullst/Rullst/blob/main/rullst-capital/README.md#upgrading-mysqlmariadb-quota-tables). Rows that earlier releases merged for keys differing only by case stay merged. PostgreSQL and SQLite tables are unchanged. |
| Capital zero tier limit | `Billable::quota_request` for a feature whose `tier_limit` is `Some(0)` now returns `QuotaError::LimitExceeded { used: 0, requested, limit: 0 }` instead of `QuotaError::InvalidRequest`, matching `check_quota`. Map it like any other quota denial (for example 402/403 with an upgrade prompt) rather than a 400/500. |
| Capital provider subscription IDs | Subscription IDs made only of dots (`.`, `..`) now fail with `CapitalError::SubscriptionError` before any provider request. A live adapter put them into the URL path, where they are dot segments that send the authenticated request to another provider endpoint. |
| Capital invoice amounts | `Invoice::validate`, `total_minor`, `try_generate_html`, the PDF renderers and `bind_succeeded_charge` now reject an item amount or total that rounds to zero minor units (for example `0.0000000005` USD or `0.0000001` JPY) with `CapitalError::InvalidInvoice`, as the error message already stated. Such an item used to pass as 0 minor units. Amounts of at least one minor unit are unchanged. |
| Messaging outbox relay key | `OrmOutboxRelay` publishes with the broker idempotency key `<lowercase hex SHA-256 of the stream>/<event_key>` instead of the bare `event_key`, so streams that share a topic no longer deduplicate (identical content) or conflict (different content) with each other. A claim published before the upgrade and not acknowledged is republished once under the new key, producing a second broker message; drain or acknowledge in-flight outbox claims before upgrading, or rely on consumer idempotency. |
| Messaging encrypted SQLite startup | `SqliteBroker::connect_encrypted` now opens one retained record per referenced storage key ID. A prior key with the right ID but wrong bytes, or a tampered record, fails at startup with `MessagingError::StorageAuthenticationFailed` (or `CorruptStorage` for damaged row metadata) instead of starting and later failing every receive whose oldest pending record uses it. Correct keyrings are unaffected. |
| Messaging Redis Streams candidate | `RedisBroker` stores a new state format (v2) so that messages available at the same time, such as every retained message of a new earliest group, are claimed in publication order instead of text order (sequence 10 before 9). A namespace provisioned by an earlier v13 development build fails with `MessagingError::ConfigurationConflict`; drain it with that build, then provision a new namespace or generation. No 12.x release contains this adapter. |
| Mail providers removed | `rullst-mail` keeps Resend (`ResendDriver`), AWS SES (`AwsSesDriver`), SendPulse (`SendPulseDriver`) and SMTP (`SmtpDriver`), the development drivers (`LogDriver`, `MemoryDriver` and the offline `mock_*` fixtures) and the shared failover, tenant resolver, pipeline, attachment inspection, suppression, observation, feedback and queue support. Removed: `SendGridDriver`, `PostmarkDriver`, `MailjetDriver`, `MailtrapDriver` and the Azure Communication Services transport (`AzureCommunicationDriver`, `AzureMailCredential`, `AzureMailAccessToken`, `AzureManagedIdentity`, `StaticAzureMailCredential`), their `MAIL_DRIVER` values `sendgrid`, `postmark`, `mailjet`, `mailjet-sandbox`, `mailtrap`, `mailtrap-sandbox` and `azure-acs`, and the settings only they read (`SENDGRID_API_KEY`, `POSTMARK_SERVER_TOKEN`, `POSTMARK_API_KEY`, `POSTMARK_MESSAGE_STREAM`, `MAILJET_API_KEY`, `MAILJET_SECRET_KEY`, `MAILTRAP_API_TOKEN`, `MAILTRAP_SANDBOX_ID`, `AZURE_COMMUNICATION_EMAIL_ENDPOINT`, and the managed-identity `IDENTITY_ENDPOINT`, `IDENTITY_HEADER` and `AZURE_CLIENT_ID`). Cargo features are unchanged. A `MAIL_DRIVER` or `[mail] driver` that names a removed driver now fails whenever the `Mail` facade resolves its driver (each send and each queued job) with `MailError::ConfigError` naming the driver and this row, whatever credentials are set; it never falls back to `log`, `memory` or an offline mock. Queued `rullst_mail_send` jobs written by 12.x name no provider: a 13 worker delivers them through the driver it is configured with, and a worker still set to a removed driver fails each job with that error, so the job stays failed until `Queue::retry_failed_job` after the driver is changed. Suppression rows and delivery observations keep their provider labels (for example `sendgrid`) and stay readable. Select a kept driver, or implement `MailDriver` in application code for another provider and install it with `Mail::set_driver` or `TenantMailResolver`, as described in [Writing your own mail transport](mail-custom-transport.md). These adapters stay in the 12.x line and in Git history. |
| Mail driver default | With neither `MAIL_DRIVER` nor `[mail] driver` set, the `Mail` facade no longer falls back to the metadata-only `log` driver in staging or production (`RULLST_ENV` or `APP_ENV` from the environment or `.env`, or `[app] env`, as `Server` resolves them); it returns `MailError::ConfigError`. Configure the real driver, or set `MAIL_DRIVER=log` explicitly. Development and test keep the fallback. From 13.0.0-rc.1, staging and production also return `MailError::ConfigError` when the selected driver's credential is empty or unset (`RESEND_API_KEY`, `SENDPULSE_API_KEY`, the SES proxy token `AWS_SES_TOKEN`/`AWS_SES_BEARER_TOKEN` when no AWS keys select native SES, or an empty `MAIL_HOST`): until then the facade captured every message in the offline mock and reported success without delivering it. Set the credential, or an explicit `mock_*` value to keep the offline mock on purpose. |
| Mail sender | Resend, SES and SMTP no longer substitute `noreply@rullst.dev` when a message has no `from`. Configure a default sender your provider account has verified with `MAIL_FROM` (or `from` in the `[mail]` section of `Rullst.toml`), for example `MAIL_FROM="Acme <no-reply@acme.example>"`: `Mail` facade sends, including generated mailables, use it for messages without a `from`, while an explicit `from` still wins. With neither, real delivery returns `MailError::ConfigError` before any request, as the 12.1 REST transports already did. New projects list an empty `MAIL_FROM` and a commented `MAIL_DRIVER` in `.env` and `.env.example`; the facade now reads its `MAIL_*` and provider settings from `.env` after the process environment, like `DATABASE_URL`. Offline mock delivery is unchanged. |
| Mail attachment inspection | `LocalAttachmentInspector` classifies markup by its root element and namespaces, as browsers do, so XML whose root is a prefixed `svg`/`html`, follows a DOCTYPE or processing instruction, binds the SVG or XHTML namespace (also through character references) or declares DTD entities is now rejected as SVG (every policy) or active markup (`strict()`); UTF-16 markup is read by its byte-order mark. Review XML attachments that embed these namespaces or entity declarations. |
| Mail link checks | The pre-flight homograph check now resolves each link as a browser does (WHATWG URL parsing through the `url` crate): tabs and newlines are removed, `\` counts as `/` for HTTP(S), `https:host`, `https:\\host` and scheme-relative `\\host` name a host, and percent-encoded or A-label (`xn--`) hosts are inspected in Unicode form. Messages whose links spell a mixed-script host this way, which were previously sent, now fail with `MailError::SendError`. Click tracking checks each destination as one link and no longer wraps one that contains whitespace or control characters, so the pipeline inspects (and may reject) the original `href`. |
| Mail facade settings | A `MAIL_PORT` that is not an integer from 1 to 65535 (for example `587000` or `smtp`) now makes `MAIL_DRIVER=smtp` facade delivery fail with `MailError::ConfigError` instead of silently connecting to port 25. An unset or empty `MAIL_PORT` still means 25. The facade now reuses the driver built from its settings across messages and queue jobs until a setting changes (or `Mail::reset_driver()` runs), so connection pools and the native SES client are shared; `MAIL_DRIVER=memory` is still rebuilt per message. |
| Mail queued attachments | Queued mail (`Mail::send` after `Mail::init_queue`, `Mail::enqueue` and `Mail::enqueue_for_tenant`) stores each attachment's bytes in the `rullst_mail_send` job as one standard base64 string instead of a JSON array with one number per byte. A 13 worker (`register_mail_handler`) still reads jobs written by 12.x, but a 12.x worker fails every job with an attachment written by 13. In a rolling deployment, upgrade every process that runs the mail worker before any process that enqueues mail; once 13 workers run, retry jobs that a 12.x worker failed with `Queue::retry_failed_job`. Before rolling back to 12.x, stop 13 producers and let 13 workers drain the queue. Jobs without attachments are unchanged. |
| Mail SES addresses | Native and bearer-proxy SES requests now send 7-bit ASCII addresses, as SES requires: internationalized domains as IDNA A-labels and non-ASCII sender display names as RFC 2047 encoded-words, instead of verbatim Unicode that SES rejected with a permanent `BadRequest`. A non-ASCII local part now fails before the request with `MailError::ValidationError`. A trusted proxy receives the encoded `FromEmailAddress` and `ToAddresses`. |
| Mail Resend scheduling | A direct (non-queued) `ResendDriver` send scheduled more than 30 days ahead, Resend's documented limit, now fails before the request with `MailError::ConfigError` instead of a permanent provider rejection. Schedule such mail through a durable Rullst queue (`Mail::enqueue`). The offline Resend fixture still accepts it. |
| Mail tracking recipient | `Message::try_with_open_tracking`/`try_with_click_tracking` (and, until 13.0.0-alpha.6 removed them, their deprecated variants) now sign the bare recipient address, so `OpenEvent.email` and `ClickEvent.email` are `alice@example.com` rather than `Alice <alice@example.com>`. Handlers that parsed the display-name form can compare the address directly. |
| Mail plain-text fallback | The text part that `Message::html` derives when no text is set (and `strip_html_to_plain_text`) now appends each absolute HTTP(S) link target after its label as `label <URL>`, unless the label already is the URL, so text-only readers keep call-to-action links. Tests that compared the whole derived text of linked HTML need the new form; set `text` explicitly to control it. |
| Labs runner | The unpublished `rullst-labs-runner` candidate (Linux Rust-to-Wasm/Wasmi executor) was removed from the v13 workspace and is not published; its source remains in git history. `rullst-labs` APIs are unchanged and never execute learner code. Applications that evaluated the candidate deploy their own isolated runner against the [controller contract](labs-runner-contract.md); the non-executing `byo_runner_controller` example shows the controller flow. |
| Education candidates | These v13 crates changed during source evaluation, before their first publication in 13.0.0-alpha.1. `rullst-supervision` returns `Capacity` for an observation once one learner (tenant and subject) holds 4096 unexpired events across all sessions, or the store-wide event limit when lower; ended sessions keep their events until event retention ends. The new `Limits::subject_events` selects another bound. The `rullst-media` upload module accepts a grant expiring up to 3600 seconds plus 300 seconds of clock skew after the browser clock, instead of refusing a maximum-length grant when the browser clock is behind the server. Its SQLite store returns `MediaError::Busy` instead of `Storage` when a lock or connection wait exceeds 3 seconds; retry it with backoff rather than treating it as an integrity incident. `rullst-labs` adds the optional `StoreConfig::tenant_exercises` quota for stores shared by several tenants; without it, `max_exercises` stays a single store-wide budget. |
| Labs package | New in 13.0: `rullst-labs` is in the release inventory and was first published in `13.0.0-alpha.1` (previously `publish = false`). Depend on it directly; it has no umbrella feature and no default features. It packages exercise, authorization, job and grading contracts only and never executes learner code; applications still deploy their own runner against the [controller contract](labs-runner-contract.md). No API changed. |
| Media S3 storage | New in 13.0, opt-in: the `rullst-media` `s3` feature adds `s3::S3Storage` for AWS S3, Cloudflare R2 and MinIO. It stores and serves the original object without transcoding: upload grants come from the new `MediaService::upload_declared` with an `UploadDeclaration` (presigned `PUT`), playback uses the new `PlaybackKind::Original` (presigned `GET`), and grants expire within 900 seconds. `UploadGrant` gains `protocol` (Bunny grants serialize `"protocol":"Tus"`), `content_type` and `content_length`; `VideoProvider` gains `upload_declared`, whose default returns `Unsupported`. Code that matches `PlaybackKind` exhaustively needs an `Original` arm; Bunny returns `Unsupported` for it. Tested offline only (the offline mock and a loopback protocol fixture); provider interoperability is not yet validated. See [S3-compatible object storage](managed-video.md#s3-compatible-object-storage-s3-r2-minio). |
| Generated billing settings | New `make:billing`/SaaS controllers read every `BILLING_*` key with `rullst::config::project_setting` (process environment, then `.env`) instead of the process environment only, and an unreadable or malformed `.env` makes billing unavailable. Their production check now uses `RullstConfig::global().environment()`, so `RULLST_ENV`/`APP_ENV` from the `.env` a started `Server` read and `[app].env` count, and an invalid value is treated as production. Existing generated controllers are not rewritten; apply the same change by hand to read `.env` values. |
| Application templates | SaaS and `make:billing` add the report module; privacy generators remain explicit additions. Updating a dependency does not replace generated controllers or application customizations. |
| Starter migrations | New Blog, ERP and Portfolio seeds no longer call SQLite-only `datetime('now')`; seeds with explicit ids advance their PostgreSQL sequences; and SaaS, LMS, `cargo rullst auth` and SQLx `make:billing` create their indexed email, status, event-key and subscription-id columns as `VARCHAR`, with the LMS audit index ordered by `id`, so these migrations also run on PostgreSQL, MySQL and MariaDB. Already-applied migrations are not re-run: an existing PostgreSQL deployment that seeded rows should run `SELECT setval(pg_get_serial_sequence('<table>', 'id'), (SELECT MAX(id) FROM <table>))` per seeded table. |
| ERP starter access | The dashboard at `/` now sits behind the same `NexusAuthPolicy` as Nexus and the inventory forms (loopback-only in debug, Basic Auth over verified TLS in release), because it lists customers and revenue. In existing ERP applications, move `get("/" => …index)` into the routes passed to `admin_access.protect_router`. |
| LMS lesson progress | The player renders a fresh random idempotency key and the controller scopes it to the requested percentage, so later saves no longer return 409. Keys are unique per learner (the replay lookup and the unique index cover `(subject_user_id, event_key)`), so one learner can no longer claim another learner's key and block their saves. Existing LMS applications keep the fixed `progress:{user}:{lesson}:next` key until they copy the new `new_progress_key`/`progress_event_key` helpers; to scope keys per learner, add `subject_user_id` to the replay query and replace `lesson_progress_events_key_unique` with a unique index on `(subject_user_id, event_key)`. |
| LMS concurrent progress saves | `record_progress` now claims the idempotency key by inserting the progress event as the transaction's first write (its `previous_percent` comes from a subquery) and treats a unique violation as a replay, so a double-submitted save returns the stored receipt instead of `503`. Existing applications must copy the service's `replay` helper and `record_progress`. |
| LMS lesson media in Nexus | The Lesson Nexus fields `media_url` and `captions_url` are `FieldKind::Text` instead of `Url`, so lessons with the seeded same-origin `/static/media/*.vtt` captions can be edited again (the player still accepts only HTTPS or root-relative sources), and `media_kind` is an `Enum` of `video`/`audio`. A lesson the player cannot render now returns a logged `500` instead of a silent `503`. Existing applications can make the same changes in `src/models/lesson.rs` and the learning controller. |
| Blog robots and sitemap | The Blog starter's `robots.txt` and `sitemap.xml` use absolute URLs from `RULLST_PUBLIC_ORIGIN` (an HTTPS origin without a path, read from the process environment, then `.env`); the sitemap lists the home page and the 1,000 newest posts. Unset, `robots.txt` has no `Sitemap:` line and the sitemap is empty instead of advertising the relative `/` and `/sitemap.xml` that crawlers reject. New Blog projects list the variable in `.env`/`.env.example`. Existing applications must copy the controller's `public_origin`, `path_segment`, `robots_txt` and `sitemap_xml`. |
| Generated login and registration | SaaS, LMS and `cargo rullst auth` controllers run Argon2id through at most four bounded permits (503 after a two-second wait) and export `credential_rate_limit` (ten submissions per peer per minute, then 429), which the SaaS/LMS routers apply to `POST /login` and `/register`. Behind a reverse proxy, configure `[security] trusted_proxies`. Existing applications must copy the controller and route changes. |
| SaaS user JSON | The SaaS starter's `User.password_hash` is now `#[orm(hidden)]`, as in the LMS starter, so `to_json()`, audit rows and post-commit Redis model events no longer carry the Argon2 hash. In an existing SaaS application, add `#[orm(hidden)]` to that field. Until 13.1.0-rc.2 `cargo rullst auth` wrote its `User` model without the attribute, so `cargo rullst upgrade` reports the field in 13.x applications as well (`V13-PASSWORD-HASH-HIDDEN`). |
| Registration timestamps | SaaS, LMS and `cargo rullst auth` registration now stores the current UTC time in `created_at`/`updated_at`; the generated `User` model reads them as `rullst::orm::Timestamp` (`chrono::DateTime<Utc>` until 13.0.0-alpha.5; see ORM date/time columns), and `utc_timestamp()`, `User::change_password` and `password_reset::redeem` take that type instead of `YYYY-MM-DD HH:MM:SS` text. Registration previously stored empty strings, which replaced the column default because the ORM inserts every field. Existing applications can copy `utc_timestamp` from a new controller; rows created earlier keep their empty timestamps until updated. |
| Billing row timestamps | SaaS and `make:billing` controllers now store the current UTC time in `created_at`/`updated_at` of the billing customer they create on a first checkout and of a new subscription (SQLx), instead of empty strings that replaced the column default because the ORM inserts every field. SQLx billing models read those columns as `rullst::orm::Timestamp` (`chrono::DateTime<Utc>` until 13.0.0-alpha.5), and the billing stores write `CURRENT_TIMESTAMP` in the column's own type instead of casting it to text; Existing applications can copy `utc_timestamp` from a new controller. |
| Registration lengths | SaaS, LMS and `cargo rullst auth` registration count the 120-character name limit and the 12-character password minimum in UTF-16 code units, as the forms' `minlength`/`maxlength` do, instead of UTF-8 bytes. The password maximum stays at the 72 bytes that `rullst::auth::hash_password` accepts, and the error message now says so. Long non-ASCII names are no longer rejected, while a non-ASCII password shorter than 12 characters (for example six Cyrillic letters, 12 bytes) is now refused. Existing sign-ins are unaffected. Existing applications can copy `form_length` and `valid_password`. |
| Revocable login sessions | Additive: `rullst-auth` adds `make_login_cookie_with_epoch(user_id, epoch, max_age)`, `encrypt_session_with_epoch`, `decrypt_session_claims`, `SessionClaims` (`verify_epoch`), `DEFAULT_SESSION_MAX_AGE`, `MAX_SESSION_MAX_AGE` and `AuthError::SessionRevoked`. `make_login_cookie` cookies keep their format, 30-day lifetime and validity; `decrypt_session` rejects the new `v2.` tokens. New SaaS, LMS and `cargo rullst auth` projects store `users.session_epoch` (`BIGINT NOT NULL DEFAULT 0`, `#[orm(db_default)]` on the model), issue epoch cookies, refuse a cookie with another epoch in `auth_middleware` (the `cargo rullst auth` middleware now loads the user on every request) and mount `POST /logout/everywhere`, which increments the epoch. To adopt in an existing application, add the column with a migration and the `#[orm(db_default)] pub session_epoch: i64` field, issue cookies with `make_login_cookie_with_epoch`, decode them with `decrypt_session_claims` and `verify_epoch`, and increment the column in one `UPDATE` for sign-out everywhere, password changes and resets, and deactivation. Existing cookies decode as epoch 0 and keep working until the first increment. `make:age-gate` and `make:privacy` accept only authentication files equal to this release's SaaS starter, so a SaaS application generated by 13.0.0-alpha.1 must adopt the new `auth_middleware.rs` and `auth_controller.rs` first. See [encrypted sessions](crates/auth.md#revocable-cookies-the-session-epoch). |
| Password change and reset | Additive: `rullst-auth` adds `PasswordResetToken` (`generate`, `expose`, `digest`), `password_reset_token_digest` and `password_reset_digests_match`. New SaaS, LMS and `cargo rullst auth` projects get `src/controllers/password_controller.rs` (`/password/change` behind `auth_middleware`, `/password/forgot` and `/password/reset`, every submission behind CSRF and `credential_rate_limit`), `src/models/password_reset.rs`, a `password_reset_tokens` migration, `User::change_password`, the `forgot_password_page`, `reset_password_page` and `change_password_page` views, a `notice` argument on `login_page` (shown on `/login?reset=done`) and the `mail` feature; the SaaS and LMS `.env` list `RULLST_PUBLIC_ORIGIN`. A change keeps only the asking browser signed in; a reset signs out every device and signs nobody in. To add the flows to an existing application that already uses session epochs, copy those three files and the migration (named after your users migration) from a new project of the same starter, add `User::change_password` to the user model, the three views and the login `notice` to `src/pages/auth.rs`, register the modules and routes as the new router does, make the `auth_controller` helpers that `password_controller` imports `pub(crate)`, enable the `mail` feature, and set `RULLST_PUBLIC_ORIGIN`, `MAIL_DRIVER` and `MAIL_FROM` for staging and production. See [Tutorial 11](tutorials/11-authentication-system.md#what-the-scaffold-currently-enforces). |
| VPS deploy proxy | `deploy --platform vps` now attaches both services to an `edge` compose network pinned to `172.31.250.0/24`, gives Caddy `172.31.250.10`, and adds that address to `[security] trusted_proxies` in `Rullst.toml` (creating it if needed) before a missing `Dockerfile` is scaffolded. Clients behind Caddy no longer share one rate-limit bucket, such as the starters' login/registration budget. Existing `docker-compose.prod.yml` files are kept: add the network and address yourself, or move the file aside and rerun the command. An existing `trusted_proxies` list is not changed. Fly.io, Railway and Render print a notice while no trusted proxy is configured. |
| Blank database status | The Blank starter's public home page (HTML and JSON API, SQLx and Turso-primary) probes the database with a one-row `User::query().first()` instead of `User::all()`, which read up to 1,000 SQLx or 10,000 Turso rows per request. Existing applications can make the same one-line change. |
| Portfolio profile | The Portfolio page shows the first profile by id instead of `Profile::find(1)`, returns `404` when none exists instead of a hard-coded placeholder person with `200`, and returns a logged `503` when a profile, project, experience or skill query fails instead of empty sections. Repository-mode `ProfileRepository::get` now returns `Result<Option<Profile>, rullst_orm::Error>` and the other repositories' `all` return `Result<Vec<_>, _>`. The seeded profile's e-mail is `hello@example.com`. Existing applications must copy the controller (and repositories) to adopt this. |
| Blog and Portfolio pages | `index_page`, `detail_page` and the Portfolio `render` take a `csp_nonce` argument from the request's `CspNonce`; style attributes became classes, the pages use system fonts and the default avatar is `/static/rullst.png`, so styling survives the production CSP. Remote avatars need a same-origin copy or a reviewed `img-src` change. |
| Generated linker configuration | `.cargo/config.toml` (mold/lld selection of the generating host) is now listed in the generated `.gitignore` and `.dockerignore`. In an existing project, add `.cargo/config.toml` to both files or delete its `-fuse-ld` flags before building in CI or Docker. |
| Build files from the 12.0 CLI | Only projects generated by the 12.0 CLI; 12.1 generators no longer write these. `.cargo/config.toml` passes the unsupported MSVC linker flag `/DEBUG:FASTLINK`: delete that `[target.x86_64-pc-windows-msvc]` block. `.gitignore` lists `/Cargo.lock`: remove the line and commit the lockfile, so builds and deployments use the versions you tested. A Dockerfile written by `--docker` or `dockerize` runs `cargo build --release`: add `--locked` once the lockfile is committed. See [Projects generated by the 12.0 CLI](#projects-generated-by-the-120-cli). |
| ERP orders and stock | `store_order` reserves stock with a conditional `UPDATE ... WHERE stock >= ?` and inserts the order in the same transaction; `add_stock` increments in SQL. Quantities outside 1–10,000, prices outside 0–1,000,000, stock outside 0–1,000,000 and names, SKUs or customer names over 255 characters (UTF-16 code units, as the forms' `maxlength` counts them) return `422`, an unknown product `404`, insufficient stock `409` and database errors `503`, instead of redirecting or rendering `0 Units`. Existing ERP applications keep the read-modify-write handlers until they copy the new controller. |
| Blog and ERP reads | Blog `index` pages through posts newest first (`?page=N`, 20 per page) and `show` queries by slug; ERP `index` pages through products (`?page=N`, 50 per page), lists the 20 newest orders and computes revenue, order count and low-stock alerts in SQL. Neither depends on `Model::all()`, which stops at the ORM's 1,000-row cap without an `ORDER BY`. Database errors now return `503` instead of an empty page or a `404`. `blog::index_page` takes a `PaginationResult<Post>` and `erp::dashboard_page` a `PaginationResult<Product>` plus a `DashboardSummary`; existing applications keep their controllers until they copy the new ones. |
| Blog and ERP page bounds | The Blog index and the ERP dashboard serve `?page=` 1–100,000 and answer a larger page with `404` instead of passing it to `paginate`, whose overflowing or out-of-range OFFSET was reported as a `503` database failure. Existing applications can add the same `MAX_PAGE` check. |
| Docker build context | The `.dockerignore` written by `--docker`/`dockerize` now also excludes `.env.*` (keeping `.env.example`), `Foundry.toml`, `*.sqlite`, `*.sqlite3`, `*.duckdb` and their journal files, so the development database and secret files no longer reach the builder stage, a remote builder or its cache. An existing `.dockerignore` is not rewritten: add these patterns to it. |
| Kubernetes Ingress | `make:k8s` now emits `ingressClassName: nginx` instead of the deprecated `kubernetes.io/ingress.class` annotation and a `spec.tls` section (`<project>-tls` Secret) for the placeholder host, so cert-manager issues a certificate. Previously generated Ingresses served the production app over plain HTTP; add a `tls` block for the real host to them. |
| Starter health probes | Every starter now merges `rullst::health::health_router()`, so the `/health` and `/ready` probes written by `make:k8s`, `deploy` (Fly, Railway, Render) and `foundry:deploy` return `200` instead of `404`, which kept Kubernetes pods unready, restarted them and failed Fly releases. Existing applications should add `.merge_axum(rullst::health::health_router())` (or the lifecycle-aware `health_router_with_lifecycle`) outside any authentication layer. |
| Health probes without the framework version | **Breaking**, from 13.0.0-alpha.6: the JSON of `/health` and `/ready` (every `rullst::health` router) no longer has `version`, the Rullst release (`"version":"13.0.0-alpha.5"`), which told any visitor which known vulnerabilities to try. `health_router()` and `health_router_with_lifecycle` answer `status`, `uptime_seconds` and `timestamp` (with the lifecycle counts on `/ready`); `health_router_with_version(app_version)` and `health_router_with_lifecycle_and_version` add only the application's `app_version`. `HealthProbeResponse` and `ReadinessProbeResponse` lose their `version` field, and `HealthProbeResponse` is `#[non_exhaustive]`, so code that reads the field or builds the struct no longer compiles. A script, dashboard or test that read `version` from a probe reads `app_version` (mount `health_router_with_version(env!("CARGO_PKG_VERSION"))`) or the framework release from the authenticated production monitor, `framework.version` of `GET /_rullst/monitor/v1` (`Server::with_monitor`). The CLI's generated deploy files only check the status code and are unchanged. `cargo rullst upgrade` reports a string `"version"` in a Rust file that names `"/health` or `"/ready`, a script line that reads `version` from `/health` or `/ready` (`V13-HEALTH-FRAMEWORK-VERSION`), and `.version` of the two payload types or a `HealthProbeResponse { .. }` literal (`V13-HEALTH-PROBE-VERSION-FIELD`). |
| Kubernetes and Buildah names | `make:k8s` and the `--buildah`/`generate:buildah` script derive their object, container, Service and image names from the package name lowercased with each run of other characters replaced by `-` (at most 55 characters), so `my_startup` or `MyApp` no longer produce manifests and tags that Kubernetes and OCI registries reject. Manifests or scripts generated for a lowercase hyphenated name are unchanged; for other names, regenerate them or rename the objects and image. |
| Pre-compressed static assets | `cargo rullst dev` deletes `static/**/*.br` and `*.zst` siblings of `html`, `css`, `js`, `json`, `svg`, `wasm`, `xml` and `txt` assets when they are not newer than their source, at startup and before each rebuild, and no longer restarts the application when only such a sibling changes. Siblings without a source file are kept. Rerun `cargo rullst build` to regenerate them; outside `dev`, rerun it after editing assets so stale siblings are not shipped. |
| Static asset caching | Files served by the standard `/static` mount no longer fall back to the production baseline's `Cache-Control: no-store`. `2xx` and `304` responses for a content-hashed name (a `.`/`-`-separated segment of 8–64 lowercase hex characters with a digit and a letter, such as `app.3f9a2c1b.css`) get `public, max-age=31536000, immutable`; other static files get `no-cache` and are revalidated with the `ETag`/`Last-Modified` that `ServeDir` already sent (`304` on a match). Missing files and dynamic responses keep `no-store`. Give an asset a new hashed name whenever its content changes, and review proxy/CDN rules that relied on `no-store` for `/static`. See [static assets](tutorials/10-static-assets-and-compression.md#step-3-cache-headers). |
| Generated release profile | New projects get `[profile.release]` with `lto = "thin"`, `codegen-units = 1` and `strip = "symbols"`; `panic` stays `unwind`. Since 13.0.0-alpha.4 they also get a `[profile.dev]` that keeps line tables for the application only ([Build times](build-times.md)). Existing manifests are not edited: copy the sections to adopt them. Release builds take longer and release backtraces lose symbol names (use `strip = "debuginfo"` to keep them). Measurements: [release defaults](resource-efficiency-roadmap.md#measured-release-defaults). |
| Generated container runtime | The `Dockerfile` written by `--docker`, `dockerize` or a first `deploy` now uses `gcr.io/distroless/cc-debian12:nonroot` for the runtime stage instead of `debian:bookworm-slim`: no shell, package manager or `HEALTHCHECK`, still UID/GID 10001 with `HOME=/app` and a writable `/app/data`. New projects only; an existing `Dockerfile` is never replaced. Probe `/health` over HTTP and run `/app/<name> db:migrate` directly instead of through a shell. |
| Interactive `new --api` | Without `--default`, `cargo rullst new <name> --api` no longer asks for a blueprint or for the build type, whose Full-Stack default discarded the flag and generated an HTML/HTMX app; it generates the Blank JSON API profile. Scripts that answered those two prompts must drop the answers. |
| CLI `new` wizard | In a terminal, `cargo rullst new` without `--default` runs a new wizard: a blueprint screen with descriptions and file-tree previews, a build-type screen (Blank only), one database list that includes *No database* for Blank (replacing the separate "need a database?" confirmation), one optional-features checklist (AI, Redis, Dockerfile, Nix flake and the storage add-ons, replacing the separate AI and Redis questions) and a review with *Create the project*, *Back* and *Cancel*; Esc goes back. An invalid project name given on the command line is refused before the first question. Scripts that typed answers into the old prompts must use flags instead. `--blueprint`, `--database`, `--no-database`, `--ai` and `--redis` no longer require `--default` and skip their questions (the `cargo_rullst::cli::Cli` parser used directly still requires it). Without an interactive terminal (or with `CI`/`TERM=dumb`) `new` without `--default` now fails immediately with a hint instead of failing at the first prompt; nothing is created. The `How to run:` block after creation became numbered `Next steps` ending on the welcome-page URL. New `--dry-run` prints the plan and writes nothing. Generated files are unchanged for the same choices. See the [CLI reference](cli_reference.md#cargo-rullst-new-name). |
| Minimal default features | Breaking (13.0.0-alpha.3): `rullst` has no default feature (it had `orm`, `drivers-all` and `queue-sqlite`) and `rullst-orm` has none (it had `drivers-all`), so `cargo add rullst` compiles no SQLx driver. A dependency that relied on those defaults now builds without the ORM, a database driver or Core's SQLite queue: code that uses `rullst::db`/`rullst::orm` stops compiling, and `Orm::init` of a driver-less `rullst-orm` returns `Error::Validation` naming the feature to enable. List what the application uses, for example `rullst = { version = "...", features = ["strict-sqlite", "queue-sqlite"] }` or `rullst-orm = { version = "...", features = ["strict-postgres"] }`; `drivers-all` keeps all three drivers. Projects generated by `cargo rullst new` already disable the defaults and list their features. `cargo rullst upgrade` reports such dependencies (`V13-RULLST-DEFAULT-FEATURES`, `V13-ORM-DEFAULT-FEATURES`). |
| Generated `rullst-orm` dependency | Projects with a SQLite, PostgreSQL, MySQL or MariaDB primary now declare `rullst-orm = { ..., default-features = false, features = ["strict-..."] }`, so the ORM's default `drivers-all` no longer adds the other SQLx drivers (and the bundled SQLite C library) to a single-backend build. Existing projects can add `default-features = false` to that line; code that relied on another driver through it must enable that driver explicitly. Since 13.0.0-alpha.3 `rullst-orm` has no default driver at all (see Minimal default features). |
| ORM adapter aggregate features | The `orm-polyglot` feature of `rullst` and the `polyglot` feature of `rullst-orm` were removed. They enabled every optional storage adapter at once, including DuckDB's bundled C++ build, which made the first build much slower. Cargo now refuses a manifest that names them: replace `orm-polyglot` with the adapters you use (`orm-turso`, `orm-surrealdb`), or `polyglot` with `turso` or `surrealdb` (13.0.0-alpha.5 removed the MongoDB, DuckDB and Qdrant adapters: see MongoDB and DuckDB adapters removed and Qdrant adapter removed). Each adapter feature is unchanged, and `--all-features` builds are not affected. `cargo rullst upgrade` reports a dependency or `[features]` entry that still names them. |
| Omni and offline sync removed | 13.0 removes `cargo rullst make:omni`, `cargo rullst omni` (including `omni android --release`) and the native-only `offline-sync` feature with `rullst::offline_sync`; the Tauri shells exposed no native API, so an installed Progressive Web App gives the same result. Run `cargo rullst make:pwa` to make the application installable, add `--android --host <host> --package-id <id>` for a Google Play package (Trusted Web Activity built with Bubblewrap, with `/.well-known/assetlinks.json` from `rullst::pwa::AssetLinks`), and package the same site for the Microsoft Store with PWABuilder ([PWA guide](tutorials/43-progressive-web-apps.md)). An existing `omni-app/` keeps building with its own Tauri toolchain but receives no further fixes; retire it once the PWA replaces it. Remove `offline-sync` from `rullst`/`rullst-core` features (Cargo refuses it) and queue browser writes in IndexedDB with idempotency keys, keeping the server authoritative. `cargo rullst upgrade` reports an Omni shell or a script that runs the removed commands (`V13-OMNI-REMOVED`) and a manifest that enables the feature (`V13-OFFLINE-SYNC-REMOVED`). |
| Starter page language | The Blank starter renders with `render_page_with_lang(&htmx, "en", ...)` and the ERP page declares `<html lang="en">`, matching their English copy; `render_page` and the earlier ERP page declared `pt-BR`. Existing applications can make the same one-line changes. |
| Repository examples | The blog showcase selects its database like `Server` and Artisan (`DATABASE_URL`, `.env`, then `Rullst.toml`, now `sqlite://blog.db?mode=rwc`) and should be started from `examples/blog`. `Post` uses fail-closed `tenant_column` with the request's `TenantContext`, and `/posts/repository` lists only the selected tenant. Its Nexus registration now declares `nexus_tenant_column`, so `/nexus` lists, searches, creates and changes posts only in the request tenant (another tenant's record is `404`) and hides `tenant_id`, which a form can no longer submit (`422`). `/pricing`, `/billing` and `/checkout` read provider credential presence (process environment, then `.env`) once at start-up instead of re-reading `.env` on every request, so a credential added later appears after a restart. Stories are bounded (120/4,000 characters, 100 per tenant, 64 KiB forms; 422, 403 or 413), listings show the newest 20, startup seeding no longer deletes posts that resemble old seeds, and pages render under the unrelaxed production CSP with same-origin assets, and the `/omni` guide page was removed with Omni. The non-working Wasm island page, the Tauri 1.5 shell and the Dioxus `omni-app` were removed; use `cargo rullst make:island`/`make:pwa`. In the SaaS example, note bodies with control characters receive 422 instead of 503, and `membership.py` rejects tenants made only of dots. |
| Windows paths in CLI and console output | Generator refusals (`make:k8s`, `dockerize`, `introspect` and the other no-clobber outputs), `audit` IDOR, unsafe-code and listener findings (and the compliance report built from them) and the development panic console now name files with `/` separators on Windows as well (`k8s/deployment.yaml`, not `k8s\deployment.yaml`). Adjust scripts that matched the backslash spelling. |
| Consumer scaffolds under symlinked directories | `make:age-gate` and `make:privacy` now inspect only the entries below the project directory for symlinks, so a project reached through a symlinked parent (macOS `/var` → `/private/var`, a Windows junction) is accepted. A symlink inside the project is still refused, as is a planned path outside it. |
| Core HSTS default | From 13.0.0-alpha.2 the staging and production header baseline sends `Strict-Transport-Security: max-age=31536000; includeSubDomains` instead of `max-age=63072000; includeSubDomains; preload`, and `rullst_security::SecureHeadersConfig::default()` uses the same value. `preload` consents to the browsers' preload list, so it is now opt-in: set `[security]` `hsts_preload = true` (with `hsts_max_age_seconds` of at least `31536000` and `hsts_include_subdomains = true`, or the server refuses to start) to keep sending it. `hsts_max_age_seconds = 63072000` restores the two-year max-age. |
| Artisan and `.env` | From 13.0.0-alpha.2 `db:migrate`, `db:rollback`, `db:status`, `db:seed` and `studio` (through `rullst::artisan!`, `check_and_run_artisan` or `Server::run`) no longer load `.env` into the process environment, matching `Server`. `DATABASE_URL` is still read from `.env`. A migration or seeder that called `std::env::var` for a value that only `.env` defines must call `rullst::config::project_setting` instead, which reads the process environment and then `./.env`. |
| Core WAF in development | From 13.0.0-alpha.2 `Server` in development (and `apply_security_baseline` with `Environment::Development`) runs the WAF rules in report-only mode: no request is refused, but each one staging and production would refuse logs a `warn` event (target `rullst::security::waf`) with the rule and path, and textual request bodies are buffered (bodies over 1 MiB are replayed in full). The new `[security]` `waf_body_exempt_paths` exempts the bodies of exact paths from inspection in every environment. |
| CSRF token on static-looking paths | From 13.0.0-alpha.2 a `GET` or `HEAD` for a path such as `/report.json` or `/static/page` receives `CsrfToken` when the browser sends a valid `rullst_csrf` cookie; it still never mints a token or sets the cookie there. From 13.0.0-alpha.6 only static files (`/static/page`) keep that rule; see CSRF static files by path. |
| Multipart CSRF refusal | From 13.0.0-alpha.2 a `multipart/form-data` request without a `_token` field the CSRF middleware can read (its first `_token` must end within the first 64 KiB, so before any file input) is still refused with `403`, but the body is `Missing CSRF token: a multipart/form-data form must send its _token field before any file field (the CSRF check reads only the first 64 KiB of the body), or send the X-CSRF-Token header` instead of `Invalid or missing CSRF token`. A readable but wrong token keeps the old text. Update tests or clients that compare that body. Forms read with the new `rullst::uploads::Multipart` get the same refusal in development; see [form uploads](form-uploads.md#csrf). |
| Secure cookies over HTTPS | From 13.0.0-alpha.2 the `rullst_csrf` cookie, and every `rullst_*` cookie (such as `rullst_session`) passing through `Server`'s security baseline, carries `Secure` in any environment when the request arrived over HTTPS: an `https` request URI, or `X-Forwarded-Proto: https` from a proxy listed in `[security] trusted_proxies` with `trust_forwarded_proto = true`. Staging and production already set it. A development or test deployment reached over HTTPS no longer needs `RULLST_ENV=staging` for this, and its browser then sends those cookies only over HTTPS. |
| CSRF cookie on cacheable responses | From 13.0.0-alpha.2 a `GET` or `HEAD` response that shared caches may store (its `Cache-Control` has `public` or `s-maxage` and neither `private` nor `no-store`) no longer sets the `rullst_csrf` cookie, so a cache cannot hand one visitor's token to another. A page that renders a form must not be publicly cacheable; give it `private` or no cache policy. The new `rullst::cache_control::public`/`private` layers label dynamic routes, such as downloads and feeds, that may be cached. |
| CSRF static files by path | **Breaking**, from 13.0.0-alpha.6: the CSRF middleware decides which `GET` and `HEAD` requests are static files, which never mint a token or set the `rullst_csrf` cookie, by the new `[security]` settings instead of the file extension: a path below `csrf_static_prefixes` (default `["/static/", "/.well-known/"]`) or equal to one of `csrf_static_paths` (default `["/favicon.ico", "/robots.txt", "/sitemap.xml", "/manifest.webmanifest", "/sw.js"]`). Until 13.0.0-alpha.5 any path ending in `.txt`, `.xml`, `.ico`, `.json`, `.css`, `.js`, `.png`, `.jpg`, `.jpeg`, `.svg`, `.webp` or `.wasm` also counted, so a dynamic page such as `/report.json` had no `CsrfToken` on a first visit (its `Extension<CsrfToken>` failed with `500`); it now gets one. An application that serves files elsewhere (for example `nest_service("/assets", ServeDir::new("assets"))`) now sets the cookie on their responses for a visitor who has none, unless the response is publicly cacheable; list the prefix with the defaults it keeps, `csrf_static_prefixes = ["/static/", "/.well-known/", "/assets/"]`, or call `SecurityConfig::with_csrf_static_prefix`/`with_csrf_static_path` where it builds a `SecurityConfig`. A list in `Rullst.toml` replaces its default; a prefix must start and end with `/`, and `/`, wildcards, route parameters, dot segments and duplicates make the server refuse to start. Verification of `POST`, `PUT`, `PATCH` and `DELETE` is unchanged. Projects generated by the CLI serve their files under `/static/` and need no change. `cargo rullst upgrade` reports `nest_service` and `route_service` calls at other paths in files that name `ServeDir` or `ServeFile`, and `GET` routes outside them that serve files or whose path ends in one of those extensions, unless the lists of the project's `Rullst.toml` cover them (`V13-CSRF-STATIC-PREFIXES`). |
| CSRF token masked per response | **Breaking**, from 13.0.0-alpha.6: `CsrfToken::as_str()` returns the `rullst_csrf` cookie's token masked for the request, `mask \|\| (token XOR mask)` in URL-safe base64 with a fresh random mask from a CSPRNG (a ChaCha12 generator per thread, seeded and reseeded from the operating system; 86 characters for the 32-character token the middleware mints), instead of the cookie value, so a compressed page never repeats the secret (BREACH). The middleware accepts that value and the cookie value itself in `_token` and `X-CSRF-Token`, compared in constant time, so forms, htmx headers and clients that read the cookie keep working, and the cookie is unchanged. Code or tests that compare the embedded value with the cookie, or expect 32 characters, must change: submit the page's value and check that it is accepted (`cargo rullst upgrade` reports the comparisons, `V13-CSRF-TOKEN-COMPARED`). This includes browser and smoke tests: a Playwright or Python script that checks the form's `_token` against the `rullst_csrf` cookie now fails at sign-in, so assert instead that the token is present and differs from the cookie (the rule also reads JavaScript, TypeScript and Python files), and run the application's browser tests before merging an upgrade, because `cargo test` does not run them. Code that reads the cookie to render a form (the `get_csrf_token` helper that `make:auth`, the SaaS starter and `make:oauth` generated before alpha.6) still works but embeds the raw token in every response; pass the value through the new `rullst::security::mask_csrf_token`, as new projects do. A multipart `_token` field may now be up to 342 bytes (was 128). |
| Compressed pages in the generated Caddyfile | From 13.0.0-alpha.6 the `Caddyfile` that `cargo rullst deploy` writes compresses pages and other application responses with `encode zstd gzip`; static files keep their pre-compressed `.br`/`.zst` siblings, which Caddy passes through. An existing `Caddyfile` is not changed and keeps pages uncompressed. To compress them, first make sure pages embed only masked CSRF tokens (`CsrfToken::as_str()` or `mask_csrf_token`) and no other secret next to text from the request, then add `encode zstd gzip` to the site block. |
| Connect mock credentials | From 13.0.0-alpha.3, outside `rullst-connect`'s own unit tests, empty or `mock_*` provider credentials need the `mock` feature (`oauth-mock` on the `rullst` facade). Without it `try_new`, `Connect::driver` and `OidcProvider::discover` return `ConnectError::InvalidConfiguration { field: "credentials", .. }` instead of building a provider whose code exchange later failed with `ConnectError::Offline`, and the deprecated `new` constructors returned a disabled provider (`CredentialMode::Invalid`, redirect `about:blank`) until 13.0.0-alpha.6 removed them. Set real credentials, build the provider only when they are configured, or enable the feature in development and test builds. |
| Connect mock authorization URL | From 13.0.0-alpha.3 a provider in mock mode returns the configured `redirect_url` with `code=mock_authorization_code`, the `state` and any PKCE challenge, instead of `https://example.invalid/rullst-connect/mock?provider=...`, which a browser could not open. Code that matched the old URL, or that redirected to its own callback to work around it, can follow the returned URL directly. |
| Account mail language and product name | From 13.0.0-alpha.3 the password controller generated for SaaS, LMS and `cargo rullst auth` projects writes account emails in the request's language (the `rullst::i18n` `Locale` when the router has `LOCALES.layer()`, else `Accept-Language`, matched to English, Brazilian Portuguese or Spanish, else `DEFAULT_MAIL_LOCALE`) instead of always `MailLocale::En`, and names the product `APP_NAME` (environment, then `.env`) before the `APPLICATION_NAME` constant. Existing projects are not changed; to adopt it, pass a `MailLocale` from `MailLocale::from_preference` to `AccountMail::new` in `send_account_mail`. |
| Production log defaults | From 13.0.0-alpha.3, in staging and production `Server` no longer prints `[HTTP]` lines for `/health` and `/ready` requests that answer below 400 (failing probes still appear); set `RULLST_LOG_HEALTH_PROBES=true` (process environment or `.env`) to restore them, and note that an invalid value now stops startup. Without `RUST_LOG`, the default tracing filter is `info,sqlx=warn` instead of `info`, which drops SQLx's own INFO events such as `acquired connection`; set `RUST_LOG=info` (or `info,sqlx=info`) to keep the previous output. |
| Security baseline in development | **Breaking**, from 13.0.0-alpha.6: `Server` applies the CSRF check and the secure headers in every environment, development and test included, and the hot-reload server of `cargo rullst dev` wraps each router generation in the same baseline (until 13.0.0-alpha.5 only staging and production had them, and hot reload had no baseline). A development `POST`, `PUT`, `PATCH` or `DELETE` without the double-submit token is now refused with `403`, also in an application whose router never added `csrf_middleware` (the API starter, a custom router); send the token as in production (`X-CSRF-Token` with the `rullst_csrf` cookie, or a `_token` field), or list the route as a machine endpoint (`Server::with_machine_endpoints`) or a signed webhook. Pages get the secure headers and `CspNonce`/`CsrfToken` in development too; `Strict-Transport-Security` is sent outside staging and production only over HTTPS, and the CSRF cookie carries `Secure` over HTTPS as before. The WAF still only reports in development. `apply_security_baseline` behaves the same way for `Environment::Development` and `Environment::Test`. New projects no longer add `csrf_middleware` and `headers_middleware` to their router; an existing router keeps working with them, but pays for both twice (`V13-ROUTER-BASELINE-LAYERS`). A test that calls `router()` directly wraps it in `rullst::security::apply_security_baseline`, as the generated `src/security_tests.rs` does. |
| Core CSP without a nonce outside HTML | **Breaking**, from 13.0.0-alpha.6: the `Content-Security-Policy` that the Core baseline (`headers_middleware`, and `Server` in staging and production) adds carries the request's `'nonce-…'` only on a response that can be an HTML document: `Content-Type` `text/html` or `application/xhtml+xml`, or no `Content-Type`. JSON, plain-text, image and other responses get the policy without a nonce (the configured `csp` when it has no `{NONCE}`, otherwise `default-src 'self'; …; script-src 'self'; style-src 'self'; …`), which is stricter. `Extension<CspNonce>` is unchanged. A page served with another `Content-Type` loses its nonce-carrying inline scripts and styles; serve it as `text/html`. A test that expects `'nonce-` on a non-HTML response checks an HTML one instead. |
| Access log writer | **Breaking**, from 13.0.0-alpha.6: `Server` no longer writes each `[HTTP]` access-log line to stdout from the request; a background thread writes the queued lines in batches, so a line appears up to a few milliseconds after its response, and lines no longer interleave with other stdout output in request order. When stdout cannot keep up (a slow pipe or log driver) the queue (8192 lines, 2 MiB) fills and further lines are dropped instead of slowing every request, and the next batch writes `[HTTP] access log: N lines dropped because stdout did not keep up`; a graceful shutdown waits up to one second for queued lines, while a killed process loses them. A test that reads the line right after the response, or kills the server at once, waits for the line or stops the server gracefully. `RULLST_ACCESS_LOG` (`on`, `off`, `errors` or `1/N`) chooses which requests are written; an invalid value stops startup with `ServerError::Configuration`. |
| Connect GitHub email | From 13.0.0-alpha.3 `GithubProvider` also calls `GET /user/emails` after `GET /user`: `ConnectUser::email` is the address GitHub marks `primary` (which may differ from the public profile address) and `email_verified` is that entry's `verified` flag (`Some(true)` or `Some(false)`) instead of always `None`. When the call fails (for example a token without the `user:email` scope) or lists no primary address, `email` stays the public profile address and `email_verified` stays `None`. Code that linked or created accounts on the GitHub email should now require `email_verified == Some(true)`; transports that answered every GET with the `/user` body keep the old result. `cargo rullst upgrade` reports `GithubProvider` and `Connect::driver("github", ...)` (`V13-CONNECT-GITHUB-EMAIL`). |
| Account mail link lifetime | From 13.0.0-alpha.3 `AccountEvent::PasswordReset` accepts a remaining lifetime of 1–1440 minutes (24 hours) instead of 1–30; the verification and email-change links keep 1–30. Every account link now states whole hours as hours ("This link expires in 2 hours.", "1 hora") and one minute in the singular ("1 minute"); other values are unchanged ("30 minutes"). |
| Generated reset link lifetime | From 13.0.0-alpha.3 new SaaS, LMS and `cargo rullst auth` projects bound `RESET_TOKEN_LIFETIME_MINUTES` (`src/models/password_reset.rs`) to 10–1440 with a compile-time assertion, and the forgot-password answer states that value instead of a hard-coded "30 minutes". In an alpha.2 project a value above 30 failed at send time (`AccountMail` refused it, so no email went out) and the answer still said 30 minutes: to change the lifetime, copy `reset_requested_notice` and `lifetime_words` from a new project's `password_controller.rs` and the assertion from its `password_reset.rs`. |
| CLI deploy targets removed | **Breaking**, from 13.0.0-alpha.4: `cargo rullst deploy` no longer writes `fly.toml`, `railway.json` or `render.yaml` or runs `flyctl`/`railway`; `--platform fly\|railway\|render` fails before writing anything. It writes, when absent, the Dockerfile (with its dependency-cache stage), `compose.yaml` (the app and Caddy with automatic HTTPS; read-only root filesystems, every capability dropped except Caddy's `NET_BIND_SERVICE`, no new privileges, a `/health` check; works with `docker compose` and `podman compose`) and the `Caddyfile` (it checks the app's `/health` every 5 seconds and holds requests for up to 15 seconds while the app restarts), and trusts Caddy in `Rullst.toml` as `deploy --platform vps` did; `--platform vps` is still accepted. `compose.yaml` replaces `docker-compose.prod.yml`, which stays yours. It refuses a `Cargo.toml` package name that is not a valid Cargo name. Provider files you already have keep working with the provider's CLI; other targets are in [Advanced deployment](advanced-deployment.md). `cargo rullst upgrade` reports `fly.toml`, `render.yaml`, `railway.json`, `railway.toml` and scripts that run the removed targets (`V13-DEPLOY-TARGETS-REMOVED`), and from 13.0.0-alpha.5 a `Caddyfile` that proxies to `app:3000` without those health checks (`V13-DEPLOY-CADDY-HEALTH`). For library users, `cargo_rullst::blueprints::deploy::{FLY_TOML, RAILWAY_JSON, RENDER_YAML, DOCKER_COMPOSE_PROD}` were removed (`COMPOSE_YAML` is new). |
| SQLite database in the deployed image | From 13.0.0-alpha.4, the `Dockerfile` that `cargo rullst deploy` and `cargo rullst dockerize` write for a project whose `Rullst.toml` `[database] url` (or, without one, `.env.example` `DATABASE_URL`) is SQLite sets `ENV DATABASE_URL=sqlite:///app/data/rullst.db?mode=rwc`, as `new --docker` already did, so the database lives in the `/app/data` volume. Earlier `dockerize` and `deploy --platform vps` left it out: the starters' relative `sqlite://db.sqlite` then pointed into the image's read-only `/app`, and the app stopped at startup under a read-only root filesystem. An existing `Dockerfile` is kept, and `deploy` warns when it lacks the line: add it to the last stage, or set `DATABASE_URL` in `.env.production`. From 13.0.0-alpha.5, `cargo rullst upgrade` reports such a `Dockerfile` (`V13-DEPLOY-SQLITE-URL`). |
| CLI Foundry, Nix, Buildah and gRPC generators removed | **Breaking**, from 13.0.0-alpha.4: `cargo rullst foundry:init`, `foundry:deploy`, `nixify`, `generate:buildah`, `make:grpc` and the `new --nix` and `new --buildah` flags were removed, with the wizard's "Nix flake" choice. Files they generated stay yours and are no longer regenerated; [Advanced deployment](advanced-deployment.md) shows Nix, Buildah, Podman Quadlet and Kubernetes setups, and gRPC code keeps working with your own `tonic`/`tonic-build` setup. `cargo rullst upgrade` reports `Foundry.toml`, a `flake.nix` written by `nixify`, `build_buildah.sh`, `src/grpc/mod.rs` and scripts that run these commands (`V13-DEPLOY-GENERATORS-REMOVED`). For library users, `cargo_rullst::cli::Commands::{FoundryInit, FoundryDeploy, GenerateBuildah, Nixify, MakeGrpc}` and the `buildah`/`nix` fields of `Commands::New` and `ProjectScaffoldOptions` were removed, with the `generators::foundry` and `generators::grpc` modules, `generators::project::{generate_buildah_script, generate_nix_files}` and the deprecated `generators::project::create_new_project`. |
| CLI self-update removed | **Breaking**, from 13.0.0-alpha.4: the CLI no longer downloads, verifies or replaces its own binary. `cargo rullst update check`, `update verify`, `update stage` and `update install review\|apply\|recover` were removed, and `update guided` lost `--scope`, `--root`, `--allow-major` and `--prerelease` (it now runs only the project flow, for a `--to` in the CLI's major). Install or update the CLI with `cargo install cargo-rullst --version =<version> --locked`; the native executables stay attached to each GitHub release for manual verification. At most once a day, in an interactive terminal, the CLI prints that command when crates.io has a newer release of its major (a newer prerelease too when the CLI is a prerelease); `RULLST_DISABLE_UPDATE_CHECK`, `CARGO_NET_OFFLINE`, `CI` and non-terminal streams silence it. `update project prepare\|verify\|review\|apply\|recover` are unchanged. `cargo rullst upgrade` reports scripts and workflows that run the removed commands (`V13-CLI-SELF-UPDATE-REMOVED`). |
| CLI `ai` removed, `footprint` renamed `green` | **Breaking**, from 13.0.0-alpha.4: `cargo rullst ai` (the terminal assistant of the earlier 13.0 prereleases, with `ai connect`, `ai fix`, `ai review` and `ai upgrade`) was removed; `cargo rullst ai …` now prints what replaces it and exits with status 1. Use your editor's or terminal's AI assistant with the project's `AGENTS.md` and `.llms.txt` (`cargo rullst generate:ai-context` writes and checks them) and the published [`llms.txt`](https://rullst.github.io/Rullst/llms.txt). Keys saved by `ai connect` stay in `~/.config/rullst/credentials.toml` (`$XDG_CONFIG_HOME/rullst/`, or `%APPDATA%\rullst\` on Windows) and its git checkpoints under `refs/rullst/ai-checkpoints/` until you delete them. The `rullst-ai` crate is unchanged. `cargo rullst footprint` is now `cargo rullst green`, an Experimental command of the same `cargo-rullst` package (no separate install): it reports only measured figures (binary and `--image` size, idle RSS, `Cargo.lock` dependency count and, with `--bench`, CPU time per request) and an SCI estimate labelled `estimate` from your `--cpu-watts` and `--grid-intensity`; it drops requests/s, latency, peak RSS and RAPL energy, and its JSON is `rullst.green.v1` instead of `rullst.cli-footprint.v1`. 13.0.0-alpha.5 renamed it `cargo rullst footprint` again, with the same flags and the JSON `rullst.footprint.v1` (CLI `green` renamed `footprint` row). `cargo rullst upgrade` reports scripts, workflows, Makefiles and justfiles that run `rullst ai` or `rullst footprint` (`V13-CLI-AI-REMOVED`). See [resource figures for an app](footprint.md). |
| CLI `green` renamed `footprint` | **Breaking**, from 13.0.0-alpha.5: `cargo rullst green` is `cargo rullst footprint`, without an alias, so `cargo rullst green` now fails as an unknown command (exit status 2). "Green" read as an environmental claim; the command measures resources and estimates SCI from your figures, and its report is a measurement and an estimate, not a certification or an environmental claim (an application that publishes the numbers is responsible for how it words them). The flags are unchanged and the JSON schema is `rullst.footprint.v1` instead of `rullst.green.v1`, with the same keys plus `page_weight`, the benchmark's `accept_encoding`, `content_encodings`, `response_bytes` and `bytes_per_request`, and the SCI's `network_method`, `cpu_energy_kwh`, `network_energy_kwh`, `inputs.network_kwh_per_gb` and `inputs.response_bytes`; `notes` is a list of five. New: `--page-weight` (a page's first-visit and repeat-visit bytes and requests, and its third-party origins, listed and never fetched) and `--network-kwh-per-gb` (a network term in the SCI estimate's energy). Idle memory and CPU time are measured on macOS and Windows too, and with `--url` the listening process is found there as well. Benchmark requests now send `Accept-Encoding: zstd, br, gzip`, so an app that compresses its responses spends CPU on compression it did not spend under alpha.4: compare CPU per request only between runs of the same release. The book page moved from `green.html` to `footprint.html` (the old address redirects). `cargo rullst upgrade` reports scripts, CI configuration, container files, Makefiles, justfiles and documentation that run `cargo rullst green` or read `rullst.green.v1` (`V13-CLI-GREEN-RENAMED`). |
| Core error console assistant panel | From 13.0.0-alpha.4 the development error page's "Fix with cargo rullst ai" panel (`cargo rullst ai fix <error-id>`) is an "Ask your AI assistant" panel: a read-only prompt to copy into your editor's or terminal's assistant, with the error message, its location, the first five project stack frames and the request method and path (no query string, headers, cookies or body), a copy button that only the page's nonce-carrying script shows, and, when `Server` records the error, the path `/_rullst/errors/{id}` of its JSON context. The retired `POST /_rullst/autofix` still answers loopback peers `410 Gone` with `success: false` and never edits files, but its message points to that panel and its `command` field is replaced by `context_url: "/_rullst/errors/<error-id>"`; a client that read `command` must read `context_url`. `catch_panic_middleware` records a panic only inside `Server`'s debug Development stack, which serves `/_rullst/errors/{id}`; the hot-reload router and an application's own router no longer record panics that nothing serves. No 12.x API changes. |
| CLI starters moved to the examples | **Breaking**, from 13.0.0-alpha.4: `cargo rullst new` offers three starters: Blank, API (`--blueprint api`, the same as `--api`) and SaaS. The LMS, Blog, Portfolio and ERP blueprints were removed: the wizard no longer lists them or asks a separate web/API question, and `--blueprint lms\|blog\|portfolio\|erp` fails before writing anything with a report naming the example and its GitHub URL (exit status 1). LMS, ERP and Portfolio are complete applications in the repository's `examples/lms`, `examples/erp` and `examples/portfolio`, tested in its workspace (13.0.0-alpha.5 removed the ERP and Portfolio examples; see ERP and Portfolio examples removed); the blog showcase is `examples/blog`. Copy one to start from it. Applications generated earlier from these blueprints keep working: their code is theirs, so no upgrade rule reports it; from 13.0.0-alpha.5, `cargo rullst upgrade` reports scripts that pass a removed `--blueprint` (`V13-CLI-BLUEPRINTS-REMOVED`). Library users of the `cargo_rullst` crate: the `blueprints::{lms, blog, portfolio, erp}` modules and `LMS_BLUEPRINT_ID`, `BLOG_BLUEPRINT_ID`, `PORTFOLIO_BLUEPRINT_ID` and `ERP_BLUEPRINT_ID` were removed (IDs 1, 3, 4 and 5 are never reused), and `BlueprintChoice::id()` became `starter()`, which returns the moved example (`MovedBlueprint`) as its error. |
| ORM derive dependencies | From 13.0.0-alpha.4 the code that `#[derive(Orm)]` generates reaches `tracing` and `tokio` through `rullst_orm`, so a crate that derives a model needs only `rullst-orm` (or the `rullst` facade with `orm`); the derive also implements `FromRow` (see ORM `FromRow` and SQLx macros). Earlier releases failed to compile (E0433, "cannot find `tracing`") unless the application declared `tracing` and `tokio` itself. The `rullst.orm.query` spans keep their name, target, level and fields. A `tracing` or `tokio` dependency declared only for the derive can be removed; keep it where your own code uses it. Projects generated by `cargo rullst new` still declare `tracing`: the Blank starter's database status logs with `tracing::warn!`. No API changes. |
| ORM `FromRow` and SQLx macros | **Breaking**, from 13.0.0-alpha.4: `#[derive(Orm)]` implements SQLx's `FromRow` for the model itself, generic over the row type like SQLx's derive, with the same meaning for the options a model accepts (field `#[sqlx(skip)]`, `#[sqlx(default)]`, `#[sqlx(json)]`, `#[sqlx(json(nullable))]` and struct-level `#[sqlx(default)]`; relation fields are never read and start from `Default::default()`). `rullst-orm` and `rullst-core` no longer enable SQLx's `macros` feature, and no Rullst crate derives SQLx traits, so an application builds without `sqlx-macros` and without a second, build-host copy of SQLx and its SQLite driver; a generated starter needs no change to its `sqlx` dependency. A model that also derives `FromRow` no longer compiles: unless the application enables SQLx's macros itself, `rullst::db::FromRow` and `rullst_orm::FromRow` are now only the trait ("expected derive macro, found trait"), and with them enabled any `FromRow` derive is a second implementation (E0119). Remove `FromRow` from the model's derive list and from the `use` line that imports it. A model that keeps its own `FromRow` (hand-written, or SQLx's derive) declares the new `#[orm(custom_from_row)]`. Structs that are not models, `sqlx::Type`/`Encode`/`Decode` derives and `sqlx::query!` and the other SQLx macros need SQLx's `derive` or `macros` feature on the application's own `sqlx` dependency, for example `sqlx = { version = "0.9", default-features = false, features = ["derive"] }`, which builds `sqlx-macros` again. `cargo rullst upgrade` locates models deriving both (`V13-ORM-FROM-ROW`) and SQLx macros that no manifest enables (`V13-SQLX-MACROS`). |
| Nexus AI assistant feature | From 13.0.0-alpha.4 the Nexus AI assistant (`/nexus/chat`, `/nexus/chat/query`) is the `ai` feature of `rullst-nexus`, on by default for the crate, and the new `nexus-ai` feature of the `rullst` facade, whose `nexus` feature no longer enables it, so Nexus builds without `rullst-ai`. Without it the panel shows no assistant link, both routes answer `404 Not Found` with a notice naming the feature (behind the same access policy), the security and telemetry pages report the assistant as not enabled, and `detect_ai_provider()` returns `(false, "AI assistant not enabled in this build")`; the public handlers keep their signatures and render that notice. With the feature, routes and behaviour are unchanged. An application that uses the assistant adds `nexus-ai` (`rullst-nexus` users without default features add `ai`); `cargo rullst new` enables it when the SaaS starter is created with AI. `cargo rullst upgrade` reviews Nexus dependencies without it (`V13-NEXUS-AI-FEATURE`). No API changes. |
| Generated starter dependencies | From 13.0.0-alpha.4 `cargo rullst new` no longer lists `tracing-subscriber`, which no generated code used (Rullst sets up logging with its own copy), and the SaaS starter lists `nexus-ai` only when AI is chosen. An existing project whose code does not use `tracing_subscriber` can remove the dependency; nothing else changes. |
| TLS crypto provider | From 13.0.0-alpha.4 every TLS connection Rullst makes uses aws-lc-rs as the rustls crypto provider; ring remains only the primitives library (HMAC, digests, randomness, signatures) of the crates that use it directly. The SQLx dependencies of the framework crates, the examples and newly generated projects use `tls-rustls-aws-lc-rs` instead of `tls-rustls` (ring) or `tls-rustls-ring`, `orm-mongodb` uses MongoDB's `rustls-tls-aws-lc`, `mail-smtp` uses lettre's `aws-lc-rs`, and the Redis Streams adapter installs aws-lc-rs instead of ring as the rustls process default when none is installed (ORM Redis connections now do the same over TLS). `Server` start-up (with Core's `orm`, `storage-s3` or `telemetry` feature), the OTLP exporter and the `rullst-studio` binary also install aws-lc-rs as the process default when none is installed, so reqwest, lettre and Redis no longer depend on which component initialised rustls first; a provider the application installs first is kept. No API changes. An application whose own `sqlx` dependency lists `tls-rustls` (as projects generated earlier do) or `tls-rustls-ring` keeps SQLx on ring, because SQLx prefers ring when any crate enables it: change the feature to `tls-rustls-aws-lc-rs`. `cargo rullst upgrade` reviews such a dependency (`V13-SQLX-TLS-RING`). `tls-rustls-ring-native-roots` also keeps SQLx on ring, with the operating system's roots; SQLx 0.9 has no aws-lc-rs feature that trusts them, so either switch to `tls-rustls-aws-lc-rs`, which trusts the bundled WebPKI roots (pass a private CA with the connection's `sslrootcert` or `ssl-ca` option), or keep native roots and record why. From 13.0.0-alpha.5, `cargo rullst upgrade` reviews that feature too (`V13-SQLX-TLS-NATIVE-ROOTS`). See [cryptography providers](security-architecture.md#cryptography-providers). |
| TLS stack of SQLite-only builds | From 13.0.0-alpha.6 a feature selection that makes no TLS connection compiles no TLS stack: `rullst-orm` enables SQLx's `tls-rustls-aws-lc-rs` only with its PostgreSQL and MySQL drivers (`strict-postgres`, `strict-mysql`, `drivers-all`, `pgvector`), Core's `orm` and `strict-sqlite` no longer build rustls, and Studio builds `rullst-capital` and its HTTPS client only with its new `capital` feature (on by default in `rullst-studio`; the facade's `capital` enables it), so the Blank and API starters with SQLite, and the Blank starter without a database, compile no rustls, aws-lc-rs or webpki roots. `Server` start-up still installs aws-lc-rs as the rustls process default wherever TLS is used: Core's new `tls` feature does it, and every feature that makes TLS connections enables it (PostgreSQL, MySQL, Redis, Turso, HTTPS clients such as AI, Capital, Mail and OAuth). New SQLite projects generate `sqlx` without `tls-rustls-aws-lc-rs`. No API changes. A project generated earlier keeps its TLS stack until it removes `tls-rustls-aws-lc-rs` from a SQLite-only `sqlx` dependency. An application with `studio` but without `capital` gets a notice on `/studio/capital` instead of the revenue dashboard, a 404 on `/api/revenue` and no `rullst::studio::revenue_dashboard`: enable `capital` to keep them. An application whose own code makes rustls connections and relied on `orm` installing aws-lc-rs as the process default enables the facade's `tls` feature, and one whose own `sqlx` dependency adds PostgreSQL or MySQL without a TLS feature beside `strict-sqlite` adds `tls-rustls-aws-lc-rs` to it. See [cryptography providers](security-architecture.md#cryptography-providers). |
| Dependency majors: `ed25519-dalek` 3, `jsonwebtoken` 12, `jsonschema` 0.61 | From 13.0.0-alpha.6. `rullst-iot`, `rullst-connect` (its `axum` feature, which the facade's `oauth` features enable) and `cargo-rullst` use `ed25519-dalek` 3 instead of 2; keys, signatures and the bytes `iot:sign` writes are unchanged. An application that declares `ed25519-dalek` 2, for example to turn on the precomputed tables of `fast` through feature unification, now builds a second copy and leaves Rullst's tables off: declare `ed25519-dalek = { version = "3", default-features = false, features = ["fast"] }` (`V13-ED25519-DALEK-3` reports a 2.x requirement in a workspace that builds Rullst's copy). `rullst-connect` and `rullst-auth` (`jwt`) use `jsonwebtoken` 12, whose `EncodingKey::from_secret` and `DecodingKey::from_secret` return a `Result` (an empty key is refused); `cargo rullst make:cors-jwt` middleware generated earlier keeps the `jsonwebtoken` 11 its project declares, and moving it to 12 takes those two changes (`V13-JSONWEBTOKEN-12` reports the calls while a manifest declares `jsonwebtoken` 11 or earlier). `rullst-security` pins `jsonschema` `=0.61.2`, so `JsonSchemaPolicy` answers `422` to some bodies that 0.60 accepted: `.` in `pattern` and `patternProperties` no longer matches `\r`, U+2028 or U+2029, and `date-time`, `date` and `time` values with a `+`, `,`, `-`, `.` or `/` where a digit belongs are refused; no rule locates the bodies a client sends. |
| CLI `auth` on database starters | From 13.0.0-alpha.4, `cargo rullst auth` works in a fresh Blank or API starter with SQLite, PostgreSQL, MySQL or MariaDB, before or after its first `db:migrate`. alpha.3 refused with "refusing to add a second users table migration" because the starter's `m20260601000000_create_users_table.rs` already creates `users`. While that migration is unchanged, the command now keeps it and writes `m<timestamp>_add_account_columns_to_users_table.rs`, which adds `email`, `password_hash`, `oauth_provider`, `oauth_id`, `is_admin` and `session_epoch` and the unique index `users_email_unique`, and gives existing rows the placeholder email `user-<id>@no-email.invalid` and no password; it also replaces the starter's unchanged two-field `User` in `src/main.rs`/`src/lib.rs` with `pub use crate::models::user::User;`. A changed or unknown users migration is still refused, now with "refusing to change the users table". When every file it writes already exists (the SaaS starter, or a second run) it reports "Authentication is already scaffolded", writes nothing and exits with status 0 instead of failing. Projects that followed the alpha.3 workaround (deleting the starter migration and database) keep working. |
| CLI `--no-database` files | From 13.0.0-alpha.4, `cargo rullst new --no-database` (Blank or API) no longer writes an empty `rullst.db`, and with `--docker` its Dockerfile no longer sets `DATABASE_URL=sqlite:///app/data/rullst.db?mode=rwc`; SQLite projects still get both. A database-free project created earlier can delete the empty `rullst.db` and that Dockerfile line. |
| CLI `make:migration:auto` without a database to compare | From 13.0.0-alpha.4, `cargo rullst make:migration:auto` exits with status 1 and a "No migration generated" report when there is no `.env`, no `DATABASE_URL` (a `--no-database` project), a non-SQLite `DATABASE_URL` or a Turso primary. alpha.3 printed a warning, exited with status 0 and suggested `cargo rullst db:migrate` to "apply the generated migrations" although none was written. A database already in sync with the models still exits with status 0, now without that next step. Scripts that ran it in such projects and relied on status 0 must stop running it there. From 13.0.0-alpha.5, `cargo rullst upgrade` reports scripts that run it (`V13-CLI-MIGRATION-AUTO-STATUS`). |
| `html!` attribute values and `render_page` | From 13.0.0-alpha.5, a `"` written in a fixed attribute value (`content="{\"a\":1}"`) comes out as `&quot;` instead of ending the attribute, and an `Option` in `name={value}` raises a `deprecated` warning at the value: `None` writes `name=""`, which still turns `disabled`, `selected` and other boolean attributes on. The output of `name={value}` is unchanged; write `name?={value}` to leave the attribute out for `None`, or `value.unwrap_or_default()` to keep the empty value. A build with `-D warnings` fails until each one is changed. `render_page`, `render_page_with_lang` and `render_page_with_head` answer htmx history restores (`HX-History-Restore-Request: true`) and boosted requests (`HX-Boosted: true`) with the whole page instead of the fragment, and `Server` adds `Vary: HX-Request` to HTML responses. |
| Internals hidden from the API documentation | From 13.0.0-alpha.4 these items are `#[doc(hidden)]`: they still compile, but they are no longer documented and are not part of the 13.x compatibility promise. Core: `html::optional_attr` (called by `html!`), `rpc::route` and `rpc::handle_request` (called by `#[server_function]`), the `server::dylib_loader` module (the hot-reload loader of `Server`) and the `artisan::runner` module, whose `check_and_run_artisan` stays documented as `artisan::check_and_run_artisan`. ORM: `CURRENT_TX` (use `Orm::transaction`), `tenant::CURRENT_TENANT` (use `with_tenant` and `get_tenant_id`), `schema::QUERY_LOGGING`, `schema::QUERY_TIMEOUT_SECS` and `schema::MAX_QUERY_LIMIT` (use `enable_query_log`, `disable_query_log`, `set_query_timeout`, `set_max_query_limit` and their getters) and `privacy::encrypt_aes_gcm`/`decrypt_aes_gcm` (documented again in 13.0.0-alpha.5). Auth: the `passkey::cbor` module. Connect: the `impl_standard_redirect_url!` and `impl_standard_refresh_token!` macros, the empty `macros` module and `client::DEFAULT_HTTP_CLIENT`. Security: `current_timestamp_str` and `get_real_rss_memory_mb` (use `rullst_core::radar::get_process_memory_mb`). Nexus: `field_kind_sql` and `generate_smart_nexus_ai_response`. Code that names them keeps compiling in alpha.4; move to the documented replacement. 13.0.0-alpha.5 makes most of them crate-private (see Hidden internals made private). No other API changes. |
| Duplicate API paths removed | **Breaking**, from 13.0.0-alpha.5: each item keeps one path. `rullst::rullst_orm` (the same module as `rullst::orm`), `rullst::security_runtime` (the same as `rullst::security::runtime`), Mail's `rullst_mail::mail` module (a second name for the crate root) and `rullst_mail::drivers::mock` (the same as `rullst_mail::mock`) were removed. Write `rullst::orm`, adding `use rullst::orm as rullst_orm;` where the code names `rullst_orm` (as code generated by `#[derive(Orm)]` does), `rullst::security::runtime`, `rullst_mail::…` and `rullst_mail::mock::…`. `cargo rullst upgrade` reports each use (`V13-API-ALIAS-PATHS`). |
| Hidden internals made private | **Breaking**, from 13.0.0-alpha.5: the internals hidden from the documentation in 13.0.0-alpha.4 that no Rullst macro expansion or other Rullst crate uses are crate-private or removed. Core: the `server::dylib_loader` and `artisan::runner` modules (`artisan::check_and_run_artisan` stays). ORM: `tenant::CURRENT_TENANT`, `schema::QUERY_LOGGING`, `schema::QUERY_TIMEOUT_SECS`, `schema::MAX_QUERY_LIMIT` and `Orm::redis_cache_namespace`. Auth: the `passkey::cbor` module. Connect: the `impl_standard_redirect_url!` and `impl_standard_refresh_token!` macros, the `macros` module (`define_provider!` stays at the crate root), `client::DEFAULT_HTTP_CLIENT`, and the methods of `ChallengeDatabase`, now on its sealed supertrait. Security: `current_timestamp_str`; `get_real_rss_memory_mb` was removed (use `rullst_core::radar::get_process_memory_mb`). Nexus: `generate_smart_nexus_ai_response`; `field_kind_sql` was removed. `Outbox::claim_next_at` and `query_cache::model_hash_key` need the new non-default `test-util` feature of `rullst-orm`, for test suites only and outside the 13.x stability promise; `query_cache::query_key` and `query_cache::invalidate_table` are now documented API, and so are `privacy::encrypt_aes_gcm` and `privacy::decrypt_aes_gcm`, which encrypt under a 32-byte key that the application manages and keep the alpha.4 format, so values encrypted with them stay readable. The other `#[doc(hidden)]` items stay public because macro expansions (`html!`, `catalog!`/`t!`, `#[memoize]`, `assert_html_snapshot!`, `#[derive(Orm)]`, `#[derive(Enum)]`, `#[derive(TursoModel)]`, `#[rullst_orm::test]`) or other Rullst crates call them; they are not part of the 13.x compatibility promise. `cargo rullst upgrade` reports the names (`V13-HIDDEN-INTERNALS-PRIVATE`). |
| Security store collections | **Breaking**, from 13.0.0-alpha.5: the `banned_ips`, `honeypot_route_hits` and `live_events` fields of `rullst_security::SecurityStore` are private, so `dashmap` and the event `Mutex` are no longer part of its API. Read them with `active_bans()` (active bans sorted by IP, expired ones pruned first), `is_banned(ip)`, `honeypot_route_hits()` (`(route, hits)` sorted by route) and `live_events()` (newest first, at most 50), which return copies. The counter fields stay public. Nexus renders its security page from these methods. Likewise `deception::global_deception_routes()` returns the new `DeceptionRoutes` (`contains`, `len`, `is_empty`, `routes()`; paths are added with `try_register_deception_trap`), `deception::default_deception_traps()` returns a sorted `Vec<String>`, and `rate_limit::global_rate_limit_store()` is private (use `is_rate_limited` or a `RateLimiter`), so `dashmap` is no longer a public dependency. `cargo rullst upgrade` reports field accesses in files that name `SecurityStore` (`V13-SECURITY-STORE-COLLECTIONS`) and the three functions (`V13-SECURITY-GLOBAL-COLLECTIONS`). |
| Connect JWKS key sets | **Breaking**, from 13.0.0-alpha.5: `JwksCache::get`, `JwksCache::get_for_kid`, `fetch_and_cache_jwks` and `fetch_and_cache_jwks_for_kid` return the new `JsonWebKeySet` instead of `jsonwebtoken`'s `JwkSet`, so `jsonwebtoken` is no longer a public dependency. It has `key_ids()`, `contains_key_id(kid)`, `len()` and `is_empty()`; the providers verify ID tokens with it as before. The deprecated `JWKS_CACHE` static (unused by verification since 12.0) was removed: own a `JwksCache`. `cargo rullst upgrade` reports these names (`V13-CONNECT-JWKS-KEY-SET`). |
| Rullst-owned error payloads | **Breaking**, from 13.0.0-alpha.5: no public error variant or `From` conversion names a `reqwest`, `jsonwebtoken`, `base64`, `redis` or `serde_json` error. `AiError::RequestError` carries `AiRequestError` (`is_timeout()`, `is_connect()`) and `AiError::SerializationError` carries `AiJsonError`; `TwinSyncError::Serialization` carries `TwinJsonError`, and `TwinSyncError` is now `#[non_exhaustive]` and implements `Error`. Each keeps the library error's message as `Display` and its causes as `source()`, so the texts are unchanged. `ConnectError` no longer implements `From` for `reqwest::Error`, `serde_json::Error`, `base64::DecodeError` or `jsonwebtoken::errors::Error`, and `rullst_orm::Error` no longer implements `From` for `serde_json::Error` or `redis::RedisError`: code that used `?` on those errors maps them, for example `.map_err(\|error\| Error::SerializationError(error.to_string()))` or `Error::CacheError(...)`; the variants and messages the crates produce are unchanged. `cargo rullst upgrade` reports the changed variants (`V13-ERROR-PAYLOADS`); the `?` conversions surface as compile errors. |
| AI provider HTTP errors | **Breaking**, from 13.0.0-alpha.5: an unsuccessful HTTP status from a provider returns the new `AiError::HttpStatus(AiHttpError)` instead of `AiError::ApiError`, from every built-in provider and streaming transport. `AiHttpError` has `status()` (the code as a number), `retry_after()` (the `Retry-After` header in seconds or Gemini's `RetryInfo` delay), `code()` and `message()` (the provider's error code and its one-line message from the body, at most 300 characters, with URL queries and key-shaped tokens redacted) and `provider()`; `AiHttpError::new` and its `with_*` methods build one in a custom provider or a test. The text is unchanged: `API error: <Provider> returned HTTP <code> <reason>`, then `: <code>: <message>` when the body has one. `ApiError` still reports malformed or incomplete replies. `cargo rullst upgrade` reports `AiError::ApiError` matches (`V13-AI-HTTP-STATUS`). |
| Wasm islands removed | **Breaking**, from 13.0.0-alpha.5: the `#[island]` attribute (`rullst::island`), `cargo rullst make:island`, `cargo rullst build:client` (the wasm-bindgen client build that wrote `static/rullst-islands.js`), the Blank starter's `src/islands/` and the `wasm32` `wasm-bindgen`/`web-sys` dependencies new projects declared were removed, with the doctor's Wasm-target check. Besides non-use, the default Content Security Policy has no `'wasm-unsafe-eval'`, which browsers require to compile WebAssembly, so islands could not run under Rullst's default headers. Code with `#[island]` no longer compiles: render the markup on the server with `html!`, send interaction to the server with htmx and use native HTML (`<dialog>`, `popover`, `<details>`) or a small same-origin script with the request's CSP nonce for client-only behaviour. `make:island` and `build:client` print this and exit with status 1. `rullst::edge` and the `wasm32` builds of the crates are unchanged; the typed server functions that islands called were removed too (Typed server functions removed). |
| Live components removed | **Breaking**, from 13.0.0-alpha.5: `rullst::live` was removed: the `LiveComponent` trait, `Live::mount`, `live_ws_handler`, the `#[live_component]` and `#[live_event]` attributes, `cargo rullst make:live` and the `live::recovery` API (`LiveRecovery`, `LiveRecoveryConfig`, `RecoverableLiveView`, `LiveScope`, `LiveSnapshot`, `LiveCommand`, `LiveResult`, `LiveRecoveryError`, `LIVE_RECOVERY_MODULE`) with its browser module. The legacy WebSocket protocol had no origin check, connection cap or idle timeout. Handle events as ordinary routes that return HTML fragments for htmx, and push server updates with Server-Sent Events: the new `rullst::realtime::RealtimeSse` (with `RealtimeSseConfig`) turns a `BroadcastManager` channel or a `TenantRealtime` subscription into a bounded `text/event-stream` response (a `retry:` reconnect delay, keep-alive comments, a shared connection limit whose refused requests receive a stream that only asks the browser to return in 5–10 s, a maximum connection lifetime, a 64 KiB event bound and `shutdown()` for the graceful drain), and HTML scaffolds ship the htmx 2 SSE extension as `static/htmx-ext-sse-2.2.4.js` (`hx-ext="sse"`, `sse-connect`, `sse-swap`; it needs htmx 2, see the htmx 2 client row). `make:live` prints this and exits with status 1. `BroadcastManager`, `PresenceTracker`, the tenant facades and `rullst::ws` are unchanged. See [Tutorial 34](tutorials/34-realtime-dashboard-sse.md). |
| Typed server functions removed | **Breaking**, from 13.0.0-alpha.5: the `#[server_function]` attribute (`rullst::server_function`, `rullst_macros::server_function`) and the `<name>_rpc_router()` it generated, `rullst::rpc` (`RpcResult`, `RpcFailure`), the `wasm32` caller `rullst::client` (`rpc_call`) and `rullst::client_contract`, the `rullst.client` v1 JSON envelope (`ClientRequest`, `ServerResponse`, `ServerFailure`, `ClientContractPolicy`, `ClientContractError`, `ContractJsonError`, `ClientVersionOffer`, `ContractVersion`, `FailureCode`, `FailureDetail`, `IdempotencyKey`, `RequestId` and the `CLIENT_CONTRACT_NAME`, `CURRENT_CLIENT_CONTRACT_VERSION`, `DEFAULT_CLIENT_CONTRACT_BODY_BYTES` and `MAX_CLIENT_CONTRACT_BODY_BYTES` constants), were removed, with the Blank starter's `src/rpc.rs` counter, whose page already used the htmx `/clicked` route. The RPC existed so that WebAssembly islands could call the server; with islands removed, htmx calls ordinary routes and Alpine.js can fetch JSON from one, so it was a second way to do the same thing. Write each function as a handler registered with `routes!` inside the CSRF layer that returns an `html!` fragment for htmx or `Json` for `fetch` (with the CSRF token in the `X-CSRF-Token` header), and report failures with HTTP status codes. `cargo rullst upgrade` reports the attribute and the paths (`V13-SERVER-FUNCTIONS-REMOVED`). |
| Frontend adapters removed | **Breaking**, from 13.0.0-alpha.5: `rullst_core::frontend` (`rullst::frontend`) was removed: the `RenderAdapter` trait and the `HtmlAdapter`, `PicoAdapter`, `TopcoatAdapter`, `TemplateAdapter`, `LiveViewAdapter`, `WasmIslandAdapter`, `LeptosAdapter` and `DioxusAdapter` wrappers. Each only answered its string as `text/html`, and nothing in Rullst used them. Return the `Markup` of `html!`, or wrap HTML rendered elsewhere in `rullst::response::Html(...)`. `cargo rullst upgrade` reports the paths (`V13-FRONTEND-ADAPTERS-REMOVED`). |
| htmx 2 client | From 13.0.0-alpha.5, `cargo rullst new` writes htmx 2.0.11 (`static/htmx-2.0.11.min.js`) and the htmx 2 Server-Sent Events extension 2.2.4 (`static/htmx-ext-sse-2.2.4.js`, unmodified: upstream fixed the reconnect backoff Rullst patched in the 1.9.12 extension) instead of htmx 1.9.12, and Core's `render_page*` load htmx 2 with htmx 2's indicator rules. An application created earlier keeps working without a change: while the `static/` directory the server publishes holds `htmx-1.9.12.min.js` and not `htmx-2.0.11.min.js`, the pages keep loading htmx 1.9.12 with its own indicator rules, and the `make:pwa` service worker stores whichever of the two the project has. `cargo rullst upgrade` reports `V13-HTMX-2` (review) on that file. To move to htmx 2, which the SSE extension needs: copy `htmx-2.0.11.min.js`, `htmx-ext-sse-2.2.4.js`, `HTMX-LICENSE` and `HTMX-EXT-SSE-LICENSE` from a new project's `static/`, change layouts of your own that name the old file, delete `static/htmx-1.9.12.min.js`, and check the htmx 2 changes a Rullst page can meet: `hx-delete` sends its parameters in the query string, so a hidden `_token` field no longer reaches the CSRF middleware (send the token in the `X-CSRF-Token` header with `hx-headers`); `hx-on="click: …"` is written `hx-on:click` (every `hx-on*` handler compiles JavaScript at run time, which Rullst's CSP without `'unsafe-eval'` refuses in both versions); requests to another origin are refused (`selfRequestsOnly`); the `hx-sse` and `hx-ws` attributes are gone (use `hx-ext="sse"`); and the history cache is kept in `sessionStorage`. The `HX-*` request and response headers that `HtmxRequest` and `HtmxResponse` read and write are unchanged. |
| MongoDB and DuckDB adapters removed | **Breaking**, from 13.0.0-alpha.5: `rullst-orm` no longer ships its MongoDB and DuckDB adapters. Removed: the `orm-mongodb` and `orm-duckdb` features of `rullst` and the `mongodb` and `duckdb` features of `rullst-orm` (Cargo refuses a manifest that names them); `rullst_orm::polyglot::MongoDbStore`; `DuckDbStore`, `AnalyticsRepository`, `AnalyticsRow`, `AnalyticsValue`, `AnalyticsTimeUnit` and `QueryLimit`; the `Backend::MongoDb`, `Backend::DuckDb` and `Capability::Analytics` variants; and `PolyglotError::Worker`, which only DuckDB's blocking worker returned. Both adapters were thin layers over the official drivers, and DuckDB's bundled C++ engine was the heaviest build in the workspace. Use the `mongodb` or `duckdb` crate in the application as the [MongoDB](recipes/mongodb.md) and [DuckDB](recipes/duckdb.md) recipes show: the client opened once at start-up, shared through application state, behind a small application trait with an offline fake for tests. `CollectionName`, `DocumentId`, `DocumentPage`, `DocumentRepository`, `DocumentInventory`, `MockDocumentStore`, `SurrealDbStore` and encrypted document recovery are unchanged, so an application can implement the document traits for its own MongoDB type and keep restoring its recovery snapshots. `cargo rullst new` no longer offers the two side stores: `--mongodb` and `--duckdb` stop with status 1 before writing anything and name the recipe, and the wizard lists neither; generated `.gitignore` and `.dockerignore` files still ignore `*.duckdb`. `cargo rullst upgrade` reports the features and the code that names the removed items (`V13-ORM-ADAPTERS-REMOVED`). |
| SurrealDB read-only graph grammar | From 13.0.0-rc.1, `GraphQuery::read_only` accepts only a fixed read grammar instead of refusing four write keywords: `MATCH`, one or more comma-separated paths of nodes `(variable:label)` and edges (`-[variable:label]->`, `<-[variable:label]-`, `-[variable:label]-`; variable and label optional), an optional `WHERE` of comparisons (`=`, `<>`, `<`, `<=`, `>`, `>=` against a variable, a property, an unsigned number or a quoted string without backslashes) and `IS [NOT] NULL` tests joined with `AND`, `OR` and `NOT`, `RETURN` of variables or properties with optional `AS` aliases, and an optional `ORDER BY` with `ASC` or `DESC`. Until then a clause that a later SurrealDB release implements, such as `CREATE` or `MERGE`, would have passed the read-only check. Any other construct now returns `PolyglotError::InvalidIdentifier` even when it only reads, for example `OPTIONAL MATCH`, `DISTINCT`, function calls, parentheses in `WHERE`, node property maps (`{name: 'Ada'}`), parameters, comments, a string with a backslash, or a variable, property or alias spelled like a grammar keyword or `LIMIT` (`n.limit`). Rewrite such a query in the accepted grammar. A keyword inside a string no longer causes a refusal: `WHERE n.note = 'set'` is accepted. No `cargo rullst upgrade` rule locates it, because graph queries are usually built at run time. |
| Qdrant adapter removed | **Breaking**, from 13.0.0-alpha.5: `rullst-orm` no longer has a Qdrant adapter. `QdrantStore`, `QdrantConfig`, the `VectorRepository` trait, `VectorCollectionName`, `VectorDimensions`, `VectorPoint`, `VectorMatch`, `VectorQueryLimit`, `Backend::Qdrant`, `Capability::Vectors`, the `qdrant` feature of `rullst-orm`, the `orm-qdrant` feature of `rullst` and `cargo rullst new --qdrant` were removed. It wrapped four operations of Qdrant's REST API; the official `qdrant-client` crate gives an application the whole API, and the [Qdrant recipe](recipes/qdrant.md) shows it with one client created at start-up, an in-memory fake behind an application trait, tenant-filtered and capped searches and tests against a container. Existing collections keep working with it (the client uses gRPC, port 6334, where the adapter used REST, 6333). Vectors next to their rows stay in PostgreSQL with `pgvector`, which is unchanged, as is the ORM's `ai` feature. `new --qdrant` is hidden and stops with status 1, naming the recipe. `cargo rullst upgrade` reports the removed features and names (`V13-ORM-QDRANT-REMOVED`). |
| Billing generator on Turso projects | **Breaking**, from 13.0.0-alpha.5: `cargo rullst make:billing` generates the SQLx billing scaffold only. In a Turso-primary project it now refuses before writing anything, because billing needs the SQLx database layer (SQLite, PostgreSQL, MySQL or MariaDB); Turso remains the primary database of the Blank and API starters only. Billing code generated by earlier releases in a Turso project is the application's and keeps compiling against the Turso adapter. |
| Academy production preset removed | **Breaking**, from 13.0.0-alpha.5: `ProductionPreset::academy()` and the `rullst-core` types `AcademyProductionPreset`, `AcademyProductionRequirement`, `AcademyCheckStatus`, `AcademyBoundaryAssessment` and `AcademyPresetError` were removed with `cargo rullst academy:doctor` and its `rullst.academy-evidence.v1` and `rullst.academy-diagnostic.v1` documents. The twelve requirements (school membership, score events, assessments, …) described Rullst Academy, an external application, not the framework, and the diagnostic only restated caller-declared evidence. Code that names them no longer compiles: keep the application's own checklist in its tests or CI. `ProductionPreset::middleware_order()`, `ProductionPreset::MIDDLEWARE_ORDER` and `ProductionMiddlewareStage` are unchanged. `academy:doctor` prints this and exits with status 1. `cargo rullst upgrade` reports the removed names, `ProductionPreset::academy` and scripts that run the command (`V13-ACADEMY-REMOVED`). |
| ERP and Portfolio examples removed | From 13.0.0-alpha.5 the repository no longer has `examples/erp` and `examples/portfolio`: both showed CRUD with a Nexus back office, which `examples/blog` and the SaaS starter already cover. No crate or API changes. `cargo rullst new --blueprint erp` or `portfolio` still fails before writing anything (exit status 1), and its report now points to `examples/blog`; their last version is in the `v13.0.0-alpha.4` tag. Applications copied from either example keep working: their code is theirs. |
| DeepSeek and Ollama as OpenAI-compatible presets | **Breaking**, from 13.0.0-alpha.5: `rullst_ai::ai::providers::deepseek::DeepSeekProvider` and `rullst_ai::ai::providers::ollama::OllamaProvider` were removed. Both services implement the OpenAI request shapes, so they are presets of the OpenAI-compatible adapter: `OpenAiCompatibleProvider::deepseek(api_key)` replaces `DeepSeekProvider::new(api_key)` (`try_with_model` replaces `with_model`) and `OpenAiCompatibleProvider::ollama(host, model)` replaces `OllamaProvider::new(host, model)` (`try_with_embedding_model` replaces `with_embedding_model`). The presets return a `Result`: a key with inner whitespace or control characters, a host that is not HTTP(S) or carries a user name, or an empty model is an `AiError::ConfigError` at construction, also in `AiClient::auto()` (`DEEPSEEK_API_KEY`, `OLLAMA_HOST`), instead of a failed request. `DeepSeekProvider::with_base_url` has no preset counterpart; for a DeepSeek-compatible gateway use `OpenAiCompatibleProvider::try_cloud(url, key, model)` with declared capabilities. Behaviour kept: the provider names `DeepSeek` and `Ollama` in errors and `AiError::HttpStatus`, Ollama's default embedding model (`nomic-embed-text`), the offline mode for an empty or `mock_*` key or host, DeepSeek JSON Schema output through its `/responses` endpoint and DeepSeek's JSON-mode system instruction. Changes: the DeepSeek default model is `deepseek-flash`, the name DeepSeek now documents (it still accepts `deepseek-v4-flash` for the same model; call `.try_with_model("deepseek-v4-flash")` to keep sending that name); both presets now stream with usage (`StreamingAiClient`); DeepSeek JSON Schema output is also enabled for `deepseek-flash` and `deepseek-v4-pro`, the models DeepSeek documents for it; Ollama is reached through its OpenAI-compatible `/v1` API (Ollama 0.5 or later) instead of `/api/chat` and `/api/embed`, so its token usage comes from `usage` and its image input accepts JPEG, PNG and WebP (Ollama's `/v1` refuses GIF); every request uses the adapter's bounded client. `cargo rullst upgrade` reports the removed module paths and type names (`V13-AI-PROVIDER-PRESETS`). |
| IoT OTA manager state | **Breaking**, from 13.0.0-alpha.5 (Experimental `rullst-iot`, announced in 13.0.0-alpha.4): `OtaManager`'s fields `current_partition`, `status` and `firmware_version` are private. Read them with the methods of the same names, `ota.current_partition()`, `ota.status()` and `ota.firmware_version()`. Code that assigned `current_partition` after `new_with_trusted_key` or `new_with_counter_store` writes `ota = ota.with_running_partition(bank)` before verifying an update (or builds the manager with `new_with_running_partition`); the new method also discards an update verified for the other bank. `cargo rullst upgrade` reports the three field accesses in files that name `OtaManager` (`V13-IOT-OTA-STATE`). |
| IoT encoder errors | **Breaking**, from 13.0.0-alpha.5 (Experimental `rullst-iot`): `MqttCodecError` and `CoapCodecError` are `#[non_exhaustive]` and gain `AllocationFailed`, which `MqttPublish::encode`, `CoapRequest::encode` and `CoapRequest::path_segment` return when the allocator refuses their buffer (on a device, a packet larger than the free heap); earlier releases aborted the program. A `match` on either enum outside `rullst-iot` needs a wildcard arm. `OtaError`, already `#[non_exhaustive]`, gains `AllocationFailed` for `OtaManifest::signing_bytes` and `OtaManager::verify_update`, and `MalformedManifest` for the new `OtaManifest::from_signing_bytes`. `verify_update` now runs the new streaming path (`OtaManager::begin_update` and `OtaImageVerifier`), which checks the signature before the image's length and digest: a malformed or invalid signature is reported before `FirmwareLengthMismatch` or `FirmwareHashMismatch`, and a manifest changed after signing is `SignatureInvalid`. A device can now build the manifest from received fields with `OtaManifest::new` or `from_signing_bytes` instead of `from_firmware`, which hashes the image a second time. `cargo rullst upgrade` reports each `match` on the two codec errors that has no catch-all arm (`V13-IOT-CODEC-ERROR-MATCH`). |
| IoT sensor card HTML | **Breaking**, from 13.0.0-alpha.5 (Experimental `rullst-iot`): `IotDashboard::render_sensor_card` returns the new `IotHtml` (escaped HTML that reads like a `&str`) instead of a `String`, and shows the reading with at most two decimals, in scientific notation outside 0.01 to 10^9 and as `n/a` when it is not finite, instead of the full `f64` text (`0.30000000000000004` is now `0.3`). Code that needs a `String` calls `.into_string()`; a Rullst view inserts the card with `Markup::from_trusted(card.into_string())`, since `rullst-iot` escaped its text. `cargo rullst upgrade` reports each file that calls it (`V13-IOT-SENSOR-CARD-HTML`). |
| Studio `local` feature | **Breaking**, from 13.0.0-alpha.5, only for a direct `rullst-studio` dependency with `default-features = false` and none of `drivers-all`, `strict-sqlite`, `strict-postgres` or `strict-mysql`: the local Studio (`Studio`, `run_studio` and its page modules) is the new `local` feature, which each of those and the facade's `studio` feature enable, so add `features = ["local"]`. `cargo install rullst-studio --no-default-features --features remote` builds the remote Studio without the ORM, Capital and Security crates. |
| Access-log paths | From 13.0.0-alpha.5, in staging and production the `[HTTP] METHOD path -> status` line of `Server` shows the route that matched (`GET /booking/{token} -> 200`) instead of the request path, and a request that matched no route its path cut to 128 bytes with bytes outside visible ASCII written `%XX`; development and test are unchanged. Log parsers or alerts that match concrete production paths set `[app] access_log_paths = "full"` in `Rullst.toml` or call `Server::access_log_paths(AccessLogPaths::Full)`; `"route"` uses templates everywhere. |
| Capital invoice minor units | **Breaking**, from 13.0.0-alpha.5: Capital's `Invoice` and `InvoiceItem` hold integer amounts in the currency's smallest unit, like `ChargeReceipt`, instead of `f64`. `InvoiceItem::amount: f64` became `amount_minor: u64` and `Invoice::total: f64` was removed: the total is the checked sum of the items (`total_minor()`, at most 99,999,999). Both structs are `#[non_exhaustive]`: build them with `Invoice::new(invoice_id, customer_email, date, currency)` and `.with_item(description, amount_minor)` (or `InvoiceItem::new`), so 49.90 BRL is `4_990`. The serialized form changes the same way (`amount_minor`, no `total`, an optional `labels` object), so invoice JSON stored by alpha.4 no longer decodes. The HTML and PDF print the new `labels` field: English by default (the same words, now with `<html lang="en">`, the currency code in capitals and a "Description \| Amount" line in the PDF), `with_locale(InvoiceLocale::PtBr)` or `InvoiceLocale::Es` for "Recibo" wording (Capital issues no tax invoice), or edited `InvoiceLabels`. `PaidInvoiceDelivery` takes its subject and PDF name from the title label (`Recibo INV-1`, `recibo-<key>.pdf`) and accepts `subject(...)` and `filename(...)`. `cargo rullst upgrade` reports each struct literal with the old fields (`V13-CAPITAL-INVOICE-MINOR-UNITS`). |
| Mail Reply-To | From 13.0.0-alpha.5, `rullst_mail::Message` has a `reply_to: Option<String>` field and a `reply_to(...)` builder. The delivery pipeline validates it like `from` (no CR/LF, one mailbox, display names allowed), and the Resend, SendPulse, AWS SES (native and proxy) and SMTP drivers send it; the offline mock and memory drivers keep it. **Breaking** only for a struct literal that lists every field without `..`: add `reply_to: None`, or build the message with `Message::new()` and its builders (since 13.0.0-alpha.6 `Message` is `#[non_exhaustive]` and only the builders compile; see Non-exhaustive enums and structs). Messages serialized without it (queued jobs) still decode, and the field is left out of the serialized form when empty. `cargo rullst upgrade` reports such literals (`V13-MAIL-MESSAGE-REPLY-TO`). |
| Capital InfinitePay adapter | From 13.0.0-alpha.5, `InfinitePayProvider::checkout(handle)` (with `with_api_key("inchk_…")` and `with_webhook_url(...)`) works against InfinitePay's public Checkout API: `create_one_off_checkout` creates a link with `POST /links`, the unsigned webhook is read with `parse_payment_notification`, and `confirm_one_off_payment` calls `POST /payment_check` and reports a payment only when InfinitePay confirms it with the server-side amount. The alpha.4 constructor `new(api_key, webhook_secret)` still compiles: it has no handle, keeps its offline fixtures with `mock_*` credentials and refuses live operations, and its `webhook_verification_mode()` returns the new `ConfirmedAtSource` instead of `Real` for a non-mock secret. `create_customer_portal` and `cancel_subscription` return `UnsupportedOperation` even with `mock_*` credentials, because InfinitePay has no portal or subscriptions. |
| Capital one-off checkout and unsigned notifications | Opt-in from 13.0.0-alpha.5: `OneOffCheckoutRequest` (server-side reference, unit amount in minor units, currency, description, quantity, success and cancel URLs, optional e-mail), `BillingProvider::create_one_off_checkout`, `parse_payment_notification` and `confirm_one_off_payment` (each defaults to `UnsupportedOperation`, so custom providers keep compiling), `OneOffCheckout`, `PaymentNotification`, `OneOffPayment`, `WebhookVerificationMode::ConfirmedAtSource` (the webhook middleware inserts a `PaymentNotification` instead of a `WebhookEvent` for such a provider) and `providers::ProviderRequest`. Stripe implements the one-off checkout with inline `price_data`; `create_one_time_checkout` with a fixed price is unchanged. `StripeCheckoutRequest` and `StripePaymentCheckoutRequest` now accept `http://localhost`, `127.0.0.1` and `[::1]` redirects for `mock_*` keys; a live key still requires HTTPS and fails with `ConfigurationError` before any request. |
| Labs outcomes and states | **Breaking**, from 13.0.0-alpha.5 (Experimental `rullst-labs`): `ExecutionProfile`, `WorkerOutcome`, `ExecutionFailure`, `TrapKind`, `CaseOutput`, `CaseGrade`, `JobResult`, `JobState` and `ResultEvidence` are `#[non_exhaustive]`, and so are the store-returned `JobView` and `CleanupJob`. A `match` on one of these enums outside `rullst-labs` needs a wildcard arm. `ExecutionFailure` gains `TimeLimit`: a runner that stops an attempt at the wall limit and confirms its teardown reports `Rejected(TimeLimit)` through `complete`, and the job ends `Failed` instead of `Cancelled`, so a learner can tell a time limit from their own cancellation (step 4 of the [runner contract](labs-runner-contract.md)). An alpha.4 process cannot read a job that ended with `TimeLimit`. The protocol v1 wire types, `ToolIdentity` and `RustSource` are unchanged, so existing stores open as before. `cargo rullst upgrade` reports each `match` on these enums without a catch-all arm in a file that names `rullst_labs` (`V13-LABS-NON-EXHAUSTIVE-MATCH`). |
| Privacy consent choices | **Breaking**, from 13.0.0-alpha.5 (Experimental `rullst-privacy`): `ConsentChoice` is `#[non_exhaustive]`. A `match` on it outside `rullst-privacy` needs a wildcard arm; treat an unknown choice like `Unset` (no consent). Comparisons such as `record.choice() == ConsentChoice::Granted`, which `make:privacy` generates, keep compiling. `cargo rullst upgrade` reports each `match` on `ConsentChoice` without a catch-all arm in a file that names `rullst_privacy` or `rullst::privacy` (`V13-PRIVACY-CONSENT-CHOICE-MATCH`). |
| Supervision obscured camera and brightness statistics | Opt-in from 13.0.0-alpha.5 (Experimental `rullst-supervision`): `PresenceObservation::Obscured` (`camera_obscured`) reports a covered, dark or blocked camera view, and `MediaSample::luminance(LuminanceStatistics::new(mean, standard_deviation, samples)?)` (`SampleFormat::LuminanceStatistics`) gives an adapter a frame's brightness statistics without any image; `MediaSample::luminance_statistics()` returns them. Likewise `MediaSample::loudness(LoudnessStatistics::new(mean_dbfs, peak_dbfs, active_fraction, window_ms)?)` (`SampleFormat::LoudnessStatistics`) gives an audio-activity adapter up to five seconds of microphone loudness statistics without any audio; `MediaSample::loudness_statistics()` returns them. Both enums were already `#[non_exhaustive]`. SQLite stores created from alpha.5 accept the new observation. A store created earlier opens and works unchanged and returns `Configuration` for `Obscured` until `SqliteSupervision::upgrade_event_schema()` rebuilds its events table once; that keeps every row, and the file then no longer opens with alpha.4 or earlier. |
| Core scheduler cron fields | **Breaking**, from 13.0.0-alpha.6: `Scheduler::task`, `task_in_tz`, `deferrable_task` and `deferrable_task_in_tz` evaluate cron expressions with Core's own evaluator instead of the `cron` crate. The syntax, the day-of-month or day-of-week rule, time zones and occurrences from 1970 through 2100 are unchanged, but each of the five fields must now be valid on its own. The `cron` crate joined a field that starts or ends with `,`, `-` or `/` with its neighbour, so `1, 2 * * *` ran at minutes 1 and 2 of every hour from January to July only (the weekday field had become the month field). Such an expression now fails registration with `SchedulerError::InvalidCron`; remove the stray space (`1,2 * * * *`). `InvalidCron` messages now name the field. `cargo rullst upgrade` evaluates the string literals passed to these methods and reports those that Core's evaluator refuses for this reason (`V13-SCHEDULER-CRON-FIELDS`). |
| Mail deprecated constructors and tracking helpers removed | **Breaking**, from 13.0.0-alpha.6: the Mail APIs deprecated in 12.0.0 were removed. `ResendDriver::new(api_key)` and `AwsSesDriver::new(region, token)` built a driver whose invalid configuration failed only in `send`: call `ResendDriver::try_new` and `AwsSesDriver::try_new`, which return a `MailError` at start-up. `Message::with_open_tracking` and `with_click_tracking` left the body untracked on invalid configuration: call `try_with_open_tracking(url, secret, campaign)?` and `try_with_click_tracking(url, secret)?`. `TrackingEngine::generate_open_token`, `generate_click_token`, `inject_open_pixel` and `rewrite_links` returned an empty token or the unchanged HTML: call `try_generate_open_token`, `try_generate_click_token`, `try_inject_open_pixel` and `try_rewrite_links`, which return a `TrackingError`. `cargo rullst upgrade` reports each use (`V13-MAIL-DEPRECATED-REMOVED`). |
| IoT legacy OTA methods removed | **Breaking**, from 13.0.0-alpha.6: `OtaManager::new`, `OtaManager::verify_signature` and `OtaManager::commit_update`, deprecated in 12.0.0, were removed with `OtaError::LegacyApiUnsupported`, the error all three always returned, because keyless construction, payload-only verification and an unconditional commit cannot bind the target, digest and rollback counter. Build the manager with `OtaManager::new_with_trusted_key(target, version, rollback_counter, public_key)` or `new_with_counter_store`, verify with `begin_update` (streamed) or `verify_update(&manifest, firmware, signature)` and commit with `commit_verified_update()`; drop arms that match `LegacyApiUnsupported` (`OtaError` stays `#[non_exhaustive]`). `cargo rullst upgrade` reports `OtaManager::new`, `LegacyApiUnsupported` and `.verify_signature(..)`/`.commit_update(..)` calls in files that name `OtaManager` (`V13-IOT-OTA-LEGACY-REMOVED`). |
| Nexus `build` and `into_router` removed | **Breaking**, from 13.0.0-alpha.6: `Nexus::build()` and `Nexus::into_router()`, deprecated in 12.0.0, were removed. When the access policy was missing or invalid they printed the error and returned a router that answered every request with 503. End the builder with `.try_build()?` (or match its `NexusBuildError`), so start-up reports the configuration error. `cargo rullst upgrade` reports `.build()` and `.into_router()` calls without arguments in files that name `Nexus` (`V13-NEXUS-INFALLIBLE-BUILD-REMOVED`). |
| AI `structured_prompt` and `is_safe` removed | **Breaking**, from 13.0.0-alpha.6: `AiClient::structured_prompt` and `GuardrailReport::is_safe`, deprecated in 12.0.0, were removed. `structured_prompt::<T>(text)` took no schema and always returned `AiError::UnsupportedCapability`: call `json_prompt::<T>(text)` for parseable JSON or `structured_prompt_with_schema::<T>(text, &schema)` for output the provider checks against a JSON Schema. Replace `report.is_safe()` with `report.passed_heuristics()`, which returns the same value. `cargo rullst upgrade` reports `structured_prompt` in files that name `rullst-ai` and `.is_safe()` in files that name a guardrail type (`V13-AI-DEPRECATED-REMOVED`). |
| Security `with_distributed` and `AuditChain::new` removed | **Breaking**, from 13.0.0-alpha.6: `RateLimiter::with_distributed` and `AuditChain::new`, deprecated in 12.0.0, were removed. `with_distributed()` selected a distributed backend that does not exist, so the limiter refused every request: remove it (`try_with_distributed` still returns `RateLimitError::DistributedBackendUnsupported`), and share a budget between processes with `RedisRateLimiter` (feature `redis-rate-limit`). Replace `AuditChain::new(key, logger)` with `AuditChain::try_new(key, logger)?`, which rejects a key shorter than 32 bytes or with fewer than eight distinct byte values at start-up instead of building a chain that refuses every event. `cargo rullst upgrade` reports `AuditChain::new` and `.with_distributed()` in files that name `RateLimiter` (`V13-SECURITY-DEPRECATED-REMOVED`). |
| Queue `purge_completed_jobs` removed | **Breaking**, from 13.0.0-alpha.6: `Queue::purge_completed_jobs`, deprecated in 12.0.0, was removed. Despite its name it removed failed jobs: call `Queue::purge_failed_jobs`, which does the same, or `purge_completed_history` to remove completed jobs where the driver keeps them. The `QueueDriver::purge_completed_jobs` hook that custom drivers implement is unchanged. `cargo rullst upgrade` reports `.purge_completed_jobs()` calls in files that name `Queue` (`V13-QUEUE-PURGE-COMPLETED-REMOVED`). |
| Connect infallible `new` constructors removed | **Breaking**, from 13.0.0-alpha.6: the infallible `new` constructors of `AppleProvider`, `Auth0Provider`, `CognitoProvider`, `DiscordProvider`, `FacebookProvider`, `GithubProvider`, `GoogleProvider`, `LinkedinProvider`, `MicrosoftProvider` and `XProvider`, deprecated in 12.0.0, were removed, and `define_provider!` no longer generates one for a provider of the application's own. On invalid configuration, or mock credentials without the `mock` feature, they returned a disabled provider whose redirect was `about:blank` and whose requests failed. Call `try_new` with the same arguments and handle `ConnectError::InvalidConfiguration`, which names the field. `CredentialMode::Invalid` and `CredentialMode::is_invalid()`, which only such a provider reported, were removed; a `match` on `CredentialMode`, which is `#[non_exhaustive]`, keeps compiling through its wildcard arm. `cargo rullst upgrade` reports the built-in providers' `new` in files that name Connect, the `new` of a type the package defines with `define_provider!`, and `CredentialMode::Invalid` (`V13-CONNECT-INFALLIBLE-NEW-REMOVED`). |
| Connect `oauth_state` session fallback | **Deprecated**, from 13.0.0-rc.1: when the session holds no challenge from `begin_oauth_session` or `begin_oidc_session`, `rullst-connect`'s `AuthSession` and `AuthSessionForm` still validate the callback against a state that the application stored itself under the `oauth_state` session key, as applications did before 12.0. That state is consumed once and compared in constant time, but it has no expiry, PKCE verifier or OIDC nonce. Each callback that uses it now logs a `tracing` warning (without the state); the fallback is kept through 13.x. Start the login with `begin_oauth_session` or `begin_oidc_session` instead of inserting `oauth_state`, or move to the store-backed `challenge::begin_login` and `finish_login`. No `cargo rullst upgrade` rule locates it: `"oauth_state"` is also a common key of an application's own manual state handling, which is not deprecated. |
| `#[route]` marker removed | **Breaking**, from 13.0.0-alpha.6: the `#[route]` attribute of `rullst-macros` (`rullst::route`, `rullst_core::route`), deprecated in 12.0.0, was removed. It registered nothing: it returned the function unchanged and refused arguments. It has no replacement attribute: delete it and its import, and register the handler with `rullst::routes!` (`get("/path" => handler)`). `cargo rullst upgrade` reports the attribute and its imports (`V13-ROUTE-MARKER-REMOVED`). |
| ORM `schema_diff` removed | **Breaking**, from 13.0.0-alpha.6 (deprecated in 13.0.0-alpha.5, first announced for removal in 14.0): `rullst_orm::schema_diff` (`extract_tables_from_ast`, `ParsedTable`, `ParsedField`) was removed with its `syn` and `walkdir` dependencies, which every application with the ORM built. Nothing in Rullst called it, and it has no library replacement: write a migration from the models with `cargo rullst make:migration:auto`, or read their tables and columns with `cargo rullst inspect schema --json`. `cargo rullst upgrade` reports each use (`V13-ORM-SCHEMA-DIFF-REMOVED`). |
| ORM explicit save mode | **Breaking**, from 13.0.0-alpha.6: every `#[derive(Orm)]` and `#[derive(TursoModel)]` model declares what `save()` writes to a stored row, or fails to compile with an error that shows both choices. A `#[sqlx(skip)] pub snapshot: RowSnapshot` field (`rullst::orm::RowSnapshot`) writes only the columns that changed since the record was read (see ORM dirty tracking); `#[orm(full_row_save)]` on the struct writes every column, which is what a model without the field did until 13.0.0-alpha.5. A full-row save loses updates: when two requests read the same row and change different fields, the later `save()` writes the earlier request's field back as it read it (a student's profile edit erases the XP awarded meanwhile). Prefer the field: struct literals then add `snapshot: RowSnapshot::default()`, and a model that derives Serde marks it `#[serde(skip)]`. Keep `full_row_save` only for a model whose code relies on overwriting the whole row, or call `mark_all_dirty()` before those saves instead. A model with both choices fails too. Turso-primary models always write every column: they declare `#[orm(full_row_save)]`, and a `RowSnapshot` field on them, which they ignored, no longer compiles. `cargo rullst upgrade` reports each model without a valid choice at its struct name. The models the CLI writes have declared the field since 13.0.0-alpha.3; its Turso models (`make:model`, `make:chat-session` and the Turso Blank starter) now declare `full_row_save`, and `generate:models` names the field `row_snapshot` for a table that has a `snapshot` column. |
| Passkeys feature | **Breaking**, from 13.0.0-alpha.6: `rullst-auth`'s `auth::passkey` module (`PasskeyAuth`, `PasskeyConfig`, `Passkey`, the shared ceremony manager and `SqlitePasskeyStore`) and aws-lc-rs, which checks the ES256 keys and signatures, are compiled only with the new `passkeys` feature, so an application without passkeys builds neither. `sqlite` and `passkey-postgres` include it. In the `rullst` facade, `auth` no longer brings passkeys: enable `auth-passkeys` (`auth-sqlite` and `auth-passkey-postgres` include it). Nexus and the generated starters use no passkeys and do not enable it. The decisions are unchanged: aws-lc-rs replaced `p256` (the public-key check) and `ring` (the signature check) with the same results on differential tests and on the Wycheproof ECDSA P-256 vectors, and high-S signatures are still accepted. Without the feature, code that names `auth::passkey` fails with E0432 or E0433 ("could not find `passkey` in `auth`"); `cargo rullst upgrade` locates it when no manifest of the workspace enables passkeys (`V13-AUTH-PASSKEYS-FEATURE`). No other API changes. |
| Media processing states | **Breaking**, from 13.0.0-alpha.6 (`rullst-media`): `Processing` is `#[non_exhaustive]` and gained `Playable`. Bunny's API status 8 (`JitPlaylistsCreated`, just-in-time encoding with Premium Encoding) maps to `Playable` instead of `Processing`: its playlists exist, so Bunny's player streams the video while encoding goes on. Status 7 (`JitSegmenting`) stays `Processing`, because the first segments do not exist yet, and `Ready` still means status 4 (`Finished`). Bunny supports just-in-time playback only in its own player, so `MediaService` publishes a `Playable` video and grants it only `PlaybackKind::Embed`; `Hls` and `Mp4_720p` return `MediaError::Unsupported` until it is `Ready`. A published video whose next read is neither `Playable` nor `Ready` is withdrawn, as a `Ready` one was. Webhook status codes are a different numbering and still only trigger a refresh. A `match` on `Processing` outside `rullst-media` needs a wildcard arm; `Processing::is_playable()` and `Processing::allows(kind)` answer whether a video can be watched now and with which kind. `cargo rullst upgrade` reports each exhaustive `match` (`V13-MEDIA-PROCESSING-MATCH`). Reported by the plataforma application. |
| Non-exhaustive enums and structs | **Breaking**, from 13.0.0-alpha.6, the 13.0 public API freeze: so that a 13.x release can add a variant or a field without breaking applications, the public enums and the structs with public fields that can grow are `#[non_exhaustive]`. The enums are the errors (`StorageError`, `RealtimeError`, `WsError`, `DiError`, `ValidationError`, `TelemetryError`, `SecurityError`, `SriError`, `SiemSpoolError`, `AuthenticatedSiemSpoolError`, `DurableAuditError`, `AgeError`, `ConsentError`) and the statuses, kinds, modes and backends (`SubscriptionStatus`, `ModelOperation`, `ColumnDefault`, `OccurrenceState`, `MissedRunPolicy`, `PromptThreatCategory`, `RateLimitBackend`, `RedisRateLimitMode`, `JwtPolicyMode`, `JwtRevocationMode`, `CeremonyDurability`, `ReplayDurability`, `ConsentDurability`, `ParentPolicy`, `JsonCapability`, `SqlChatBackend`, `DistributedTraceKind`, `QueryFindingKind`, and IoT's `AnomalyState`, `NodeStatus`, `HarvesterState`, `PowerMode`, `PinMode`, `CoapMethod`, `CoapMessageType` and `ModbusFunction`). The structs include Nexus's `FieldMeta`, `RegistryEntry` and `NexusState`; Mail's `Message`, `Attachment`, `ResendDriver` and `SmtpDriver`; Connect's `ConnectUser`, `ExchangeParams`, `AuthCallback`, `HttpRequest`, `HttpResponse` and `TokenExchangeForm`; the WebAuthn types of `auth::passkey`, `Passkey` and `ApplicationJwtClaims`; Capital's `WebhookEvent`, `WebhookEventRecord` and `RevenueMetrics`; Core's `QueuedJob`, `QueuedJobDetail`, `TraceSpan`, `RealtimeMessage` and telemetry snapshots; AI's `Message`, `ToolParam`, `ProviderCapabilities`, `RagRetrievalError` and audit events; the ORM's `PaginationResult`, `PrivacyReport`, `ClaimedOutboxEvent`, `ModelCommittedEvent` and schema `Column`; Security's `TimingGuardConfig` and reports; IoT's data structs; and Studio's settings and reports. A `match` on one of these enums outside its crate needs a wildcard arm, and code outside the crate builds these structs with their constructors, because a literal no longer compiles, with `..Default::default()` either: `FieldMeta::new(name, label, kind).hidden().readonly()`, `RegistryEntry::new`, `NexusState::new`, `Message::new()` and its builders (Mail), `ExchangeParams::new(code).with_code_verifier(verifier).with_expected_nonce(nonce)`, `ConnectUser::new(id, name, access_token)`, `HttpRequest::new`, `HttpResponse::new(status, body)`, `TokenExchangeForm::new`, `Passkey::new`, `WebhookEvent::new(..).with_ends_at(..)`, `WebhookEventRecord::new`, `RevenueMetrics::new`, `QueuedJob::new`, `QueuedJobDetail::new(..).with_error(..)`, `TraceSpan::new`, `ToolParam::new`, AI's `Message::new`, `RagRetrievalError::new`, `RagAuditError::new`, `PaginationResult::new`, `PrivacyReport::new` and `TimingGuardConfig::new`; `AuthCallback` and `ClaimedOutboxEvent` start from `default()` and `ProviderCapabilities` from `PORTABLE` or `NONE`, then take field assignments. Reports, events and snapshots that Rullst returns are read, not built: a test deserializes one. Reading and assigning public fields keeps working. In `rullst-media`, `PlaybackKind`, `ProviderMode` and `sqlite::Lifecycle` are `#[non_exhaustive]` (besides `Processing`, see Media processing states), and so are `ProviderBinding`, `RemoteVideo`, `WebhookHeaders` and the store's `sqlite::Asset`: an application-owned `VideoProvider` reports `ProviderBinding::new(library, mode, environment)` and builds `RemoteVideo::new(id, library, title, description, processing, length_seconds, mp4_720p)`, and a Bunny webhook route passes `WebhookHeaders::new(version, algorithm, signature)` to `verify_notification`; Media's `Action` and `Scope` stay exhaustive on purpose, like Labs'. Models generated by the SaaS starter (`src/models/user.rs` and the subscription model) and `make:oauth apple` controllers before alpha.6 build `FieldMeta` and `AuthCallback` with literals; new projects use the constructors. Types whose next variant or field must break callers stay exhaustive and say why in their documentation: Labs' `Action`, `Teardown`, `LeaseStatus` and protocol v1 structs, Privacy's `AgeDecision`, `AgeOutcome`, `Assurance`, `AgeDeclaration`, and `AgeMethod` and `RiskLevel` (the input domain of the Verus-proven `AgePolicy::permits`), Auth's `CeremonyKind`, Core's `AttributePresence`, `CompletionStatus` and `AbortStatus`, IoT's `MqttQos` and `PinState`, Studio's `DistributedTraceStatus` and V1 trace wire types, and the newtypes `ValidatedJson`, `ValidatedForm`, `Inject`, `RawHtml` and the ORM's `Json`. `cargo rullst upgrade` reports each `match` without a wildcard arm (`V13-NON-EXHAUSTIVE-MATCH`) and each literal (`V13-NON-EXHAUSTIVE-LITERAL`) in a file that names the type's crate or reaches it through `use super::*;` from a module that imports it, and reviews literals whose origin it cannot tell (`V13-NON-EXHAUSTIVE-LITERAL-GLOB`). |
| Distributed tracing layer type | **Breaking**, from 13.0.0-alpha.6: `DistributedTelemetry::layer` returns `impl tracing_subscriber::Layer<S> + Send + Sync + 'static` instead of `tracing_opentelemetry::OpenTelemetryLayer<S, opentelemetry_sdk::trace::SdkTracer>`, so `opentelemetry_sdk` and `tracing-opentelemetry`, which break every few months, are no longer public dependencies and a 13.x release can update them. `registry().with(runtime.layer())`, `.with_filter(..)` and `.boxed()` keep working, and the exported spans and `TraceParent` are unchanged. Code that writes the layer's type writes `impl Layer<S>` or boxes it (`Box<dyn Layer<S> + Send + Sync>`). `OpenTelemetryLayer`'s own builder methods (`with_location`, `with_threads`, `with_level`, `with_target`, `with_tracked_inactivity`, `with_context_activation`, the `with_error_*` methods, `with_counting_event_filter` and `with_tracer`) no longer compile on it; drop them, because the minimized pipeline removes the span attributes and events they add before export. The subscriber type `S` must be `Send + Sync`, as every subscriber installed with `set_global_default` or `with_default` already is. |
| Validation field errors | **Breaking**, from 13.0.0-alpha.6: `ValidationError::ValidationError { errors, is_htmx }` carries `rullst::FieldErrors` (also `rullst::validation::FieldErrors`) instead of `validator::ValidationErrors`, so the error type of the `validator` crate is no longer part of Rullst's API. `errors.messages()` and `errors.codes()` return each field path's messages and validator codes as a `BTreeMap<String, Vec<String>>` (nested paths read `address.zip` and `items[0].name`), `errors.is_empty()` tells whether any field failed, and `errors.as_any().downcast_ref::<validator::ValidationErrors>()` reaches the `validator` errors with their parameters. Build the variant from `FieldErrors::validate(&payload)`, which runs the payload's constraints, or from `FieldErrors::default()`, and add a failure that only the handler can see with `errors.add(field, code, message)`. The JSON response (`{"errors": {"<path>": ["<message>"]}}`), the HTMX fragment, `Display` and `Debug` are unchanged. `rullst::Validate` and the bound of `ValidatedForm` and `ValidatedJson` stay those of `validator` 0.21, which the application's `#[derive(Validate)]` implements, so `validator` stays a public dependency. |
| Studio OpenAPI documents | From 13.0.0-alpha.6, `Studio::with_openapi` and `rullst::studio::api_playground::router` take any `serde::Serialize` document instead of utoipa 6's `OpenApi`: the `OpenApi` of utoipa 5, 6 or a later release, or a `serde_json::Value` read from a file. `utoipa` is no longer a public dependency, and `.with_openapi(ApiDoc::openapi())` compiles as before. **Breaking** only for an argument whose type came from the parameter: write the type for `Default::default()`, a `serde_json::from_str(..)` without one, or `.into()` (`utoipa::openapi::OpenApi::default()`, `serde_json::from_str::<serde_json::Value>(..)`). Studio serializes the document once and serves those bytes at `/studio/api/openapi.json`. `/studio/api` renders a utoipa document exactly as before, lists the operations of any OpenAPI 3.1 or 3.2 document, and for another one (such as 3.0) says that it cannot list them and links the JSON. |
| `chrono` replaced by `jiff` | **Breaking**, from 13.0.0-alpha.6: RustSec marked `chrono` unmaintained (RUSTSEC-2026-0543), so Rullst no longer depends on it and uses `jiff` 1. The ORM's date and time types are `rullst::orm::Timestamp` (for `chrono::DateTime<Utc>`), `rullst::orm::DateTime` (`NaiveDateTime`), `rullst::orm::Date` (`NaiveDate`) and `rullst::orm::Time` (`NaiveTime`), also as `rullst::db::*`: they wrap and dereference to jiff's types, convert to and from them, and store the same bytes in the same columns, so existing rows need no data migration. `rullst::orm::chrono` is gone and `rullst::orm::jiff` re-exports jiff; `RullstValue`'s chrono variants are replaced by `Timestamp`, `CivilDateTime`, `CivilDate` and `CivilTime`, and model fields and query values take the new types (`Timestamp::now()` for `Utc::now()`). `Locale::format_date`, `format_time` and `format_datetime` take jiff civil values by value (or a `&jiff::ZonedDateTime`); Mail's `Message::send_at` and `send_at` field, `MailAssertion::with_scheduled_at` and the `expires_at` of `AccountEvent::PasswordResetAt` and `EmailLoginAt`, and Capital's `Invoice::new` date and `Invoice.date`, take a `jiff::Timestamp`. Queued messages and invoices serialize as before. An application may keep chrono for its own code by declaring it; its own SQLx queries that bind or read chrono values then need SQLx's `chrono` feature on its own `sqlx` dependency. `cargo rullst upgrade` reports chrono where it meets these APIs (`V13-ORM-CHRONO-TYPES`, `V13-LOCALE-JIFF-DATES`, `V13-MAIL-JIFF-TIMESTAMPS`, `V13-CAPITAL-INVOICE-JIFF-DATE`). Details: [moving off `chrono`](#moving-off-chrono). |
| Messaging schedules use the scheduler's cron syntax | **Breaking**, from 13.0.0-alpha.6: `RecurringDefinition::new` (`rullst-messaging`, feature `schedules-postgres`) reads its five-field UTC cron expression with Core's POSIX syntax, as `Scheduler::task` does, instead of the `cron` crate's. Weekdays run from 0 to 7 (0 and 7 are Sunday) instead of 1 (Sunday) to 7 (Saturday), so `2-6` now means Tuesday to Saturday and Monday to Friday is `1-5`; names such as `MON-FRI` keep their meaning. When both the day of the month and the weekday are restricted, a day that matches either one runs the schedule, instead of a day that matches both. Each field must be valid on its own, so a field that starts or ends with `,`, `-` or `/` (`1, 2 * * *`, `/5 * * * *`), which the `cron` crate joined with its neighbour, or that runs a number into a name (`1jan`), which it split, is refused with `RecurringError::InvalidInput`. Definitions stored before the upgrade keep the meaning they were created with (deprecated until 14.0), and `PostgresRecurringStore::create` refuses to change one in place (`RecurringError::LegacyDefinition`): keep a stored schedule's expression as it is (its `RecurringMetadata::syntax()` is `CronSyntax::Legacy`), or cancel it and create the POSIX expression under a new name. `cargo rullst upgrade` reports each `RecurringDefinition::new` call whose expression is not a string literal that means the same under both syntaxes (`V13-MESSAGING-CRON-POSIX`), for review, with a literal's POSIX form for a schedule not yet stored where the rewrite is mechanical. Details: [Messaging schedules and POSIX cron](#messaging-schedules-and-posix-cron). |
| Labs pinned-runner names | **Breaking**, from 13.0.0-rc.1 (maintainer-approved after the alpha.6 API freeze, so that no public name says Experimental): in `rullst-labs`, `ExecutionProfile::LinuxExperimental { tools, receipt_key }` is `ExecutionProfile::PinnedRunner { tools, receipt_key }`, and `ResultEvidence::Experimental { receipt, observations }` is `ResultEvidence::SignedReceipt { receipt, observations }`; fields and behaviour are unchanged. Rename the paths in construction, `let … else` and `match` arms. Only the Rust names changed: both variants are still serialized as `LinuxExperimental` and `Experimental`, so profile digests, store bindings, stored jobs and signed receipts are byte-identical, a store created by an earlier release opens with the renamed profile, and a JSON or TOML configuration that names the profile keeps `"LinuxExperimental"` (the new names are not accepted there). `cargo rullst upgrade` reports `LinuxExperimental` and `ResultEvidence::Experimental` in Rust code, not in strings (`V13-LABS-VARIANTS-RENAMED`). |
| IoT simulator fixtures removed | **Breaking**, from 13.0.0-rc.1 (maintainer-approved after the alpha.6 API freeze): `rullst-iot` no longer has the `experimental-simulators` feature, the `hsm` and `pqc` modules, or `SimulatedHsmDevice`, `SimulatedHsmProfile`, `SimulatedPqcFixture` and `SimulatedMqttPayloadFormatter`. They only hashed bytes with SHA-256 or formatted a number; they were no HSM, post-quantum cryptography or MQTT client. Cargo refuses a dependency or `[features]` entry that enables the feature: remove it, and give a test that used a fixture its own fixed bytes (for example `sha2::Sha256::digest(seed)`, or `telemetry.value.to_string()` for the formatter). `cargo rullst upgrade` reports the feature on a `rullst-iot` dependency or in `[features]`, and the four type names in Rust code (`V13-IOT-SIMULATORS-REMOVED`). |
| Empty settings in staging and production | From 13.0.0-rc.1, an empty or unset setting that selects an offline fallback is a configuration error in staging and production instead of a silent mock: `AiClient::auto()` with no AI provider configured returns `AiError::ConfigError` naming `OPENAI_API_KEY`, `ANTHROPIC_API_KEY`, `GEMINI_API_KEY`, `DEEPSEEK_API_KEY`, `GROQ_API_KEY` and `OLLAMA_HOST` (until then it answered every prompt with offline fixture text), and a client from `AutoAiConfig::into_client()` without a provider fails each request; newly generated Turso Blank and API starters stop at start-up when `TURSO_DATABASE_URL` is empty instead of writing the application's data to the local `TURSO_OFFLINE_PATH` file; newly generated billing code (`make:billing`, the SaaS starter) refuses an empty `BILLING_API_KEY` or `BILLING_WEBHOOK_SECRET` in staging as it already did in production, and the SaaS starter's development `.env` sets `mock_` values for them. Set the real value, or an explicit `mock_*` value to keep the offline fixture on purpose (production billing still refuses `mock_*`). Development and test keep the fallbacks. These checks resolve staging and production as `Server` does: the process `RULLST_ENV`, then `APP_ENV`, then either one from `.env`, then `[app] env` in `Rullst.toml`. `TursoOrm::init_from_env`, `TursoStore::connect` and `S3Credentials::from_env` cannot see the runtime environment and are unchanged; an application that calls them refuses an empty value in production itself. Code generated by earlier releases is unchanged. |
| Early configuration read | From 13.0.0-rc.2, a `RullstConfig::global()` read before `Server` starts no longer freezes the defaults: `Server` replaces them with the loaded `Rullst.toml`, so later reads see `[app] env` and the other settings, and logs a warning that names the early read when the two differ (a reference taken earlier keeps the defaults). It also warns when a configuration installed with `RullstConfig::set_global` before the `Server` differs from `Rullst.toml`, which stays the global one. In 13.0.0-rc.1 the defaults stayed, silently. |
| Nexus AI setup text | From 13.0.0-rc.2, Nexus's AI setup answer and chat page say that provider keys are read from the process environment, not from `.env`, which is what `AutoAiConfig` always did; before 13.0.0-rc.2 they told the reader to add the keys to `.env`, where they were never read. |
| Loopback environment at build time | From 13.0.0-rc.2, `LocalStudioAccess::protect_router` and the loopback `NexusAuthPolicy` resolve the environment as `Server` does (the process `RULLST_ENV`, then `APP_ENV`, then either one from `./.env`, then `[app] env` in `./Rullst.toml`; an invalid value, or a malformed or unreadable `.env` or `Rullst.toml` that the resolution has to read, refuses) where 13.0.0-rc.1 read the process variables only. In a debug build whose `.env` or `[app] env` sets staging or production, an explicit loopback policy now fails with `LocalAccessRequiresDebugBuild`, `NexusAuthPolicy::local_development_or_basic_from_env()` (generated by `cargo rullst add nexus`) requires the `NEXUS_ADMIN_*` credentials (and Basic Auth needs verified TLS), and `local_development_or_application()` (the SaaS starter) uses the application's sign-in. `rullst::config::project_environment()` is the new function for that resolution. |

The [12.0→12.1 guide](migration-v12-1.md) still applies to applications that have
not adopted the 12.1 account, payment and deployment changes. Skipping directly
to 13 does not perform those application/database migrations.

### `html!` returns `Markup`

`cargo rullst upgrade` reports `V13-HTML-MARKUP-RETURN` for a function that
declares a `String` (`String`, `Html<String>`, `Result<String, _>`) and
returns `html!`, and `V13-HTML-RAW-MARKUP` for `RawHtml` around `html!`
output. Before:

```rust,ignore
use rullst::html;
use rullst::html::RawHtml;

fn badge(label: &str) -> String {
    html! { <span class="badge">{label}</span> }
}

fn rows(names: &[&str]) -> String {
    let rows: String = names
        .iter()
        .map(|name| html! { <tr><td>{name}</td><td>{RawHtml(badge("new"))}</td></tr> })
        .collect();
    html! { <table>{RawHtml(rows)}</table> }
}
```

After:

```rust
use rullst::html;
use rullst::html::Markup;

fn badge(label: &str) -> Markup {
    html! { <span class="badge">{label}</span> }
}

fn rows(names: &[&str]) -> Markup {
    let rows: Markup = names
        .iter()
        .map(|name| html! { <tr><td>{name}</td><td>{badge("new")}</td></tr> })
        .collect();
    html! { <table>{rows}</table> }
}

assert_eq!(
    rows(&["<Ana>"]),
    "<table><tr><td>&lt;Ana&gt;</td><td><span class=\"badge\">new</span></td></tr></table>"
);
```

Keep `RawHtml` (or `Markup::from_trusted`) only for trusted HTML produced
outside `html!`, such as a sanitizer's output, and never for request data.

### Projects generated by the 12.0 CLI

The 12.0.0 and 12.1.2 CLIs generate the same Rust sources, `Cargo.toml`,
`Rullst.toml` and `.env` for the Blank and Blog starters, so the rows above and
their findings apply unchanged. Three generated files differ; `cargo rullst
upgrade` reports each under the "Build files from the 12.0 CLI" row:

- `.cargo/config.toml` contains a `[target.x86_64-pc-windows-msvc]` block whose
  `rustflags` pass the unsupported MSVC linker flag `/DEBUG:FASTLINK`
  (`V13-MSVC-FASTLINK`). Delete that block; 12.1 no longer generates it.
- `.gitignore` lists `/Cargo.lock` (`V13-CARGO-LOCK-IGNORED`). Remove that line
  and commit the lockfile, so builds and deployments use the versions you
  tested. The upgrade itself works without a committed lockfile.
- A Dockerfile written by `--docker` or `dockerize` runs
  `cargo build --release` (`V13-DOCKER-UNLOCKED-BUILD`). Add `--locked` once
  the lockfile is committed.

The starter's `rullst-orm` dependency relies on default features; since
13.0.0-alpha.3 `rullst-orm` has none, so after the upgrade it has no SQLx
driver until the backend is named. The `V13-ORM-DEFAULT-FEATURES` finding
gives the fix.

### Moving off `chrono`

RustSec published
[RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543.html)
on 2026-11-17: `chrono` is unmaintained. The advisory reports no
vulnerability, and the `chrono` maintainer recommends `jiff` or `time`. Up to
13.0.0-alpha.5 `chrono` 0.4 was a public dependency of Rullst 13, so
13.0.0-alpha.6 removes it from every Rullst crate and uses
[`jiff`](https://docs.rs/jiff/1) 1 instead. This section details the
"`chrono` replaced by `jiff`" row. Your application may keep using `chrono`
in its own code: declare it in your own `Cargo.toml` and convert values where
they reach a Rullst API.

**Database columns.** SQLx 0.9 has date/time codecs only for `chrono` and
`time`, and Rust's orphan rule prevents Rullst from implementing SQLx's traits
for jiff's types. The ORM therefore owns four column types in
`rullst_orm::temporal`, also exported as `rullst::orm::*` and `rullst::db::*`:

| `chrono` type (to alpha.5) | Rullst type (from alpha.6) | Wraps | Schema helper |
| :--- | :--- | :--- | :--- |
| `DateTime<Utc>` | `rullst::orm::Timestamp` | `jiff::Timestamp` | `timestamp_tz()`, and `timestamps()` |
| `NaiveDateTime` | `rullst::orm::DateTime` | `jiff::civil::DateTime` | `timestamp()` |
| `NaiveDate` | `rullst::orm::Date` | `jiff::civil::Date` | `date()` |
| `NaiveTime` | `rullst::orm::Time` | `jiff::civil::Time` | `time()` |

Each type converts to and from the jiff type with `From` and dereferences to
it, so jiff's methods apply (`at.as_second()`). The ORM types also have
their own arithmetic and accessors, which take ORM values and return an ORM
value where the result is a date or a time: `checked_add`, `checked_sub`,
`saturating_add`, `saturating_sub`, `duration_since` and `duration_until` on
`Timestamp`, `DateTime` and `Date`; `tomorrow` and `yesterday` on `DateTime`
and `Date`; `days_since` and `days_until` on `Date`; and `date()` and `time()`
on `DateTime`. Do not convert to jiff and back for these: an `.into()` on
their result turns an ORM value into itself, which clippy reports as
`useless_conversion`. Convert with `.into()` only what jiff's own methods
return. `Display`, `Debug`, serde and `FromStr` are byte for byte those of
the `chrono` type it replaces (a `Timestamp` displays
as `2026-10-15 09:30:00.500 UTC` and serializes as
`"2026-10-15T09:30:00.500Z"`), and parsing accepts every form `chrono`
accepted first, then jiff's own forms (`FromStr::Err` is `jiff::Error`). The
jiff value behind `Deref` formats in jiff's style
(`2026-10-15T09:30:00.5Z`). The types are also `Copy`, `Ord` and `Hash`, and
`Timestamp::now()` reads the system clock. `rullst::orm::chrono`
(`rullst_orm::chrono`) is removed, and `rullst::orm::jiff` re-exports the jiff
crate that these types use. Step 20 of the
[alpha.5 to alpha.6 checklist](#upgrading-an-alpha5-application-to-alpha6)
maps chrono's methods to jiff's (`format` to `strftime`, `parse_from_str` to
`strptime`, `timestamp` to `as_second`, …). Use the new types in model fields (also inside
`Option`), in `#[derive(Nexus)]` models and as query values. In
`RullstValue`, the variants `Timestamp`, `CivilDateTime`, `CivilDate` and
`CivilTime` replace `DateTime`, `NaiveDateTime`, `Date` and `Time`. Your own
SQLx queries can bind and read the new types on the strict pools; the SQLx
`Any` pool has no codec for them, as it had none for `chrono`. If your own
SQLx code binds or reads `chrono` values (or names `sqlx::types::chrono`),
enable the `chrono` feature on your own `sqlx` dependency, because Rullst no
longer enables it. `rullst::db::*` glob-exports `DateTime`, `Date`, `Time` and
`Timestamp`, so a module that also has `use chrono::prelude::*` gets
ambiguous names: import the types it uses by name.

**Stored data needs no migration.** On SQLite, PostgreSQL, MySQL and MariaDB
the new types write exactly the bytes that the `chrono` types wrote, and they
read every form those types read. Existing rows need no data migration, and
old and new rows can share a column. `Default` gives the same values as
before: 1970-01-01 for `Date`, 1970-01-01T00:00:00 for `DateTime`, the Unix
epoch for `Timestamp` and midnight for `Time`.

jiff's range is narrower than `chrono`'s. A value outside it is a decode or
parse error, never a panic or a clamped value:

- `DateTime`, `Date` and `Time` hold years -9999 to 9999.
- `Timestamp` holds `-9999-01-02T01:59:59Z..=9999-12-30T22:00:00.999999999Z`.
  The common end-of-time sentinel `9999-12-31 23:59:59` in a `timestamp_tz()`
  column no longer reads: the error names the range and suggests NULL in an
  `Option<Timestamp>` field for "no end", a value within the range, or reading
  the column as a civil `DateTime`, which keeps the full range. Find such
  rows before upgrading:
  `SELECT id FROM events WHERE ends_at > '9999-12-30 22:00:00+00'` on
  PostgreSQL, or `> '9999-12-30 22:00:00'` on MySQL/MariaDB.

A few stored values read differently; none of them is a value Rullst writes:

- a leap second (`:60`) reads as second 59, with the same fraction;
- a few lenient text forms that only `chrono` read from a stored timestamp,
  such as a space before the offset or a `UTC` suffix, no longer decode;
- a Nexus date-time whose UTC instant falls in the year 10000 may fail on the
  strict PostgreSQL or MySQL/MariaDB pools.

**APIs outside the database take jiff's own types:**

- **Core.** `Locale::format_date(date: impl Into<jiff::civil::Date>, style)`,
  `format_time(time: impl Into<jiff::civil::Time>, style)` and
  `format_datetime(value: impl Into<jiff::civil::DateTime>, date_style,
  time_style)` used to take `&impl chrono::Datelike` and `Timelike`. Pass a
  civil value by value: an ORM `Date`, `Time` or `DateTime` converts as it
  is, and `*value` turns an ORM `DateTime` into the civil date-time that
  `format_date` and `format_time` also accept. Each also accepts a
  `&jiff::ZonedDateTime`, so for an instant pass
  `&jiff::ZonedDateTime` in the reader's zone
  (`at.in_tz("America/Sao_Paulo")?`); looking a zone up by name needs jiff's
  time zone database, which `jiff = "1"` with its default features in your
  own `Cargo.toml` provides. The formatted text is unchanged. Every
  Core build now depends on `jiff`. The scheduler's API is unchanged, and the
  `scheduler-tz` feature still adds the IANA time zone database.
- **Mail.** `Message.send_at` is an `Option<jiff::Timestamp>`, and
  `Message::send_at(timestamp: impl Into<jiff::Timestamp>)` and the memory
  driver's assertion `MailAssertion::with_scheduled_at(expected: impl
  Into<jiff::Timestamp>)` take one. The `expires_at` field of
  `AccountEvent::PasswordResetAt` and `AccountEvent::EmailLoginAt` is also a
  `jiff::Timestamp`.
- **Capital.** `Invoice.date` is a `jiff::Timestamp`, and
  `Invoice::new(invoice_id, customer_email, date: impl
  Into<jiff::Timestamp>, currency)`.
- An ORM `Timestamp` passes to these methods as it is; assign one to the
  fields with `.into()`.
- Messaging, Security and Auth have no public change. The serialized forms
  do not change: messages queued as JSON before the upgrade deliver at their
  time, and an invoice's JSON is byte for byte the same.

**Typical rewrites.** In the right column, `Timestamp`, `SignedDuration` and
`at` are jiff's types. An ORM `Timestamp` dereferences to `jiff::Timestamp`,
so write `*at` where an expression needs the jiff value itself.

| To alpha.5 (`chrono`) | From alpha.6 (`jiff`) |
| :--- | :--- |
| `Utc::now()` | `jiff::Timestamp::now()`, or `rullst::orm::Timestamp::now()` for a model field |
| `Utc::now() + Duration::minutes(5)` | `Timestamp::now() + SignedDuration::from_mins(5)`, or `Timestamp::now().checked_add(SignedDuration::from_mins(5))?`, which returns an error instead of panicking at the end of jiff's range |
| `at.timestamp()` | `at.as_second()` |
| `NaiveDate::from_ymd_opt(2026, 10, 22)` | `jiff::civil::Date::new(2026, 10, 22)?` (or `jiff::civil::date(2026, 10, 22)` for a constant) |
| `"2026-10-15T09:30:00Z".parse::<DateTime<Utc>>()` | `"2026-10-15T09:30:00Z".parse::<Timestamp>()` |
| `at.format("%d/%m/%Y")` | `at.strftime("%d/%m/%Y")` |
| `at.naive_utc()` | `jiff::tz::TimeZone::UTC.to_datetime(at)` |

```rust
use rullst::orm::jiff::{civil, SignedDuration, ToSpan};
use rullst::orm::{Date, DateTime, Timestamp};

// A `timestamp_tz()` field and an instant five minutes later.
let created_at = Timestamp::now();
let expires_at = created_at.checked_add(SignedDuration::from_mins(5))?;
assert_eq!(expires_at.as_second() - created_at.as_second(), 300);

// `Display` keeps chrono's text; the jiff value behind `Deref` has jiff's.
let at: Timestamp = "2026-10-15T09:30:00.5Z".parse()?;
assert_eq!(at.to_string(), "2026-10-15 09:30:00.500 UTC");
assert_eq!((*at).to_string(), "2026-10-15T09:30:00.5Z");

// A `date()` field. Mail and Capital take an ORM `Timestamp` or a jiff one.
let due: Date = civil::Date::new(2026, 10, 22)?.into();
assert_eq!(due.to_string(), "2026-10-22");
let invoice = rullst::capital::Invoice::new("INV-1", "ana@example.com", created_at, "BRL");
let reminder = rullst::mail::Message::new().send_at(expires_at);

// Arithmetic on an ORM value returns an ORM value: no `.into()` round trip.
let class_at: DateTime = "2026-10-15T18:30:00".parse()?;
let reminder_at: DateTime = class_at.checked_sub(2.hours())?;
let next_week: Date = class_at.date().saturating_add(7.days());
assert_eq!(next_week.days_since(class_at.date()), 7);
assert_eq!(reminder_at.duration_until(class_at), SignedDuration::from_hours(2));

// Compare like with like: `*` gives the jiff value behind an ORM value.
let doors_open: civil::DateTime = civil::date(2026, 10, 15).at(18, 0, 0, 0);
assert!(*class_at > doors_open);
assert!(class_at > DateTime::from(doors_open));
# let _ = (invoice, reminder);
# Ok::<(), Box<dyn std::error::Error>>(())
```

**`DateTime` and `DateTime`.** `rullst::orm::DateTime` and
`jiff::civil::DateTime` are different types with the same name, and so are the
other three pairs. A comparison or an argument that mixes them fails with
E0308 "mismatched types", whose note says that the two types "have similar
names, but are actually distinct types". It usually comes from a `*` in front
of an ORM value compared with a value an ORM method returned, as in
`*class_at <= now.saturating_add(1.hours())` where `now` is an ORM
`DateTime`. Compare like with like: drop the `*` there, dereference the ORM
side when the other side is jiff's (`*class_at > doors_open`), or convert the
jiff side (`class_at > DateTime::from(doors_open)`). Cross-type
`PartialEq`/`PartialOrd` against `jiff` is intentionally omitted in 13.x
because adding a second comparison impl breaks type inference (`E0283`) on
`.parse()`, `.into()`, `serde_json::from_str()`, and `Default::default()` (and
reverse impls on `jiff` types would also break pure-`jiff` code across crates
that depend on `rullst-orm`).

**How `cargo rullst upgrade` helps.** Four `MUST-CHANGE` rules, all
introduced in 13.0.0-alpha.6, report the code that passes or reads `chrono`
values where Rullst now takes the new types. Each one names the "`chrono`
replaced by `jiff`" row and the replacement to apply by hand:

- `V13-ORM-CHRONO-TYPES`: `chrono` types in model fields, Nexus models and
  query values, and `rullst::orm::chrono` paths;
- `V13-LOCALE-JIFF-DATES`: `Locale::format_date`, `format_time` and
  `format_datetime` calls;
- `V13-MAIL-JIFF-TIMESTAMPS`: `Message::send_at`, `with_scheduled_at` and the
  `expires_at` of the account events;
- `V13-CAPITAL-INVOICE-JIFF-DATE`: `Invoice::new` and `invoice.date`.

### Messaging schedules and POSIX cron

The `cron` crate depends on `chrono`, so 13.0.0-alpha.6 also stops using it
for Messaging's durable recurring publications (`schedules-postgres`, facade
`messaging-schedules-postgres`); see the "Messaging schedules use the
scheduler's cron syntax" row. A new `RecurringDefinition` now reads its five
fields exactly like [Core's `Scheduler::task`](crates/core.md), with POSIX
semantics in UTC:

| | Up to alpha.5 (the `cron` crate) | From alpha.6 (POSIX, like `Scheduler::task`) |
| :--- | :--- | :--- |
| Weekday numbers | 1 = Sunday to 7 = Saturday; 0 is rejected | 0 to 7: 0 and 7 are Sunday, 1 is Monday |
| Day-of-month and weekday both restricted | both must match | either one matches |
| A field that starts or ends with `,`, `-` or `/` | joined with its neighbour, which shifts the later fields | rejected |

Weekday names (`Mon`, `Mon-Fri`) mean the same day in both syntaxes. The same
text can change meaning, as these examples show:

| Expression | Up to alpha.5 | From alpha.6 |
| :--- | :--- | :--- |
| `0 9 * * 1` | Sundays at 09:00 | Mondays at 09:00 |
| `0 9 * * 2-6` | Monday to Friday | Tuesday to Saturday |
| `0 9 * * 7` | Saturdays | Sundays |
| `0 9 * * 0` | rejected | Sundays |
| `0 0 1 * Mon` | the 1st, when it is a Monday | the 1st of every month, and every Monday |
| `1, 2 * * *` | accepted, with `1,` and `2` joined into one field | rejected by `RecurringDefinition::new` |

Definitions stored before the upgrade keep their meaning. Each definition
records the syntax it was created with, and a definition stored without that
record is read with the earlier `cron`-crate rules, now called the legacy
syntax. `RecurringDefinition::syntax()` and `RecurringMetadata::syntax()`
return `CronSyntax::Posix` or `CronSyntax::Legacy`
(`rullst::messaging::schedules::CronSyntax`, `#[non_exhaustive]`), and
`create` and `schedules()` return the metadata, so inspection lists show
which definitions are legacy. The legacy syntax is deprecated: reading such
definitions is planned for removal in 14.0. An expression that only the
legacy syntax accepted, such as `1, 2 * * *`, is refused by
`RecurringDefinition::new` with its own `InvalidInput` message, while a stored
definition with it keeps running. A legacy definition deserialized from JSON
exported before the upgrade keeps its syntax, and `create` accepts it, so an
export and import moves schedules without changing their meaning.
`RecurringDefinition::posix_equivalent()` returns the POSIX expression whose
occurrences are exactly those of a definition (`0 9 * * 1`, Sundays in the
legacy syntax, gives `0 9 * * 0`), or `None` when there is none: both day
fields restricted, tokens that joined into another field, or a result over 128
bytes. A POSIX definition returns its own expression.

`cargo rullst upgrade` reports `V13-MESSAGING-CRON-POSIX` at each
`RecurringDefinition::new` call whose expression is not a string literal that
means the same in both syntaxes, and gives a literal's POSIX form when the
rewrite is mechanical. What to do depends on whether that schedule is already
stored:

- **A schedule already stored** (created before the upgrade). Calling
  `create` again at startup with the same name and the same expression
  replays: it returns the stored metadata with `syntax() ==
  CronSyntax::Legacy`, logs a warning and keeps the old meaning (`0 9 * * 1`
  stays Sundays), so startup does not fail. Leave the code as it is to keep
  the legacy schedule until 14.0. To move it to POSIX, cancel it and create
  the POSIX expression (`posix_equivalent()` of the stored definition, when it
  has one) under a new name. Any other definition under a legacy name, the
  rewritten expression included (`0 9 * * 0`), fails with
  `RecurringError::LegacyDefinition`: "schedule name is held by a legacy cron
  definition; keep its expression to keep it running, or cancel it and create
  the POSIX definition under a new name". A cancelled name can never be
  reused.
- **A new schedule.** Write the expression in the POSIX syntax: subtract one
  from each weekday number, or use weekday names, and where an expression
  restricts both the day of the month and the weekday, decide whether you
  mean "both" or "either".

Check expressions read from configuration or a database yourself. Plan a
rollback as a database restore: a 13.0 prerelease before alpha.6 cannot read
definitions that record their syntax, so take a backup before alpha.6 creates
its first definition.

## Upgrading an alpha.2 application to alpha.3

This checklist moves an application from 13.0.0-alpha.2 to 13.0.0-alpha.3.
The rows above that name alpha.3, and the ORM database-managed columns, ORM
dirty tracking and Omni rows, are the changes in between. The
[rehearsal on generated starters](tutorials/36-assisted-framework-upgrades.md#1300-alpha2-to-1300-alpha3)
shows the expected result.

1. **Prepare.** Work on a branch with a clean tree and a committed
   `Cargo.lock`, record the current `cargo test` result, and back up every
   database (check that the backup restores).
2. **Install the alpha.3 CLI.**
   `cargo install cargo-rullst --version =13.0.0-alpha.3 --locked --force`,
   then `rullst --version` must print `13.0.0-alpha.3`.
3. **Name the features.** `rullst` (which enabled `orm`, `drivers-all` and
   `queue-sqlite`) and `rullst-orm` (`drivers-all`) have no default features
   any more. A dependency that relied on them lists what the application
   uses, for example
   `rullst = { version = "=13.0.0-alpha.3", default-features = false, features = ["orm", "strict-sqlite", "queue-sqlite"] }`
   (`drivers-all` keeps the three SQLx drivers). Remove `offline-sync` from
   `rullst` and `rullst-core` features. Projects generated by `cargo rullst
   new` already disable the defaults and list their features.
4. **Inspect.** Run `cargo rullst upgrade --dry-run` and fix every
   `MUST-CHANGE` finding first (`V13-OFFLINE-SYNC-REMOVED` is the one alpha.3
   adds). These findings concern alpha.3 changes and usually need an edit:
   - `V13-ORM-SKIP-MANAGED-COLUMNS`: replace `#[orm(skip)]` with
     `#[orm(db_default)]` on `User::is_admin` and `User::session_epoch` (SaaS,
     LMS and `cargo rullst auth` models generated by alpha.2) and on any
     other column the database manages. No schema change is needed.
   - `V13-ORM-TRANSACTION-ERRORS`: `Orm::transaction` returns its closure's
     own error type, so match that error instead of `DatabaseError`. A
     closure whose error type lacks `From<rullst_orm::Error>` (such as
     `String`) no longer compiles, which `cargo check` reports; return
     `rullst_orm::Error` or an application error that wraps it.
   - `V13-RULLST-DEFAULT-FEATURES` and `V13-ORM-DEFAULT-FEATURES`: step 3.
   - `V13-CONNECT-GITHUB-EMAIL`: the GitHub provider now returns the primary
     address and GitHub's verified flag; link or create accounts on it only
     when `email_verified == Some(true)`.
   - `V13-OMNI-REMOVED` and `V13-OFFLINE-SYNC-REMOVED`: replace the Omni
     shell with `cargo rullst make:pwa`, as the Omni row describes.

   The plan reads the application's version from its manifests and
   `Cargo.lock` and applies only the rules introduced after 13.0.0-alpha.2,
   which are the ones above; its `Rules:` line says how many earlier rules it
   skipped. If it names 13.0.0-alpha.1 instead, a requirement still has the
   caret form of the alpha.1 CLI (`"13.0.0-alpha.1"`), and the alpha.2 rules
   are listed too. `--all-rules` also lists the rules for the 12.x to 13
   changes that alpha.2 already contained, such as `V13-REFERRER-NO-REFERRER`,
   `V13-MAIL-FACADE-CONFIG`, `V13-LMS-RECORD-PROGRESS` and
   `V13-HOT-RELOAD-MACHINE-ENDPOINTS`; an alpha.2 application already runs
   with those changes, so they need no edit for this step.
5. **Apply.** `cargo rullst upgrade` pins every Rullst dependency, including
   direct `rullst-auth`, `rullst-security` or `rullst-connect` lines, to
   `=13.0.0-alpha.3`, runs `cargo fix` and `cargo check --locked`, and
   restores the files if a step fails (`--keep-on-failure` keeps the failed
   state for diagnosis). Make the edits from step 4, then update the
   dependencies of the changelog's Dependency security entries that the
   lockfile contains:
   `cargo update -p ammonia -p rustls-webpki -p webpki-roots -p webpki-root-certs`.
6. **Read the alpha.3 rows that no rule locates** and adjust the application
   where it depends on them: ORM transactional migrations and the pool (no
   `Orm::pool()` inside a `within_transaction()` migration), Connect mock
   credentials and Connect mock authorization URL (mock credentials need the
   `mock` feature, `oauth-mock` on the facade), Production log defaults
   (health probes are no longer logged, SQLx INFO events are hidden, and an
   invalid `RULLST_LOG_HEALTH_PROBES` stops startup), and the opt-in ORM
   dirty tracking, Nexus time zone (`Nexus::with_time_zone`, in the Nexus
   dates and times row) and Account mail language and product name. Workarounds
   for alpha.2 defects that the changelog's "Fixes from alpha.2 dogfooding"
   lists, such as raw SQL to filter on `is_admin`, can then go.
7. **Verify** with the production feature set: `cargo build`, `cargo test`
   and `cargo clippy --all-targets -- -D warnings`; `db:migrate` against a
   restored copy of the production database; then sign-in, "Sign out
   everywhere", Nexus access for an `is_admin` account, each configured
   provider and the health probes on staging before production.

## Upgrading an alpha.3 application to alpha.4

This checklist moves an application from 13.0.0-alpha.3 to 13.0.0-alpha.4.
The rows above that name alpha.4 are the changes in between. Most of them
change the CLI and the files it generates. In the framework crates,
`#[derive(Orm)]` now implements `FromRow` and Rullst no longer enables SQLx's
macros, the facade's `nexus` feature leaves out the AI assistant, every TLS
connection uses aws-lc-rs, and some internals are hidden from the API
documentation. Work through the steps in order.

1. **Prepare.** Work on a branch with a clean tree and a committed
   `Cargo.lock`, record the current `cargo test` result, and back up every
   database (check that the backup restores).
2. **Install the alpha.4 CLI.**
   `cargo install cargo-rullst --version =13.0.0-alpha.4 --locked --force`,
   then `rullst --version` must print `13.0.0-alpha.4`. `cargo rullst green`
   (the former `footprint`) is part of this package; there is nothing else to
   install. `cargo rullst ai` was removed: use your editor's or terminal's AI
   assistant with the project's `AGENTS.md` (`cargo rullst generate:ai-context`)
   and the published [`llms.txt`](https://rullst.github.io/Rullst/llms.txt).
3. **Inspect.** `cargo rullst upgrade --dry-run` applies only the rules
   introduced after 13.0.0-alpha.3. These eight can appear:
   - `V13-ORM-FROM-ROW` (`MUST-CHANGE`, step 5): a model that derives
     `FromRow` beside `Orm`. Every model generated before alpha.4 does
     (`#[derive(Debug, Clone, FromRow, Orm)]`).
   - `V13-SQLX-MACROS` (`MUST-CHANGE`, step 5): a SQLx derive on a struct or
     enum that is not a model, or a `sqlx::query!`-style macro, while no
     manifest enables SQLx's `derive` or `macros` feature.
   - `V13-SQLX-TLS-RING` (`REVIEW`, step 6): a `sqlx` dependency or a
     `[features]` entry that enables `tls-rustls`, `tls-rustls-ring` or
     `tls-rustls-ring-webpki`. Projects generated before alpha.4 list
     `tls-rustls`.
   - `V13-NEXUS-AI-FEATURE` (`REVIEW`, step 7): a `rullst` dependency with
     `nexus` or `nexus-tz` but not `nexus-ai`, or a `rullst-nexus` dependency
     without default features and without `ai`.
   - `V13-CLI-AI-REMOVED`, `V13-CLI-SELF-UPDATE-REMOVED`,
     `V13-DEPLOY-TARGETS-REMOVED` and `V13-DEPLOY-GENERATORS-REMOVED`
     (`REVIEW`, step 9): scripts that run removed commands, and the files of
     the removed deploy targets and generators.

   The 13.0.0-alpha.5 CLI adds five rules for alpha.4 changes that the
   alpha.4 CLI does not locate: `V13-SQLX-TLS-NATIVE-ROOTS` (step 6),
   `V13-CLI-MIGRATION-AUTO-STATUS` and `V13-CLI-BLUEPRINTS-REMOVED` (step 9),
   and `V13-DEPLOY-SQLITE-URL` and `V13-DEPLOY-CADDY-HEALTH` (step 10).
   Steps 9 to 11 also list changes that no rule locates; read them even when
   the plan has no finding.
4. **Apply, keeping a failed state.** A model that still derives `FromRow`
   does not compile against alpha.4, and one without it does not compile
   against alpha.3, so the edits of step 5 come after the version change. Run
   `cargo rullst upgrade --keep-on-failure`: it pins every Rullst dependency
   to `=13.0.0-alpha.4`, runs `cargo fix` and `cargo check --locked`, and,
   when they fail, keeps the edited files instead of restoring them and names
   the must-change findings. When the plan has no `MUST-CHANGE` finding, a
   plain `cargo rullst upgrade` is enough; go on with step 6. From the
   13.0.0-alpha.5 CLI, a plain `cargo rullst upgrade` stops before changing
   anything while the plan has must-change findings, so `--keep-on-failure`
   is how it applies the versions first.
5. **Fix the models and SQLx macros.**
   - Remove `FromRow` from each model's derive list and from the `use` line
     that imports it: `#[derive(Debug, Clone, FromRow, Orm)]` becomes
     `#[derive(Debug, Clone, Orm)]`, and `use rullst::db::{Orm, FromRow, RowSnapshot};`
     becomes `use rullst::db::{Orm, RowSnapshot};`. A model that keeps its
     own `FromRow` (hand-written, or SQLx's derive) declares
     `#[orm(custom_from_row)]` instead.
   - For SQLx derives on other types (`FromRow`, `Type`, `Encode`, `Decode`)
     and `sqlx::query!`-style macros, add `derive` or `macros` to the features
     of the application's own `sqlx` dependency. This compiles `sqlx-macros`
     again ([Build times](build-times.md)).
6. **Switch SQLx to aws-lc-rs.** In the application's `sqlx` dependency and
   in any `[features]` entry, replace `tls-rustls` (or `tls-rustls-ring`,
   `tls-rustls-ring-webpki`) with `tls-rustls-aws-lc-rs`. SQLx prefers ring
   whenever any crate enables it, so one such feature keeps every database
   connection on ring while Rullst's other TLS connections use aws-lc-rs. Keep
   the `sqlx` dependency itself: the CLI reads it to recognise a SQLx project.
   The alpha.4 CLI does not report `tls-rustls-ring-native-roots` (the alpha.5
   CLI reviews it as `V13-SQLX-TLS-NATIVE-ROOTS`), because switching it
   changes the trusted roots: SQLx 0.9 has no aws-lc-rs feature with the
   operating system's roots, and `tls-rustls-aws-lc-rs` trusts the bundled
   WebPKI roots. Switch, passing a private CA with the connection's
   `sslrootcert` or `ssl-ca` option, or keep it and record why (TLS crypto
   provider row,
   [cryptography providers](security-architecture.md#cryptography-providers)).
7. **Decide on the Nexus AI assistant.** If the application uses
   `/nexus/chat`, add `nexus-ai` to the `rullst` features (or `ai` to a
   `rullst-nexus` dependency without default features). Otherwise nothing is
   needed: both chat routes answer `404 Not Found` with a notice, the panel
   shows no assistant link, and Nexus no longer brings `rullst-ai` into the
   build.
8. **Validate.** Run `cargo rullst upgrade` again. It makes no further version
   edits and checks the result with `cargo fix` and `cargo check --locked`.
9. **Update scripts, CI and other tools.** Replace the commands the review
   rules name:
   - `rullst ai …` with your own assistant, and `rullst footprint` with
     `rullst green` (`V13-CLI-AI-REMOVED`); on alpha.5 the command is
     `footprint` again (see the next checklist);
   - `update check|verify|stage|install` and `update guided --scope|--root`
     with `cargo install cargo-rullst --version =<version> --locked`, keeping
     `update project …` (`V13-CLI-SELF-UPDATE-REMOVED`);
   - `deploy --platform fly|railway|render`, `foundry:init`,
     `foundry:deploy`, `nixify`, `generate:buildah` and `make:grpc`
     (`V13-DEPLOY-TARGETS-REMOVED`, `V13-DEPLOY-GENERATORS-REMOVED`). The
     files they generated (`fly.toml`, `render.yaml`, `railway.json`,
     `Foundry.toml`, a `nixify` `flake.nix`, `build_buildah.sh`,
     `src/grpc/mod.rs`) stay yours and keep working with their own tools; keep
     or delete them.

   The alpha.4 CLI locates none of these (the alpha.5 CLI reports the first two,
   as `V13-CLI-BLUEPRINTS-REMOVED` and `V13-CLI-MIGRATION-AUTO-STATUS`);
   check them yourself:
   - `cargo rullst new --blueprint lms|blog|portfolio|erp` fails before
     writing anything: copy the application from [`examples/`](examples.md)
     instead;
   - `cargo rullst make:migration:auto` exits with status 1 when there is no
     SQLite database to compare (no `.env`, no `DATABASE_URL`, a non-SQLite
     URL or a Turso primary);
   - a client of the retired `POST /_rullst/autofix` reads `context_url`
     instead of `command`.
10. **Regenerate the deployment files.** An application deployed with the
    files of `cargo rullst deploy --platform vps` or `cargo rullst dockerize`
    runs `cargo rullst deploy` again. It keeps an existing `Dockerfile` and
    `Caddyfile` and writes `compose.yaml`, which replaces
    `docker-compose.prod.yml` (that file stays until you remove it). Then:
    - for SQLite, `deploy` warns when the `Dockerfile` lacks
      `ENV DATABASE_URL=sqlite:///app/data/rullst.db?mode=rwc`. Add it to the
      last stage, or set `DATABASE_URL` in `.env.production`; otherwise the
      database path points into the image's read-only `/app` and the app stops
      at startup;
    - the new `Caddyfile` checks `/health` every 5 seconds and holds requests
      for up to 15 seconds (`lb_try_duration`) while the app restarts. To get
      it, move the old file aside and run `cargo rullst deploy` again, or copy
      its `reverse_proxy` block;
    - since 13.0.0-alpha.5 the generated `Dockerfile` has a `static-assets`
      stage that writes the `.br`/`.zst` siblings of `static/`, which the
      runtime stage copies. A Dockerfile generated earlier serves static
      files uncompressed unless `cargo rullst build` ran before
      `docker build`: copy the stage from a Dockerfile that
      `cargo rullst dockerize` writes in a scratch copy of the project. No
      `upgrade` rule reports it. In alpha.5 pages stayed uncompressed: the
      `Caddyfile` had no `encode` for them because they carried the CSRF
      token unmasked. Since 13.0.0-alpha.6 the token is masked per response
      and the generated `Caddyfile` compresses pages; see "Compressed pages
      in the generated Caddyfile" and
      [Compression](vm-deployment.md#6-start-it).

    The alpha.4 CLI reports neither file (the alpha.5 CLI reports both, as
    `V13-DEPLOY-SQLITE-URL` and `V13-DEPLOY-CADDY-HEALTH`); start the stack as the
    [Linux VM guide](vm-deployment.md) shows.
11. **Optional clean-ups.** No rule reports these.
    - A `tracing` or `tokio` dependency declared only for `#[derive(Orm)]` can
      go (ORM derive dependencies row); keep it where your own code uses it.
      `tracing-subscriber` can go when no code uses `tracing_subscriber`.
    - A SaaS application whose code does not import `rullst_connect` can
      remove that dependency.
    - Copy the `[profile.dev]` sections that new projects get
      ([Build times](build-times.md)).
    - Code that names an item now hidden from the documentation keeps
      compiling; move to the replacement that the "Internals hidden from the
      API documentation" row names.
    - A `--no-database` project can delete its empty `rullst.db` and, with
      `--docker`, the Dockerfile's `DATABASE_URL` line.
    - If `Cargo.lock` has `crypto-bigint` 0.7.6 to 0.7.8, which crates.io
      yanked, run `cargo update -p crypto-bigint`.
12. **Verify** with the production feature set: `cargo build`, `cargo test`
    and `cargo clippy --all-targets -- -D warnings`; `db:migrate` against a
    restored copy of the production database; then, on staging, sign-in,
    Nexus (with or without the assistant), each configured provider and the
    health probes before production.

## Upgrading an alpha.4 application to alpha.5

This checklist moves an application from 13.0.0-alpha.4 to 13.0.0-alpha.5.
The rows above that name alpha.5 are
the changes in between. alpha.5 makes 13.0 smaller: it removes the Wasm
islands, the Live components (including `live::recovery`), the typed server
functions with their `rullst.client` envelope, the unused frontend adapters,
the Turso variant of `make:billing` and the MongoDB and DuckDB adapters of
`rullst-orm`, replaces the Qdrant adapter with an application recipe, drops
the Academy production preset, which belonged to one application, turns the
DeepSeek and Ollama providers into presets of the OpenAI-compatible adapter,
and adds Server-Sent Events for server push (`RealtimeSse`). New applications
load htmx 2.0.11; existing ones keep their htmx 1.9.12 until they move. It also makes `OtaManager`'s state fields private and the
IoT codec errors `#[non_exhaustive]`, rejects
dynamic Alpine.js directive values in `html!`, moves the local Studio behind
`rullst-studio`'s `local` feature and writes route templates instead of
request paths in the staging and production access log. And it cleans up the
public API before it is frozen for 13.x: one path per item, internals made
crate-private, private Security collections, error and key-set types that
name no third-party type, and a typed HTTP status error in `rullst-ai`.
In Capital, invoices hold integer minor units and print localized
labels, a provider-neutral one-off checkout confirms payments at the source and
the InfinitePay adapter works against InfinitePay's Checkout API; Mail messages
gain `Reply-To`. Labs' outcome and state enums become `#[non_exhaustive]`
with a `TimeLimit` outcome, Privacy's `ConsentChoice` becomes
`#[non_exhaustive]`, and Supervision gains an obscured-camera
observation and brightness-statistics samples. In the CLI, `cargo rullst green`
is `cargo rullst footprint`, without an alias. Applications that use none of
them only change versions. Work through the
steps in order.

1. **Prepare.** Work on a branch with a clean tree and a committed
   `Cargo.lock`, record the current `cargo test` result, and back up every
   database (check that the backup restores).
2. **Install the alpha.5 CLI.**
   `cargo install cargo-rullst --version =13.0.0-alpha.5 --locked --force`,
   then `rullst --version` must print `13.0.0-alpha.5`.
3. **Inspect.** `cargo rullst upgrade --dry-run` applies only the rules
   introduced after 13.0.0-alpha.4. These can appear:
   - `V13-ISLANDS-REMOVED` (`MUST-CHANGE`, step 5): an `#[island]`
     attribute or a `rullst::island` path, also in a `use` group.
   - `V13-LIVE-REMOVED` (`MUST-CHANGE`, step 6): a `#[live_component]` or
     `#[live_event]` attribute, or a `rullst::live` path (`LiveComponent`,
     `Live::mount`, `live_ws_handler`, `live::recovery`), also inside `html!`
     and `routes!`.
   - `V13-SERVER-FUNCTIONS-REMOVED` (`MUST-CHANGE`, step 5): a
     `#[server_function]` attribute or a `rullst::rpc`, `rullst::client` or
     `rullst::client_contract` path, also in a `use` group.
   - `V13-FRONTEND-ADAPTERS-REMOVED` (`MUST-CHANGE`, step 5): a
     `rullst::frontend` path (`HtmlAdapter`, `LeptosAdapter`, …).
   - `V13-API-ALIAS-PATHS` (`MUST-CHANGE`, step 7): `rullst::rullst_orm`,
     `rullst::security_runtime`, `rullst_mail::mail` or
     `rullst_mail::drivers::mock`, in a path or a `use` tree.
   - `V13-HIDDEN-INTERNALS-PRIVATE` (`REVIEW`, step 8): a name of an
     internal that alpha.5 made crate-private or removed.
   - `V13-SECURITY-STORE-COLLECTIONS` (`REVIEW`, step 8): `.banned_ips`,
     `.honeypot_route_hits` or `.live_events` in a file that names
     `SecurityStore`.
   - `V13-SECURITY-GLOBAL-COLLECTIONS` (`REVIEW`, step 8):
     `global_deception_routes`, `default_deception_traps` or
     `global_rate_limit_store`.
   - `V13-CONNECT-JWKS-KEY-SET` (`REVIEW`, step 8): `JWKS_CACHE`,
     `JwksCache`, `fetch_and_cache_jwks` or `fetch_and_cache_jwks_for_kid`.
   - `V13-ERROR-PAYLOADS` (`REVIEW`, step 9): `AiError::RequestError`,
     `AiError::SerializationError` or `TwinSyncError::Serialization`.
   - `V13-AI-HTTP-STATUS` (`REVIEW`, step 10): `AiError::ApiError`.
   - `V13-ISLAND-COMMANDS-REMOVED` and `V13-LIVE-COMMAND-REMOVED` (`REVIEW`,
     step 19): workflows, root scripts, Makefile and justfile that run
     `make:island`, `build:client` or `make:live`.
   - `V13-HTML-DYNAMIC-ALPINE-DIRECTIVE` (`MUST-CHANGE`, step 12): a dynamic
     value in an `x-*` attribute of `html!` (`x-data={state}`).
   - `V13-IOT-OTA-STATE` (`REVIEW`, step 12): `.current_partition`, `.status`
     or `.firmware_version` in a file that names `OtaManager`.
   - `V13-IOT-CODEC-ERROR-MATCH` (`MUST-CHANGE`, step 12): a `match` on
     `MqttCodecError` or `CoapCodecError` without a wildcard arm.
   - `V13-IOT-SENSOR-CARD-HTML` (`REVIEW`, step 12): a call of
     `IotDashboard::render_sensor_card`.
   - `V13-CAPITAL-INVOICE-MINOR-UNITS` (`MUST-CHANGE`, step 13): an
     `Invoice { .. total .. }` or `InvoiceItem { .. amount .. }` literal in a
     file that names Capital.
   - `V13-MAIL-MESSAGE-REPLY-TO` (`MUST-CHANGE`, step 14): a `Message { .. }`
     literal that lists every field without `..`.
   - `V13-PRIVACY-CONSENT-CHOICE-MATCH` (`MUST-CHANGE`, step 15): a `match` on
     `ConsentChoice` without a wildcard arm, in a file that names
     `rullst_privacy` or `rullst::privacy`.
   - `V13-LABS-NON-EXHAUSTIVE-MATCH` (`MUST-CHANGE`, step 15): a `match` on a
     Labs outcome or state enum (`JobState`, `JobResult`, `CaseGrade`, …)
     without a wildcard arm, in a file that names `rullst_labs`.
   - `V13-ORM-ADAPTERS-REMOVED` (`MUST-CHANGE`, step 16): the `orm-mongodb`,
     `orm-duckdb`, `mongodb` or `duckdb` feature of a Rullst dependency or
     `[features]` entry, or, in a file that names `polyglot`, `MongoDbStore`,
     `DuckDbStore` and the DuckDB analytics types; also
     `PolyglotError::Worker`, `Backend::MongoDb`, `Backend::DuckDb` and
     `Capability::Analytics`.
   - `V13-CLI-GREEN-RENAMED` (`REVIEW`, step 19): `cargo rullst green`,
     `rullst green` or `rullst.green.v1` in CI workflows and configuration,
     scripts, Dockerfiles and Containerfiles, Makefiles, justfiles and
     documentation.
   - `V13-ORM-QDRANT-REMOVED` (`MUST-CHANGE`, step 17): the `orm-qdrant` or
     `qdrant` feature of a Rullst dependency or `[features]` entry, or, in a
     file that names the ORM, `QdrantStore`, `QdrantConfig`,
     `VectorRepository`, the `Vector*` types, `Backend::Qdrant` and
     `Capability::Vectors`.
   - `V13-ACADEMY-REMOVED` (`MUST-CHANGE`, step 17): `ProductionPreset::academy`,
     an `Academy*` production type, or a script that runs `academy:doctor`.
   - `V13-AI-PROVIDER-PRESETS` (`MUST-CHANGE`, step 17): `DeepSeekProvider`,
     `OllamaProvider` or their `providers::deepseek` and `providers::ollama`
     modules.
   - `V13-HTMX-2` (`REVIEW`, step 6): `static/htmx-1.9.12.min.js` without
     `static/htmx-2.0.11.min.js`. Nothing breaks: Core's pages keep loading
     the htmx 1.9.12 the application vendors until it moves to htmx 2.

   The five rules added in 13.0.0-alpha.5 for alpha.4 changes that the
   alpha.4 CLI did not locate (`V13-SQLX-TLS-NATIVE-ROOTS`,
   `V13-CLI-MIGRATION-AUTO-STATUS`, `V13-CLI-BLUEPRINTS-REMOVED`,
   `V13-DEPLOY-SQLITE-URL` and `V13-DEPLOY-CADDY-HEALTH`; steps 6, 9 and 10 of
   the [alpha.3 to alpha.4 checklist](#upgrading-an-alpha3-application-to-alpha4)
   say what to do) also apply to an alpha.4 application. The review rules for
   private or changed APIs name code that no longer compiles, so a failed check
   repeats their guidance.

   A `REVIEW` finding you checked and keep, such as a changelog line or a
   script that pins an earlier CLI, can carry a comment
   `rullst-upgrade: reviewed <CODE>` after the code on its line, or alone on
   the line above it (`# rullst-upgrade: reviewed V13-CLI-GREEN-RENAMED`,
   `<!-- rullst-upgrade: reviewed V13-CLI-GREEN-RENAMED -->`,
   `// rullst-upgrade: reviewed V13-PAGE-BOUNDS: bounded by the extractor`).
   The plan then leaves that location out, still reports the rule's other
   locations in the file and counts the marked ones. A `MUST-CHANGE` finding
   ignores the marker.
4. **Apply, keeping a failed state.** Code that uses the removed APIs does not
   compile against alpha.5. Run `cargo rullst upgrade --keep-on-failure`: it
   pins every Rullst dependency to `=13.0.0-alpha.5`, runs `cargo fix` and
   `cargo check --locked`, and, when they fail, keeps the edited files and
   names the must-change findings. Fix what steps 5 to 17 name; without a
   `MUST-CHANGE` finding, a plain `cargo rullst upgrade` is enough, and the
   review findings of steps 8 to 12 still need a look.
5. **Replace the islands, server functions and frontend adapters.** Remove
   `#[island]` and render the component with `html!` on the server. Move interaction that needs the server to htmx
   (`hx-get`, `hx-post`, `hx-target`, `hx-swap`); use native HTML
   (`<dialog>`, `popover`, `<details>`) for disclosure and dialogs, or a small
   same-origin script loaded with the request's CSP nonce. Then delete
   `src/islands/` and its `mod` line, `static/rullst-islands.js` and the
   wasm-bindgen output in `static/`, the `cdylib` crate type that
   `build:client` added to `[lib]` (unless the crate needs it) and the
   `[target.'cfg(target_arch = "wasm32")'.dependencies]` table with
   `wasm-bindgen` and `web-sys`, unless your own code uses them.

   Turn each `#[server_function]` into an ordinary handler registered with
   `routes!` inside the CSRF layer, and remove its `<name>_rpc_router()`
   call: return an `html!` fragment that htmx swaps, or
   `rullst::extract::Json` (`rullst::web::axum::Json` before 13.1) that an
   Alpine.js component reads with `fetch`, sending the page's CSRF token in
   the `X-CSRF-Token` header.
   Report failures with HTTP status codes instead of `RpcFailure` codes. A
   handler that returned a `rullst::frontend` adapter returns its `Markup` or
   `rullst::response::Html(...)` instead.
6. **Move to htmx 2 when you are ready, and replace the Live components.**
   - New applications load htmx 2.0.11 (htmx 2 client row). Yours keeps
     loading its `static/htmx-1.9.12.min.js` until you move: copy
     `htmx-2.0.11.min.js`, `htmx-ext-sse-2.2.4.js`, `HTMX-LICENSE` and
     `HTMX-EXT-SSE-LICENSE` from the `static/` of a project created with the
     alpha.5 CLI (`cargo rullst new` in a scratch directory), point layouts
     of your own that name `htmx-1.9.12.min.js` at the new file, delete the
     old one, and check the three htmx 2 changes a Rullst page can meet:
     `hx-delete` sends its parameters in the query string (send the CSRF
     token in the `X-CSRF-Token` header with `hx-headers` instead of a
     hidden `_token` field), `hx-on="click: …"` is written `hx-on:click`,
     and requests to another origin are refused. Then open each page with
     the browser's developer console to catch errors.
   - Turn each event of a `LiveComponent` into a route that changes the
     state and returns the component's new HTML; the page sends it with
     htmx (`<button hx-post="/counter/increment" hx-target="#counter"
     hx-swap="outerHTML">`), and the CSRF token goes in a hidden `_token`
     field or the `X-CSRF-Token` header as for any form.
   - For updates the server pushes (dashboards, notifications), publish the
     new fragment to a `BroadcastManager` channel and return
     `RealtimeSse::channel(&manager, "dashboard")` (or
     `RealtimeSse::subscribe` with a `TenantRealtime` subscription) from an
     authenticated `GET` route. The page loads
     `/static/htmx-ext-sse-2.2.4.js` after htmx, with the request's nonce,
     and declares `hx-ext="sse" sse-connect="/events"` on a container and
     `sse-swap="stats"` on the element an event named `stats` replaces. The
     extension is the htmx 2 one, so move to htmx 2 first (previous item);
     it is the upstream `htmx-ext-sse` 2.2.4 file, unmodified (its SHA-256 is
     in `cargo-rullst/src/blueprints/assets/README.md`). Call `RealtimeSse::shutdown()`
     in the future passed to `Server::run_with_shutdown`, so that open
     streams do not hold the graceful drain.
   - Remove the WebSocket route, `src/live/`, the `htmx-ext-ws` script and,
     for `live::recovery`, its browser module route.

   [Tutorial 34](tutorials/34-realtime-dashboard-sse.md) builds a complete
   dashboard this way.
7. **Use the one path of each item** (Duplicate API paths removed row):
   `rullst::rullst_orm::…` becomes `rullst::orm::…` (with
   `use rullst::orm as rullst_orm;` where code names `rullst_orm`),
   `rullst::security_runtime::…` becomes `rullst::security::runtime::…`,
   `rullst_mail::mail::…` becomes `rullst_mail::…` and
   `rullst_mail::drivers::mock::…` becomes `rullst_mail::mock::…`.
8. **Replace the private internals and store fields** (Hidden internals made
   private and Security store collections rows): use `Orm::transaction`,
   `with_tenant`/`get_tenant_id`, the `schema` query-log, timeout and limit
   setters and getters, `artisan::check_and_run_artisan` and
   `rullst_core::radar::get_process_memory_mb`. For the security store,
   `store.live_events.lock()` becomes `store.live_events()`,
   `store.banned_ips.iter()` becomes `store.active_bans()`,
   `store.banned_ips.contains_key(ip)` becomes `store.is_banned(ip)` and
   `store.honeypot_route_hits.iter()` becomes `store.honeypot_route_hits()`.
   `global_deception_routes().contains(path)` and `.len()` keep compiling;
   iterate `routes()` instead of the set and add paths with
   `try_register_deception_trap`. Code that read the JWKS key set uses
   `key_ids()` or `contains_key_id(kid)`, and code that used `JWKS_CACHE`
   owns a `JwksCache`. Tests that called `Outbox::claim_next_at` or
   `query_cache::model_hash_key` enable `rullst-orm`'s `test-util` feature
   in `[dev-dependencies]`.
   The Connect provider macros, `DEFAULT_HTTP_CLIENT`, `passkey::cbor` and
   the Nexus helpers have no public replacement: copy what you need.
   `rullst_orm::privacy::encrypt_aes_gcm`/`decrypt_aes_gcm` stay public and
   documented; code that calls them needs no change.
9. **Adapt to the Rullst error payloads** (Rullst-owned error payloads row).
   Code that read the `reqwest::Error` of `AiError::RequestError` calls
   `is_timeout()` or `is_connect()` on the `AiRequestError`, and other
   payloads are read through `Display` and `source()`. Add a `_` arm to an
   exhaustive `match` on `TwinSyncError`. Where `?` turned a `serde_json` or
   `redis` error into `rullst_orm::Error` (in an observer, a hook or your
   own query code), or a `reqwest`, `serde_json`, `base64` or `jsonwebtoken`
   error into `ConnectError`, map it explicitly:
   `.map_err(|error| rullst_orm::Error::SerializationError(error.to_string()))?`
   or `Error::CacheError(...)`. No rule locates these `?` conversions; the
   compiler names them.
10. **Use the typed AI HTTP errors** (AI provider HTTP errors row). Replace
    text searches such as `message.contains("429")` with
    `AiError::HttpStatus(error)` and `error.status()`; wait
    `error.retry_after()` before retrying, and show `error.message()` (the
    provider's own reason, for example why a model is unavailable). Arms that
    matched `AiError::ApiError` for HTTP failures no longer see them, and
    tests that build `AiError::ApiError("… returned HTTP 429 …")` by hand
    keep passing although providers no longer return it: build
    `AiError::HttpStatus(AiHttpError::new("Gemini", 429))` instead.
11. **Billing in a Turso project.** `make:billing` now refuses a Turso-primary
    project. Billing code an earlier CLI generated there stays and keeps
    working; to generate it again, move the application to a SQLx database
    (SQLite, PostgreSQL, MySQL or MariaDB) first.
12. **Alpine.js values, IoT OTA state and errors, Studio and access-log paths.**
    - Write `x-*` directives as static strings and pass server values through
      a `data-*` attribute (`data-count={count}`, read as
      `$el.dataset.count`) or a `<script type="application/json">` data block
      (`html!` event handlers row).
    - Read `ota.current_partition()`, `ota.status()` and
      `ota.firmware_version()`; replace `ota.current_partition = bank` with
      `ota = ota.with_running_partition(bank)` (IoT OTA manager state row).
    - Give each `match` on `MqttCodecError` or `CoapCodecError` a `_ =>` arm,
      and treat `AllocationFailed` as running out of memory rather than as
      invalid input: the same packet encodes once memory is free (IoT encoder
      errors row).
    - Call `.into_string()` on the `IotHtml` of `render_sensor_card` where a
      `String` is needed, or insert it with
      `Markup::from_trusted(card.into_string())` (IoT sensor card HTML row).
    - A direct `rullst-studio` dependency with `default-features = false` and
      no driver profile adds `features = ["local"]` (Studio `local` feature
      row).
    - Log parsers that match concrete production request paths set
      `[app] access_log_paths = "full"` in `Rullst.toml` (Access-log paths
      row).
13. **Move invoices to minor units** (Capital invoice minor units row).
    Replace each literal with the constructors, converting every amount to the
    currency's smallest unit:

    ```rust,ignore
    // alpha.4
    let invoice = Invoice {
        invoice_id: "INV-42".into(),
        customer_email: "owner@example.com".into(),
        date: Utc::now(),
        items: vec![InvoiceItem { description: "Plan".into(), amount: 49.90 }],
        total: 49.90,
        currency: "BRL".into(),
    };
    // alpha.5
    let invoice = Invoice::new("INV-42", "owner@example.com", Utc::now(), "BRL")
        .with_item("Plan", 4_990)
        .with_locale(InvoiceLocale::PtBr); // optional: "Recibo" labels
    ```

    Read `item.amount_minor` instead of `item.amount` and `total_minor()`
    instead of `total`. Invoices stored as alpha.4 JSON need a one-off
    conversion (multiply each amount by the currency's minor-unit factor and
    drop `total`). A `PaidInvoiceDelivery` for a Portuguese or Spanish invoice
    is now titled `Recibo …`; set `subject(...)` or `filename(...)` to keep
    another wording.
14. **Add `reply_to` to exhaustive `Message` literals** (Mail Reply-To row):
    write `reply_to: None`, or build the message with `Message::new()` and its
    builders, which alpha.6 requires anyway. Use `.reply_to(visitor_email)` where replies should reach someone
    other than the sender.
15. **Handle the Privacy, Labs and Supervision changes** (Privacy consent
    choices, Labs outcomes and states and Supervision obscured camera and
    brightness statistics rows). Add a `_ =>` arm to each `match` on
    `ConsentChoice` that treats an unknown choice as no consent, and to each
    `match` on a Labs enum that shows an unknown state or result generically;
    show `ExecutionFailure::TimeLimit` as the exercise's time limit. A runner controller that stopped attempts at the
    wall limit through `abandon_attempt` can now report them with
    `Rejected(TimeLimit)` and `complete` once teardown is confirmed. To record
    `PresenceObservation::Obscured` in an existing Supervision store, back it
    up, move every process that opens it to alpha.5, then call
    `store.upgrade_event_schema().await?` once (it returns `false` when there
    is nothing to do).
16. **Move MongoDB and DuckDB into the application** (MongoDB and DuckDB
    adapters removed row). Remove the `orm-mongodb`/`orm-duckdb` (or
    `mongodb`/`duckdb`) feature, add the official crate and follow the
    [MongoDB](recipes/mongodb.md#migrating-from-mongodbstore) or
    [DuckDB](recipes/duckdb.md#migrating-from-duckdbstore) recipe:
    `MongoDbStore::connect_or_mock(uri, database)` becomes a `mongodb::Client`
    created once at start-up (with an in-memory fake selected by an empty or
    `mock_*` URL), and `DuckDbStore` becomes a `duckdb::Connection` whose
    queries run on `tokio::task::spawn_blocking`. Keep the stored data: the
    driver reads the same collections and database files. Code that matched
    `PolyglotError::Worker`, `Backend::MongoDb`, `Backend::DuckDb` or
    `Capability::Analytics` drops those arms.
17. **Replace what alpha.5 removed from the framework.**
    - Qdrant adapter removed: remove the `orm-qdrant` (or `qdrant`) feature,
      add `qdrant-client` and follow the
      [Qdrant recipe](recipes/qdrant.md#migrating-from-qdrantstore):
      `QdrantStore::connect_or_mock(...)` becomes a `qdrant_client::Qdrant`
      created once at start-up (an in-memory fake for an empty or `mock_*`
      URL), and `QDRANT_URL` moves to the gRPC port 6334. Drop `--qdrant` from
      scripts that run `cargo rullst new`.
    - Academy production preset removed: delete the uses of
      `ProductionPreset::academy()` and the `Academy*` types, and keep the
      application's own production checklist as tests (or a CI step) that
      check each boundary it relies on; remove `academy:doctor` from scripts
      and workflows. `ProductionPreset::middleware_order()` still gives the
      framework's middleware order.
    - DeepSeek and Ollama as OpenAI-compatible presets: replace
      `DeepSeekProvider::new(key)` with
      `OpenAiCompatibleProvider::deepseek(key)?` and
      `OllamaProvider::new(host, model)` with
      `OpenAiCompatibleProvider::ollama(host, model)?` (both from
      `rullst::ai::providers::openai_compatible`), `.with_model(m)` with
      `.try_with_model(m)?` and `.with_embedding_model(m)` with
      `.try_with_embedding_model(m)?`. Check that the Ollama server is 0.5 or
      later (it serves `/v1`) and that images sent to it are JPEG, PNG or WebP.
    - ERP and Portfolio examples removed: nothing to change. An application
      copied from `examples/erp` or `examples/portfolio` keeps its code; compare
      it with `examples/blog` for later framework changes.
18. **Review Capital's new one-off checkout and InfinitePay** (Capital
    InfinitePay adapter and Capital one-off checkout rows). An application that
    implemented InfinitePay itself can move to
    `InfinitePayProvider::checkout(handle)` with `create_one_off_checkout`,
    `parse_payment_notification` and `confirm_one_off_payment`; mark a charge
    paid only when `OneOffPayment::is_paid()` is true. Tests that expected an
    InfinitePay mock portal URL or a successful mock cancellation now get
    `UnsupportedOperation`. A Stripe development setup that passed the
    `https://` form of a local URL to a `mock_*` key can pass
    `http://localhost:…` again.
19. **Update scripts, CI and other tools.** Remove the `make:island`,
    `build:client` and `make:live` steps the review rules name; the commands
    exit with status 1 and print what replaces them. Drop `--mongodb` and
    `--duckdb` from scripts that run `cargo rullst new`. Replace
    `cargo rullst green` with `cargo rullst footprint`, and `rullst.green.v1`
    with `rullst.footprint.v1` where a script checks the report's schema
    (`V13-CLI-GREEN-RENAMED`); the flags are unchanged. Where a workflow or
    script installs a pinned CLI
    (`cargo install cargo-rullst --version =13.0.0-alpha.4`), pin
    `=13.0.0-alpha.5` too: the alpha.4 CLI has no `footprint`. A benchmark now
    asks for compressed responses (`Accept-Encoding: zstd, br, gzip`), so
    compare its CPU per request with alpha.5 runs only. If the application publishes
    these figures, check the wording: the report is a measurement and an
    estimate, not a certification or an environmental claim.
20. **Validate.** Run `cargo rullst upgrade` again. It makes no further version
    edits and checks the result with `cargo fix` and `cargo check --locked`.
21. **Verify** with the production feature set: `cargo build`, `cargo test`
    and `cargo clippy --all-targets -- -D warnings`; then, on staging, every
    page that used an island or a Live component, with the browser's
    developer console open to catch CSP violations, before production.

## Upgrading an alpha.5 application to alpha.6

This checklist moves an application from 13.0.0-alpha.5 to 13.0.0-alpha.6.
The rows above that name alpha.6 are the changes in between. alpha.6 is the
13.0 feature and public API freeze: it removes every API that was still
deprecated, makes the public enums and structs that can grow
`#[non_exhaustive]`, makes each ORM model choose what `save()` writes, puts
passkeys behind a feature, stops the health probes from reporting the
framework version, and changes the security baseline (CSRF and the secure headers in
every environment, a CSRF token masked per response, static files by path
and a CSP nonce only on HTML responses). It also keeps the OpenTelemetry
crates, utoipa and the `validator` error type out of the public API,
replaces chrono with jiff in Rullst's date and time APIs, and reads
messaging schedules with the scheduler's cron syntax. The
access log is written by a
background thread, cron fields are checked one by one, and `cargo rullst
auth` sets up server-side login sessions. Each item below names the
`cargo rullst upgrade` rule that locates it, or says that no rule does.
Work through the steps in order.

1. **Prepare.** Work on a branch with a clean tree and a committed
   `Cargo.lock`, record the current `cargo test` result, and back up every
   database (check that the backup restores).
2. **Install the alpha.6 CLI.**
   `cargo install cargo-rullst --version =13.0.0-alpha.6 --locked --force`,
   then `rullst --version` must print `13.0.0-alpha.6`.
3. **Inspect.** `cargo rullst upgrade --dry-run` applies only the rules
   introduced after 13.0.0-alpha.5, and since alpha.6 it reports a rule at
   every line it matches, so expect more locations than an alpha.5 plan
   showed. If the manifests already pin `=13.0.0-alpha.6` (you switched the
   versions first), the plan applies none of these rules, because they are
   not newer than the version the project uses; run
   `cargo rullst upgrade --dry-run --from 13.0.0-alpha.5` (a CLI from
   13.0.0-rc.1 on warns about it and accepts `--from`; with the alpha.6 CLI,
   use `--all-rules`). These rules can appear:
   - `MUST-CHANGE`: `V13-MAIL-DEPRECATED-REMOVED`,
     `V13-SECURITY-DEPRECATED-REMOVED`, `V13-CONNECT-INFALLIBLE-NEW-REMOVED`,
     `V13-ROUTE-MARKER-REMOVED` and `V13-ORM-SCHEMA-DIFF-REMOVED` (step 5),
     `V13-ORM-SAVE-MODE` (step 6), `V13-AUTH-PASSKEYS-FEATURE` (step 7),
     `V13-HEALTH-PROBE-VERSION-FIELD` (step 8),
     `V13-MEDIA-PROCESSING-MATCH` (step 17), `V13-NON-EXHAUSTIVE-MATCH`
     and `V13-NON-EXHAUSTIVE-LITERAL` (step 18),
     `V13-TELEMETRY-LAYER-TYPE`, `V13-VALIDATION-FIELD-ERRORS` and
     `V13-STUDIO-OPENAPI-INFERRED` (step 19), `V13-ORM-CHRONO-TYPES`,
     `V13-LOCALE-JIFF-DATES`, `V13-MAIL-JIFF-TIMESTAMPS` and
     `V13-CAPITAL-INVOICE-JIFF-DATE` (step 20), and
     `V13-MESSAGING-CRON-POSIX` (step 21).
   - `REVIEW`: `V13-IOT-OTA-LEGACY-REMOVED`,
     `V13-NEXUS-INFALLIBLE-BUILD-REMOVED`, `V13-AI-DEPRECATED-REMOVED` and
     `V13-QUEUE-PURGE-COMPLETED-REMOVED` (step 5, review findings because
     another type can have a method of that name),
     `V13-HEALTH-FRAMEWORK-VERSION` (step 8), `V13-SCHEDULER-CRON-FIELDS`
     (step 9), `V13-ROUTER-BASELINE-LAYERS` (step 10),
     `V13-CSRF-STATIC-PREFIXES` (step 11), `V13-CSRF-COOKIE-IN-PAGE` and
     `V13-CSRF-TOKEN-COMPARED` (step 12), `V13-DEPLOY-CADDY-ENCODE` (step 15),
     `V13-NON-EXHAUSTIVE-LITERAL-GLOB` (step 18),
     `V13-AUTH-SESSION-REGISTRY` and `V13-AUTH-SESSION-EPOCH-CALLS` (step
     16), `V13-JSONWEBTOKEN-12` and
     `V13-ED25519-DALEK-3` (step 22), and `V13-SQLITE-WAL-AVAILABLE` (the
     optional WAL step at the end).

   The changes of steps 13 and 14 have no rule, and parts of steps 9, 10, 12
   and 22 have none: read them even when the plan is empty.
4. **Apply, keeping a failed state.** Code that uses the removed APIs, a
   model without a save mode, passkeys without the feature, or a `match` or
   struct literal of a type that became `#[non_exhaustive]` does not compile
   against alpha.6. Run `cargo rullst upgrade --keep-on-failure`: it pins
   every Rullst dependency to `=13.0.0-alpha.6`, runs `cargo fix` and
   `cargo check --locked`, and, when they fail, keeps the edited files and
   names the must-change findings. Fix what steps 5 to 8 and 17 to 21 name; without a
   `MUST-CHANGE` finding, a plain `cargo rullst upgrade` is enough.
5. **Replace the removed deprecated APIs.** Each was deprecated in 12.0.0
   (`schema_diff` in 13.0.0-alpha.5) and has a replacement that reports a
   configuration error at start-up instead of failing later:
   - Mail (`V13-MAIL-DEPRECATED-REMOVED`): `ResendDriver::new` and
     `AwsSesDriver::new` become `try_new`, `Message::with_open_tracking` and
     `with_click_tracking` become `try_with_open_tracking(url, secret,
     campaign)?` and `try_with_click_tracking(url, secret)?`, and the
     `TrackingEngine` helpers `generate_open_token`, `generate_click_token`,
     `inject_open_pixel` and `rewrite_links` become their `try_` forms,
     which return a `TrackingError`.
   - Security (`V13-SECURITY-DEPRECATED-REMOVED`): remove
     `RateLimiter::with_distributed()` (share a budget between processes
     with `RedisRateLimiter`, feature `redis-rate-limit`), and replace
     `AuditChain::new(key, logger)` with `AuditChain::try_new(key, logger)?`,
     which rejects a key shorter than 32 bytes or with fewer than eight
     distinct byte values.
   - Connect (`V13-CONNECT-INFALLIBLE-NEW-REMOVED`): call `try_new` with the
     same arguments on `GithubProvider` and the other built-in providers, and
     on a `define_provider!` provider of your own (the rule reports its `new`
     when the package defines it with `define_provider!`), and handle
     `ConnectError::InvalidConfiguration`. Drop the uses of
     `CredentialMode::Invalid` and `is_invalid()`.
   - `#[route]` (`V13-ROUTE-MARKER-REMOVED`): delete the attribute and its
     import; register the handler with `rullst::routes!`
     (`get("/path" => handler)`).
   - ORM `schema_diff` (`V13-ORM-SCHEMA-DIFF-REMOVED`): there is no library
     replacement; write migrations with `cargo rullst make:migration:auto`
     or read tables and columns with `cargo rullst inspect schema --json`.
   - IoT (`V13-IOT-OTA-LEGACY-REMOVED`): build the manager with
     `OtaManager::new_with_trusted_key` or `new_with_counter_store`, verify
     with `begin_update` or `verify_update` and commit with
     `commit_verified_update()`; drop arms that match
     `OtaError::LegacyApiUnsupported`.
   - Nexus (`V13-NEXUS-INFALLIBLE-BUILD-REMOVED`): end the builder with
     `.try_build()?` instead of `.build()` or `.into_router()`.
   - AI (`V13-AI-DEPRECATED-REMOVED`): replace `structured_prompt::<T>(text)`
     with `json_prompt::<T>(text)` or
     `structured_prompt_with_schema::<T>(text, &schema)`, and
     `report.is_safe()` with `report.passed_heuristics()`.
   - Queue (`V13-QUEUE-PURGE-COMPLETED-REMOVED`): call
     `Queue::purge_failed_jobs`, which does what `purge_completed_jobs` did,
     or `purge_completed_history` to remove completed jobs. A custom
     `QueueDriver` keeps its `purge_completed_jobs` hook.
6. **Choose each model's save mode** (ORM explicit save mode row,
   `V13-ORM-SAVE-MODE`). Every `#[derive(Orm)]` and `#[derive(TursoModel)]`
   model declares what `save()` writes, or it no longer compiles. Prefer
   `#[sqlx(skip)] pub snapshot: RowSnapshot` (`rullst::orm::RowSnapshot`),
   which writes only the changed columns: add `snapshot:
   RowSnapshot::default()` to struct literals and `#[serde(skip)]` to the
   field of a model that derives Serde. Keep `#[orm(full_row_save)]` on the
   struct only for a model whose code relies on overwriting the whole row.
   Turso-primary models declare `#[orm(full_row_save)]` and no `RowSnapshot`
   field. The other models the CLI generated since 13.0.0-alpha.3 already
   have the field.
7. **Enable passkeys where you use them** (Passkeys feature row,
   `V13-AUTH-PASSKEYS-FEATURE`). In the `rullst` facade, `auth` no longer
   brings `auth::passkey`: add `auth-passkeys` (`auth-sqlite` and
   `auth-passkey-postgres` include it), or `passkeys` on a direct
   `rullst-auth` dependency (`sqlite` and `passkey-postgres` include it).
   Without it, code that names `auth::passkey` fails with E0432 or E0433.
8. **Stop reading the framework version from the probes** (Health probes
   without the framework version row). `HealthProbeResponse` and
   `ReadinessProbeResponse` have no `version` field, and
   `HealthProbeResponse` is `#[non_exhaustive]`, so code that reads the
   field or builds the struct fails (`V13-HEALTH-PROBE-VERSION-FIELD`). A
   script, dashboard or test that read `version` from `/health` or `/ready`
   (`V13-HEALTH-FRAMEWORK-VERSION`) reads `app_version` instead (mount
   `health_router_with_version(env!("CARGO_PKG_VERSION"))`), or the
   framework release from `framework.version` of the authenticated
   production monitor.
9. **Check the cron expressions** (Core scheduler cron fields row,
   `V13-SCHEDULER-CRON-FIELDS`). Each of the five fields must be valid on its
   own, so an expression with a field that starts or ends with `,`, `-` or
   `/`, such as `1, 2 * * *`, now fails registration with
   `SchedulerError::InvalidCron`, whose message names the field. Remove the
   stray space (`1,2 * * * *`) and check that the schedule still means what
   you intended: the `cron` crate had joined such a field with its
   neighbour. The rule evaluates the string literals passed to
   `Scheduler::task`, `task_in_tz`, `deferrable_task` and
   `deferrable_task_in_tz`; check an expression held in a constant, read from
   configuration or built at run time yourself.
10. **Rely on `Server` for the CSRF check and the secure headers** (Security
    baseline in development row). `Server` applies both in every environment,
    and `cargo rullst dev` wraps each router generation in them. Remove
    `csrf_middleware` and `headers_middleware` layers from your router: it
    keeps working with them but pays for both twice
    (`V13-ROUTER-BASELINE-LAYERS`). In development and tests a `POST`, `PUT`,
    `PATCH` or `DELETE` without the double-submit token is now refused with
    `403`: send the token as in production (`X-CSRF-Token` with the
    `rullst_csrf` cookie, or a `_token` field), or list the route as a
    machine endpoint (`Server::with_machine_endpoints`) or a signed webhook.
    A test that calls `router()` directly wraps it in
    `rullst::security::apply_security_baseline`, as the generated
    `src/security_tests.rs` does. No rule locates the development requests
    that now need the token: they come from browsers, scripts, other services
    and test helpers that the source does not show to reach `Server` without
    it.
11. **List the static file paths that are not under `/static/`** (CSRF
    static files by path row, `V13-CSRF-STATIC-PREFIXES`). A `GET` or `HEAD`
    is a static file, which never mints a CSRF token or sets the
    `rullst_csrf` cookie, only below `[security] csrf_static_prefixes`
    (default `["/static/", "/.well-known/"]`) or at one of
    `csrf_static_paths`, no longer by its extension. For files served
    elsewhere (`nest_service("/assets", ServeDir::new("assets"))`), list the
    prefix with the defaults it keeps,
    `csrf_static_prefixes = ["/static/", "/.well-known/", "/assets/"]`, or
    call `SecurityConfig::with_csrf_static_prefix`/`with_csrf_static_path`.
    The rule also reports `GET` routes that serve files outside those paths
    (since the 13.0.0-rc.1 CLI): a `get_service` of `ServeDir` or
    `ServeFile`, and a `get` route whose path ends in an extension that
    alpha.5 treated as static, such as `.route("/feed.xml", get(feed))` or
    `get("/data.json" => data)` in `routes!`. List such a file in
    `csrf_static_paths` with the defaults you keep
    (`csrf_static_paths = ["/favicon.ico", "/robots.txt", "/sitemap.xml",
    "/manifest.webmanifest", "/sw.js", "/feed.xml"]`). Dynamic pages such as
    `/report.json` now get a `CsrfToken` and need no change: mark them
    `rullst-upgrade: reviewed V13-CSRF-STATIC-PREFIXES`. Since the
    13.0.0-rc.2 CLI the rule reads both lists from the project's
    `Rullst.toml`, as `Server` does, and leaves out the paths they cover (a
    `nest_service` only below a prefix); a path added in code with
    `with_csrf_static_prefix`/`with_csrf_static_path` is not read, so mark
    its location reviewed. It compares a path as written, without the prefix
    of an enclosing `.nest("/blog", ..)`: check a route of a nested router by
    its full path.
12. **Embed the masked CSRF token** (CSRF token masked per response row).
    `CsrfToken::as_str()` no longer equals the `rullst_csrf` cookie: it
    returns the token masked for each response (86 characters for the
    32-character token). Forms, htmx headers and clients that read the cookie
    keep working. Code or tests that compared the embedded value with the
    cookie, or expected 32 characters, submit the page's value instead and
    check that it is accepted. `V13-CSRF-TOKEN-COMPARED` reports an `==`,
    `assert_eq!`, `.eq(..)` or `.ct_eq(..)` between a cookie value and
    another token, and a `.contains(..)` of a cookie value, where the
    operands or the file name CSRF; a length check (`32`) is not located.
    Browser and smoke tests change too: a script that expects the form's
    `_token` to equal the cookie (`cookie.value !== token` before a `throw`,
    `expect(token).toBe(cookie.value)`, `assert page_token == cookie`) now
    fails at sign-in, so assert that the token is present and differs from
    the cookie (`if (!token || token === cookie.value) throw ...`). The rule
    reads JavaScript, TypeScript and Python files that mention CSRF for such
    lines; scripts that send the cookie's value as `_token` or
    `X-CSRF-Token` need no change. `cargo test` does not run these scripts:
    run the application's browser tests before merging the upgrade. A
    `get_csrf_token` helper generated before alpha.6 by `cargo rullst auth`,
    the SaaS starter or `make:oauth` reads the cookie and embeds the raw token
    in every response; pass its value through
    `rullst::security::mask_csrf_token`, as new projects do
    (`V13-CSRF-COOKIE-IN-PAGE`). So does an application's own helper that
    reads the cookie by name, such as `cookie(headers, "rullst_csrf")` put in
    a `<meta name="csrf-token">` or a `_token` field: since the 13.0.0-rc.1
    CLI the rule reports every `"rullst_csrf"` or `"rullst_csrf="` string
    outside tests in a file that never calls `mask_csrf_token` (before, only
    the generated helper's `.strip_prefix("rullst_csrf=")`). A file that
    reads the cookie only to send it in a request header needs no change:
    mark the line `rullst-upgrade: reviewed V13-CSRF-COOKIE-IN-PAGE`. A multipart `_token` field may now be up to
    342 bytes.
13. **Serve pages as `text/html`** (Core CSP without a nonce outside HTML
    row; no rule). The request's CSP nonce is only in the policy of a
    response with `Content-Type` `text/html` or `application/xhtml+xml`, or
    none; a page served with another type loses its nonce-carrying inline
    scripts and styles. A test that expects `'nonce-` on a JSON or plain-text
    response checks an HTML one instead.
14. **Read the access log asynchronously** (Access log writer row; no rule).
    A background thread writes the `[HTTP]` lines a few milliseconds after
    their responses and drops lines when stdout cannot keep up, with a
    `lines dropped` notice. A test that reads the line right after the
    response, or kills the server at once, waits for the line or stops the
    server gracefully. Lines are in the order in which responses finished,
    not in which requests arrived, so a script that reads the log as a
    sequence of requests matches lines by path and status instead.
    `RULLST_ACCESS_LOG` (`on`, `errors`, `1/N` or `off`)
    chooses which requests are written; any other value in the environment
    or `.env` now stops startup with `ServerError::Configuration`. Since
    13.0.0-rc.1 a request that the CSRF check, the WAF, the rate limiter,
    Traffic Shield or lifecycle admission refuses is written too, ending in
    ` refused by <layer>`; until then it reached no line, in development
    neither.
15. **Compress pages in an existing `Caddyfile` when you are ready**
    (Compressed pages in the generated Caddyfile row,
    `V13-DEPLOY-CADDY-ENCODE`). Nothing breaks: the `Caddyfile` of an
    existing deployment keeps pages uncompressed. After step 12, when pages
    embed only masked CSRF tokens and no other secret next to text from the
    request, add `encode zstd gzip` to the site block, as new
    `cargo rullst deploy` files do.
16. **Authentication scaffolds and server-side sessions** (Server-side login
    sessions row, `V13-AUTH-SESSION-REGISTRY`, `V13-AUTH-SESSION-EPOCH-CALLS`). `cargo rullst auth` now needs
    exactly one strict database profile (`strict-sqlite`, `strict-postgres`
    or `strict-mysql`) and enables its session registry feature; it refuses
    a project with `drivers-all` or several profiles before writing anything,
    so scripts that run it there select one profile first. A project
    generated by `cargo rullst auth` or the SaaS starter before alpha.6 keeps
    its session-epoch cookies, and `make:mfa` and `make:oauth` keep issuing
    them in it; the rule reports each epoch-cookie call outside tests while
    no manifest enables a registry feature (in any file since the 13.0.0-rc.1
    CLI; before, only in the generated file names, so a renamed file went
    unreported). Nothing breaks if you keep them. Adopting the registry is opt-in, and no command rewrites your
    authentication code (`update project apply` changes only manifests and
    the lockfile), so make the change by hand, on a branch:
    1. Generate a reference with the alpha.6 CLI and the same options, in a
       scratch directory: `cargo rullst new reference --default --blueprint
       saas --database sqlite` (your database), or a Blank starter followed
       by `cargo rullst auth`. Its files are the exact target of each step
       below; diff yours against them.
    2. `Cargo.toml`: add `auth-session-registry-sqlite`, `-postgres` or
       `-mysql` (your strict profile) to the `rullst` features.
    3. Copy the reference's `*_create_rullst_auth_sessions_table` migration
       into your migrations, with a name that sorts after the migration that
       creates `users`, and register it, then run `cargo rullst db:migrate`
       (`db:rollback` drops the table). Since the 13.0.0-rc.1 CLI it links
       `user_id` to `users (id)` with `ON DELETE CASCADE`, so an account
       deleted with SQL takes its sessions with it; see
       [accounts deleted with SQL](session-management.md#accounts-deleted-with-sql)
       for a table created by an earlier one.
    4. `src/middlewares/auth_middleware.rs`: take the reference file, which
       adds `sessions()`, `start_session`, `revalidation` and `signed_in`
       (`authenticate_request`, still checking the account's session epoch
       with `accepts_session`) and inserts `AuthenticatedSession` and `User`
       next to the account id.
    5. `src/controllers/auth_controller.rs`: sign in and register with
       `start_session(&user, &headers)` instead of `login_cookie`, and sign
       out with `sign_out`; `src/controllers/password_controller.rs`: after a
       password change revoke the account's sessions and give the asking
       browser a new one, and after a reset revoke them all; `User::revoke_sessions`
       also deletes the account's registry rows. Replace its `cookie_epoch`,
       which the alpha.5 CLI generated to read the session epoch with
       `decrypt_session_claims`: under the registry it finds no epoch in the
       registered cookie, so every password change would send the user back
       to sign-in without changing the password. Take the epoch from the
       `AuthenticatedSession` that `auth_middleware` inserts
       (`session.claims().epoch`), as the reference's `change_password` does.
    6. Add the reference's `src/controllers/sessions_controller.rs` and the
       `sessions_page` of its `src/pages/auth.rs`, and mount `GET /sessions`, `POST /sessions/revoke` and
       `POST /sessions/revoke-others` behind `auth_middleware` and CSRF.
    7. With `make:mfa` or `make:oauth`, apply the same sign-in change to
       `src/controllers/mfa/account.rs` and `src/controllers/oauth/mod.rs`.
    8. Cookies issued before the switch are refused, so every user signs in
       once more, unless you accept `decrypt_session_claims` cookies beside
       registry cookies for at most their remaining lifetime (30 days by
       default). Run the tests and `cargo rullst upgrade --dry-run --from
       13.0.0-alpha.5`: once the feature is enabled, `V13-AUTH-SESSION-REGISTRY`
       no longer reports, and `V13-AUTH-SESSION-EPOCH-CALLS` reports each
       `decrypt_session_claims` or `make_login_cookie_with_epoch` call left in
       any file outside tests (since the 13.0.0-rc.1 CLI). These calls compile
       and pass the tests that need no database, but the registry refuses
       what they read or issue; replace each, or mark the transition's
       `decrypt_session_claims` `rullst-upgrade: reviewed
       V13-AUTH-SESSION-EPOCH-CALLS`.
17. **Handle the media `Playable` state** (Media processing states row,
    `V13-MEDIA-PROCESSING-MATCH`). `rullst-media`'s `Processing` is
    `#[non_exhaustive]` and gained `Playable`, Bunny's API status 8
    (`JitPlaylistsCreated`), which alpha.5 reported as `Processing`. Add a
    wildcard arm to each `match` on it, and show `Playable` as watchable in
    Bunny's embedded player (`PlaybackKind::Embed`) and as processing for
    HLS or MP4 playback, or use `processing.allows(kind)`. `MediaService`
    now publishes a `Playable` video; `Ready` still means finished.
18. **Add wildcard arms and use the constructors** (Non-exhaustive enums and
    structs row, `V13-NON-EXHAUSTIVE-MATCH`, `V13-NON-EXHAUSTIVE-LITERAL`,
    `V13-NON-EXHAUSTIVE-LITERAL-GLOB`).
    The public enums and structs that a 13.x release may extend are
    `#[non_exhaustive]`. Give each `match` on one of these enums a wildcard
    arm (`_ => ...`) that treats an unknown error generically and an unknown
    status, kind or mode as the most cautious case you handle. Build the
    structs with their constructors instead of a literal, where
    `..Default::default()` no longer compiles either:
    `FieldMeta::new(name, label, kind).hidden().readonly()` in hand-written
    Nexus models (the SaaS starter's `src/models/user.rs` and subscription
    model have such literals), `AuthCallback::default()` and field
    assignments in a `make:oauth apple` controller,
    `ExchangeParams::new(code).with_code_verifier(verifier)` (for a nonce
    kept in an `Option`, `with_expected_nonce` takes a `&str` and has no
    `Option` form, so assign the public field,
    `params.expected_nonce = challenge.nonce.as_deref();`, or branch:
    `if let Some(nonce) = challenge.nonce.as_deref() { params = params.with_expected_nonce(nonce); }`),
    `ConnectUser::new(id, name, access_token)` and `HttpResponse::new` in
    custom Connect providers and clients, `WebhookEvent::new` in a custom
    billing provider, `QueuedJob::new` in a custom queue driver,
    `Message::new()` with its builders for Mail, `WebhookHeaders::new` and
    `RemoteVideo::new` for Media (a Bunny webhook route and a custom
    `VideoProvider`), and the others the row lists.
    Reading and assigning public fields keeps working. The decision enums of
    Labs and Privacy stay exhaustive, so they need no wildcard.
    A file that reaches a Rullst type through a glob import (`use super::*;`
    in a test module) may not name the type's crate. For `use super::*;`
    the rules look at the parent module (found through the package's `mod`
    declarations, `#[path]` included, and further `use super::*;` links): a
    literal whose name that module imports from the type's crate is
    `V13-NON-EXHAUSTIVE-LITERAL`, and one whose name it defines or imports
    from another crate is the application's own type and is not reported.
    When the module tree cannot tell (a `crate::` import or another glob),
    the literal is reported for review
    (`V13-NON-EXHAUSTIVE-LITERAL-GLOB`), and `cargo check` names any that
    still build a Rullst type (E0639).
19. **Use Rullst's types where a dependency left the API** (Distributed
    tracing layer type, Validation field errors and Studio OpenAPI documents
    rows). Write `impl tracing_subscriber::Layer<S>` (or box the layer) where
    code named `OpenTelemetryLayer`, and drop that type's own builder calls
    on `runtime.layer()` (`V13-TELEMETRY-LAYER-TYPE`). Read a validation
    failure with `errors.messages()`, `errors.codes()` and
    `errors.is_empty()`, and build one from `FieldErrors::validate(&payload)`
    or `FieldErrors::default()` with `add(field, code, message)`
    (`V13-VALIDATION-FIELD-ERRORS`); code that needs the `validator` errors
    themselves downcasts `errors.as_any()`. Give an OpenAPI argument its type
    where it had none (`V13-STUDIO-OPENAPI-INFERRED`). Studio now accepts a
    utoipa 5 document, so an application held on utoipa 6 only for Studio
    may choose either.
20. **Move dates and times from chrono to jiff** (`chrono` replaced by
    `jiff` row). Rullst's APIs take jiff values instead of chrono's:
    - ORM (`V13-ORM-CHRONO-TYPES`): make model fields `rullst::orm::Timestamp`
      instead of `DateTime<Utc>`, `rullst::orm::DateTime` instead of
      `NaiveDateTime`, `rullst::orm::Date` instead of `NaiveDate` and
      `rullst::orm::Time` instead of `NaiveTime` (inside `Option` too), set
      them with `Timestamp::now()` or from jiff values (`.into()`, `.parse()`),
      and pass them as query values. Replace `rullst::orm::chrono` paths with
      `rullst::orm::jiff` or your own `jiff = "1"`. The columns keep their
      bytes, so no data migration runs.
    - Core (`V13-LOCALE-JIFF-DATES`): pass a jiff civil value, or
      `&zoned` for a `jiff::ZonedDateTime` in the visitor's zone, to
      `format_date`, `format_time` and `format_datetime`. Pass an ORM value
      itself or a reference to it (`locale.format_date(&day,
      DateStyle::Short)` with `day: rullst::orm::Date`), or the jiff value
      behind it (`*day`).
    - Mail and Capital (`V13-MAIL-JIFF-TIMESTAMPS`,
      `V13-CAPITAL-INVOICE-JIFF-DATE`): pass a `jiff::Timestamp` to
      `send_at`, `with_scheduled_at`, the `expires_at` of
      `PasswordResetAt` and `EmailLoginAt`, and `Invoice::new`.

    Since the 13.0.0-rc.1 CLI, `V13-LOCALE-JIFF-DATES` and
    `V13-CAPITAL-INVOICE-JIFF-DATE` leave a call alone when the file shows
    that its value is a jiff one: a `jiff::`, `civil::`, `Zoned` or
    `Timestamp` path, an ORM type's path (`rullst::orm::Timestamp::now()`),
    a parameter, binding or struct field of such a type, a function of the
    file that returns one, or a chain through `.in_tz(..)`. A read of a
    field the file does not declare as chrono, such as a field of a model
    declared in another file, is left alone too, also (since the
    13.0.0-rc.2 CLI) through `?`, `.clone()`, `.unwrap()` or an
    `.unwrap_or_else(..)` whose fallback is not chrono
    (`charge.paid_at.unwrap_or_else(Timestamp::now)`, or a closure whose
    body holds a jiff value such as `|| Timestamp::now()`). Another value
    whose type the file does not show is still reported, so an application
    that finished the move can still see such calls with `--all-rules` or
    `--from`; they are must-change findings, so check that each compiles
    and continue with `--keep-on-failure`.

    Code that keeps chrono for its own work declares `chrono` itself and
    converts where it meets Rullst; its own SQLx queries that bind or read
    chrono values need the `chrono` feature on its own `sqlx` dependency.
    See [moving off `chrono`](#moving-off-chrono) for the type table, the
    range limits and examples.

    Code moved from chrono to jiff mostly changes method names. The ORM
    types have the common operations themselves, returning ORM types, and
    dereference to the jiff value (`*at`) for the rest of jiff's methods.
    They have no `+` or `-` operators, because jiff's panic on overflow; the
    checked and saturating methods report it instead:

    | chrono | jiff |
    | :--- | :--- |
    | `value.format("%d/%m/%Y")` | `value.strftime("%d/%m/%Y")`: `%Y`, `%m`, `%d`, `%H`, `%M`, `%S`, `%A` and `%B` mean what they meant, but chrono's `%f` (always nine digits) is jiff's `%9f` or `%N`, because jiff's `%f` writes only the digits needed |
    | `NaiveDate::parse_from_str(text, "%Y-%m-%d")` | `jiff::civil::Date::strptime("%Y-%m-%d", text)`: the format comes first |
    | `at.timestamp()` | `at.as_second()` (`as_millisecond()` for `timestamp_millis()`) |
    | `day.month0()`, `day.month()` | `day.month() - 1`, `day.month()`: `year()` is an `i16` and `month()`, `day()`, `hour()` are `i8`, so cast where code expected `i32` or `u32` |
    | `NaiveDate::from_ymd_opt(2026, 11, 19)` | `jiff::civil::Date::new(2026, 11, 19)`, which returns a `Result` (`i16`, `i8`, `i8` arguments) |
    | `day.iter_days()` | `day.series(1.day())` (`use jiff::ToSpan`) |
    | `day + Duration::days(n)` | `day.saturating_add(n.days())` or `day.checked_add(n.days())?` on a `Date` or `DateTime` (`use jiff::ToSpan`); a `Timestamp` has no calendar, so `at.checked_add(SignedDuration::from_hours(24 * n))?`, and its `saturating_add` returns a `Result` that is an error for a `Span` with units above hours. `checked_sub` and `saturating_sub` subtract |
    | `day.succ_opt()`, `day.pred_opt()` | `day.tomorrow()?`, `day.yesterday()?` on a `Date` or `DateTime` |
    | `(later - earlier).num_days()` | `later.days_since(earlier)` or `earlier.days_until(later)` on an ORM `Date` (whole calendar days, an `i64`); `later.duration_since(earlier)` and `duration_until` on an ORM `Timestamp`, `DateTime` or `Date` give a `SignedDuration` (`as_secs() / 86_400` for whole days of 24 hours). jiff's `Span`, which jiff's own `since` and `until` return, has no `num_days`: for two jiff dates, `later.since(earlier)?.get_days()` |
    | `at.date()`, `at.time()` | `rullst::orm::DateTime`'s `date()` and `time()`, which return `rullst::orm::Date` and `Time` |
    | `at.to_rfc3339()` | `rullst::orm::Timestamp::to_rfc3339()`, byte for byte chrono's output (`2026-10-15T09:30:00.500+00:00`), also for a `jiff::Timestamp` through `rullst::orm::Timestamp::from(at).to_rfc3339()`. jiff's own `Display` (`to_string()`) writes `Z` instead of `+00:00` and the shortest fraction, which changes the text of a JSON export or a test expectation |
    | Comparing an ORM value with a jiff value | E0308, "have similar names, but are actually distinct types": compare like with like, `*orm_value <= jiff_value` or `orm_value <= rullst::orm::DateTime::from(jiff_value)` ([moving off `chrono`](#moving-off-chrono)) |
21. **Review messaging schedules for POSIX cron** (Messaging schedules use
    the scheduler's cron syntax row, `V13-MESSAGING-CRON-POSIX`).
    `RecurringDefinition::new` now reads a new definition's expression as
    Core's `Scheduler` does. Review each finding:
    - A schedule an earlier version already stored keeps its old meaning
      (deprecated until 14.0). Leave its expression exactly as it is:
      creating it again under the same name with a changed expression fails
      with `RecurringError::LegacyDefinition`. To migrate it, cancel it and
      create the POSIX expression under a new name; a cancelled name is never
      reused. `RecurringDefinition::posix_equivalent()` of the stored
      definition (deserialized from its JSON) gives that expression when
      one exists.
    - For a schedule first created after the upgrade, write POSIX: move each
      weekday number down by one (`2-6`, Monday to Friday, becomes `1-5`;
      names stay) and, where the expression restricts both the day of the
      month and the weekday, restrict one and check the other when the
      message is handled, because a day that matches either one now runs it.
      The finding's note gives a string literal's POSIX form when the rewrite
      is mechanical.

    `RecurringDefinition::new` refuses a field that starts or ends with `,`,
    `-` or `/` (`1, 2 * * *`, `/5 * * * *`) or runs a number into a name
    (`1jan`), stored or not: stop creating such a schedule in code, or cancel
    it and create a POSIX expression under a new name.
    See [Messaging schedules and POSIX cron](#messaging-schedules-and-posix-cron).
22. **Dependencies and feature graphs** (no rule).
    - `cargo rullst make:cors-jwt` middleware generated earlier keeps the
      `jsonwebtoken` 11 its project declares. To move it to 12, the version
      `rullst-connect` and `rullst-auth` (`jwt`) now use, handle the
      `Result` that `EncodingKey::from_secret` and
      `DecodingKey::from_secret` now return (an empty key is refused)
      (`V13-JSONWEBTOKEN-12` reports the calls while a manifest declares
      `jsonwebtoken` 11 or earlier).
    - An application that turns on `ed25519-dalek`'s precomputed tables
      through feature unification declares
      `ed25519-dalek = { version = "3", default-features = false, features = ["fast"] }`;
      a 2.x requirement builds a second copy and leaves the tables off
      (`V13-ED25519-DALEK-3` reports one in a workspace that builds
      `rullst-iot` or `rullst-connect`).
    - `JsonSchemaPolicy` (`jsonschema` 0.61.2) answers `422` to some bodies
      that 0.60 accepted: `.` in `pattern` and `patternProperties` no longer
      matches `\r`, U+2028 or U+2029, and `date-time`, `date` and `time`
      values with a `+`, `,`, `-`, `.` or `/` where a digit belongs are
      refused. No rule locates them: the bodies are runtime input.
    - With `studio` but without `capital`, `/studio/capital` shows a notice
      instead of the revenue dashboard, `/api/revenue` answers 404 and
      `rullst::studio::revenue_dashboard` is gone: enable `capital` to keep
      them. An application whose own code makes rustls connections and
      relied on `orm` installing aws-lc-rs as the process default enables
      the facade's `tls` feature (TLS stack of SQLite-only builds row).
23. **Update scripts, CI and other tools.** Where a workflow or script
    installs a pinned CLI (`cargo install cargo-rullst --version
    =13.0.0-alpha.5`), pin `=13.0.0-alpha.6`. Check the health-probe scripts
    of step 8 and any client that posts to the development server (step 10).
24. **Validate.** Run `cargo rullst upgrade` again. It makes no further version
    edits and checks the result with `cargo fix` and `cargo check --locked`.
25. **Verify** with the production feature set: `cargo build`, `cargo test`
    and `cargo clippy --all-targets -- -D warnings`; then, on staging, sign-in
    and sign-out, every form and htmx request (CSRF), every page with the
    browser's developer console open to catch CSP violations, the health
    probes, the scheduled tasks and the access log, before production.

Optional, once the upgrade runs in production: **SQLite applications can
turn on WAL** (SQLite WAL journal row; `V13-SQLITE-WAL-AVAILABLE` reports a
SQLite project without `sqlite_journal_mode`, for information: nothing
changes until you opt in, and `sqlite_journal_mode = "delete"` or a
`rullst-upgrade: reviewed V13-SQLITE-WAL-AVAILABLE` marker keeps the rollback
journal without a finding). Add
`sqlite_journal_mode = "wal"` under `[database]` in `Rullst.toml`, after
switching your backups to `sqlite3 ".backup"` and only when the database is
on a local disk of the one host that runs the application.

## Upgrading an alpha.6 application to rc.1

This checklist moves an application from 13.0.0-alpha.6 to 13.0.0-rc.1.
To go straight to 13.0.0-rc.2, use `13.0.0-rc.2` wherever it says
`13.0.0-rc.1`, then follow
[Upgrading an rc.1 application to rc.2](#upgrading-an-rc1-application-to-rc2).
After the alpha.6 freeze, rc.1 adds fixes, documentation and changes the
maintainer approved one by one; two of them rename or remove public API, and
several change what a working alpha.6 deployment does at start-up or on a
request. Code that `cargo rullst` generated earlier is never rewritten.

1. **Prepare.** Work on a branch with a clean tree and a committed
   `Cargo.lock`, record the current `cargo test` result, and back up every
   database.
2. **Install the rc.1 CLI** (`cargo install cargo-rullst --version
   =13.0.0-rc.1 --locked --force`; `rullst --version` must print
   `13.0.0-rc.1`) and run `cargo rullst upgrade --dry-run` before changing
   the versions. It applies the rules introduced after 13.0.0-alpha.6:
   `V13-IOT-SIMULATORS-REMOVED`, `V13-LABS-VARIANTS-RENAMED` and
   `V13-AUTH-SESSION-EPOCH-CALLS`. If the manifests already pin
   `=13.0.0-rc.1`, add `--from 13.0.0-alpha.6`.

   Then run `cargo rullst upgrade --dry-run --from 13.0.0-alpha.5` too. A
   rule keeps the release that introduced it when a later release changes
   it, so the first plan skips the five alpha.6 rules that rc.1 widened:
   `V13-CSRF-TOKEN-COMPARED` (now also every JavaScript, TypeScript and
   Python file that mentions CSRF, for a line that expects the form token
   to equal the `rullst_csrf` cookie), `V13-CSRF-COOKIE-IN-PAGE` (every
   `"rullst_csrf"` or `"rullst_csrf="` string outside tests in a file that
   never calls `mask_csrf_token`), `V13-CSRF-STATIC-PREFIXES` (also routes
   with a `get_service` of a `ServeDir` or `ServeFile`, and `GET` routes
   whose path ends in a file extension that alpha.5 treated as static, such
   as `.xml` or `.json`, whether the handler serves a file or renders the
   response), `V13-AUTH-SESSION-REGISTRY` (session-epoch cookie calls in any
   file outside tests) and `V13-NON-EXHAUSTIVE-LITERAL` (also literals
   reached through `use super::*;`, which the alpha.6 CLI reported only for
   review as `V13-NON-EXHAUSTIVE-LITERAL-GLOB`). rc.1 also narrowed
   `V13-LOCALE-JIFF-DATES` and `V13-CAPITAL-INVOICE-JIFF-DATE`,
   which no longer report jiff values. This second plan runs every alpha.6
   rule again, so it also lists what the alpha.6 upgrade already handled,
   and it links the
   [alpha.5 to alpha.6 checklist](#upgrading-an-alpha5-application-to-alpha6),
   which explains these rules. A `REVIEW` finding you checked can carry a
   `rullst-upgrade: reviewed <CODE>` comment after the code on its line, or
   alone on the line above it
   (`// rullst-upgrade: reviewed V13-CSRF-COOKIE-IN-PAGE: masked by the caller`);
   the plan then leaves that location out. A `MUST-CHANGE` finding ignores
   the marker. One whose message says the code no longer compiles needs no
   change where that code builds with alpha.6: the finding is wrong.
3. **The two API changes.** `rullst-iot` no longer has the
   `experimental-simulators` feature or its `Simulated*` types; remove the
   feature and give tests their own fixed bytes (`V13-IOT-SIMULATORS-REMOVED`).
   `rullst-labs` renamed `ExecutionProfile::LinuxExperimental` to
   `ExecutionProfile::PinnedRunner` and `ResultEvidence::Experimental` to
   `ResultEvidence::SignedReceipt`; their serialized names are unchanged
   (`V13-LABS-VARIANTS-RENAMED`).
4. **Empty settings in staging and production** (Empty settings in staging
   and production row; no rule locates them). The `Mail` facade returns
   `MailError::ConfigError` when the selected driver's credential
   (`RESEND_API_KEY`, `SENDPULSE_API_KEY`, the SES proxy token) is empty or
   unset. For `MAIL_DRIVER=smtp` only an empty `MAIL_HOST` (`MAIL_HOST=`
   or blanks) is refused: an unset `MAIL_HOST` still means `127.0.0.1`
   (port 25 unless `MAIL_PORT` is set), with no configuration error, so an
   SMTP deployment that dropped the line sees each send fail unless a relay
   listens there. `AiClient::auto()` returns
   `AiError::ConfigError` when no AI provider is configured, and a client
   from `AutoAiConfig::into_client()` then fails every request. On alpha.6
   both answered with an offline mock. Both resolve staging and production
   as `Server` does: the process `RULLST_ENV`, then `APP_ENV`, then either
   one from `.env`, then `[app] env` in `Rullst.toml`. Set the real value
   before deploying, or an explicit `mock_*` value where the mock is wanted,
   such as a staging server without a provider account.
5. **A mock behind a live AI provider.** In staging and production
   `AiClient::auto()` and `AutoAiConfig::from_env()` refuse a chain in which
   a `mock_*` key sits beside a live one, because the mock would answer
   whenever the live provider failed. Remove the leftover `mock_*` value.
6. **Remote Studio.** The standalone `rullst-studio` answers `403` until you
   open the `http://127.0.0.1:<port>/studio?key=…` address it prints at each
   start; a bookmark of `http://127.0.0.1:5556/studio` stops working.
7. **Local Studio and loopback Nexus.** `LocalStudioAccess` and
   `NexusAuthPolicy::LoopbackOnly` refuse requests that carry a forwarding
   header or use HTTP/1.0, and requests whose `Server` resolved staging or
   production. Building them fails with `LocalAccessRequiresDebugBuild` in
   a debug build whose process `RULLST_ENV` or `APP_ENV` is staging,
   production or invalid; there,
   `NexusAuthPolicy::local_development_or_application` and
   `local_development_or_basic_from_env` select the application's sign-in or
   Basic Auth. A staging debug build that served Nexus without credentials
   needs those credentials now.
8. **SurrealDB graph reads.** `GraphQuery::read_only` accepts only its
   read grammar (`MATCH`, an optional `WHERE`, `RETURN` and `ORDER BY`);
   rewrite a query that uses anything else, such as `OPTIONAL MATCH` or
   `DISTINCT`, or it returns `PolyglotError::InvalidIdentifier`.
9. **OpenAI-compatible endpoints.** `OpenAiCompatibleProvider` and its
   DeepSeek and Ollama presets now give up on a connection that takes more
   than five seconds, as the native adapters do, instead of waiting for the
   whole-request deadline.
10. **Logs.** Requests that `Server`'s own layers refuse (CSRF, the WAF in
    staging and production, the rate limiter, Traffic Shield, machine
    endpoint authentication, lifecycle admission) now get an access-log line
    such as `[HTTP] POST /login -> 403 (0.31 ms) refused by csrf`; a script
    that counts lines sees more of them. A release build serving a
    non-loopback address as development or test logs a `warn` event, and a
    `rullst-connect` callback that still uses the legacy `oauth_state`
    session key logs a deprecation warning.
11. **Database pools.** PostgreSQL and MySQL pools created by `Orm::init*`
    ping a connection before handing it out only after 500 ms idle, so a
    connection that dies sooner fails its next query once.
12. **Optional.** Code generated by the rc.1 CLI also refuses empty settings
    in staging and production: the Turso starter (`TURSO_DATABASE_URL`),
    billing (`BILLING_API_KEY`, `BILLING_WEBHOOK_SECRET`, now in staging too)
    and `make:oauth`, whose `environment()` reads `.env` and `[app] env`
    before `Server` starts. Compare with a project the rc.1 CLI generates and
    copy what you want. The session registry's table can cascade deletions
    from `users`, as the
    [alpha.5 to alpha.6 checklist](#upgrading-an-alpha5-application-to-alpha6)
    describes.
13. **Verify.** Switch every Rullst requirement to `=13.0.0-rc.1`, run
    `cargo update -p rullst --precise 13.0.0-rc.1`, `cargo test` and a start
    with `RULLST_ENV=staging` and the deployment's settings, before the
    production deployment. Then search the whole repository for the previous
    version string (`grep -rn 13.0.0-alpha.6 .`, skipping `target/`) and
    update what the manifests do not cover: the CI files that install
    `cargo-rullst` (`RULLST_CLI_VERSION`, which otherwise keeps installing
    the alpha.6 CLI against an rc.1 project and still passes), README
    badges and text, deployment documentation, and any kit or generated
    project that embeds a Rullst `Cargo.toml` and `Cargo.lock` (its
    generated manifests, course texts and test assertions too). In an
    embedded project, `cargo update -p rullst --precise 13.0.0-rc.1` moves
    only the Rullst packages and leaves the other locked versions alone.
    `cargo rullst upgrade` does not list these occurrences. It does not
    refresh the generated AI context either: in a project with `.llms.txt`
    and `.rullst/context-map.json` (written by `cargo rullst new` and
    `cargo rullst generate:ai-context`), which record the Rullst
    requirements, run `cargo rullst generate:ai-context` after the switch,
    then `cargo rullst generate:ai-context --check`, which fails until the
    files match the new versions.

## Upgrading an rc.1 application to rc.2

13.0.0-rc.2 fixes two defects found in rc.1. It removes and renames nothing;
it adds `rullst::config::project_environment()` and `PartialEq` for the
configuration structs. `cargo rullst upgrade` has no rule for rc.2.

1. **Change the pins.** Switch every Rullst requirement from `=13.0.0-rc.1`
   to `=13.0.0-rc.2`, install the rc.2 CLI (`cargo install cargo-rullst
   --version =13.0.0-rc.2 --locked --force`), and update the other places
   step 13 of the [rc.1 checklist](#upgrading-an-alpha6-application-to-rc1)
   lists (`RULLST_CLI_VERSION` in CI, README badges, deployment
   documentation, embedded kits). The next `cargo build` moves the locked
   Rullst packages. If the project depends on `rullst-iot` or `rullst-connect`
   (directly, through `rullst-auth`'s `oauth` feature, or through the `rullst`
   facade's `iot`, `iot-ingest` or `oauth*` features), also run
   `cargo update -p curve25519-dalek` so its `Cargo.lock` moves from `5.0.0`
   to `5.1.0` (`RUSTSEC-2026-0620`).
2. **The alpha.6 rules rc.1 widened.** If the project was upgraded from
   alpha.6 without `cargo rullst upgrade --dry-run --from 13.0.0-alpha.5`
   (the [alpha.6 to rc.1 checklist](#upgrading-an-alpha6-application-to-rc1)
   did not name it before rc.2), run it now with the rc.2 CLI: a plan
   without `--from` runs none of these rules. Step 2 of that checklist names
   the five widened rules and how to mark findings that the alpha.6 upgrade
   already handled.
3. **A configuration read before `Server` starts** (Early configuration read
   row). If code calls `RullstConfig::global()` before `Server` starts, the
   reads after start-up now see `Rullst.toml`, and `Server` logs a warning
   that names the early read when the two differed. A reference taken before
   start-up keeps the defaults: read the configuration after `Server`
   starts, or call `rullst::config::project_environment()` where only the
   environment is needed.
4. **Studio and Nexus at build time** (Loopback environment at build time
   row). In a debug build whose `.env` or `[app] env` sets staging,
   production or an invalid value, or whose `.env` or `Rullst.toml` is
   malformed when it has to be read, the local Studio and an explicit
   loopback Nexus policy now fail to build with
   `LocalAccessRequiresDebugBuild`, as they already did for the process
   variables. `NexusAuthPolicy::local_development_or_basic_from_env()`
   (generated by `cargo rullst add nexus`) then requires the
   `NEXUS_ADMIN_USERNAME` and `NEXUS_ADMIN_PASSWORD` credentials, so start-up
   stops without them, and Basic Auth refuses requests that lack verified
   TLS; `local_development_or_application()` (the SaaS starter) uses the
   application's sign-in. Run local development with a development or test
   environment, or give a shared environment an authenticated policy.
5. **Verify.** Run `cargo test` and compare with the rc.1 result, start the
   application with its staging settings and check the start-up log for the
   new warning. In a project with `.llms.txt` and `.rullst/context-map.json`,
   run `cargo rullst generate:ai-context` and then
   `cargo rullst generate:ai-context --check`: `cargo rullst upgrade` does
   not refresh them, and they record the Rullst requirements.

## Upgrading an rc.2 application to 13.0.0

`13.0.0` carries the exact same Rust library and CLI code as `13.0.0-rc.2`: it
removes, renames and changes nothing in runtime behaviour or public APIs.

1. **Change the pins.** Switch every Rullst requirement in `Cargo.toml` from
   `=13.0.0-rc.2` to `"13.0.0"` (or `"=13.0.0"` if exact pinning is preferred),
   install the `13.0.0` CLI (`cargo install cargo-rullst --locked --force`), and
   update `RULLST_CLI_VERSION` in CI, README badges, deployment documentation
   and any embedded kits. The next `cargo build` or `cargo update` moves the
   locked Rullst packages to `13.0.0`.
2. **Refresh generated context files if used.** In a project with `.llms.txt`
   and `.rullst/context-map.json`, run `cargo rullst generate:ai-context` and
   verify `cargo rullst generate:ai-context --check`, then run `cargo test`.

## Upgrading a 13.0 application to 13.1

13.1 is a compatible minor release. It keeps the defaults of 13.0.0 for an
existing application unless the application opts in with `[app] behavior`,
apart from security fixes, which apply to every application, and the
corrections listed below. This section lists, by crate, what a 13.0
application can notice, with what to do; most applications only change their
pins. The [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md)
has every change, with the smaller ones that need no action.

1. **Change the pins.** A requirement written `"13.0.0"` (caret) already
   admits 13.1.1, and `cargo update` moves the lock file
   to it; replace an exact `"=13.0.0"` with `"=13.1.1"`, on every Rullst
   package. Install the matching CLI
   (`cargo install cargo-rullst --locked --force`) and update `RULLST_CLI_VERSION` in CI. Update the pins
   before running `make:*` with the 13.1 CLI: the code it generates uses
   `rullst::extract` and `rullst::middleware`, which 13.0 does not have, and
   `cargo rullst doctor` warns while the `rullst` requirement admits 13.0.
   Since 13.1.0-rc.2, `make:*` stops before writing anything in that case
   unless `Cargo.lock` already resolves 13.1, or you pass
   `--allow-older-rullst` ([the Rullst version check](cli_reference.md#the-rullst-version-check)).
   Since 13.1.0-rc.2, also run `cargo update -p libsqlite3-sys` in a project
   that uses SQLite: Rullst now requires `sqlx` 0.9.1, which accepts the
   `libsqlite3-sys` release that fixes `RUSTSEC-2026-0459`, but Cargo keeps
   the version the lock file already names. Then remove
   `--ignore RUSTSEC-2026-0459` from the `cargo audit` step of a CI workflow
   written by an earlier `cargo rullst new`
   ([security advisory exceptions](security-advisory-exceptions.md#remediation-history)).
   `cargo rullst upgrade` reports both (`V13-LIBSQLITE3-SYS-UPDATE`,
   `V13-AUDIT-IGNORE-SQLITE-ADVISORY`).
2. **Run `cargo rullst upgrade --dry-run`** with the 13.1 CLI. It reports the
   generated code listed under [Code the 13.0 CLI generated](#code-the-130-cli-generated),
   every workflow line that pins the CLI (`V13-WORKFLOW-CLI-PIN`), and, for
   review, the files that use an API whose behaviour changed below without
   `[app] behavior`: the AI guardrail (`V13-AI-GUARDRAIL-IMAGES`),
   `OpenAiCompatibleProvider` (`V13-AI-TRUNCATED-REPLIES`), the SMTP and SES
   mocks (`V13-MAIL-MOCK-CHECKS`) and the Studio and Nexus local-access
   errors (`V13-LOCAL-ACCESS-ERRORS`). It does not report the four changes to
   generated code of [From 13.1.0 to 13.1.1](#from-1310-to-1311), which apply to
   code from any earlier CLI: read them too.
3. **Build with `-D warnings` and run the tests.** The new `html!` warnings,
   the stricter mail mocks and the errors listed below show up there first.
4. **Decide about `[app] behavior = "13.1"`**
   ([what it switches](#what-app-behavior--131-switches)). Nothing in it is
   needed to run 13.1.

### From a 13.1 release candidate

An application on `13.1.0-rc.1` or `13.1.0-rc.2` changes its exact pins to
`"13.1.1"` (or `"=13.1.1"`), installs the `13.1.1` CLI and runs
`cargo rullst upgrade --dry-run` again: every 13.1 rule applies to it, also
those it already answered on the candidate
([why](tutorials/36-assisted-framework-upgrades.md#rules-by-release)). The
items below marked "since 13.1.0" are the ones that are new since rc.2; from
rc.1, also read those marked "since 13.1.0-rc.2". Coming from rc.2, look at
these first:

- a project whose two-step verification was made by the rc.2 CLI changes it by
  hand ([Code the 13.0 CLI generated](#code-the-130-cli-generated),
  `V13-MFA-STEP-UP-SHARE`), and one with `make:chat-session` can copy the new
  `history` ([Stored conversations](#stored-conversations));
- `[server] request_head_timeout_seconds` behind Caddy: use 150 instead of the
  75 that rc.2 recommended;
- delete the `println!` that announces Studio in `src/main.rs`; `run_studio`
  prints that line itself once it listens;
- tests with a paused Tokio clock that hash passwords, screen prompts over
  2 KiB or scan attachments ([`rullst-auth`](#rullst-auth)).

### From 13.1.0 to 13.1.1

13.1.1 changes no default and no public API. A requirement written `"13.1.0"`
(caret) already admits it, and `cargo update` moves the lock file to it;
replace an exact `"=13.1.0"` on every Rullst package, install the `13.1.1` CLI
and update `RULLST_CLI_VERSION` in CI. `cargo rullst upgrade` changes the pins and
a `RULLST_CLI_VERSION` that names the earlier version. Four generators had
defects. The code they wrote, with any earlier CLI, belongs to the application:
`cargo rullst upgrade` neither changes nor reports it.

- **`make:billing` and the SaaS starter:** before you remove a price from
  `BILLING_ALLOWED_PLAN_IDS`, copy `known_prices` from a new
  `src/controllers/billing_live.rs` and, in `refresh_subscription`, pass
  `&known_prices(config, state)` to `retrieve_subscription` instead of
  `&config.allowed_plan_ids`; or keep the price in the list while someone
  subscribes to it. A cancellation of a removed price was not recorded: if you
  already removed one, make the change or put the price back, then resend the
  failed `customer.subscription.*` events from the Stripe dashboard.
- **`make:oauth` with `ExistingAccountPolicy::LinkAndResetPassword`,** which is
  not the default: in `resolve_account` of `src/controllers/oauth/mod.rs`, return
  `AccountError::ExistingAccount` when
  `normalize_email(&existing.email) != email`.
- **`make:pwa`:** add `if (response.redirected) return false;` to `storable` in
  `src/pwa/sw.js` and raise the version of the package.
- **`make:k8s` with SQLite:** the manifests start two replicas without a volume.
  Set `replicas` to 1, delete `k8s/hpa.yaml`, mount a persistent volume at
  `/app/data` with `fsGroup: 10001` in the pod's `securityContext`, and use
  `strategy: type: Recreate`, also in `all-in-one.yaml`; or move to PostgreSQL or
  MySQL.

### What `[app] behavior = "13.1"` switches

`[app] behavior` in `Rullst.toml` selects the defaults of a release. Without it,
or with `behavior = "13.0"`, an application keeps the defaults of 13.0.0. New
projects that the 13.1 CLI creates set `behavior = "13.1"`, which switches
exactly six things, five in `rullst-core` and one in `rullst-orm`:

- **Release builds need an explicit environment.** A release build refuses to
  start unless `RULLST_ENV`, `APP_ENV` or `[app] env` selects the environment,
  instead of defaulting to development. Set one of them in every deployment
  before opting in.
- **`Server` shares one `SecurityConfig`.** The security baseline installs only
  `Extension<Arc<SecurityConfig>>` instead of cloning an owned
  `SecurityConfig` into every request. A handler or middleware of yours that
  extracts `Extension<SecurityConfig>` then finds no extension and its route
  answers `500` at request time; change it to
  `Extension<std::sync::Arc<SecurityConfig>>`. Without the setting both
  extensions are installed, so the change can be made first.
- **The WAF adds the rules introduced in 13.1.0** (see
  [The Core WAF](#the-core-waf)). They refuse ordinary content that 13.0.0
  accepted, in staging and production; run the application in development with
  the setting first.
- **`Server::rate_limit` decides before the WAF and CSRF** (since
  13.1.0-rc.2). The limiter runs inside the security baseline, after the
  secure headers and CORS, so a request it refuses gets its `429` before
  anything of its head or body is screened or read. Requests that the WAF,
  CSRF or lifecycle admission then refuse have taken a token, where 13.0.0
  counted only the requests that passed them, and a client over
  its budget gets `429` where 13.0.0 answered `403` for a request the WAF or
  CSRF refuses. The default key is derived as before. A custom key
  extractor (`RateLimiter::with_key_extractor`) now runs before the WAF step
  and CSRF, so it no longer sees what they add: the request that your
  `MachineRequestVerifier::verify` returns (an extension it attached, such
  as a verified machine identity) and `CsrfToken`. An extractor that keyed
  on such an extension silently falls back to its own default for every
  request; key on what the client sends instead (the socket peer, which
  `TrustedProxyLayer` resolves first, or a header), or limit verified
  identities in the handler or a route layer. Since 13.1.0-rc.2
  `Server::shield` (Traffic Shield) admits in the same place, just before the
  limiter: a request it sheds gets `503` before anything of its head or body
  is screened or read and without taking a token, an admitted request stays
  counted until the handler is done with it, and lifecycle admission now
  comes after the shield, so a server that is draining and overloaded at
  once answers with Traffic Shield's `503` instead of lifecycle's. See
  [the recommended production composition](security-layers.md#recommended-production-composition).
- **The CSRF cookie leaves every response a shared cache may store** (since
  13.1.0-rc.2). The `rullst_csrf` cookie that a first `GET` or `HEAD` mints
  is set only on a response whose `Cache-Control` has `no-store` or
  `private` (RFC 9111 section 3), such as the default `no-store`, and no
  longer on one with `max-age=300` or `no-cache` alone. A response without
  `Cache-Control` still gets the cookie, since the secure headers label it
  `no-store`. A page that renders a form and sets such a policy now gives a
  first-time visitor no cookie, so its form is refused with `403`: keep the
  default `no-store` there, or use `private`
  (`rullst::cache_control::private`). Under `behavior = "13.0"` too, send
  `private` or `no-store` on every page with a form or a `CsrfToken`; see
  [Static files and the CSRF token](security-layers.md#static-files-and-the-csrf-token).
- **The ORM's transactions are strict** (since 13.1.0-rc.2), for the pool that
  `Server` or Artisan opens; an application that opens its own pool calls
  `Orm::set_strict_transactions(true)` or uses
  `OrmConfig::with_strict_transactions(true)`. PostgreSQL discards a whole
  transaction after any failed statement. A closure that ignores the error
  and returns `Ok`, for example one that maps a caught `UniqueViolation` to a
  value, gets `DatabaseError` from `Orm::transaction`, where 13.0.0 returned
  `Ok` although nothing was stored. Run a statement that may fail in a nested
  `Orm::transaction`, whose savepoint undoes only that statement, or avoid the
  error with `INSERT ... ON CONFLICT DO NOTHING`. `Orm::raw` refuses `COMMIT`,
  `ROLLBACK`, `END`, `ABORT`, `PREPARE TRANSACTION` and, on MySQL/MariaDB,
  `BEGIN` and `START TRANSACTION` inside the closure with `Validation`, and
  that transaction does not commit; use `Orm::begin_transaction` for a
  transaction you end yourself. If one of these, or DDL on MySQL/MariaDB, was
  sent through `execute_query!` or `dispatch_executor!` and ended the
  transaction, `Orm::transaction` returns `DatabaseError`; a migration with
  `within_transaction()` is exempt on MySQL/MariaDB, one that opens its own
  `Orm::transaction` is not. Without the setting all keep their 13.0.0 result;
  the first two log a `rullst_orm` warning, so the places to change can be
  found first.

`cargo rullst upgrade` lists the six items, and `deploy:doctor` accepts the
key. It reads `Rullst.toml` at the workspace root and in every package of
the workspace (a virtual workspace whose application member holds it, for
example), names the file when it is not the root's own, and says which
`Rullst.toml` it could not read (not valid, larger than 1 MiB, not UTF-8 or a
symbolic link), instead of leaving the section out. `rullst-security`, `rullst-ai` and the other crates read no `[app]`
setting, so their changes below apply whatever `behavior` says. An application
that mounts `waf_middleware`, `csrf_middleware` or `apply_security_baseline`
itself, outside `Server`, selects the 13.1 WAF rules and CSRF cookie rule with
`.layer(Extension(BehaviorVersion::V13_1))` outside them.

### Code the 13.0 CLI generated

Run `cargo rullst upgrade --dry-run` with the 13.1 CLI: it reports the
locations of every item below that names a rule code, and
`rullst-upgrade: reviewed <CODE>` on the line, or alone on the line above it,
records one you have checked.

- **`html!` values in `<style>` and `<script>` (CI fails until changed).**
  13.1.0 raises a `deprecated` warning for a `{…}` value inside an `html!`
  `<script>` or `<style>` body that is not a `RawHtml` or `Markup`, and for a
  dynamic `srcdoc` value that is not a `Markup`. The CI that
  `cargo rullst new` writes runs `cargo clippy --all-targets -- -D warnings`,
  so the warning fails it. The 13.0 CLI wrote such a value in the SaaS
  starter's `src/pages/auth.rs` (`{CARD_STYLES}`), the pages of `make:mfa`
  (`{STYLES}`) and the HTML views of `make:controller` (`{STYLES}`). Write the
  application's own text as `{rullst::html::Markup::from_trusted(STYLES)}`;
  pass request data to a script through `data-*` attributes instead
  (`V13-HTML-RAW-TEXT-INTERPOLATION`). The same applies to the application's
  own `html!` code; see [`html!`](#html-rullst-macros).
- **The SaaS starter's billing webhook (review).** The 13.0 starter lists
  `/billing/webhook` only in `[security] csrf_signed_webhook_paths`, so in
  staging and production the WAF inspects each Stripe event before its
  signature is checked, and a customer name such as `ACME; cat food` refuses
  that event with `403` on every delivery. A 13.1 SaaS project registers the
  route as a signed machine endpoint: `src/controllers/billing_controller.rs`
  has `webhook_endpoints(secret)` and `configured_webhook_endpoints()`, whose
  verifier checks the single `Stripe-Signature` header with
  `StripeProvider::verify_signature`, and `src/main.rs` installs them with
  `.with_machine_endpoints(controllers::billing_controller::configured_webhook_endpoints()?)`.
  Copy those functions from a new SaaS project or from `make:billing`, or
  list the path in `waf_body_exempt_paths` as well
  (`V13-SIGNED-WEBHOOK-WAF-BODY`). With the machine endpoint, an unsigned or
  wrongly signed delivery gets `401` before it reaches the billing code.
  `main` then reads the billing settings before `Server` starts, so in a
  controller generated before 13.1.0-rc.2 also replace
  `rullst::RullstConfig::global().environment()` with
  `rullst::config::project_environment()`: incomplete production settings are
  then refused at start-up also when only `.env` or `Rullst.toml` selects
  production.
- **Provider sign-in of `make:oauth` (review).** Since 13.1.0-rc.2 the
  generated flow stores a challenge only after two budgets in `start`, one
  for all clients together (sized from `MAX_LIVE_CHALLENGES` in
  `src/controllers/oauth/mod.rs` and a challenge's lifetime) and one for each
  IPv6 /48, answers `429` beyond them without using the database, and first
  deletes the challenge that the browser's `rullst_oauth_challenge` cookie
  still names. Copy `STARTS_PER_MINUTE`, `NETWORK_STARTS_PER_MINUTE`, the
  limiters, `Client`, `admits_start`, `report_refusal`, `network_key`,
  `presented_challenge`, `too_many`, `discard_previous`, the `challenge`
  field of `PageContext` and `start` from a project made with the 13.1 CLI;
  then give `start` in each `src/controllers/oauth/<provider>.rs` the
  parameter `client: super::Client` and pass `&client` to `super::start`.
  Routes stay as they are. The budgets are kept in each application process
  (lower the two constants when several processes share the database), they
  count client addresses behind a reverse proxy only with `[security]
  trusted_proxies`, the subscribers of one residential or mobile operator can
  share a /48 and then its budget, and clients spread over many unrelated
  networks can still use up the budget of all clients
  (`V13-OAUTH-START-LIMITS`). `make:oauth` run by the 13.1 CLI on an earlier
  flow still adds the provider and says that the flow lacks the limits.
- **Age declarations of `make:age-gate` (review).** Since 13.1.0-rc.2 the
  generated controller limits the declarations assessed for each signed-in
  account and answers `429` beyond it. Copy `DECLARATIONS_PER_MINUTE`, the
  `DECLARATIONS` limiter, its check in `submit` (after the challenge opens,
  before `state.gate.assess(..)`) and `too_many()` from
  `src/controllers/age_controller.rs` of a project made with the 13.1 CLI.
  The budget is kept in each application process and is per account: it does
  not bound all accounts together (`V13-AGE-GATE-ACCOUNT-LIMIT`).
- **Credential limit of `cargo rullst auth` and the SaaS starter (review).**
  Since 13.1.0-rc.2 the generated `credential_rate_limit` (the route layer of
  `POST /login`, `/register` and the password change and reset submissions)
  takes an attempt from the client's budget, an IPv4 address or an IPv6 /64,
  and then one from the share of its IPv6 /48
  (`NETWORK_CREDENTIAL_ATTEMPTS_PER_MINUTE`, 120 a minute: twelve clients'
  budgets), and answers `429` beyond either; a client over its own budget
  spends nothing of the share, while a client refused by a used-up share
  still spends its own attempt, so it can stay refused for up to a minute
  after the share refills. Copy `NETWORK_CREDENTIAL_ATTEMPTS_PER_MINUTE`,
  the `NETWORK_CREDENTIAL_LIMITER` and `REFUSED` limiters,
  `credential_rate_limit`, `admits_credentials` and `network_key` from
  `src/controllers/auth_controller.rs` of a project made with the 13.1 CLI;
  routes stay as they are. The budgets are kept in each application process
  (lower the constants when several processes serve the application); behind
  a reverse proxy they see client addresses only with `[security]
  trusted_proxies` (`cargo rullst deploy --platform vps` sets it for its
  Caddy proxy), or every visitor counts as the proxy; and the subscribers of
  one residential or mobile operator can share a /48, and then its share
  (`V13-CREDENTIAL-NETWORK-LIMIT`).
- **Two-step verification of `make:mfa` (security, change by hand).** Until
  13.1.0-rc.2 the limit of five codes in five minutes was not exact when
  requests for one account arrived together on PostgreSQL, and on every
  database the form that turns the factor off had no limit for each account
  and a password change did not end a sign-in that was waiting for its code
  (`V13-MFA-ATTEMPT-LIMIT`). In a new project made with the 13.1 CLI run
  `cargo rullst auth` and `cargo rullst make:mfa`, then in your project:
  1. Add a migration (`cargo rullst make:migration`) that runs
     `ALTER TABLE mfa_challenges ADD COLUMN session_epoch BIGINT NOT NULL DEFAULT 0`,
     and apply it before the new code serves requests.
  2. Replace `challenge.rs`, `factor.rs` and `account.rs` in
     `src/controllers/mfa/` with the new ones. An application that uses the
     authentication contract keeps its `account.rs` and changes three things
     in it: `Account` gets the field `pub epoch: i64`, set to `epoch: 0` in
     its `From<ContractAccount>`; `sign_in_cookie` gets
     `_epoch: Option<i64>` as its second parameter and returns
     `Result<Option<String>, MfaError>`; and its body maps the cookie with
     `.map(Some)` before `.map_err(unavailable)`. A project without the
     session registry (no `start_session` in
     `src/middlewares/auth_middleware.rs`) takes the new `account.rs` but
     replaces the last expression of `sign_in_cookie` with the last two
     statements of its own function: `let epoch = user.current_session_epoch()…`
     and the cookie, with the same `.map(Some)`.
  3. In `src/controllers/mfa.rs` add `pub use challenge::second_step_at;` and
     `pub use challenge::verify_step_up;`, call `verify_step_up` instead of
     `verify_second_factor` in `disable`, and copy the two calls of
     `account::sign_in_cookie` in `confirm` and `challenge_submit`, with the
     `match` around each, from the new file, and the line
     `let epoch = Some(challenge.epoch);` above the second. Copy the
     `Ok(false)` arm after `count_attempt` in `challenge_submit` too. If your
     `confirm`
     has no `headers: HeaderMap` parameter (projects made before
     13.0.0-alpha.6), add it as in the new file. Call `verify_step_up` in
     your own step-up checks too.
  4. In `login_submit` of `src/controllers/auth_controller.rs` change
     `mfa::second_step(user.id, "/dashboard")` to
     `mfa::second_step_at(user.id, user.session_epoch, "/dashboard")`, and in
     `complete` of `src/controllers/oauth/mod.rs`, if you have it,
     `mfa::second_step(user.id, next)` to
     `mfa::second_step_at(user.id, user.session_epoch, next)`. `user` is the
     row whose password or provider identity was checked. An application that
     uses the authentication contract has no session epoch and keeps
     `second_step`.
- **Two-step verification made by the CLI of 13.1.0-rc.2 (security, change by
  hand).** Its step-up checks (the form that turns the factor off, and your
  own `verify_step_up` calls) could use up the account's five codes from a
  session, and the owner then waited up to five minutes to sign in
  (`V13-MFA-STEP-UP-SHARE`). Replace `src/controllers/mfa/challenge.rs` with
  the one of a project made with the 13.1.0 CLI, which does steps 1 to 3, and
  do steps 4 and 5; no table changes. By hand:
  1. In `challenge.rs`, next to `MAX_ATTEMPTS`, add
     `pub const STEP_UP_ATTEMPTS: i32 = 2;` and
     `const _: () = assert!(STEP_UP_ATTEMPTS > 0 && STEP_UP_ATTEMPTS < MAX_ATTEMPTS);`,
     and in `count_step_up` bind `STEP_UP_ATTEMPTS` instead of `MAX_ATTEMPTS`.
  2. In `replace` renew the expiry without ever moving it back:
     `SET id_hash = ?, target = ?, session_epoch = ?, expires_at = CASE WHEN expires_at < ? THEN ? ELSE expires_at END WHERE …`,
     with `.bind(now.saturating_add(CHALLENGE_SECONDS))` twice after
     `.bind(issue.epoch)`.
  3. Give a valid step-up code's attempt back only to the challenge that
     counted it: move `let now = unix_now();` from `count_step_up` to
     `verify_step_up`, before the call, which becomes
     `count_step_up(owner, now)` (add the parameter `now: i64`); end the SQL
     with `attempts = attempts - 1` in
     `WHERE user_id = ? AND attempts > 0 AND expires_at <= ?`, and add
     `.bind(now.saturating_add(CHALLENGE_SECONDS))` after its `.bind(owner)`.
  4. In `src/controllers/mfa/factor.rs` copy `remove_factor` from the new
     project, so that turning the factor off and `admin:mfa-reset` also clear
     the codes counted against it, and the message of `TooManyAttempts`.
  5. In `src/controllers/mfa.rs` copy the `Ok(false)` arm after
     `count_attempt` in `challenge_submit`: when a newer sign-in replaced the
     challenge, the page says to sign in again instead of "Too many wrong
     codes".

  Step-up checks then answer `429` from the third wrong code on instead of
  the sixth. Projects made by an earlier CLI get this with the item above. An
  application that uses the authentication contract and wants a password change
  to end a waiting second step also replaces `sign_in_cookie` in
  `src/controllers/mfa/account.rs`, because the earlier one ignores the epoch
  ([how to add one](cli_reference.md#session-epoch-with-the-authentication-contract)):

  ```rust,ignore
  pub(super) async fn sign_in_cookie(
      id: i32,
      epoch: Option<i64>,
      _headers: &HeaderMap,
  ) -> Result<Option<String>, MfaError> {
      let cookie = auth_contract::sign_in_cookie(id)
          .await
          .map_err(unavailable)?;
      if let Some(epoch) = epoch {
          let account = find(id).await?.ok_or(MfaError::Unavailable)?;
          if account.epoch != epoch {
              return Ok(None);
          }
      }
      Ok(Some(cookie))
  }
  ```
- **Password-reset requests of `cargo rullst auth` and the SaaS starter
  (review).** Until 13.1.0-rc.2 parallel requests for one account could send
  several reset emails within the 60-second cooldown on MySQL and MariaDB
  (each new link replaced the one before). Copy `issue` from
  `src/models/password_reset.rs` of a new project
  (`V13-PASSWORD-RESET-COOLDOWN`).
- **Password hash in the `User` model of `cargo rullst auth` (review).** Until
  13.1.0-rc.2 the command wrote `password_hash` without `#[orm(hidden)]`, so
  `to_json()`, audit rows and model events of that model carry the Argon2
  hash. Add the attribute to the field in `src/models/user.rs`; no table
  changes. Audit rows already written keep the hash
  (`V13-PASSWORD-HASH-HIDDEN`).
- **Graceful shutdown with server-sent events (review).** A
  `run_with_shutdown` future that waits only for `tokio::signal::ctrl_c()`,
  as tutorial 34 showed in 13.0, replaces the `SIGTERM` handling of
  `Server::run`; wait for `rullst::server::builder::shutdown_signal()` before
  `RealtimeSse::shutdown()` instead (`V13-SHUTDOWN-CTRL-C-ONLY`, reported
  where a file calls `run_with_shutdown`, waits for `ctrl_c` and names
  neither `shutdown_signal` nor `SignalKind::terminate`).
- **Queue workers started as `make:worker` printed (review).** The 13.0 CLI
  printed `let _worker_handle = workers::start_workers(worker)?;` and nothing
  to stop it. Dropping the handle when `main` returns aborts the worker: a job
  in flight stays `processing` until its lease stalls (`stalled_after`, 600
  seconds by default), and the fifth stall fails it. Keep the handle and call
  `worker_handle.shutdown().await` after `Server::run` returns, as the 13.1
  CLI prints; the job then goes back to the queue at once. Log the error it
  returns (`if let Err(error) = worker_handle.shutdown().await {
  tracing::warn!(%error, "queue worker reported an error before it stopped"); }`)
  instead of passing it on with `?`: it is the first worker error not yet read
  with `next_error()`, a job that failed hours earlier included, and `?` would
  make the stop exit with an error. `V13-WORKER-HANDLE-DROPPED` reports a
  `start_workers` result bound to `_` or an underscore name, and a `?` after
  the `shutdown().await` of a worker handle (a name the file binds to
  `start_workers`, a worker's `run()` or a `WorkerHandle`, or a receiver whose
  name contains `worker`), as the 13.0 Mail guide wrote.
- **JSON write routes of the API starter and `make:controller --api`.** A
  write route that is not registered in `machine_endpoints()` is guarded only
  by the browser CSRF check, which is not authentication: any client that
  sends a `rullst_csrf` cookie and the same value in `X-CSRF-Token` passes it.
  The 13.0 comments said such routes were reachable only with the bearer
  token. Check that every write route under `/api/` is registered there, or
  authenticates the request in its handler. No rule reports this.

### The Core WAF

**Nothing to change for the WAF signatures.** Without `behavior = "13.1"` the
WAF applies the signatures and the single percent-decoding pass of 13.0.0. The
rules that 13.1.0 adds (inline `<svg`, `onload`/`onerror`/`onfocus`/`onmouseover`
with spaces before `=`, the decoding of numeric HTML character references, a
second percent-decoding pass, the content of MySQL executable comments and,
since 13.1.0-rc.2, `sleep`, `pg_sleep`, `benchmark` and `load_file` called with
whitespace, a comment or identifier quotes before the parenthesis, PostgreSQL's
`pg_sleep_for` and `pg_sleep_until`, comments between the words of a SQL
signature, `union` glued to a number, `truncate` with a table name but without
the word `table`, the other chained statements with the optional words a
database server allows behind the verb (`create temporary table`,
`insert ignore into`), `javascript:` split by a tab or line break or with its colon
as `&colon;`, and a vertical tab or a character reference to whitespace read as a
space)
apply only with that setting, because they refuse ordinary content that 13.0.0
accepted: an inline SVG icon in a form field, `window.onload = init` in a code
sample.

The two decoding rules do not refuse a value because it is encoded: they
decode it and apply the signatures to the result. `&#38;` passes, and so does
a pasted URL such as `https://example.com/?q=caf%C3%A9%20menu` (`%2520` once
the browser encodes the form field), because `&` and `café menu` match no
signature. `&#60;script&#62;` is refused, and so is the pasted URL
`https://example.com/?q=%22cats%22%20or%20dogs%20%3D%20love`, because they
decode to `<script>` and to `"cats" or dogs = love`, a quote followed by `or`
and a comparison.

The filter reads text: it cannot know what a value is for. It is a second
layer. What protects a query is parameters (`sqlx::query(...).bind(...)`, or
the ORM, which binds values), with this setting or without it.

For the same reason a few ordinary phrases are refused under `"13.1"`: the
words "sleep", "benchmark" and "load_file" followed by a number, a ratio, a
date or an equation in parentheses ("sleep (7/10)", "sleep (30/12)",
"benchmark (n = 1000)"), a text that ends with "; truncate" or "; drop
tables" and a single name, notes about a database such as "fix the schema;
create unique index on email", and a constant in parentheses after "values",
as in "clean the sheet; replace missing values (null) with zero". A field that
takes such text, in a health journal for example, is a case for the exemption
below.

Before opting in, run the application in development with `behavior = "13.1"`
and read the `rullst::security::waf` warnings, which name the rule and path of
each request staging and production would refuse. Where the content is
legitimate, exempt the field with `[security] waf_body_exempt_fields`
(`{ "/profile" = ["bio"] }`), or the whole body of a route with
`waf_body_exempt_paths`; a match in the query string, the path, a cookie or
the `Referer` has no exemption. See
[WAF rules added in 13.1](security-layers.md#waf-rules-added-in-131) and
[accepting WAF false positives](security-layers.md#seeing-and-accepting-waf-false-positives).

These WAF changes apply to every application, whatever `behavior` says:

- **`javascript:` in a sentence and `sleep(` before a Rust `Duration` pass.**
  13.0.0 refused "In JavaScript: use let" and
  `thread::sleep(Duration::from_millis(10))` in a form field or a JSON
  string. They now pass; `javascript:` in every position where a browser
  reads a URL scheme and `sleep(` with any other argument are refused as
  before. Nothing to change. A shell metacharacter before a command name
  (`cd app && ls`) and `../` are still refused wherever the WAF reads. See
  [signatures narrowed in 13.1](security-layers.md#signatures-narrowed-in-131).
- **A body exemption can name one field, and a route with parameters.**
  `[security] waf_body_exempt_fields` lists, by route, the form, JSON or
  multipart fields whose values skip the body signatures; the rest of the
  body stays inspected. Routes in it and in `waf_body_exempt_paths` may hold
  `{name}` parameters (`/posts/{id}/edit`). Existing `waf_body_exempt_paths`
  entries mean what they meant. Two entries that one request path can match
  now fail at start-up.
- **A JSON body that cannot be parsed is inspected string by string
  (security fix).** In 13.0.0, a body that `serde_json::Value` could not
  parse was inspected only as raw text, so a signature written with JSON
  escapes passed when the body also held something `Value` refuses and a
  typed handler ignores (`"n":1e999`, a lone surrogate escape, more than 128
  nested levels). Such a body is now refused with `403` in staging and
  production when one of its strings, decoded, carries a signature. Requests
  that carry no signature are unaffected. If a route must accept such text,
  list its path in `waf_body_exempt_paths`. See
  [JSON bodies that cannot be parsed](security-layers.md#json-bodies-that-cannot-be-parsed).
- **A verified signed webhook is no longer refused for its text.** A request
  matched by `MachineEndpoint::signed_webhook` is authenticated before the
  body rules, and its body is not inspected once the verifier accepted it;
  in 13.0.0 an event holding `"ACME; cat food"` or `x'--` in a payer-typed
  field got `403` on every delivery. A request the verifier refuses gets
  `401` where 13.0.0 answered `403` for a body with a signature. A webhook
  route that is only listed in `csrf_signed_webhook_paths` (the handler
  verifies the signature) is still inspected: add its path to
  `waf_body_exempt_paths`, or register it as a `signed_webhook` machine
  endpoint. See [webhook bodies](security-layers.md#webhook-bodies).

- **Large bodies are screened on the blocking pool.** A textual body over
  64 KiB is screened on Tokio's blocking pool instead of the async worker
  that read it, and at most one such screening per available CPU (at least
  two) runs at a time: a request waits for a free slot. Screening also takes
  less CPU time, and the verdicts are unchanged. A screening that cannot
  finish (it panicked, or the runtime is shutting down) refuses the request
  with `503` and the `body-inspection-failed` rule in staging and production;
  development logs the rule instead. Since 13.1.0-rc.2 a body waits at most
  five seconds for a slot: then the request is refused with `503`,
  `Retry-After: 5` and the `body-screening-busy` rule, whatever
  `[app] behavior` says (rc.1 let it wait without a limit); a short burst
  of more than about five seconds of screening work therefore answers `503`
  to the large bodies behind it where rc.1 delayed them. Also since rc.2,
  under every setting, a `/health` or `/ready` probe that carries a body or
  more than 4 KiB of query string and headers takes a rate-limit token and
  can be shed by Traffic Shield; probes from orchestrators and load
  balancers carry neither. Without
  `behavior = "13.1"` the WAF still runs before `Server::rate_limit` and
  Traffic Shield, so a request it screens has taken no rate-limit token; with
  it, the rate limiter decides first (above). Limit request rates and body
  sizes in the reverse proxy too. See [the recommended production composition](security-layers.md#recommended-production-composition).

### `rullst-core`

- **Machine endpoints with a placeholder (security fix).** A request that puts
  `.` or `..` in a `{name}` placeholder's place, or an empty segment where
  another segment follows (`/api/./posts/7`, `/api//posts/7`), now needs the
  endpoint's credential and answers `401` without it; 13.0.0 checked such a
  request only for the browser CSRF token while the router still ran the
  handler. Routes without a placeholder are not affected. If a machine route's
  handler uses a placeholder only as a label (a tenant or version beside the
  real identifier), review what it accepted.
- **CSRF cookie (security fix).** A `304 Not Modified` response no longer
  sets the `rullst_csrf` cookie, because a cache could store it (since
  13.1.0-rc.2). A visitor without the cookie gets it from the next page.
- **Busy servers.** A body over 64 KiB, or a request head over 64 KiB, that
  waits five seconds for the WAF gets `503` with `Retry-After` (since
  13.1.0-rc.2); 13.0.0 screened every such body at once and slowed all
  requests.
- **Development error page.** The page with the panic's details is shown only
  to a direct request from the same machine; others get a short `500` with
  the error ID (since 13.1.0-rc.2). To read the details from another device,
  open `/_rullst/errors/{id}` on the machine itself.
- **Access log.** Only the exact path `/_rullst_hmr` is left out of the access
  log and the development telemetry feed; an application route or a `404`
  under that prefix is now logged.
- **SQLite queue.** A claim whose commit fails (a reader holding a
  rollback-journal database past the busy timeout, a full disk) is now the
  claim's error, and the job stays `pending`; 13.0.0 handed such a job to a
  worker and could run it again on every poll.
- **Redis cache and queue.** After a reply that timed out (500 ms for the
  cache, 10 s for the queue) or a `READONLY` reply, the driver replaces its
  connection, so the next operation reconnects; the failing operation still
  returns its error.
- **ORM spans in logs.** The subscriber that `Server::run` and
  `telemetry::init_telemetry` install creates `rullst.orm.*` spans only once
  something records them (the development dashboard, the production monitor,
  or a `telemetry` build). Until then a log line written during an ORM call
  has no `rullst.orm.query{…}:` prefix. A `RUST_LOG` with a span directive,
  such as `info,[rullst.orm.query]=debug`, keeps every ORM span; an
  application that installs its own subscriber is not affected.
- **Pools of Rullst's own stores.** The SQLx pools that the framework's stores
  open outside `rullst_orm::Orm` (queue, sessions, passkeys, JWT revocation,
  mail suppression, messaging, privacy, Capital, Media, Labs, Supervision) no
  longer ping a connection on every acquire; on PostgreSQL they ping one that
  was idle for at least 500 ms, as `Orm` does. A connection the server closed
  within that time surfaces as the failing operation's error.
- **`RealtimeSse::shutdown`** ends open streams; `Server` drains with no
  deadline unless `shutdown_drain_timeout` is set (below), so without it an
  open stream holds the shutdown until its `max_lifetime` (30 minutes by
  default). See the shutdown item above. Since 13.1.0, over HTTP/1.1,
  `Server` closes a connection that is still waiting to write when that
  lifetime ends, because its client stopped reading or reads slower than the
  stream sends; such a client misses the stream's last bytes. `EventSource`
  reconnects as after any other end.
- **Upgraded connections (since 13.1.0).** Without `[server]` limits,
  `hyper::upgrade::Upgraded` no longer downcasts to `TokioIo<TcpStream>`: the
  server wraps the socket. Read and write the `Upgraded` value itself. Axum's
  WebSockets are not affected.
- **`429` and access-log lines (since 13.1.0).** The `429` of
  `Server::rate_limit` and `rate_limit_middleware` carries `Retry-After`. A
  request that no route matches has an access-log line also when there is a
  `static/` directory and the application sets no `.fallback(...)`, so
  scanners add `404` lines to such an application's log;
  `RULLST_ACCESS_LOG` bounds the log as before.
- **Connection and request limits (new, opt-in, since 13.1.0-rc.2).** A
  `[server]` table in `Rullst.toml` (`request_head_timeout_seconds`,
  `request_body_timeout_seconds`, `response_write_timeout_seconds`,
  `max_connections`, `shutdown_drain_timeout_seconds`), or the `Server`
  methods of the same names without `_seconds`, bound how long a client may
  take to send a request head and a request body (a late body is answered
  `408`), how long it may leave a response unread, how many connections are
  open at once, and how long a shutdown waits for requests in progress.
  Nothing changes unless you set one; an unknown key of `[server]`, and since
  13.1.0 of `[database]` and `[security]`, is named in a start-up warning. Setting any of them makes
  the server speak HTTP/1.1 only (it no longer answers HTTP/2 over cleartext
  with prior knowledge) and the development hot-reload server ignores them.
  An invalid value stops start-up with `ServerError::Configuration`.
  Production values and what each one covers are in
  [connection and request limits](security-layers.md#connection-and-request-limits);
  they may become defaults in 14.0. `cargo rullst deploy:doctor` knows the
  new keys.
- **`MachineCaller` (new, since 13.1.0-rc.2).** A handler argument,
  `rullst::security::MachineCaller`, that answers `401` (with
  `WWW-Authenticate: Bearer`) unless a machine endpoint registered with
  `Server::with_machine_endpoints` authenticated the request. A JSON write
  route missing from `machine_endpoints()` is guarded only by the browser
  CSRF check, which any client passes by sending a `rullst_csrf` cookie and
  the same value in `X-CSRF-Token`; with this argument such a route refuses
  every request instead. The 13.1 API starter's `create_message` and the
  write handlers of `make:controller --api` take it. In an application
  generated earlier, add `_caller: MachineCaller` as the first argument of
  the handlers of routes registered in the machine-endpoint policy; nothing
  changes for them. Do not add it to a handler whose route the policy does
  not register, such as a webhook listed in `[security]
  csrf_signed_webhook_paths` (the 13.0 SaaS starter's `/billing/webhook`):
  that route gets no proof, so the handler would answer `401` to every
  delivery. Register such a route as a `MachineEndpoint::signed_webhook`
  first. The machine layer's own `401` now also carries
  `WWW-Authenticate: Bearer`.
- **`PiiMasking` (new, since 13.1.0-rc.2).** Only for applications that set
  `[security] enable_pii_masking = true`: masking also changes the values of
  edit forms, and a handler that saves them stores the asterisks. Nexus now
  handles its own forms. In your own update handlers take
  `Option<Extension<PiiMasking>>` and call `review` for each e-mail address,
  long number or free text, and in create handlers with `""` as the stored
  text, as in
  [masked edit forms](security-layers.md#masked-edit-forms-and-identifiers).
  Check rows edited while masking was on for values such as
  `a**@example.com` or `*********0123`: the original value is not recoverable
  from them.
- **PII masking leaves identifiers alone (since 13.1.0).** With
  `enable_pii_masking`, and in prompts masked by `rullst-ai`, the digits of
  UUIDs, hexadecimal tokens, hashed static file names and SVG shapes are no
  longer masked as a card number. Nothing to do, unless a response or prompt
  can hold a card number inside a longer hexadecimal value
  ([rules and limits](security-layers.md#masked-edit-forms-and-identifiers)).

### `html!` (`rullst-macros`)

- **Dynamic `hx-vals`, `hx-headers` and `hx-request` values.** A dynamic or
  conditional value of these attributes (also with a `data-` prefix) that
  starts with `js:` or `javascript:`, after the leading whitespace htmx trims,
  is now written as `{}`, so htmx evaluates nothing. It compiles without a
  warning, and the request then carries no values: code that built a `js:`
  expression at run time (only possible with a CSP that allows
  `'unsafe-eval'`) stops sending those values. JSON values are written as
  before. A static literal, `hx-vals="js:{…}"`, is not changed. Send request
  data as JSON in `hx-vals`, or put it in `data-*` attributes that a
  same-origin script reads. `hx-vars` is written as given and is for trusted
  values only.
- **Deprecation warnings.** A `{…}` value inside `<script>` or `<style>` that
  is not a `RawHtml` or `Markup`, and a dynamic `srcdoc` value that is not a
  `Markup`, raise a `deprecated` warning, which fails a build with
  `-D warnings`, also for a value that is safe, such as a number inside
  `<style>`. Wrap the application's own text in
  `rullst::html::Markup::from_trusted(…)` (or `RawHtml` in a `<script>` or
  `<style>` body), and pass request data through `data-*` attributes or a
  JSON endpoint; build a `srcdoc` document with `html!`.
- **Rendering.** `html!` writes a page into one buffer; the output is the same
  byte for byte. The compile error for a value whose type does not implement
  `HtmlEscape` now names `push_escaped` instead of `escape`.

### `rullst-orm`

- **Single-statement `save()`, opt-in.** With
  `Orm::set_single_statement_save(true)` (or `[database]
  single_statement_save = true`, below) and the query timeout off
  (`Orm::set_query_timeout(0)`, or `query_timeout_seconds = 0` below), a direct
  `save()` that sends one statement (an insert, a full-row update, or a
  tracked update that writes every column of a model without
  `#[orm(db_default)]` columns or a soft-delete marker), for a model that is
  not auditable and has no `before_save`/`after_save` hook, policy or
  registered observer, no longer sends `BEGIN`/`COMMIT`, and no
  `rullst.orm.transaction.begin` span is recorded. A rejected statement still
  persists nothing. Two outcomes differ: an insert whose `id` column does not
  decode as the model's `i32` key keeps the row when `save()` returns the
  decode error, and a save whose future is dropped after its statement was
  sent (a request cancelled, a timeout around the call) may still persist, as
  a dropped `COMMIT` may. Without the call nothing changes, whatever the
  timeout, and `[app] behavior = "13.1"` does not turn it on. In
  13.1.0-rc.1 the timeout alone selected it: an application tried on rc.1
  with the timeout off gets its transactions back on rc.2 and calls
  `Orm::set_single_statement_save(true)` to keep the single statement.
- **Pool settings in `Rullst.toml`** (since 13.1.0-rc.2, opt-in).
  `[database] max_connections` (at least 1; the database server's own
  connection limit applies) sizes the pool that `Server` and the Artisan
  commands open, which otherwise holds SQLx's 10 connections;
  `[database] query_timeout_seconds` (0 turns it off, at most 86,400) sets the
  query timeout, otherwise 30 seconds; and `[database] single_statement_save
  = true` allows the single-statement save above, otherwise off. A value out
  of range stops start-up with an error naming the setting. Without the keys
  nothing changes. A key applies where Core starts the pool and replaces a
  setter call made before that; an application that started its own pool
  before `Server` gets none of them, and a setter call after start replaces
  the key's value. In code, `OrmConfig::with_max_connections`,
  `with_query_timeout_seconds` and `with_single_statement_save` do the same for
  `Orm::init_with_config`. See
  [Pool size, query timeout and single-statement save](crates/orm.md#pool-size-query-timeout-and-single-statement-save).
- **Tracked updates of every column** no longer read the row back
  (`RETURNING *`, or a `SELECT` on MySQL and MariaDB), whatever the timeout, so
  a stored row that fails to decode or decrypt no longer fails such a save.
- **Outbox claim indexes (review).** Since 13.1.0-rc.2 `Outbox::install`
  adds `rullst_outbox_claim_idx (stream, status, id)` and
  `rullst_outbox_attempts_idx (stream, status, attempts)` to `rullst_outbox`,
  and `Outbox::claim_next` uses them, so a claim no longer reads every row
  the stream ever held (on SQLite under the write lock). An
  `OutboxMigration` that already ran is not run again: run
  `Outbox::install()` once, for example from a new migration, or create the
  two indexes in your own migration if it owns the outbox DDL. On a large
  PostgreSQL table, create them first with `CREATE INDEX CONCURRENTLY` under
  the same names; `Outbox::install` then leaves them. A failed concurrent
  build leaves an invalid index under that name, which `Outbox::install`
  also leaves: check `SELECT indexrelid::regclass FROM pg_index WHERE NOT
  indisvalid`, drop such an index and build it again. Claims are the same
  without the indexes, only slower; MySQL before 8.0.20 ignores the index
  hint of the claims, which stay correct but may read the delivered history.
  On MySQL/MariaDB, a claim, acknowledgement or failure chosen as an InnoDB
  deadlock victim (1213) is now retried up to three times inside
  `claim_next`, `acknowledge` and `fail` instead of returning the error at
  once. No rule reports this.
- **Ignored errors in a transaction.** When the database ended a transaction
  because a statement failed (a MySQL/MariaDB deadlock, for example) and the
  closure of `Orm::transaction` ignored that error, 13.0.0 ran the later
  statements outside the transaction and could return `Ok`. Later calls in
  the closure and the transaction itself now return `DatabaseError` (since
  13.1.0-rc.2). Pass the error on, and run the whole transaction again.
- **Cancelled statements on MySQL and MariaDB.** A connection whose server is
  silent for five seconds after a statement was cancelled is closed instead
  of kept (since 13.1.0-rc.2), so the server may abort a cancelled statement
  that is still running.
- **`hostaddr` (security fix).** The PostgreSQL stores of the mail
  suppression list, recurring schedules, privacy, shared passkeys and account
  recovery decide by the address they connect to, `hostaddr` or `PGHOSTADDR`
  included, whether TLS must be verified (since 13.1.0-rc.2). With a remote
  address, the server's certificate must match the host name of the URL.
- **Added:** `TursoConfig::with_secure_defaults(bool)` and
  `TursoOrm::init_from_env_with_secure_defaults(bool)`, which refuse an empty
  `TURSO_DATABASE_URL` in staging and production. The 13.0 methods are
  unchanged.

### `rullst-security` and the AI guardrail

These changes apply to every application that uses the item, whatever
`behavior` says: `rullst-security` and `rullst-ai` read no `[app]` setting.
Most applications have nothing to change.

- **`rate_limit_middleware` (security exception).** All IPv6 clients of one
  /48 now share 480 admitted requests per minute, on top of the 120 per
  IPv4 address or IPv6 /64 of 13.0.0. Clients behind one large prefix (a
  campus, a carrier pool, an IPv6 VPC) can receive `429` where 13.0.0
  admitted them. Since 13.1.0-rc.2 `[security]`
  `rate_limit_ipv6_48_per_minute` (or `PeerRateLimiter` with
  `peer_rate_limit_middleware`) sets the ceiling from 120 to 4,096; it cannot
  be turned off. If your traffic needs more, replace the middleware with your
  own on `RateLimiter::check`, or with Core's `rullst::rate_limit_middleware`.
  See [shared IPv6 prefixes](crates/security.md#shared-ipv6-prefixes).
- **`HoneypotLayer` without a fallback (since 13.1.0).** `Server` logs a
  start-up warning when the project has a `static/` directory and a trap path
  matches neither a route nor a `.fallback(...)` of the router, because that
  path then never reaches the layer; the warning names it. Add the fallback before the layer; the layers after it then also run
  on unmatched paths, so an authentication layer among them answers those
  paths instead of a `404`.
- **`UserContext::is_owner_of` (security exception).** A context with an
  empty `user_id` no longer owns a resource whose owner identifier is empty;
  `authorize_owner_or_role` and `authorize_tenant_owner_or_role` then return
  `Forbidden` unless a role allows the request. Give guests no `UserContext`,
  or a role, instead of an empty identifier.
- **Login guard.** Prefer `try_begin_attempt` before verifying the password
  ([order of calls](crates/security.md#login-guard));
  the 13.0 methods are unchanged. The `LOGIN_JAIL_TRIGGERED` event now names
  the identity by a 12-digit SHA-256 prefix, so code that read an account
  name or address out of the event text no longer finds it.
- **Redis connections.** `RedisRateLimiter` (and the new `RedisLoginGuard`)
  replaces its connection after a command that got no reply in time or a
  `READONLY` reply, so the next check reconnects.
- **Prompt filters accept more.** `AiClient` (all calls, and the reply of a
  stateful chat), `AiGuardrails`, `LlmFirewall` and `ai_firewall_middleware`
  no longer refuse text with a zero-width joiner or non-joiner (joined emoji,
  Persian, Indic scripts), a flag emoji whose tag characters spell a listed
  ISO 3166-2 subdivision code (England, Scotland, Wales, Texas and about
  5,000 others), or one ideographic variation selector directly after a CJK
  ideograph (a Japanese name variant).
  If your application stripped these characters before calling the model to
  avoid `BlockedByFirewall("invisible_unicode")` or a `400`, it can stop.
  Nothing that hides readable text is newly accepted: tag characters and
  ideographic variation selectors elsewhere and the other invisible controls
  are refused as in 13.0.0, and the two joiners are removed before phrase
  matching, so they cannot split a trigger phrase.
  `LlmFirewall::sanitize_unicode` keeps the accepted characters.
- **Large prompts leave the async worker.** `rullst-ai` reads text over 2 KiB
  on a thread of its own and `ai_firewall_middleware` inspects a body over
  64 KiB on Tokio's blocking pool, with the same verdicts. At most one per
  available CPU is read at a time in each crate (at least two in
  `rullst-security`), and further calls wait without a time limit: in arrival
  order in `rullst-security`, while in `rullst-ai` a short text goes before a
  longer one that arrived up to ten seconds earlier. In a service generated earlier by
  `make:chat-session`, replace `judge` in `src/ai/chat_service.rs` with the
  async function under [Stored conversations](#stored-conversations) and
  `.await` its two calls, so that this check leaves the worker too. A reading
  that does not finish returns an `AiError`, or `503` from the middleware,
  instead of a panic in the request's task; the text is not sent.
- **Response DLP masks more.** A database URL password with an apostrophe
  (raw, `&#x27;` or `&#39;`) and a URL whose scheme is not lower-case are now
  masked. Text in which an unquoted database URL without credentials is
  directly followed by an apostrophe and later `:`…`@`, with no space or URL
  delimiter in between, is masked between that `:` and `@` where 13.0.0 left
  it alone.
- **Honeypot bans less.** A trap URL opened as a navigation its user started
  (`Sec-Fetch-Mode: navigate`, `Sec-Fetch-User: ?1`) is refused and recorded
  but no longer bans the address; requests without these headers ban as
  before.
- **Honeypot bans cover an IPv6 /64 (security fix).** A `HoneypotLayer` ban
  of an IPv6 peer refuses every address of its /64, and a peer that arrives
  IPv4-mapped (`::ffff:192.0.2.10`) shares its IPv4 address's ban. 13.0.0
  banned the exact address, so a client rotating addresses inside its /64
  was never refused. Clients that share one /64, such as virtual machines
  of a hosting provider that numbers them from one /64, or reverse proxies
  and load balancer nodes numbered from one /64 when the application sees
  their addresses instead of the clients', now share a ban, as they already
  share the rate limiters' per-/64 budget. Peers under the well-known NAT64
  prefix (`64:ff9b::/96`) or in the IPv4-translated form
  (`::ffff:0:a.b.c.d`) are banned by their IPv4 address, one client at a
  time, as before; a translator on a network-specific prefix puts its IPv4
  clients in one /64, which then shares one ban.
  `HoneypotState::unban_ip` lifts such a ban without a restart, and
  `HoneypotState::is_banned` answers for the /64 too; telemetry still
  records the exact address, and its ban record and the `warn` line name
  the range the ban covers. What to do: behind a reverse proxy or load
  balancer, set `[security] trusted_proxies` to its address range so bans
  apply to the visitors' addresses; behind a stateless translator on a
  network-specific prefix (anything other than `64:ff9b::/96`), do not mount
  `HoneypotLayer`, because every IPv4 visitor would share one ban.
- **`FieldEncryptor` errors.** An envelope whose version field is not 1 to 8
  ASCII letters or digits is `VaultError::InvalidEnvelope`; 13.0.0 returned
  `UnsupportedEnvelopeVersion` with the field copied into it.
- **`DurableSiemSpool`.** On Unix a new spool file is created with mode
  `0600` (13.0.0 used the process default). An existing file keeps its
  permissions; a collector that reads the spool as another user needs access
  granted on the file or its group.
- **`sri_script_tag_from_file` and `sri_link_tag_from_file`** return
  `SriError::NotRegularFile` for a path that opens but is not a regular
  file (on Unix a directory, a device or a pipe).
- **`JsonSchemaPolicy`** validates with `jsonschema` 0.66.1 (0.65.0 in
  13.1.0-rc.1) instead of 0.61.2. That crate's fixes between the two (regular expressions, formats,
  `$ref` resolution) can change which request bodies a schema accepts; run
  the application's schema tests.

- **Markdown images in guardrail text (security fix).** The `rullst-ai`
  guardrail (`AiGuardrails`, used by every `AiClient` call, the built-in
  providers, RAG context selection and the reply check of `StatefulChat`)
  parses text with a CommonMark parser, as plain CommonMark, with the GitHub
  Flavored Markdown extensions and with the parser's other extensions. It
  refuses a remote Markdown image wherever it appears, including in code
  spans, code blocks and tables, and refuses an image whose label could name
  a link reference definition with a remote destination (labels compared by
  their ASCII letters and digits; any label it cannot reduce that way could
  name any definition), and an image when text after it that could
  end its label is followed by a remote destination or reference (so
  `[![logo](logo.png)](https://…)`, `vec![x] (https://…)`,
  `![logo](logo.png) and [site](https://…)` and
  `use vec![x] and see [docs](https://…)` in one paragraph are refused;
  put such Rust code in a code span or its own paragraph). Measured on the
  sources of 1,364 crates.io package versions, this refuses 24 of 48,714
  Markdown sections and 356 of 5,500 whole `.rs` files (344 of them
  generated `web-sys` bindings) that the guardrail accepts without it.
  The same-paragraph reading replaced a first-target rule before release
  and is narrower than it in three ways: a label after a blank line, a `>`
  that does not open a line, and a target after a blank line inside a
  comment, tag, `$…$` or backticks do not count as the image's target.
  The image check also reads the text without link reference definition
  lines (also as renderers' own definition steps remove them), the blank
  lines between the items of a list holding a quote line or a nested list
  and after it, and C0 control characters other than tab and line feed,
  which some renderers remove before reading it; on the same sources this
  refuses 3 Markdown sections more (one changelog section, in three
  versions of a crate). A text for which these readings cannot be made
  within their bounds is refused too, such as one with more than three
  definitions holding a `!` near an image. An attribute that loads an
  address or runs a script is refused as well where it stands in braces, in
  a paragraph with a link or image, or on a line that opens a code block,
  table or directive, because some renderers write such text into HTML
  attributes. Fenced blocks of backticks at the left margin with a language
  name or nothing else behind them, and code spans outside brackets, are
  not judged for it; an indented fenced block, such as one in a list item,
  is, and so is one where renderers may disagree about where it starts or
  ends. It refuses 4 of 19,837 Markdown sections from npm packages, none
  of 48,678 from crates.io and 24 of 5,500 whole `.rs` files that
  were accepted before, such as text that names an event
  handler with its value, without code marks, beside a link. It also
  refuses raw HTML `img`, `image`, `source`,
  `input`, `video` and `audio` tags whose source attributes are not
  certainly local, `data:` URLs included, wherever they stand. Such a text
  that 13.0.0 accepted, such as a prompt or retrieved passage that quotes a
  remote image as an example, or a retrieved HTML page with remote images,
  now fails with `AiError::BlockedByFirewall("data_exfiltration")`. The HTML
  inspection has no setting to turn it off: an application that must pass
  text with remote image tags through the guardrail, for example an HTML
  e-mail relayed to a model, must strip or rewrite those tags before calling
  it. Since 13.1.0-rc.2 a text longer than 64 KiB that holds a `![` or one
  of those tags is refused the same way without its images being read, so
  the check's time stays bounded (on the same sources, 46 of the 5,500
  whole `.rs` files, those over 64 KiB with `#![…]` or `vec![…]`); send a
  longer context as several messages of at most 64 KiB. `RagPipeline`
  builds one prompt, so a query whose assembled prompt is over 64 KiB and
  holds an image in any passage now ends with `ContextRejected`; the
  default 32,768-character context stays within it for one-byte text but
  not for CJK text (up to three bytes a character). Lower
  `max_context_chars` or store documents without images. The pipeline now
  checks the part of each document it includes, after masking the whole
  document, so a threat in a part that is never sent no longer rejects the
  query. `cargo rullst upgrade` reports each file that names `AiClient`,
  `AiGuardrails`, `StatefulChat`, `StreamingAiClient`, `RagPipeline` or a
  built-in provider, at its first such line (`V13-AI-GUARDRAIL-IMAGES`).
  See [Guarded client](crates/ai.md#guarded-client). An application that
  sends stored messages again must also read
  [Stored conversations](#stored-conversations).
- **Stream raw-response limit.** The streaming transports of `rullst-ai`
  (OpenAI-compatible, Anthropic, Gemini) read up to 64 MiB of raw events for
  one reply, where 13.0.0 stopped at 2 MiB; the limit is derived from the
  caller's `StreamLimits` (1 KiB per allowed chunk plus the allowed text,
  never less than 2 MiB). The output byte limit is unchanged (for the chunk
  limit see Longer streams under `rullst-ai`), and responses that are not
  streamed keep their 2 MiB limit.
- **Adjacent database URLs.** Response DLP of `rullst-security` now masks the
  password of a database URL that directly follows another database URL
  without a password (`redis://a:6379,redis://user:secret@b:6379`).

#### Stored conversations

A chat sends its stored history to the provider again on every turn, and the
guardrail judges each of those messages again. A reply that 13.0.0 or
13.1.0-rc.1 stored can be one the guardrail now refuses: an HTML example with
an `<img src="https://…">`, a linked badge, or `vec![x]` and a link in one
paragraph. The same applies to a message that an instance still running the
earlier version stores during a rolling deploy. Without the handling below,
every later turn of that conversation fails with
`BlockedByFirewall("data_exfiltration")`.

- **`StatefulChat` of `rullst-ai`** needs no change. Since 13.1.0-rc.2 it
  sends the placeholder `[This earlier message is not available.]`, with the
  same role, for a stored message the guardrail refuses. It keeps no `system`
  messages. The refused text
  does not reach the provider, the stored row keeps its text, and an `info`
  event of the `tracing` target `rullst_ai::guardrail` gives the reason code
  and the number of messages replaced, without their text. A new message is
  judged as before: a refused one is an error and is not stored.
- **A service generated by `make:chat-session` before 13.1.0-rc.2** is your
  code and is not rewritten. It also saves the user's message before the
  guardrail sees it (13.0.0 did too), so a refused message stays in the
  history. Edit `src/ai/chat_service.rs` in two places. Import
  `AiGuardrails` and `Message`, and add a function:

  ```rust,ignore
  use rullst::ai::{AiClient, AiError, AiGuardrails, Message};

  /// Judges a text as the client does and, with personal data masked, as a
  /// built-in provider then does. A long text takes a while to read, so it is
  /// read away from the async worker.
  async fn judge(text: &str) -> Result<(), AiError> {
      let text = text.to_string();
      let judged = tokio::task::spawn_blocking(move || {
          let masked = AiGuardrails::prepare(&text)?;
          AiGuardrails::prepare(&masked).map(drop)
      });
      // A text that could not be judged is refused.
      judged
          .await
          .unwrap_or_else(|_| Err(AiError::Other("the text could not be judged".to_string())))
  }
  ```

  and in `send` replace the lines from `let history` to the end of the `for`
  loop:

  ```rust,ignore
  // Judged before it is saved: a refused message leaves no row.
  judge(text).await?;
  let history = self.session.history().await?;
  let mut builder = self.client.chat();
  for message in history {
      let message = match message.role.as_str() {
          "system" => {
              // A refused instruction is an error before any row is
              // saved: the model must not answer without it.
              judge(&message.content).await?;
              Message::system(message.content)
          }
          "user" => Message::user(message.content),
          "assistant" => Message::assistant(message.content),
          role => return Err(StatefulChatError::InvalidHistoryRole(role.to_string())),
      };
      builder = builder.message(message.stored());
  }
  ```

  The rest of the method stays as it is. Rows need no migration. The
  generated service writes no `system` rows. If your application keeps its
  instructions in such rows, a refused one in the window fails every turn,
  before the user's message is saved, because the model must not answer
  without it: rewrite the row, or delete it and send the instructions from
  code. Instructions belong in code in any case: a service generated before
  13.1.0 sends the newest 100 rows, so any `system` row, refused or not, is no
  longer sent once 100 newer rows exist. Add them with `builder.system(…)`
  before the loop, or copy `ChatSession::history` from a newly generated
  `src/models/chat.rs`, which also returns the newest 10 `system` rows. **Add
  this index first**, in a new migration (`cargo rullst make:migration`): the
  copied method has a second query, and without the index it reads the
  messages of every conversation on each turn. It speeds up the older
  `history` too.

  ```rust,ignore
  Schema::table("chat_messages", |table| {
      table.index(&["session_id", "id"]);
  })
  .await
  ```

  With Turso, add the statement
  `CREATE INDEX chat_messages_session_id_id_index ON chat_messages (session_id, id)`.
  Keep values a user chose, such as a display name, out of instructions. The
  service does not judge replies, so the page that shows them must
  [not load remote content](cli_reference.md#cargo-rullst-makechat-session).
- **Your own code that sends stored messages**, through `AiClient::chat()`,
  `StreamingAiClient::stream_chat` or a provider, marks each of them with
  `Message::stored()`. `ChatMemoryEntry::message()` returns them marked. The
  mark does not apply to the last `user` message and what follows it, which
  still fail the call when refused, so an application may save the new message
  first and mark the whole history it then loads. Nor does it apply to a
  `system` message: a refused instruction is always an error. A custom
  provider that rebuilds messages with `Message::new` before it passes them to
  another provider loses the mark.

### `rullst-ai`

- **Truncated replies are errors.** `OpenAiCompatibleProvider` (the DeepSeek
  and Ollama presets, Groq and a custom `OPENAI_BASE_URL` in
  `AiClient::auto()`) returns `AiError::ApiError` (`… reply is incomplete …`)
  for a non-streaming reply that stopped at the output token limit or that a
  content filter withheld, where 13.0.0 returned the partial text. DeepSeek's
  JSON Schema output does the same when its response `status` is
  `incomplete`. Set a higher output limit with the new
  `OpenAiCompatibleProvider::with_max_tokens` (without it no limit is sent
  and the server's own default applies), or handle the error.
  `cargo rullst upgrade` reports each file that names
  `OpenAiCompatibleProvider` or calls `AiClient::auto`, at its first such
  line (`V13-AI-TRUNCATED-REPLIES`).
- **Stream timeouts.** A stream from `AnthropicProvider`, `GeminiProvider` or
  `OpenAiCompatibleProvider` waits for its response headers up to the request
  timeout (30 seconds by default), for each read of the body up to the stream
  idle timeout (the request timeout by default) and for the whole reply up to
  the stream total timeout (10 minutes by default, or the request timeout when
  that is longer). In 13.0.0 the whole stream was bounded by the request
  timeout, so a healthy stream longer than 30 seconds failed. Set them with
  `with_stream_idle_timeout` and `with_stream_total_timeout`. A bound that
  passes is still `AiError::RequestError` with `is_timeout()`. Non-streaming
  requests are unchanged. See
  [stream timeouts](crates/ai.md#stream-timeouts-131).
- **Longer streams.** `StreamingAiClient` accepts up to 65,536 chunks per
  reply (`StreamLimits::default()` and the `try_new` ceiling), up from 4,096;
  the 2 MiB byte limits are unchanged.
- **Tools.** A tool that panics inside `ToolRegistry::execute` is recorded as
  `Failed` and returns `ToolExecutionError::ExecutionFailed` instead of
  unwinding (`panic = "abort"` still ends the process). A
  `DurableToolAuditTrail` that cannot hold a call's outcome refuses the call
  with `AuditUnavailable` before the tool runs, where 13.0.0 ran the tool and
  then returned `OutcomeUnaudited`.
- **Ollama hosts.** The documentation no longer lists an Ollama host among the
  inputs an end user may supply: the host is where the server sends its
  requests, so it comes from configuration.

### `rullst-auth`

- **Application key in `Rullst.toml` (security exception, fails closed).**
  `get_app_key` and `parse_app_key_from_toml` read `app_key` or `key` only at
  the top level of `Rullst.toml` or directly under `[app]`. A `key = …` in
  another table (a provider's key, for example) supplied the application key in
  13.0.0 when `APP_KEY` was not set; it is now ignored, with a `warn!` that
  does not show the value. Such a deployment fails with
  `AuthError::MissingAppKey` in staging and production, and gets a
  development key in development and test, so sessions sealed with the old
  value stop opening there. Set `APP_KEY`, or move the line to the top level
  or `[app]`. Keys already there resolve as before.
- **Password hashing (security fix).** `hash_password_async` and
  `verify_password_async` run at most one hash per CPU at once, at least four
  (since 13.1.0-rc.2). Further calls wait in order without a time limit, so
  a burst of sign-ins delays the ones behind it: keep a rate limit on the
  route. Since 13.1.0 they run on threads of their own instead of Tokio's
  blocking pool, so `max_blocking_threads` no longer bounds them, and Tokio
  does not know that they run. In a test with a paused clock
  (`start_paused = true`, `tokio::time::pause()`), the whole clock therefore
  runs ahead, by days if a timer is that far away, while such a call, an AI
  call with over 2 KiB of text or the scan of a mail attachment of 64 KiB or
  more is awaited. Every pending timer of the runtime can fire: a timeout
  around the call, and the sleeps and intervals of other tasks. Call
  `tokio::time::resume()` before the call (and `pause()` again after it), or
  use the synchronous `hash_password` and `verify_password`.
- **Session registry on MySQL and MariaDB.** Concurrent first sign-ins no
  longer fail with `Unavailable`. On every database a sign-in now runs one
  more statement, before its transaction.
- **Session registry builder (new in 13.1).** `SessionRegistry::with_accounts_table(table, column)`
  returns a builder whose `open` and `create_table` create the table with a
  cascading foreign key on `user_id`, and refuse an existing table without
  that key with the new `SessionRegistryError::MissingForeignKey`. Both run
  DDL, so they need the privilege to create the table and its indexes even
  when they exist (on PostgreSQL, ownership of the table), and report a
  missing privilege as `SessionRegistryError::PermissionDenied` (since
  13.1.0-rc.2; `Unavailable` in rc.1). The builder's `connect` runs no DDL:
  it checks that the table exists with the key, for a role that only reads
  and writes rows. `SessionRegistry::open`, `create_table` and `connect`
  behave as in 13.0.0.
- **Development key file.** A development key file that has to be replaced is
  written to a new owner-only file and moved into place (development and test
  only).

### `rullst-mail`

- **Native AWS SES.** A send has a 5-second connection deadline and a
  30-second deadline for the whole operation, and is made once: the AWS SDK no
  longer resends after a timeout, a 5xx or a 429, so the error reaches the
  caller or the queue's retry instead (a resend could deliver a message
  twice). A config passed to `AwsSesDriver::from_native_config` keeps the
  timeouts it sets, but its retry policy (including the standard one
  `aws_config::load_defaults` sets) is replaced by a single attempt.
- **Secret masking.** A value after a name that only ends in `key`, `token`,
  `secret` or `password` (`?sortkey=price`, `client_secret=`) is masked only
  when it looks like a token (16 or more base64url or JWT characters that are
  not a plain word), and `bearer` followed by an ordinary word (`the bearer of
  this card`) is no longer masked. Values after `key=`, `token=`, `password=`,
  `secret=` and `api_key=` at the start of a name are still masked. The same
  rule decides when an attachment is refused with `secret_detected` and when
  an `ActionLink` is refused.
- **SMTP and SES mocks refuse what delivery refuses.** `mock_smtp` and the SES
  fixture now run the checks of live delivery before recording a message: a
  message without a sender or a body, one scheduled for later, or (SES) one
  with an address that is not 7-bit returns `MailError::ConfigError` or
  `ValidationError` where 13.0.0 returned `Ok(())`. Tests or development
  flows that sent such a message through these mocks now get the error
  production would have returned; set `MAIL_FROM` (or `[mail] from`) or the
  message's `from`, and a body. `cargo rullst upgrade` reports the Rust files
  that name `SmtpDriver` or `AwsSesDriver` or set `MAIL_DRIVER` to `smtp`,
  `ses` or `aws_ses` (once per file), and each such driver setting of a root
  `.env` file or `Rullst.toml` (`V13-MAIL-MOCK-CHECKS`).
- **Queued mail.** Each queued message carries a delivery ID, with which
  Resend does not send a job repeated within 24 hours twice (since
  13.1.0-rc.2); other providers can still send a second copy. A driver of
  your own that implements `send_with_delivery_id` now gets queued mail
  through it. While Resend still handles an earlier attempt, a send can
  return the new `MailError::DeliveryInProgress`, which the queue retries.
- **`lettre` 0.11.26** is the minimum, for its security advisories.

### `rullst-media` and `rullst-labs`

- **Abandoned intents (Media).** `update`, `delete`, `refresh` and `publish`
  answered `Busy` on every retry while an intent of a failed or timed-out call
  was left, until `reconcile` ran. Once the intent's 45-second lease has run
  out, or when it was never claimed, they now drive it first and check the
  caller's revision again: they return `Conflict` when the intent moved it
  (re-read the asset and repeat the call with the new revision), or the
  intent's own error (`Unavailable`, for example). An intent under a live
  lease is still `Busy`.
- **Resending a create (Media).** `VideoProvider::create_is_idempotent` is a
  new provided method; its default, `false`, keeps the 13.0 rule that an
  unconfirmed create is never sent again, so an application-owned provider
  changes nothing unless it returns `true`. The S3 adapter returns `true`: a
  create whose first metadata write failed transiently is sent again after its
  lease by `reconcile`, `retry_failed` or the next management call, instead of
  stopping the asset as `CreationUnconfirmed`. Bunny Stream creates are never
  sent again, except one whose connection never opened: `BunnyStream` reports
  it with the new provided method `create_reporting_unsent`, and the next
  `create` or `reconcile` sends it.
- **Failed `initialize` (Media and Labs).** `SqliteMedia::initialize` and
  `SqliteLabs::initialize` remove the database file they created when they
  fail before their schema commits, so the next call can succeed without
  deleting it by hand.
- **Added (Media):** `S3Credentials::from_env_with_secure_defaults(bool)`,
  which refuses an unset AWS key pair in staging and production.
- **Labs lease margin.** The documentation now says what the code did in
  13.0.0: a job claimed close to its expiry gets a lease that can end 6
  seconds after the wall limit, not 15. A runner reports `TimeLimit` before
  `LeasedJob::expires_at()`.

### `rullst-studio` and `rullst-nexus`

- **Local access in a deployed debug build.** Building the local Studio
  boundary (`LocalStudioAccess::protect_router`) or a loopback Nexus policy in
  a debug build whose environment is staging, production or invalid, or whose
  `.env` or `Rullst.toml` cannot be read, now fails with
  `StudioBuildError::LocalAccessRequiresDevelopmentEnvironment` or
  `NexusBuildError::LocalAccessRequiresDevelopmentEnvironment`.
  `LocalAccessRequiresDebugBuild` now means a release build only. Start-up
  code that matched `LocalAccessRequiresDebugBuild` to start without Studio or
  Nexus, and returned every other error, stops at start-up in that
  configuration: match the new variant too. This is not behind
  `[app] behavior`. `cargo rullst upgrade` reports
  `LocalAccessRequiresDebugBuild` in a file that does not name the new
  variant (`V13-LOCAL-ACCESS-ERRORS`).
- **Nexus AI assistant.** When a configured provider does not answer, or its
  settings cannot be read, the assistant says so and logs a warning, instead
  of answering with the offline schema helper.
- **New in 13.1, nothing changes for 13.0 code:** `/studio/sql` (read-only SQL
  with the `studio-ai` feature for drafts) and the Nexus webhooks panel
  (`nexus-webhooks`). The panel shows an outbox registered with
  `with_tenant_webhook_outbox` only to requests of that tenant, one
  registered with `with_webhook_outbox` only to requests with neither a
  `TenantContext` nor a `TenantMembership`, and nothing to a request with a
  membership but no selected tenant (since 13.1.0-rc.2; rc.1 showed every
  outbox to every administrator).

### `rullst-connect` and `rullst-supervision`

- **ID tokens (security fix).** A token whose `nbf` is more than 60 seconds
  ahead or `null`, or whose `iss` is not a single string, is refused (since
  13.1.0-rc.2). If a provider's tokens are refused, check the server's clock.
- **Error text (security fix).** `ConnectError` names fields and sizes and no
  longer quotes the provider's response body, which can hold a token (since
  13.1.0-rc.2). Code that searched the text for a provider's message finds
  only `error_description` and `message`.
- **`SqliteChallengeStore`.** A consume whose commit fails returns
  `ChallengeError::StorageUnavailable("consume challenge")`; 13.0.0 returned
  the challenge although SQLite had undone its deletion.
- **Supervision grants.** When the store-wide grant limit is reached, a new
  grant first removes a bounded batch of expired grants of any tenant, so
  `authority` returns `None` for a removed grant instead of the expired
  record. An expired grant authorized nothing before either.

### `rullst-capital`, `rullst-privacy` and `rullst-messaging`

- **InfinitePay (security fix).** `confirm_one_off_payment` refuses with
  `InvalidCharge` a transaction that this process already confirmed paid for
  another order (since 13.1.0-rc.2). Confirming the same order again still
  works.
- **Privacy stores and a clock in milliseconds.** Since 13.1.0-rc.2 the replay
  and consent stores refuse a time past the year 9999. With the built-in clock
  nothing changes. An application whose own clock reports milliseconds, which
  the consent stores accepted before, gets `ConsentError::ClockRollback` until
  the clock reports seconds; the crate's README describes the repair of a
  store that kept such a time.
- **Redis broker errors.** Since 13.1.0-rc.2 the call that quarantines a
  namespace returns `CorruptStorage`; before, it returned `StorageUnavailable`
  and only the next call said `CorruptStorage`. Code that retries on
  `StorageUnavailable` now stops one call earlier.

### `cargo-rullst`

- `cargo rullst audit` lists each advisory that cargo-audit reports (ID,
  title, crate, version, fixed versions), at most 50; `--json` keeps its
  summary unchanged and writes the list to standard error.
- The Studio of `cargo rullst studio` answers only direct requests from the
  same machine, opened as `localhost`, `127.0.0.1` or `[::1]`, and does not
  start in staging or production (security fix, since 13.1.0-rc.2).
- `make:worker` prints the worker's shutdown after `Server::run` (see above),
  and the comments that `make:controller --api` and the API starter generate
  say that a write route outside `machine_endpoints()` needs its own
  authentication.
- Docker images written by `cargo rullst new --docker` use Rust 1.101.0
  (1.100.1 in 13.1.0); the
  Rust 1.96 minimum is unchanged.
- `cargo rullst upgrade` reports, for review, the 13.0 code and settings
  listed in this section that still build: an audit step that ignores
  `RUSTSEC-2026-0459`, a `libsqlite3-sys` below 0.39, a dropped worker handle,
  a Ctrl+C-only shutdown future, and the AI, Mail, Studio and Nexus APIs whose
  behaviour changed (since 13.1.0-rc.2). Its `[app] behavior` section covers
  every package of a workspace and names a `Rullst.toml` it cannot read.
- The 13.1 upgrade rules carry the release `13.1.0`, also in its candidates,
  so an application that tried `13.1.0-rc.1` runs them again when it moves to
  `13.1.0`.

<a id="why-the-candidate-uses-a-new-major"></a>

## Why v13 uses a new major

Adding optional privacy APIs, a new crate or more features does not by itself
require a major version. A fully compatible increment would belong in a minor
release under the [compatibility policy](compatibility-policy.md).

The v13 release changes a supported CLI/configuration contract:
13.0 removes commands and public items that 12.x applications can use (the
rows marked Breaking above list them), for example
`cargo rullst make:omni` and `cargo rullst omni`, the `offline-sync` feature
with `rullst::offline_sync`, and the `Commands::MakeOmni`/`Commands::Omni`
variants and `OmniPlatformChoice` of the `cargo-rullst` library. This
intentional change supports retaining v13 for the synchronized release train;
it does not mean every application's Rust code needs rewriting. The Omni row
above documents the replacement.

A green version-aware SemVer job alone cannot establish that v13 could be
renamed to 12.2. The current command derives the release type from the
manifest; the 12.1-to-13 comparison permits major changes. The hosted comparison
at `4773171a` reported **0 executed checks and 254 skipped checks** for compared
libraries. Treat that as no Rust API compatibility result, not as proof that
breaking changes are absent. Any reconsideration as a minor release requires
an explicit minor-level API comparison plus review and regression tests for
CLI, configuration, serialized contracts and generated consumers. Resolve the
known Android compatibility change before making that claim.

## Use the target-major CLI

A v12 CLI cannot learn v13 migration rules just by downloading another binary:
install the v13 CLI, then start a **new invocation of that v13 CLI** for the
project migration.

To install the published `13.1.1` CLI from crates.io:

```bash
cargo install cargo-rullst --locked
rullst --version
```

The output must identify `13.1.1`. Reinstall with `--force` to switch versions
(for example `--version =<prerelease>` when testing a prerelease).

To evaluate unreleased `main` changes instead, build the CLI from the reviewed
checkout:

```bash
cargo build --locked -p cargo-rullst
./target/debug/rullst --version
```

Use that explicit executable path instead of assuming a `rullst` already on
`PATH` is the same binary. This is a local source build, not authenticated
published distribution evidence. Generated projects then refer to the matching
local framework packages; keep that checkout available and review those paths.
The final package rehearsal must independently prove registry-based consumers.

## Prepare, verify, review and apply

Keep a restorable application and database backup. Quiesce writers during file
application/recovery and review the application's ignored files, toolchain and
Cargo configuration. The Git working directory's tracked and non-ignored files
are copied into private preparation storage; the root `Cargo.lock` is included
even if ignored. Typical ignored secret files and build outputs are excluded.

Using the selected v13 executable, the structured sequence is:

```text
rullst update project prepare --project /path/to/app --to 13.1.1 --json
rullst update project verify --prepared PREPARED_DIRECTORY --dry-run --json
rullst update project verify --prepared PREPARED_DIRECTORY --allow-project-code --json
rullst update project review --verified VERIFIED_DIRECTORY --json
rullst update project apply --verified VERIFIED_DIRECTORY --approved-review REVIEW_SHA256 --json
```

Use the directories returned by the preceding commands. Inspect the complete
review before supplying its digest. Verification executes trusted build scripts,
procedural macros and tests, and is offline by default; the private copy is not
a sandbox. Supply `--allow-network` only after reviewing that separate need.
Select the application's actual feature policy (`--features`, `--all-features`
or `--no-default-features`) instead of assuming default features cover production.

Preparation accepts supported versioned dependency declarations and preserves
their TOML structure. Unversioned path/git dependencies, ambiguous ranges,
unsupported source majors, stale inputs and unresolved source findings require
manual review. Verification requires every managed framework package in the
candidate lockfile to resolve to the selected exact target. It runs locked
workspace checks and tests before review can authorize manifest/lockfile edits.

After application, source-file recovery uses the same reviewed operation:

```text
rullst update project recover --verified VERIFIED_DIRECTORY --approved-review REVIEW_SHA256 --json
```

Recovery rejects later conflicting edits. It restores the recorded manifest and
lockfile states; it cannot undo database writes, network calls, provider effects
or other external effects of application tests. It does not deploy either state.

## Privacy remains an application decision

The preview [privacy guide](privacy-age-assurance-roadmap.md) documents the explicit local source
selection and authenticated SaaS installation contracts. Do not enable an
age restriction merely because the framework offers one. Select a server-owned
policy for the actual action and accept declarations only where that policy
permits their assurance level. Production rejects unsupported stronger methods
and process-local replay storage.

Consent-store files, replay databases, encryption/signing keys, subject/tenant
binding and retention/restore procedures need their own deployment plan.
Shared-local SQLite consent is not a multi-host consensus store; the optional
`consent-postgres` store shares consent through one authoritative PostgreSQL
database. The profile
export remains available independently of optional-consent configuration, but it
only exports the authenticated account fields supported by its adapter.

## Evidence and remaining acceptance

`update_project_cli` exercises distinct 12.1.0 and 13 packages through real Cargo
resolution, prepare/verify/review/apply/recover, changed inputs and wrong approval
digests. Those intentionally tiny packages prove the updater protocol, not the
framework's runtime API compatibility. The separate generated-starter suites
compile actual framework source and execute application/authentication tests;
the age/privacy suites also exercise both opt-in installation orders.

Final release admission still requires the combined exact-commit workspace and
feature/consumer matrix, strict Clippy and formatting, package/native artifact
rehearsals, the required security/fuzz workflows, and this inventory updated for
all admitted changes. Application sandbox/provider journeys and deployment smoke
tests remain distinct from framework CI. See the [SST](spec.md#-12-assisted-framework-upgrade-contract)
and [delivery plan](v13-delivery-plan.md).
