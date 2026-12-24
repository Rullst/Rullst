# 36. Assisted framework upgrades

Rullst v12 introduced a bounded upgrade transaction for existing applications.
The goal is to make the safe, repeatable part a single command while refusing
to guess about application data or security policy.

> The transaction steps below were written for `12.1.0`; check [publication status](../v12.md).
> The v12 line reached end of life on 16 October 2026, so a v12 application
> moves to v13 with the v13 CLI. The v13 source rules and the rule
> classification are described in
> [v12 to v13: source findings](#v12-to-v13-source-findings) and belong to
> `13.0.0`. Install `cargo-rullst` and complete
> the application-specific validation below before any production rollout.

## What the command can guarantee

`cargo rullst upgrade` can inventory the Cargo workspace, update the Rullst
release train, apply compiler suggestions, require `cargo check`, and restore
the files it controls after a failure. It cannot prove that a database upgrade,
authorization rule, provider integration or deployment still behaves correctly.

The automatic transaction owns only:

- versioned Rullst dependencies in exact Cargo workspace manifests;
- the root `Cargo.lock` produced by Cargo resolution;
- Rust edits proposed by `cargo fix`;
- a `cargo check --workspace --all-targets --locked` gate using the application's
  selected features.

The 12.1 updater writes managed requirements as `=VERSION`, preserving the
explicitly selected release instead of allowing Cargo to choose a later patch
or minor version. `cargo fix` resolves the candidate lockfile, and the final
check must use that resolution unchanged. Review these pins before restoring
any broader dependency-update policy in your application.

It never runs migrations, changes secrets, invents tenant/ownership policy,
opens Nexus or Studio, contacts application providers, or marks the result
production-ready.

## 1. Prepare the application

Create a branch, make the worktree reviewable, record the old test result, and
back up every database. Prove the database backup can be restored before
changing the framework.

Install the CLI from the same release train as the target framework:

```bash
cargo install cargo-rullst --locked --force
```

The framework command does not update its own executable. This matters for v5:
the already-published v5 CLI cannot gain the v12 migration engine
retroactively, and the v13 CLI upgrades only from v12 or later. A v5
application first moves to v12 with the end-of-life 12.x CLI
(`cargo install cargo-rullst --version 12.1.0 --locked --force`, as the steps
below show), then to v13. Run each CLI inside the application.

## 2. Inspect without writing

```bash
cargo rullst upgrade --dry-run
```

The plan shows every dependency edit and source finding. `MUST-CHANGE`
(`BLOCKER` in the 12.x CLI) means a known old API or option requires a source
change; `REVIEW` means the code uses an API, feature or configuration whose
behaviour changed and must be revalidated. Neither label means that unreported
code is automatically safe.

For automation, request JSON:

```bash
cargo rullst upgrade --dry-run --json > upgrade-plan.json
```

The root object uses `schema_version: "rullst.upgrade-plan.v1"` and identifies
the rule catalog, exact target, manifest changes, detected source majors,
findings, automatic scope and mandatory manual gates. Consumers must reject an
unknown schema version rather than silently interpreting it as v1. The v13 CLI
extends v1 additively (see [the v13 fields](#json-plan-fields)); consumers must
ignore keys they do not know.

Use an explicit target to make the selected published version visible:

```bash
cargo rullst upgrade --to 13.0.0 --dry-run
```

Other targets must exist in the registry and belong to the installed CLI's
major train, so a CLI never applies rules it does not carry: a v12 CLI cannot
plan a v13 migration, and the v13 CLI cannot downgrade a project.

## 3. Apply the transaction

After resolving or accepting every finding:

```bash
cargo rullst upgrade
```

Before the first write, the CLI snapshots Cargo workspace manifests, the root
lockfile, Rust sources and the workflows whose `RULLST_CLI_VERSION` it
rewrites under `rullst-upgrades` in Cargo's target directory, `target/`
unless `CARGO_TARGET_DIR` or `build.target-dir` moves it (it prints the
directory before writing):

```text
target/rullst-upgrades/<UTC-run-id>/
├── files/
├── index.tsv
├── project
├── report.md
└── report.json
```

It then edits the TOML while preserving comments and relative order, runs
compiler-provided fixes and executes the Cargo check gate. A failing gate
restores the controlled files automatically and returns a non-zero status.

To deliberately keep a partial result for diagnosis:

```bash
cargo rullst upgrade --keep-on-failure
```

To restore a persisted snapshot after that mode or after an interrupted run:

```bash
cargo rullst upgrade \
  --restore target/rullst-upgrades/<UTC-run-id>
```

Restore accepts only a path-validated snapshot inside the current project's
`target/rullst-upgrades` directory or the `rullst-upgrades` directory of
Cargo's target directory, made for the current project: the `project` file
records the project's root, so a target directory shared by several projects
never restores one project's files into another (a backup without that file,
from an earlier release, restores only from the project's own
`target/rullst-upgrades`). On Unix, a `rullst-upgrades` directory outside the
project is created readable only by you, and one owned by another user or
writable by group or others is refused. `cargo clean` deletes `target`, so retain a
normal version-control commit or copy a needed diagnostic report before
cleaning.

### Recovery boundaries and 12.1.0 hardening

Stop editors, watchers and other writers before restoring. File recovery does
not undo build-script/test side effects or database/external-service changes.
Keep an independent version-control backup; the directory under `target` is not
a substitute for one. A filesystem error during application can leave some
files restored and others unchanged, so always review the result.

Since 12.1.0 the CLI preflights the entire backup, stages every replacement
before writing originals, and rejects linked or malformed paths. It limits
indexes to 8 MiB/100,000 entries, each snapshot to 64 MiB and the total to
512 MiB. Disk failure while staging leaves originals intact; failure during
the later per-file apply reports progress and retains the backup. This is not
an all-files atomic commit and does not defend against hostile concurrent
filesystem changes. These improvements are **not in 12.0.0**.

## 4. Finish a v5 to v12 migration

This step uses the v12 CLI. The v13 CLI accepts only v12 and v13 projects, so
upgrade older applications to v12 first and then to v13.

The v5 README used attribute-style routing and a server builder with no router
or port. The scanner reports these markers instead of applying a global text
replacement. Replace the old shape:

```rust,ignore
#[routes]
fn home() -> Response {
    // ...
}

Server::new()
    .route("/", get(home))
    .run()
    .await;
```

with an explicit v12 router and typed error propagation:

```rust,no_run
use rullst::{Server, response::Html, routes};

async fn home() -> Html<&'static str> {
    Html("Hello from v12")
}

#[rullst::runtime::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = routes![get("/" => home)];
    Server::new(app).run(3000).await?;
    Ok(())
}
```

Then follow the complete [v5 → v12 guide](../migration-v5-to-v12.md), including
feature selection, disposable database migration/rollback, explicit Nexus and
Studio boundaries, provider validation and authorization negatives.

## 5. Run the application-owned gates

At minimum:

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo build --release
```

Also test the actual production feature set, restore/migrate/rollback against a
production-shaped database copy, cross-user and cross-tenant denials, proxy/TLS
identity, CSRF/CORS, Nexus/Studio exposure and every configured live provider.

## v12 to v13: source findings

The v13 CLI carries the `rullst-upgrade-rules-v4` catalog. It parses the
application instead of matching text: Rust files with `syn` (so comments, doc
comments and string literals never match an API rule, and macro bodies such as
`html!` and `routes!` are read token by token), Cargo manifests with a TOML
parser, and a few generated project files (`.gitignore`, `.dockerignore`,
`.cargo/config.toml`, `Foundry.toml`, `docker-compose.prod.yml`, Kubernetes
YAML, an Omni shell under `omni-app/`, `rullst-client.ts`, `Dockerfile`,
`.env`/`.env.example` keys and release scripts, and, for
`V13-CLI-GREEN-RENAMED`, scripts, CI files, container files, Makefiles and
documentation up to four directories deep). Files are read without
following symbolic links; a finding records a rule and a line, never file
contents. A Rust file that does not parse, is not UTF-8 or is larger than
2 MiB is listed as `NOT SCANNED`.

Each finding has a stable code (`V13-...`), a kind, a location, a one-line
message and the first-column title of its row in the
[v13 migration guide](../migration-v13.md#changes-from-the-published-1210-source):

```text
Source findings (rullst-upgrade-rules-v4): 1 must-change, 2 review
  MUST-CHANGE src/views/home.rs:12 [V13-HTML-DYNAMIC-EVENT-HANDLER] a dynamic value in an `on*`/`hx-on*` attribute of `html!` no longer compiles
      migration-v13 row: `html!` event handlers
  REVIEW src/main.rs:64 [V13-RENDER-PAGE-LANGUAGE] `render_page` declares `lang="pt-BR"`; English pages should use `render_page_with_lang`
      migration-v13 row: Starter page language
```

- **must-change**: a compile-breaking or API-shape change that the code uses
  (for example a dynamic `onclick={...}` in `html!`, a `belongs_to` without
  `foreign_key`, a struct-level `#[sqlx(rename_all)]` on a model, a `match` on
  `FieldKind` without a wildcard, code that names the OpenTelemetry layer type
  that `DistributedTelemetry::layer` returned before 13.0.0-alpha.6).
- **review**: the code uses an API, feature or configuration whose behaviour
  changed (for example `Model::all()`, `ValidatedJson`, the `Mail` facade,
  `render_page`, a generated `.gitignore` without the SQLite journal files).

A rule is reported at every line it matches in Rust sources, scripts and
project files (since 13.0.0-alpha.6; earlier CLIs reported a review rule
only at its first location in each file, and the manifest rules whose rows
say so stay once per manifest). The plan and the Markdown report list a rule's
locations in one file on one entry, in line order
(`REVIEW src/ai.rs:12, 40, 77 [V13-AI-HTTP-STATUS] ...`); the JSON document
has one finding per location, sorted by file, line and code, and the counts
count locations. A location you reviewed and keep can carry a
`rullst-upgrade: reviewed` marker (see
[Fixing the findings](#fixing-the-findings)); the plan then leaves that
location out and still reports the rule's other locations. The
[rule classification](#v12--v13-rule-classification) lists which migration
rows have rules.

The review rules about how the deployed application behaves skip test code
(since 13.0.0-alpha.6): files below a `tests` directory or named `tests.rs`,
`*_tests.rs` or `*_test.rs`, and, in any file, an item marked `#[cfg(test)]`,
`#[test]` or another `…::test` attribute (`#[tokio::test]`), with everything
inside it, such as the inline `mod tests { … }` of a controller. Those rules
are `V13-CSRF-COOKIE-IN-PAGE`, `V13-CSRF-STATIC-PREFIXES`,
`V13-ROUTER-BASELINE-LAYERS`, `V13-CREDENTIAL-RATE-LIMIT`,
`V13-LMS-RECORD-PROGRESS`, `V13-ERP-DASHBOARD-ACCESS`, `V13-ERP-STORE-ORDER`,
`V13-PAGE-CSP-NONCE`, `V13-PAGE-BOUNDS` and `V13-PORTFOLIO-PROFILE`. Before,
`V13-CSRF-COOKIE-IN-PAGE` skipped only test files, `V13-CREDENTIAL-RATE-LIMIT`
and `V13-LMS-RECORD-PROGRESS` only test functions and modules, and the other
seven reported test code too. Must-change rules and
the review rules whose change a test also observes (a removed probe field,
new header values, the ORM sandbox attribute) still report test code.

Must-change findings stop `cargo rullst upgrade` before it changes anything:
the code they name does not compile with the target, so changing the versions
and running the Cargo gates (minutes on a cold cache) could only fail and
restore the project. The plan, `--dry-run` included, says so; the error names
each rule with its first locations and guidance. Fix them and run the command
again, or pass `--keep-on-failure` to change the versions anyway and fix them
in the kept files (as the
[alpha.3 to alpha.4 checklist](../migration-v13.md#upgrading-an-alpha3-application-to-alpha4)
does for `FromRow`, whose removal does not compile against alpha.3). Review
findings never stop it; its `cargo check` gate still restores the project when
the code does not compile, and the gate's error repeats the guidance of
`V13-CAPITAL-REMOVED` and `V13-MAIL-REMOVED` findings, which name removed APIs
but are review findings.
`update project verify`, `review` and `apply` refuse a preparation that has
must-change findings and carry review findings in the plan.

### Rules by release

Each rule records the release that introduced the change it reports. The
rules for the 12.x to 13 changes date from 13.0.0-alpha.1; a rule added later,
or reworded because a later release changed what it reports, carries that
release:

| Release | Rules |
| :--- | :--- |
| 13.0.0-alpha.1 | The other 93 rules |
| 13.0.0-alpha.2 | `V13-HTML-MARKUP-RETURN`, `V13-HTML-RAW-MARKUP`, `V13-STUDIO-LAYOUT-STRING`, `V13-ORM-CONSTRAINT-ERRORS`, `V13-TEXT-TIMESTAMPS`, `V13-POLYGLOT-FEATURE` |
| 13.0.0-alpha.3 | `V13-CONNECT-GITHUB-EMAIL`, `V13-ORM-TRANSACTION-ERRORS`, `V13-ORM-SKIP-MANAGED-COLUMNS`, `V13-ORM-DEFAULT-FEATURES` (reworded: `rullst-orm` has no default driver), `V13-RULLST-DEFAULT-FEATURES`, `V13-OMNI-REMOVED`, `V13-OFFLINE-SYNC-REMOVED` |
| 13.0.0-alpha.4 | `V13-DEPLOY-TARGETS-REMOVED`, `V13-DEPLOY-GENERATORS-REMOVED`, `V13-CLI-SELF-UPDATE-REMOVED`, `V13-CLI-AI-REMOVED`, `V13-ORM-FROM-ROW`, `V13-SQLX-MACROS`, `V13-NEXUS-AI-FEATURE`, `V13-SQLX-TLS-RING` |
| 13.0.0-alpha.5 | `V13-SQLX-TLS-NATIVE-ROOTS`, `V13-DEPLOY-SQLITE-URL`, `V13-DEPLOY-CADDY-HEALTH`, `V13-CLI-MIGRATION-AUTO-STATUS`, `V13-CLI-BLUEPRINTS-REMOVED` (alpha.4 changes that no alpha.4 rule located; an application already on alpha.4 gets them), `V13-API-ALIAS-PATHS`, `V13-HIDDEN-INTERNALS-PRIVATE`, `V13-SECURITY-STORE-COLLECTIONS`, `V13-ERROR-PAYLOADS`, `V13-SECURITY-GLOBAL-COLLECTIONS`, `V13-CONNECT-JWKS-KEY-SET`, `V13-AI-HTTP-STATUS`, `V13-ISLANDS-REMOVED`, `V13-ISLAND-COMMANDS-REMOVED`, `V13-LIVE-REMOVED`, `V13-LIVE-COMMAND-REMOVED`, `V13-SERVER-FUNCTIONS-REMOVED`, `V13-FRONTEND-ADAPTERS-REMOVED`, `V13-HTML-DYNAMIC-ALPINE-DIRECTIVE`, `V13-IOT-OTA-STATE`, `V13-IOT-CODEC-ERROR-MATCH`, `V13-IOT-SENSOR-CARD-HTML`, `V13-CAPITAL-INVOICE-MINOR-UNITS`, `V13-ORM-ADAPTERS-REMOVED`, `V13-MAIL-MESSAGE-REPLY-TO`, `V13-PRIVACY-CONSENT-CHOICE-MATCH`, `V13-LABS-NON-EXHAUSTIVE-MATCH`, `V13-CLI-GREEN-RENAMED`, `V13-ACADEMY-REMOVED`, `V13-ORM-QDRANT-REMOVED`, `V13-AI-PROVIDER-PRESETS`, `V13-HTMX-2` |
| 13.0.0-alpha.6 | `V13-HEALTH-FRAMEWORK-VERSION` (a default change of the 13.0 freeze) |
| 13.0.0-alpha.6 | `V13-HEALTH-PROBE-VERSION-FIELD` (a default change of the 13.0 freeze) |
| 13.0.0-alpha.6 | `V13-CSRF-STATIC-PREFIXES` (a default change of the 13.0 freeze) |
| 13.0.0-alpha.6 | `V13-CSRF-COOKIE-IN-PAGE` (the masked CSRF token) |
| 13.0.0-alpha.6 | `V13-DEPLOY-CADDY-ENCODE` (compressed pages) |
| 13.0.0-alpha.6 | `V13-ROUTER-BASELINE-LAYERS` (the baseline in every environment) |
| 13.0.0-alpha.6 | `V13-MAIL-DEPRECATED-REMOVED` (an API still deprecated, removed) |
| 13.0.0-alpha.6 | `V13-IOT-OTA-LEGACY-REMOVED` (an API still deprecated, removed) |
| 13.0.0-alpha.6 | `V13-NEXUS-INFALLIBLE-BUILD-REMOVED` (an API still deprecated, removed) |
| 13.0.0-alpha.6 | `V13-AI-DEPRECATED-REMOVED` (an API still deprecated, removed) |
| 13.0.0-alpha.6 | `V13-SECURITY-DEPRECATED-REMOVED` (an API still deprecated, removed) |
| 13.0.0-alpha.6 | `V13-QUEUE-PURGE-COMPLETED-REMOVED` (an API still deprecated, removed) |
| 13.0.0-alpha.6 | `V13-CONNECT-INFALLIBLE-NEW-REMOVED` (an API still deprecated, removed) |
| 13.0.0-alpha.6 | `V13-ROUTE-MARKER-REMOVED` (an API still deprecated, removed) |
| 13.0.0-alpha.6 | `V13-ORM-SCHEMA-DIFF-REMOVED` (an API still deprecated, removed) |
| 13.0.0-alpha.6 | `V13-ORM-SAVE-MODE` (the explicit ORM save mode) |
| 13.0.0-alpha.6 | `V13-AUTH-PASSKEYS-FEATURE` (passkeys behind a feature) |
| 13.0.0-alpha.6 | `V13-MEDIA-PROCESSING-MATCH` (Media's `Playable` state) |
| 13.0.0-alpha.6 | `V13-NON-EXHAUSTIVE-MATCH` (the non-exhaustive public enums) |
| 13.0.0-alpha.6 | `V13-NON-EXHAUSTIVE-LITERAL` (the non-exhaustive public structs) |
| 13.0.0-alpha.6 | `V13-NON-EXHAUSTIVE-LITERAL-GLOB` (the non-exhaustive public structs, through a glob import) |
| 13.0.0-alpha.6 | `V13-SCHEDULER-CRON-FIELDS` (cron fields checked one by one) |
| 13.0.0-alpha.6 | `V13-CSRF-TOKEN-COMPARED` (the masked CSRF token) |
| 13.0.0-alpha.6 | `V13-JSONWEBTOKEN-12` (a dependency major) |
| 13.0.0-alpha.6 | `V13-ED25519-DALEK-3` (a dependency major) |
| 13.0.0-alpha.6 | `V13-SQLITE-WAL-AVAILABLE` (the opt-in WAL journal) |
| 13.0.0-alpha.6 | `V13-AUTH-SESSION-REGISTRY` (the opt-in session registry) |
| 13.0.0-alpha.6 | `V13-TELEMETRY-LAYER-TYPE` (a dependency kept out of the API) |
| 13.0.0-alpha.6 | `V13-VALIDATION-FIELD-ERRORS` (a dependency kept out of the API) |
| 13.0.0-alpha.6 | `V13-STUDIO-OPENAPI-INFERRED` (a dependency kept out of the API) |
| 13.0.0-alpha.6 | `V13-ORM-CHRONO-TYPES` (chrono replaced by jiff) |
| 13.0.0-alpha.6 | `V13-LOCALE-JIFF-DATES` (chrono replaced by jiff) |
| 13.0.0-alpha.6 | `V13-MAIL-JIFF-TIMESTAMPS` (chrono replaced by jiff) |
| 13.0.0-alpha.6 | `V13-CAPITAL-INVOICE-JIFF-DATE` (chrono replaced by jiff) |
| 13.0.0-alpha.6 | `V13-MESSAGING-CRON-POSIX` (the scheduler's cron syntax for messaging) |
| 13.0.0-rc.1 | `V13-LABS-VARIANTS-RENAMED` (no public name says Experimental) |
| 13.0.0-rc.1 | `V13-IOT-SIMULATORS-REMOVED` (no public name says Experimental) |
| 13.0.0-rc.1 | `V13-AUTH-SESSION-EPOCH-CALLS` (epoch-cookie calls beside the session registry) |
| 13.1.0 | `V13-WORKFLOW-CLI-PIN` (workflow CLI pins reported on every upgrade) |
| 13.1.0 | `V13-HTML-RAW-TEXT-INTERPOLATION` (the `html!` raw-text deprecation) |
| 13.1.0 | `V13-PASSWORD-HASH-HIDDEN` (the `User` model of `cargo rullst auth`; the SaaS starter's since 13.0.0-alpha.1) |
| 13.1.0 | `V13-SIGNED-WEBHOOK-WAF-BODY` (signed webhooks authenticated before the WAF's body rules) |
| 13.1.0 | `V13-OAUTH-START-LIMITS` (limits on starting a generated provider sign-in) |
| 13.1.0 | `V13-AGE-GATE-ACCOUNT-LIMIT` (a per-account limit on generated age declarations) |
| 13.1.0 | `V13-AUDIT-IGNORE-SQLITE-ADVISORY` (the SQLite advisory exception no longer needed) |
| 13.1.0 | `V13-LIBSQLITE3-SYS-UPDATE` (a `libsqlite3-sys` below the fixed release) |
| 13.1.0 | `V13-WORKER-HANDLE-DROPPED` (the worker handle that 13.0 `make:worker` dropped) |
| 13.1.0 | `V13-SHUTDOWN-CTRL-C-ONLY` (a shutdown future without `SIGTERM`) |
| 13.1.0 | `V13-AI-GUARDRAIL-IMAGES` (the guardrail's HTML and run-on image refusals) |
| 13.1.0 | `V13-AI-TRUNCATED-REPLIES` (truncated OpenAI-compatible replies are errors) |
| 13.1.0 | `V13-MAIL-MOCK-CHECKS` (the SMTP and SES mocks check messages) |
| 13.1.0 | `V13-LOCAL-ACCESS-ERRORS` (the Studio and Nexus development-environment error) |
| 13.1.0 | `V13-CREDENTIAL-NETWORK-LIMIT` (a share per IPv6 /48 in the generated credential limit) |
| 13.1.0 | `V13-MFA-ATTEMPT-LIMIT` (the exact code limit of the generated second sign-in step) |
| 13.1.0 | `V13-MFA-STEP-UP-SHARE` (the share of those codes that sessions may use) |
| 13.1.0 | `V13-PASSWORD-RESET-COOLDOWN` (one generated reset token in each cooldown) |

A rule of the 13.0 line is dated by the first release tag whose catalog
contains its code
(`git show v13.0.0-alpha.2:cargo-rullst/src/generators/build/upgrade/rules/catalog.rs`,
or `git log -S'"V13-..."'` on that file), checked against the CHANGELOG entry
that names it; a new rule takes the next release. From 13.1 on, a rule takes
the version of the minor release it belongs to (`13.1.0`), also in that
release's candidates: an application that tried `13.1.0-rc.1` runs the 13.1
rules again when it moves to `13.1.0`, because they were introduced after the
version it uses. Unit tests check that every
rule names one of these releases and that this table lists each release's
rules. The release in preparation has one row per rule, so pull requests that
add rules each add their own line.

The plan takes the application's Rullst version to be the oldest version that
a Rullst requirement in the workspace manifests admits (`=13.0.0-alpha.3`,
or `13.0.0-alpha.1`, a caret requirement) or that `Cargo.lock` holds. When that
version is a 13.0 prerelease, only the rules introduced after it apply: an
alpha.6 application gets the rc.1 rules, an alpha.5 application also the
alpha.6 rules, an alpha.4 application also the alpha.5 rules, an alpha.3 application also the alpha.4 rules, an alpha.2
application also the seven alpha.3 rules, and an alpha.1 application also the
alpha.2 rules, because the earlier changes are already in the version it runs. The plan says what it skipped:

```text
Source findings (rullst-upgrade-rules-v4): 0 must-change, 1 review
  Rules: introduced after 13.0.0-alpha.2, the Rullst version this project uses; earlier rules skipped: 100 (findings hidden: 3, by rule: V13-HTML-MARKUP-RETURN 2, V13-RENDER-PAGE-LANGUAGE 1); --all-rules applies every rule
```

A v12 application, or one whose version cannot be read (path dependencies
without a version and no `Cargo.lock`), gets every rule. `--all-rules`
applies every rule to a prerelease application too, for example to review the 12.x to 13 changes again. Project
preparations (`cargo rullst update`) always apply every rule, because their
must-change findings gate execution.

An application whose manifests already pin the target version (for example
right after switching to `=13.0.0-alpha.6` by hand, then running the
alpha.6 CLI) has skipped the rules of that version too: they were
introduced in it, not after it. Since the 13.0.0-rc.1 CLI the plan says so,
under the `Rules:` line:

```text
  WARNING: this project already uses 13.0.0-alpha.6, the target version, so the rules introduced in 13.0.0-alpha.6 and earlier did not run, and a plan without findings says nothing about them; to apply the rules introduced since the version you upgraded from, run `cargo rullst upgrade --dry-run --from <VERSION>` with that version (for example `--from 13.0.0-alpha.5`), or `--all-rules` for every rule
```

`--from <VERSION>` applies the rules introduced after that exact version
instead of after the project's, here the alpha.6 rules again:

```bash
cargo rullst upgrade --dry-run --from 13.0.0-alpha.5
```

The plan then names both versions (`Rules: introduced after
13.0.0-alpha.5, passed with --from (this project uses 13.0.0-alpha.6); …`)
and links the checklist for the `--from` version and those of every later
release up to the target, in reading order (since the 13.1.0-rc.2 CLI; earlier
CLIs link only the first one and the 13.0 to 13.1 one). `--from` cannot be newer
than the project's version, which would skip rules the project was never
checked against, and cannot be combined with `--all-rules`. It is refused
when the project's version cannot be read from its manifests or
`Cargo.lock`, because every rule applies then.

A rule that a later release widens keeps the release that introduced it, so
`--from` with the version a project upgraded from does not rerun it.
13.0.0-rc.1 widened five alpha.6 rules; an application upgraded from alpha.6
runs them with `--from 13.0.0-alpha.5`, as step 2 of the
[alpha.6 to rc.1 checklist](../migration-v13.md#upgrading-an-alpha6-application-to-rc1)
describes. Since the 13.0.0-rc.2 CLI, the warning for a project already on
13.0.0-rc.1 or later ends with this: "a rule keeps the release that
introduced it when a later release widens it, so the five alpha.6 rules that
13.0.0-rc.1 widened need `--from 13.0.0-alpha.5` or earlier".

### JSON plan fields

`--dry-run --json` keeps every `rullst.upgrade-plan.v1` key. Each element of
`source_findings` keeps `path`, `line`, `code` (the stable rule id), `severity`
(`BLOCKER` or `REVIEW`) and `message`, and adds:

| Key | Meaning |
| :--- | :--- |
| `kind` | `must-change` or `review` |
| `introduced_in` | The release that introduced the rule's change, such as `13.0.0-alpha.3` |
| `migration_row` | First-column title of the row in `migration-v13.md` |
| `migration_url` | The published table of the v13 migration guide |
| `note` | What this location needs beyond the rule's guidance, such as the POSIX form of a messaging schedule's cron literal (`V13-MESSAGING-CRON-POSIX`); `null` for most findings. The human plan prints it as `line N: …` under the finding (since the 13.0.0-alpha.6 CLI) |

The root object adds `finding_counts` (`must_change`, `review` and
`reviewed`, the review locations a `rullst-upgrade: reviewed` marker left
out), `unscanned_sources` (project-relative paths), `migration_guide` (the
checklist for the application's version: the alpha.2 one for alpha.2, the
alpha.3 one for alpha.3, the alpha.4 one for alpha.4, the alpha.5 one for
alpha.5, the alpha.6 one for alpha.6 and later 13.0 prereleases (since the
13.0.0-rc.1 CLI; the 13.0.0-alpha.6 CLI gives the alpha.5 one for alpha.5 and
later, earlier CLIs the alpha.4 one), otherwise the table), `migration_guides`
(that link and the checklists of the later releases up to the target) and
`rule_selection`: `current_version` (the application's Rullst version, or
`null` when it cannot be read), `from_version` (the `--from` version, or
`null`; since the 13.0.0-rc.1 CLI), `all_rules` (`--all-rules`, and always
`true` in project preparations), `skipped_rules` (rules introduced in or
before `from_version`, else `current_version`, that were not applied),
`hidden_findings` (the findings those rules would have added) and
`target_rules_skipped` (`true` when the project already uses the target
version and the plan printed the warning above; since the 13.0.0-rc.1
CLI). A consumer that ignores unknown keys reads the
plan as before; findings of skipped rules are absent from `source_findings`
and `finding_counts`.

## Fixing the findings

Each finding names its rule and the first-column title of its row in the
[v13 migration guide](../migration-v13.md#changes-from-the-published-1210-source),
which says what changed and how to adapt. Fix them by hand, or with your
editor's or terminal's AI assistant given the plan, the migration row and the
project's `AGENTS.md` (`cargo rullst generate:ai-context`); review every edit
it proposes. `cargo rullst ai upgrade`, which proposed such fixes in earlier
13.0 prereleases, was removed in 13.0.0-alpha.4.

A practical order:

1. `cargo rullst upgrade --dry-run` and read every finding with its migration row.
2. Fix findings that also compile against v12 (most review items and the
   `html!`, ORM and Nexus must-change items), then run the v12 tests.
3. `cargo rullst upgrade`. When a fix needs a v13 API (for example
   `rullst::FieldErrors` for a validation failure), run
   `cargo rullst upgrade --keep-on-failure`, fix the kept
   state, and finish with `cargo rullst upgrade` (no further version edits; it
   validates the result).
4. Run the application-owned gates below.

A `REVIEW` finding that you checked and decided to keep, such as a changelog
entry that names an old command or code that already bounds its input, can
carry a marker comment with the rule's code, in any comment syntax, after the
code on the finding's line or alone on the line directly above it:

```rust,ignore
// rullst-upgrade: reviewed V13-PAGE-BOUNDS: the extractor caps `page`
let posts = Post::query().paginate(page, 20).await?;
```

```yaml
- run: cargo rullst make:migration:auto # rullst-upgrade: reviewed V13-CLI-MIGRATION-AUTO-STATUS
```

Several codes can follow one marker (`V13-A, V13-B`), and words after the
codes are free text. The plan leaves the marked location out, still
reports the rule's other locations in the same file, and counts the marked
locations (`Reviewed: N review location(s) marked ...`, and
`finding_counts.reviewed` in JSON). A marker on a `MUST-CHANGE` finding has no
effect: that code does not build until it changes.

## Rehearsal on generated starters

A rehearsal generates starters with a published CLI, points their Rullst
dependencies at a checkout of the next version through `[patch.crates-io]`
(the registry requirements stay, so the upgrade edits them as it would for a
published release), runs `cargo rullst upgrade` with the newer CLI and then
each project's build, tests and Clippy.

### 13.0.0-alpha.2 to 13.0.0-alpha.3

The October 2026 rehearsal used the published `v13.0.0-alpha.2` Linux binary,
checked with `sha256sum -c cli-checksums-x86_64-unknown-linux-gnu.txt` from the
same release, and a CLI built from `main`; the projects built with Rust
1.99.0. Because `main` still carried the alpha.2 version, the rehearsal
exported it (`git archive`), set every package to `13.0.0-alpha.3` in that
copy, patched the projects to the copy and passed `--to 13.0.0-alpha.3`. The
published alpha.3 CLI targets its own version, so `--to` is not needed there.

```bash
./cargo-rullst-13.0.0-alpha.2-x86_64-unknown-linux-gnu rullst new a2-saas --default \
  --blueprint saas --database sqlite --skip-initial-migration
cargo build && cargo test            # on 13.0.0-alpha.2; commit Cargo.lock
# append [patch.crates-io] entries for every rullst package in Cargo.lock, commit
cargo rullst upgrade --dry-run --to 13.0.0-alpha.3
cargo rullst upgrade --to 13.0.0-alpha.3
# edit what the findings ask for, then
cargo build && cargo test && cargo clippy --all-targets -- -D warnings
```

Blank, Blank `--api`, SaaS and LMS starters built on alpha.2 without warnings,
and 3, 3, 7 and 11 tests passed. Against the alpha.3 candidate:

| Starter | Must-change | Review | `cargo rullst upgrade` | Manual edits | alpha.3 build, tests and Clippy |
| :--- | :--- | :--- | :--- | :--- | :--- |
| Blank | 0 | 0 | passed; changed only `Cargo.toml` and `Cargo.lock` | none | no warnings; 3 passed; clean |
| Blank `--api` | 0 | 1 (`V13-HOT-RELOAD-MACHINE-ENDPOINTS`) | passed; changed only `Cargo.toml` and `Cargo.lock` | none | no warnings; 3 passed; clean |
| SaaS | 0 | 4 (`V13-ORM-SKIP-MANAGED-COLUMNS`; `V13-REFERRER-NO-REFERRER` in two files, `V13-MAIL-FACADE-CONFIG`) | passed; changed only `Cargo.toml` and `Cargo.lock` | `#[orm(skip)]` to `#[orm(db_default)]` on `User::is_admin` and `User::session_epoch` | no warnings; 7 passed; clean |
| LMS | 0 | 6 (`V13-ORM-SKIP-MANAGED-COLUMNS`; `V13-LMS-RECORD-PROGRESS` in three files, `V13-REFERRER-NO-REFERRER`, `V13-MAIL-FACADE-CONFIG`) | passed; changed only `Cargo.toml` and `Cargo.lock` | the same `User` edit | no warnings; 11 passed; clean |

`V13-ORM-SKIP-MANAGED-COLUMNS` is the only finding about an alpha.3 change.
The other findings locate APIs whose behaviour changed between 12.x and
13.0.0-alpha.2, so they also appear on a new alpha.2 or alpha.3 starter and
need no edit in an application that already runs alpha.2. After the `User`
edit the SaaS and LMS dry runs report 3 and 5 findings, all of that kind.
The rehearsal's CLI applied every rule; the plan now skips the rules an
alpha.2 application already runs with (see [Rules by release](#rules-by-release)),
so its default dry run lists only `V13-ORM-SKIP-MANAGED-COLUMNS` for SaaS and
LMS and nothing for Blank and Blank `--api`, and `--all-rules` lists the
findings in the table.

An HTTP smoke test of each upgraded starter (`db:migrate`, then the server in
development) passed. In SaaS and LMS, registration stored `is_admin = 0` and
`session_epoch = 0` from the column defaults, "Sign out everywhere" raised the
epoch and the earlier cookie was refused, signing in again worked and the
loopback Nexus answered `200`. Blank and the JSON API answered `/` and
`/health`, and the API's bearer `POST /api/messages` returned `201` (`401`
without the token).

The same starters generated by the alpha.3 CLI differ from the alpha.2 ones
only in the `User` fields above, in the localized account mail and `APP_NAME`
of the password controller and `.env` and the checked reset-link lifetime of
`src/models/password_reset.rs` (the "Account mail language and product name"
and "Generated reset link lifetime" rows; existing projects keep their code)
and in the SaaS users migration, which imports through `rullst::db` instead of
`rullst_orm` (both compile). The
[alpha.2 to alpha.3 checklist](../migration-v13.md#upgrading-an-alpha2-application-to-alpha3)
turns this into steps for a real application.

Limits: SQLite only; the starters use none of the other APIs that alpha.3
removes or changes (Omni, `offline-sync`, default features, `Orm::transaction`,
mock Connect credentials), so their rules ran only in the catalog's unit
tests; no live mail, billing or OAuth provider was called.

### Earlier rehearsals: v12 to v13

`.github/rehearse-v12-upgrade.sh` is a manual helper (not a CI job) for the
v12 to v13 path; its header documents the arguments. In October 2026 it and
the published 12.3.0 binary upgraded Blank, Blog, SaaS and LMS starters of the
12.0.0, 12.1.2 and 12.3.0 CLIs to the 13.0.0-alpha.1 workspace with review
findings only (5 to 14 per starter, for example `V13-GITIGNORE-DATABASES`,
`V13-MODEL-ALL` and `V13-HEALTH-PROBES`) and no source edit, with one
exception: the 12.3 SaaS starter still names `LemonSqueezyProvider`, so
`cargo fix` failed and the project was restored until the Lemon Squeezy
branches of `src/controllers/billing_controller.rs` and the `BILLING_STORE_ID`
lines of `.env` and `.env.example` were removed, as `V13-CAPITAL-REMOVED`
describes (that edit also compiles on 12.3). Starters of the 12.0 CLI also
carry the [build files](../migration-v13.md#projects-generated-by-the-120-cli)
listed in the migration guide. Those counts predate the alpha.2 and alpha.3
rules and were not re-measured.

## v12 → v13 rule classification

Every row of the [v13 migration guide](../migration-v13.md#changes-from-the-published-1210-source)
is classified for `rullst-upgrade-rules-v4`:

- **(a) must-change**: a compile-breaking or API-shape change detectable in
  application source;
- **(b) review**: changed behaviour worth reviewing when the application uses
  the affected API, feature or configuration, which the rules locate;
- **(c) none**: no application impact, or not detectable in the application
  (CLI behaviour, generator output for new projects, opt-in features, fixes
  of inputs that previously failed).

A row with both a must-change and a review part has both classes. A row can
map to several rules and a rule to several rows; when a row changes in a
later release, update this table and the rule together. Unit tests of the
CLI check that every row of the guide is classified once, that every rule of
the catalog is listed on its row, and that this page states no row or rule
totals, which every new row or rule would change.

| Migration row | Class | Rules | Notes |
| :--- | :--- | :--- | :--- |
| Existing runtime APIs | (c) none | — | General statement; the session-schema migration is the next row |
| CLI pins in workflows | (b) review | `V13-WORKFLOW-CLI-PIN` | Literal `RULLST_CLI_VERSION` and `cargo-rullst` `--version` or `@` pins in `.github/workflows` YAML files that name another version than the target (a `RULLST_CLI_VERSION` of exactly the previous version is rewritten by the upgrade instead), applied on every upgrade regardless of the project's current release; introduced in 13.1.0 |
| `html!` values in `<script>`, `<style>` and `srcdoc` | (b) review | `V13-HTML-RAW-TEXT-INTERPOLATION` | `{…}` values inside an `html!` `<script>` or `<style>` body and dynamic `srcdoc` values that are not a `Markup` (or `RawHtml` in a raw-text body), which raise a `deprecated` warning; a `Markup` it cannot see through can carry the reviewed marker; introduced in 13.1.0 |
| Signed webhook bodies and the WAF | (b) review | `V13-SIGNED-WEBHOOK-WAF-BODY` | Each `csrf_signed_webhook_paths` entry of `Rullst.toml` that is neither in `waf_body_exempt_paths` nor named in a Rust file of the project that calls `signed_webhook`; the Apple callback of `make:oauth` is no webhook and is left out while `src/controllers/oauth/apple.rs` exists; introduced in 13.1.0 |
| Generated provider sign-in starts | (b) review | `V13-OAUTH-START-LIMITS` | The first `begin_login(..)` call of `src/controllers/oauth/mod.rs`, in the root and in each package, when the file declares `MAX_LIVE_CHALLENGES` and lacks a `.check_and_consume(..)` call or a `.remove(..)` call beside a `ChallengeId`; comments and strings never count; introduced in 13.1.0 |
| Generated credential limit per IPv6 /48 | (b) review | `V13-CREDENTIAL-NETWORK-LIMIT` | The `fn credential_rate_limit` of `src/controllers/auth_controller.rs`, in the root and in each package, when the file has fewer than two `.check_and_consume(..)` calls; comments and strings never count; introduced in 13.1.0 |
| Generated second sign-in step | (b) review | `V13-MFA-ATTEMPT-LIMIT`, `V13-MFA-STEP-UP-SHARE` | The first string literal of `src/controllers/mfa/challenge.rs`, in the root and in each package, that contains `SELECT attempts, expires_at FROM mfa_challenges`, which every CLI from 13.0.0-alpha.5 to 13.1.0-rc.1 wrote; the second rule: the first that contains `SET attempts = attempts + 1 WHERE user_id = ? AND attempts < ?`, which the CLI of 13.1.0-rc.2 wrote, in a file without `.bind(STEP_UP_ATTEMPTS)`, else the first with its `session_epoch = ? WHERE user_id = ? AND attempts < ?`, else the first that ends with its `SET attempts = attempts - 1 WHERE user_id = ? AND attempts > 0`; SQL wrapped over lines is found, and comments never count; introduced in 13.1.0 |
| Generated password-reset cooldown | (b) review | `V13-PASSWORD-RESET-COOLDOWN` | The first string literal of `src/models/password_reset.rs`, in the root and in each package, that contains `SELECT created_at FROM password_reset_tokens`; comments never count; introduced in 13.1.0 |
| Generated age declarations | (b) review | `V13-AGE-GATE-ACCOUNT-LIMIT` | The first `.assess(..)` call of `src/controllers/age_controller.rs`, in the root and in each package, when the file defines `with_age_gate` and has no `.check_and_consume(..)` call; introduced in 13.1.0 |
| SQLite advisory exception removed | (b) review | `V13-AUDIT-IGNORE-SQLITE-ADVISORY`, `V13-LIBSQLITE3-SYS-UPDATE` | `V13-AUDIT-IGNORE-SQLITE-ADVISORY`: each line outside a comment that names `RUSTSEC-2026-0459` and `ignore` in `.github/workflows` YAML files, a root `Makefile`, `justfile` or shell script, and each line outside a comment that names it in `deny.toml` or `.cargo/audit.toml`; `V13-LIBSQLITE3-SYS-UPDATE`: each `libsqlite3-sys` package below 0.39 in the root `Cargo.lock` (at its `name` line), and each manifest requirement that admits no version from 0.39 on (`0.38`, `<0.39`, `>=0.30, <=0.38.9`); introduced in 13.1.0 |
| `#[memoize]` keeps `unsafe` and `where` | (c) none | — | Very rare; the compiler reports each such call and function at its place. |
| Queue worker shutdown | (b) review | `V13-WORKER-HANDLE-DROPPED` | A `let` whose pattern is `_` or a name starting with `_` and whose value calls `start_workers`, and a `?` after `.shutdown().await` on a name that the file binds to `start_workers(..)`, a worker's `run()` or a `WorkerHandle`, or on a receiver whose name contains `worker` (with a note); introduced in 13.1.0 |
| Graceful shutdown signals | (b) review | `V13-SHUTDOWN-CTRL-C-ONLY` | Each `run_with_shutdown(..)` call of a file whose tokens, macro bodies included, name `ctrl_c` and none of `shutdown_signal`, `terminate` or `SIGTERM`; introduced in 13.1.0 |
| AI guardrail images | (b) review | `V13-AI-GUARDRAIL-IMAGES` | The first line of each Rust file that names `AiClient`, `AiGuardrails`, `StatefulChat`, `StreamingAiClient`, `RagPipeline` or a built-in provider (`OpenAiProvider`, `AnthropicProvider`, `GeminiProvider`, `OpenAiCompatibleProvider`); the HTML text it may pass cannot be located; introduced in 13.1.0 |
| AI truncated replies | (b) review | `V13-AI-TRUNCATED-REPLIES` | The first line of each Rust file that names `OpenAiCompatibleProvider` or calls `AiClient::auto`; introduced in 13.1.0 |
| SMTP and SES mocks | (b) review | `V13-MAIL-MOCK-CHECKS` | The first line of each Rust file that names `SmtpDriver` or `AwsSesDriver` or passes `"MAIL_DRIVER"` with `smtp`, `ses` or `aws_ses`; each such `MAIL_DRIVER` line of a root `.env` or `.env.*` file, and the `driver` of `[mail]` or `[mailer]` in `Rullst.toml`; whether the mock is selected depends on credentials it does not read; introduced in 13.1.0 |
| Studio and Nexus local access errors | (b) review | `V13-LOCAL-ACCESS-ERRORS` | Each `LocalAccessRequiresDebugBuild` in a Rust file that does not name `LocalAccessRequiresDevelopmentEnvironment`; introduced in 13.1.0 |
| Account/session registry | (b) review | `V13-AUTH-RECOVERY-MIGRATE` |  |
| Server-side login sessions | (b) review | `V13-AUTH-SESSION-REGISTRY`, `V13-AUTH-SESSION-EPOCH-CALLS` | `make_login_cookie_with_epoch` and `decrypt_session_claims` calls (not `use` lines) outside test code, in any file of the package (until the 13.0.0-rc.1 CLI, only in the files that `cargo rullst auth`, the SaaS starter, `make:mfa` and `make:oauth` generated before 13.0.0-alpha.6, so a renamed file went unreported), at every location: `V13-AUTH-SESSION-REGISTRY` while no manifest enables an `auth-session-registry-*` (or `rullst-auth` `session-registry-*`) feature, opt-in (the checklist lists the files to change, and no command rewrites them), introduced in 13.0.0-alpha.6; `V13-AUTH-SESSION-EPOCH-CALLS` once a manifest enables one, because the registry's middleware refuses the epoch cookies those calls read or issue, introduced in 13.0.0-rc.1 |
| Private object storage | (c) none | — | Opt-in `storage-s3` candidate |
| R2 public URLs | (b) review | `V13-R2-PUBLIC-URL` |  |
| Tenant local storage | (c) none | — | Only a tenant directory below a regular file changes the error; not located |
| Distributed tracing | (b) review | `V13-OTLP-ENVIRONMENT` |  |
| Core queue | (b) review | `V13-QUEUE-SEMANTICS` | Unindexed 12.x Redis failures are not located |
| Core scheduler, cache and realtime | (b) review | `V13-PRESENCE-COUNTING` | The `TenantCache` key encoding is not located |
| Core memory cache sweeps | (c) none | — | Internal sweep cadence; reads unchanged |
| Studio queue monitor | (b) review | `V13-QUEUE-DRIVER-PREVIEWS` |  |
| Studio API playground | (c) none | — | Since 13.0.0-alpha.6 `with_openapi` takes any utoipa version's document, so the utoipa 6 requirement that this row's must-change rule reported until alpha.5 is gone; the Studio OpenAPI documents row has the rule for what remains |
| Studio local access and table view | (b) review | `V13-STUDIO-TABLE-VALUES` |  |
| LMS blueprint | (c) none | — | Generator output; existing applications keep their code |
| Consumer generators | (c) none | — | Generator commands |
| `html!` event handlers | (a) must-change | `V13-HTML-DYNAMIC-EVENT-HANDLER`, `V13-HTML-DYNAMIC-ALPINE-DIRECTIVE` | Dynamic `x-*` (also `data-x-*`) values at every location (`V13-HTML-DYNAMIC-ALPINE-DIRECTIVE`, 13.0.0-alpha.5) |
| `html!` returns `Markup` | (a) must-change | `V13-HTML-MARKUP-RETURN`, `V13-HTML-RAW-MARKUP`, `V13-STUDIO-LAYOUT-STRING` | Located in function signatures and `RawHtml` calls, including `html!` bodies; a `String` collected from `html!` output, an `#[island]` call or `Live::mount` output is reported where `RawHtml` wraps it; Studio's `data_browser::studio_layout`, which still takes and returns a `String`, is reported where it receives `html!` output or an `html!` body interpolates its page |
| Core request validation | (b) review | `V13-VALIDATION-STATUS` |  |
| Core feature flags and scheduler | (b) review | `V13-SCHEDULER-WEEKDAYS` | A/B splits: the two feature-flag rules below; the bucket reassignment depends on flag configuration and is not located |
| Memory feature-flag splits | (b) review | `V13-MEMORY-FEATURE-SPLITS` |  |
| Database feature-flag splits | (b) review | `V13-DB-FEATURE-SPLITS` |  |
| Security headers | (b) review | `V13-REFERRER-NO-REFERRER` |  |
| Core WAF signatures | (c) none | — | Only requests that previously failed with 403 change |
| Core security header precedence | (c) none | — | Explicit header values in handlers and inner layers are not located |
| AI provider streaming and stop reasons | (b) review | `V13-AI-GEMINI-STOP-REASONS` |  |
| AI image-beacon guardrail | (c) none | — | Guardrail hardening without an application API change |
| AI RAG tenant tags | (b) review | `V13-AI-RAG-TENANT-TAGS` |  |
| Anthropic provider output | (b) review | `V13-AI-ANTHROPIC-OUTPUT` |  |
| OpenAI provider output | (b) review | `V13-AI-OPENAI-OUTPUT` |  |
| Ollama host | (c) none | — | Only values that previously failed change meaning |
| AI chat memory keys on MySQL/MariaDB | (b) review | `V13-AI-CHAT-MEMORY-KEYS` | The database backend is not located |
| Core CSRF on HEAD | (c) none | — | HEAD previously failed with 500 |
| Hot-reload machine endpoints | (b) review | `V13-HOT-RELOAD-MACHINE-ENDPOINTS` |  |
| Core JSON PII masking | (b) review | `V13-PII-MASKING` |  |
| Core PII masking of range responses | (b) review | `V13-PII-MASKING` |  |
| Security DLP, RASP and honeypot | (b) review | `V13-SECURITY-DLP-HONEYPOT` |  |
| Security audit log lines | (b) review | `V13-SECURITY-AUDIT-LOG-LINES` |  |
| Connect generic OIDC | (b) review | `V13-OIDC-OPTIONAL-NAME` |  |
| Age assurance | (c) none | — | Opt-in APIs and generator |
| Optional consent and export | (c) none | — | Opt-in generator |
| Project context | (c) none | — | CLI generator |
| Typed API generation | (c) none | — | Opt-in CLI profile |
| CLI generator output | (b) review | `V13-TS-CLIENT-REGENERATE` | Other generator changes affect new output only |
| CLI generator robustness | (b) review | `V13-TS-CLIENT-REGENERATE`, `V13-GITIGNORE-DATABASES` | Other generator changes affect new output only |
| ORM database-managed columns | (b) review | `V13-ORM-SKIP-MANAGED-COLUMNS` | Reports each `#[orm(skip)]` field that the model's `FromRow` reads (no `#[sqlx(skip)]` or `#[sqlx(default)]`, no `custom_from_row` or struct-level `#[sqlx(default)]`), such as the alpha.2 starters' `is_admin`/`session_epoch` |
| SQLite WAL journal | (b) review | `V13-SQLITE-WAL-AVAILABLE` | Informational, once per project: `Rullst.toml`'s `[database] url` line when it is a SQLite URL, or else a SQLite `DATABASE_URL` line of `.env` or `.env.example`, when `[database]` has no `sqlite_journal_mode`; opt-in key that new SQLite projects set, so existing ones keep their journal; introduced in 13.0.0-alpha.6 |
| ORM dirty tracking | (c) none | — | The `RowSnapshot` field was opt-in until 13.0.0-alpha.6; a model with neither it nor `full_row_save` is reported under ORM explicit save mode |
| ORM partial updates | (b) review | `V13-ORM-PARTIAL-UPDATE` |  |
| ORM derive checks | (a) must-change | `V13-ORM-BELONGS-TO-KEY`, `V13-ORM-IGNORED-RELATION-KEY`, `V13-ORM-SEARCHABLE-TABLE` |  |
| ORM queries and cache | (b) review | `V13-ORM-SQLX-JSON-SERIALIZE`, `V13-ORM-QUERY-CACHE-KEY` | Count, chunk-order and stream changes are not located |
| ORM query-cache index | (b) review | `V13-ORM-CACHE-PREFIX` |  |
| ORM Redis model hashes | (b) review | `V13-ORM-REDIS-HASHES` |  |
| ORM outbox keys on MySQL/MariaDB | (b) review | `V13-OUTBOX-MYSQL-KEYS` | The database backend is not located |
| ORM audit payloads on MySQL/MariaDB | (b) review | `V13-ORM-AUDIT-PAYLOADS` | Auditable models and audit-table setup; the database backend is not located |
| Turso migrations | (b) review | `V13-TURSO-ROLLBACK-DRIFT` |  |
| Schema table names on PostgreSQL | (b) review | `V13-SCHEMA-PG-TABLE-CASE` |  |
| Legacy `SecretString` ciphertext | (c) none | — | Older values become readable; no source change |
| `SecretString` client input | (b) review | `V13-SECRET-STRING-CLIENT-INPUT` |  |
| ORM protected values and `SecretString` serialization | (b) review | `V13-ORM-PROTECTED-VALUES` | Encrypted and masked model fields, and `SecretString` fields of serialized structs and models |
| Offline Redis mock | (b) review | `V13-REDIS-MOCK-TIE-ORDER` |  |
| SQLite DSN paths | (c) none | — | Only stray files of earlier versions |
| Auto-healing diagnostics | (b) review | `V13-AUTO-HEALING-DIAGNOSTICS` |  |
| ORM migrations | (c) none | — | Existing migrations keep their behaviour; `db:seed` refusing pending migrations is command behaviour |
| ORM transactional migrations and the pool | (c) none | — | `within_transaction()` is a v13 API, so v12 migrations are unaffected |
| ORM instance mutations | (b) review | `V13-ORM-MISSING-ROW` | Plain `delete()` calls are not located |
| ORM encryption key settings | (c) none | — | Only `.env` entries that the process environment lacks change; `.env` is not read |
| ORM constraint errors | (b) review | `V13-ORM-CONSTRAINT-ERRORS` | Code that matches `DatabaseError` |
| ORM transaction errors | (b) review | `V13-ORM-TRANSACTION-ERRORS` | `Orm::transaction` calls in files that mention `DatabaseError`; `cargo check` reports closure error types without `From<rullst_orm::Error>` |
| ORM query values | (c) none | — | Only exhaustive `match`es on `RullstValue` break, and `cargo check` reports them |
| ORM date/time columns | (b) review | `V13-TEXT-TIMESTAMPS` | `String` `created_at`/`updated_at` fields of SQLx models; whether the table's migration calls `timestamps()` is not checked |
| Schema builder constraints | (c) none | — | Only `Column` struct literals break, and `cargo check` reports them |
| ORM sandbox tests | (a) must-change | `V13-ORM-SANDBOX-TEST` | Flags every sandbox test as review; `cargo check` reports the signatures that no longer compile |
| ORM model SQLx options | (a) must-change | `V13-ORM-SQLX-STRUCT-OPTION` |  |
| ORM trashed scopes | (b) review | `V13-ORM-ONLY-TRASHED` |  |
| ORM bulk soft deletes | (b) review | `V13-ORM-TRASHED-DELETE-ALL` |  |
| ORM joined scopes | (b) review | `V13-ORM-SQL-TEXT` |  |
| ORM chunk bounds | (b) review | `V13-ORM-CHUNK-BOUNDS` |  |
| ORM eager pivot order | (c) none | — | The order was unspecified before |
| PersonalData reports | (b) review | `V13-PERSONAL-DATA-REPORT` |  |
| Nexus derive | (a) must-change | `V13-NEXUS-PRIMARY-KEY`, `V13-NEXUS-FIELD-KIND-NUMBER` | The field-kind rule is a review |
| Nexus composite keys | (c) none | — | Opt-in composite keys; only `RegistryEntry` struct literals break, and `cargo check` reports them |
| Nexus dates and times | (c) none | — | Derived field kinds change without a source edit; comparisons with `FieldKind::DateTime` are not located |
| Nexus access in the starters | (c) none | — | Generator output; alpha.2 `#[orm(skip)]` fields are reported under ORM database-managed columns |
| Nexus credentials | (b) review | `V13-NEXUS-DOTENV` |  |
| Nexus panel | (a) must-change | `V13-NEXUS-FIELD-KIND-MATCH` | Other panel changes are runtime behaviour without an application API |
| CLI migration catalog | (c) none | — | CLI |
| CLI `upgrade` downgrades | (c) none | — | CLI |
| CLI Foundry service environment | (b) review | `V13-FOUNDRY-SERVICE` |  |
| CLI Foundry build artifact | (b) review | `V13-FOUNDRY-SERVICE` |  |
| CLI generators | (b) review | `V13-MFA-CLIENT-SECRET` | Other changes affect new generator output only |
| CLI operations | (b) review | `V13-FOUNDRY-SERVICE` | Script exit statuses are not located |
| CLI diagnostics and side effects | (c) none | — | CLI |
| CLI home screen | (c) none | — | CLI |
| CLI security audit | (c) none | — | CLI |
| CLI dashboard audit | (c) none | — | CLI |
| Core deferrable jobs | (c) none | — | Opt-in APIs |
| Core scheduler time zones | (c) none | — | Opt-in `scheduler-tz` feature |
| Dash N+1 warning | (c) none | — | CLI |
| CLI security report | (c) none | — | CLI |
| Generated security tests | (c) none | — | Generator output for new projects |
| Blank JSON API starter | (c) none | — | Generator output; existing API projects keep their behaviour |
| CLI audit lockfile | (c) none | — | CLI |
| RASP shell signatures | (c) none | — | Request matching; not detectable in source |
| CLI footprint report | (c) none | — | New CLI command; renamed `green` in alpha.4 (CLI `ai` removed, `footprint` renamed `green` row) and `footprint` again in alpha.5 (CLI `green` renamed `footprint` row) |
| CLI `dev`/`dash` shutdown | (c) none | — | CLI |
| CLI `dev --ts-sync` | (c) none | — | CLI |
| CLI `dash` live metrics | (c) none | — | CLI |
| Core development telemetry | (b) review | `V13-DEV-TELEMETRY-ROUTE` |  |
| Core development error console | (c) none | — | Development-only page; `handle_autofix` callers are not located |
| CLI `ai fix` and `ai review` | (c) none | — | Added and removed within the 13.0 prereleases |
| CLI project updates on SELinux | (c) none | — | CLI |
| CLI `pkg` in a virtual workspace | (c) none | — | CLI |
| CLI `new` repository | (c) none | — | CLI |
| CLI generated `validator` dependency | (c) none | — | Generator output; `cargo check` reports a missing `validator` dependency |
| CLI `make:model` imports | (c) none | — | Generator output for new models |
| CLI `dockerize` and `generate:buildah` | (c) none | — | Affected generated files are not distinguishable |
| CLI errors and exit codes | (c) none | — | CLI output and scripts |
| CLI `doctor` | (c) none | — | CLI |
| CLI output additions | (c) none | — | CLI |
| SaaS plan gates | (c) none | — | Opt-in generated module |
| Capital providers and NFS-e removed | (b) review | `V13-CAPITAL-REMOVED` | Compile-breaking; reported for review because a name such as `FiscalError` can also be an application type; also locates `BILLING_PROVIDER=lemonsqueezy` and `BILLING_STORE_ID` in `.env` and `.env.example` |
| Capital quota keys on MySQL/MariaDB | (b) review | `V13-CAPITAL-QUOTA-KEYS` | `SqlQuotaStore`/`SqlQuotaBackend`; the database backend is not located |
| Capital zero tier limit | (b) review | `V13-CAPITAL-ZERO-TIER` |  |
| Capital provider subscription IDs | (c) none | — | Rejects dot-only identifiers before a request |
| Capital invoice amounts | (c) none | — | Only amounts below one minor unit change |
| Messaging outbox relay key | (b) review | `V13-OUTBOX-RELAY-KEY` |  |
| Messaging encrypted SQLite startup | (c) none | — | Correct keyrings are unaffected |
| Messaging Redis Streams candidate | (c) none | — | No 12.x release contains the adapter |
| Mail providers removed | (b) review | `V13-MAIL-REMOVED` | Compile-breaking; also locates removed `MAIL_DRIVER` values and settings in Rust strings, `.env`, `.env.example` and `Rullst.toml` |
| Mail driver default | (b) review | `V13-MAIL-FACADE-CONFIG` |  |
| Mail sender | (b) review | `V13-MAIL-FACADE-CONFIG` |  |
| Mail attachment inspection | (b) review | `V13-MAIL-ATTACHMENT-INSPECTION` |  |
| Mail link checks | (c) none | — | Depends on message content |
| Mail facade settings | (b) review | `V13-MAIL-FACADE-CONFIG` |  |
| Mail queued attachments | (b) review | `V13-MAIL-QUEUED-ATTACHMENTS` | `Mail::init_queue`, `Mail::enqueue`/`enqueue_for_tenant` and `register_mail_handler` |
| Mail SES addresses | (c) none | — | Requests SES rejected now succeed |
| Mail Resend scheduling | (b) review | `V13-MAIL-RESEND-SCHEDULE` |  |
| Mail tracking recipient | (b) review | `V13-MAIL-TRACKING-RECIPIENT` |  |
| Mail plain-text fallback | (b) review | `V13-MAIL-TEXT-FALLBACK` |  |
| Labs runner | (a) must-change | `V13-LABS-RUNNER-REMOVED` |  |
| Education candidates | (c) none | — | New v13 packages, first published in 13.0.0-alpha.1 |
| Labs package | (c) none | — | New package in the release inventory |
| Media S3 storage | (c) none | — | New opt-in feature of a package first published in 13.0.0-alpha.1 |
| Generated billing settings | (b) review | `V13-BILLING-PROJECT-SETTINGS` |  |
| Application templates | (c) none | — | Generator output |
| Starter migrations | (b) review | `V13-SQLITE-ONLY-SEED-TIME` |  |
| ERP starter access | (b) review | `V13-ERP-DASHBOARD-ACCESS` |  |
| LMS lesson progress | (b) review | `V13-LMS-PROGRESS-KEY` |  |
| LMS concurrent progress saves | (b) review | `V13-LMS-RECORD-PROGRESS` | A `record_progress` function that uses `lesson_progress_events` and whose first SQL write is not the event insert; calls and routes that only name it are not reported |
| LMS lesson media in Nexus | (b) review | `V13-LMS-MEDIA-KINDS` |  |
| Blog robots and sitemap | (b) review | `V13-BLOG-ROBOTS-SITEMAP` |  |
| Generated login and registration | (b) review | `V13-CREDENTIAL-RATE-LIMIT` | `hash_password`/`hash_password_async` calls outside `run_password_work` in a function without a semaphore permit, in a file whose code does not name `credential_rate_limit` (comments and strings do not count); migrations, seeds, `src/bin`, tests, benches, examples and test functions are not reported. A call of the application's own `hash_password` (through `crate`, `self`, `super`, or a module or function the file imports from them or declares) is not reported when the package defines that function with its hashing under `run_password_work` or a semaphore permit (since 13.0.0-alpha.6); mark a limit the rule does not follow with `rullst-upgrade: reviewed V13-CREDENTIAL-RATE-LIMIT: <reason>` |
| SaaS user JSON | (b) review | `V13-PASSWORD-HASH-HIDDEN` |  |
| Registration timestamps | (b) review | `V13-EMPTY-TIMESTAMPS` |  |
| Billing row timestamps | (b) review | `V13-EMPTY-TIMESTAMPS` |  |
| Registration lengths | (b) review | `V13-UTF16-LENGTHS` |  |
| Revocable login sessions | (c) none | — | Additive APIs and generator output |
| Password change and reset | (c) none | — | Additive APIs and generator output |
| VPS deploy proxy | (b) review | `V13-VPS-DEPLOY-PROXY` |  |
| Blank database status | (b) review | `V13-MODEL-ALL` |  |
| Portfolio profile | (b) review | `V13-PORTFOLIO-PROFILE` |  |
| Blog and Portfolio pages | (b) review | `V13-PAGE-CSP-NONCE` |  |
| Generated linker configuration | (b) review | `V13-LINKER-CONFIG` |  |
| Build files from the 12.0 CLI | (b) review | `V13-MSVC-FASTLINK`, `V13-CARGO-LOCK-IGNORED`, `V13-DOCKER-UNLOCKED-BUILD` | Projects generated by the 12.0 CLI |
| ERP orders and stock | (b) review | `V13-ERP-STORE-ORDER` |  |
| Blog and ERP reads | (b) review | `V13-MODEL-ALL` |  |
| Blog and ERP page bounds | (b) review | `V13-PAGE-BOUNDS` |  |
| Docker build context | (b) review | `V13-DOCKER-CONTEXT` |  |
| Kubernetes Ingress | (b) review | `V13-K8S-INGRESS-TLS` |  |
| Starter health probes | (b) review | `V13-HEALTH-PROBES` |  |
| Health probes without the framework version | (a) must-change, (b) review | `V13-HEALTH-PROBE-VERSION-FIELD`, `V13-HEALTH-FRAMEWORK-VERSION` | Must-change: `.version` read in a file that names `HealthProbeResponse` or `ReadinessProbeResponse`, and a `HealthProbeResponse { .. }` literal. Review: a string `"version"` in a Rust file whose text has `"/health` or `"/ready` (such as `body["version"]` in a probe test), and a script, workflow, Makefile or justfile line that names `/health` or `/ready` and reads `.version`, `"version"` or `'version'`; a read spread over several lines is not located; at every location; introduced in 13.0.0-alpha.6 |
| Kubernetes and Buildah names | (b) review | `V13-K8S-NAMES` |  |
| Pre-compressed static assets | (c) none | — | CLI |
| Static asset caching | (c) none | — | Runtime default; not detectable in source |
| Generated release profile | (c) none | — | Generator output for new projects |
| Generated container runtime | (c) none | — | Generator output for new projects |
| Interactive `new --api` | (c) none | — | CLI |
| CLI `new` wizard | (c) none | — | CLI |
| Minimal default features | (b) review | `V13-RULLST-DEFAULT-FEATURES`, `V13-ORM-DEFAULT-FEATURES` | Reports `rullst` and `rullst-orm` dependencies that keep their defaults and select no driver |
| Generated `rullst-orm` dependency | (c) none | — | Generator output; such a dependency is reported under Minimal default features |
| ORM adapter aggregate features | (a) must-change | `V13-POLYGLOT-FEATURE` | Dependency `features` and `[features]` entries such as `"rullst/orm-polyglot"` |
| Omni and offline sync removed | (a) must-change, (b) review | `V13-OFFLINE-SYNC-REMOVED`, `V13-OMNI-REMOVED` | The feature in dependency `features` and `[features]` entries; the shell's `omni-app/tauri.conf.json` or `omni-app/src/lib.rs`, and `cargo rullst omni`/`make:omni` in workflows, root scripts, Makefile and justfile |
| Starter page language | (b) review | `V13-RENDER-PAGE-LANGUAGE` |  |
| Repository examples | (c) none | — | Repository examples, not applications |
| Windows paths in CLI and console output | (c) none | — | CLI output |
| Consumer scaffolds under symlinked directories | (c) none | — | CLI |
| Core HSTS default | (c) none | — | Runtime default; not detectable in source |
| Artisan and `.env` | (c) none | — | `std::env::var` calls in migrations and seeders are not located |
| Core WAF in development | (c) none | — | Development-only behaviour |
| CSRF token on static-looking paths | (c) none | — | Only requests that previously received no token change |
| Multipart CSRF refusal | (c) none | — | Only the refusal text changes; tests that compare it are not located |
| Secure cookies over HTTPS | (c) none | — | Runtime behaviour; not detectable in source |
| CSRF cookie on cacheable responses | (c) none | — | `Cache-Control` values set by handlers are not located |
| CSRF static files by path | (b) review | `V13-CSRF-STATIC-PREFIXES` | `.nest_service("/path", ..)` and `.route_service("/path", ..)` with a literal path that `csrf_static_prefixes` and `csrf_static_paths` do not cover (since the 13.0.0-rc.2 CLI those of the project's `Rullst.toml`, read as `Server` reads them, with Core's defaults for a missing key or file; a `Rullst.toml` that `Server` refuses keeps the defaults and each finding says why; a `nest_service` is covered only below a prefix, and a path is compared as written, without the prefix of an enclosing `.nest(..)`), in a file that names `ServeDir` or `ServeFile`, and, since the 13.0.0-rc.1 CLI, `GET` routes at such a literal path that serve files: `.route("/path", get_service(..))` whose service names `ServeDir` or `ServeFile`, and `.route("/path", get(..))` or a `routes!` `get("/path" => ..)` whose path ends in an extension that 13.0.0-alpha.5 treated as static (`.txt`, `.xml`, `.ico`, `.json`, `.css`, `.js`, `.png`, `.jpg`, `.jpeg`, `.svg`, `.webp`, `.wasm`), outside test code, at every location; dynamic pages that now get a token need no change and are not located; introduced in 13.0.0-alpha.6 |
| CSRF token masked per response | (b) review | `V13-CSRF-COOKIE-IN-PAGE`, `V13-CSRF-TOKEN-COMPARED` | the string `"rullst_csrf"` or `"rullst_csrf="`, which reads the cookie by name (the `.strip_prefix("rullst_csrf=")` of the `get_csrf_token` helper generated before 13.0.0-alpha.6, and, since the 13.0.0-rc.1 CLI, an application's own `cookie(headers, "rullst_csrf")`, `jar.get("rullst_csrf")`, `c.name() == "rullst_csrf"` or a constant holding the name; a string that only contains the name, such as `format!("rullst_csrf={token}")`, is not a read), outside test code (a `tests` directory, `tests.rs`, `*_tests.rs`, `*_test.rs`, and `#[cfg(test)]` modules and test functions of other files) in a file that does not call `mask_csrf_token`, at every location; `V13-CSRF-TOKEN-COMPARED`, in code and tests: an `==`, `assert_eq!`, `debug_assert_eq!`, `.eq(..)` or `.ct_eq(..)` whose operands are a cookie value (an identifier containing `cookie`, or the literal `rullst_csrf=`) and another token (`token` or `csrf` without `cookie`), and a `.contains(..)` of a cookie value on something else that `!` does not negate, where the operands or the file name CSRF, at every location; and, in JavaScript, TypeScript and Python files that mention CSRF (`.js`, `.mjs`, `.cjs`, `.jsx`, `.ts`, `.mts`, `.cts`, `.tsx` and `.py`, such as browser and smoke tests, up to five directories deep, outside `target`, `node_modules`, `vendor`, `dist`, `.git`, `.rullst` and Python virtual environments, minified `.min.*` files excluded), a line that expects a cookie value and a token to be equal: an `==` or `===` between them, a `!=` or `!==` in the condition of an `if`, an equality assertion (`assert.equal`, `assert.strictEqual`, `assert.deepEqual`, `expect(..).toBe`, `toEqual`, `toStrictEqual` or `toHaveValue` without `.not`, `assertEqual`), or a check that something other than a cookie contains the cookie's value (`.includes(..)`, `toContain`, `assertIn`, Python's `in`); a name assigned from a cookie read counts as the cookie, and sending the cookie's value as `_token` or `X-CSRF-Token` is not reported; multi-line `if` conditions (including Python backslash continuations) and local helper functions that compare or check containment of two parameters are tracked; length checks (`32`) are not located; introduced in 13.0.0-alpha.6 |
| Compressed pages in the generated Caddyfile | (b) review | `V13-DEPLOY-CADDY-ENCODE` | A root `Caddyfile` with `reverse_proxy app:3000` and no `encode` line, reported at the proxy line; introduced in 13.0.0-alpha.6 |
| Connect mock credentials | (c) none | — | Credentials come from configuration and are not located |
| Connect mock authorization URL | (c) none | — | Mock mode only |
| Account mail language and product name | (c) none | — | Generator output; existing projects keep their code |
| Production log defaults | (c) none | — | Runtime defaults; not detectable in source |
| Security baseline in development | (b) review | `V13-ROUTER-BASELINE-LAYERS` | `.layer(..)` and `.route_layer(..)` calls whose argument names `csrf_middleware` or `headers_middleware`, at every location; the development requests that now need the CSRF token are not located; introduced in 13.0.0-alpha.6 |
| Access log writer | (c) none | — | Runtime behaviour; not detectable in source |
| Core CSP without a nonce outside HTML | (c) none | — | Runtime behaviour; the `Content-Type` of a response is not located |
| Connect GitHub email | (b) review | `V13-CONNECT-GITHUB-EMAIL` | `GithubProvider` and `Connect::driver("github", ...)` |
| Account mail link lifetime | (c) none | — | Only reset lifetimes that previously failed change; the link wording is not located |
| Generated reset link lifetime | (c) none | — | Generator output; existing projects keep their code |
| CLI deploy targets removed | (b) review | `V13-DEPLOY-TARGETS-REMOVED`, `V13-DEPLOY-CADDY-HEALTH` | `fly.toml`, `render.yaml`, `railway.json`, `railway.toml`, and `deploy --platform fly\|railway\|render` in workflows, root scripts, Makefile and justfile; introduced in 13.0.0-alpha.4; a root `Caddyfile` with `reverse_proxy app:3000` but without a `health_uri` or `lb_try_duration` line (`V13-DEPLOY-CADDY-HEALTH`, 13.0.0-alpha.5) |
| SQLite database in the deployed image | (b) review | `V13-DEPLOY-SQLITE-URL` | A root `Dockerfile` without `DATABASE_URL` in a project whose `Rullst.toml` `[database] url` (or, without one, `.env.example` `DATABASE_URL`) is SQLite, the check `cargo rullst deploy` warns with, reported at the last `FROM`; introduced in 13.0.0-alpha.4, rule since 13.0.0-alpha.5 |
| CLI Foundry, Nix, Buildah and gRPC generators removed | (b) review | `V13-DEPLOY-GENERATORS-REMOVED` | `Foundry.toml`, a `nixify` `flake.nix`, `build_buildah.sh`, `src/grpc/mod.rs`, and the removed commands in workflows, root scripts, Makefile and justfile; introduced in 13.0.0-alpha.4 |
| CLI self-update removed | (b) review | `V13-CLI-SELF-UPDATE-REMOVED` | `rullst update check\|verify\|stage\|install`, or `update guided` with `--scope`/`--root`, in workflows, root scripts, Makefile and justfile; introduced in 13.0.0-alpha.4 |
| CLI `ai` removed, `footprint` renamed `green` | (b) review | `V13-CLI-AI-REMOVED` | `rullst ai` or `rullst footprint` in workflows, root scripts, Makefile and justfile; introduced in 13.0.0-alpha.4 |
| CLI `green` renamed `footprint` | (b) review | `V13-CLI-GREEN-RENAMED` | `cargo rullst green`, `rullst green` or `rullst.green.v1` in CI workflows and configuration, scripts, Dockerfiles and Containerfiles, Makefiles, justfiles and documentation (Markdown and other text formats), up to four directories deep, Rust sources and build output excluded; the first unmarked line per file; introduced in 13.0.0-alpha.5 |
| Core error console assistant panel | (c) none | — | Development-only page; `handle_autofix` response readers are not located; introduced in 13.0.0-alpha.4 |
| CLI starters moved to the examples | (b) review | `V13-CLI-BLUEPRINTS-REMOVED` | Workflows, root scripts, Makefile and justfile that pass `--blueprint lms\|blog\|portfolio\|erp` (also `=value`, quoted or on a continuation line); applications generated from the removed starters keep their code; introduced in 13.0.0-alpha.4, rule since 13.0.0-alpha.5 |
| ORM derive dependencies | (c) none | — | Fix of code that previously failed to compile; a `tracing` or `tokio` dependency kept for the derive still works; introduced in 13.0.0-alpha.4 |
| ORM `FromRow` and SQLx macros | (a) must-change | `V13-ORM-FROM-ROW`, `V13-SQLX-MACROS` | Models deriving `FromRow` beside `Orm` (any path, separate derive attributes included) unless `#[orm(custom_from_row)]`; SQLx derives on other structs and enums and `sqlx::…::query!`-family macros when no manifest enables SQLx's `derive`/`macros` (or its default features); introduced in 13.0.0-alpha.4 |
| Nexus AI assistant feature | (b) review | `V13-NEXUS-AI-FEATURE` | A `rullst` dependency with `nexus`/`nexus-tz` but not `nexus-ai`, or `rullst-nexus` without default features and without `ai`; introduced in 13.0.0-alpha.4 |
| Generated starter dependencies | (c) none | — | Generator output for new projects; an unused `tracing-subscriber` in an existing project keeps working; introduced in 13.0.0-alpha.4 |
| TLS crypto provider | (b) review | `V13-SQLX-TLS-RING`, `V13-SQLX-TLS-NATIVE-ROOTS` | A `sqlx` dependency (any manifest of the workspace, `[workspace.dependencies]` included) or a `[features]` entry that enables `tls-rustls`, `tls-rustls-ring` or `tls-rustls-ring-webpki`, reported once per manifest; `tls-rustls-ring-native-roots` is a separate review (`V13-SQLX-TLS-NATIVE-ROOTS`, 13.0.0-alpha.5, also once per manifest), because SQLx 0.9 has no aws-lc-rs feature with native roots and `tls-rustls-aws-lc-rs` trusts the bundled WebPKI roots; the runtime provider defaults need no change; introduced in 13.0.0-alpha.4 |
| TLS stack of SQLite-only builds | (c) none | — | Dependency graph and generator output for new projects; an existing project keeps its `sqlx` TLS feature, and the rare uses of the old graph (Studio's revenue dashboard without `capital`, the application's own rustls clients relying on `orm`) are not located; introduced in 13.0.0-alpha.6 |
| Dependency majors: `ed25519-dalek` 3, `jsonwebtoken` 12, `jsonschema` 0.61 | (b) review | `V13-ED25519-DALEK-3`, `V13-JSONWEBTOKEN-12` | `V13-ED25519-DALEK-3`: each `ed25519-dalek` declaration whose requirement admits only 2.x or earlier, when a manifest of the workspace declares `rullst-iot`, `rullst-connect` or the facade with `iot`, `iot-ingest` or an `oauth` feature; `V13-JSONWEBTOKEN-12`: `EncodingKey::from_secret` and `DecodingKey::from_secret` calls while a manifest declares `jsonwebtoken` 11 or earlier, at every location; the bodies `jsonschema` 0.61 refuses are runtime input and not located; introduced in 13.0.0-alpha.6 |
| CLI `auth` on database starters | (c) none | — | CLI behaviour on new runs; earlier generated files are unchanged; introduced in 13.0.0-alpha.4 |
| CLI `--no-database` files | (c) none | — | Generator output for new projects; an empty `rullst.db` is not located; introduced in 13.0.0-alpha.4 |
| CLI `make:migration:auto` without a database to compare | (b) review | `V13-CLI-MIGRATION-AUTO-STATUS` | Workflows, root scripts, Makefile and justfile that run `make:migration:auto`, which exits with status 1 when there is no SQLite database to compare; introduced in 13.0.0-alpha.4, rule since 13.0.0-alpha.5 |
| `html!` attribute values and `render_page` | (c) none | — | The compiler's `deprecated` warning locates each `Option` in `name={value}`; the quote escaping and the whole-page htmx answers need no change; introduced in 13.0.0-alpha.5 |
| Internals hidden from the API documentation | (c) none | — | The items still compile in alpha.4; only their documentation and compatibility promise change; introduced in 13.0.0-alpha.4 (alpha.5 makes most private: Hidden internals made private) |
| Duplicate API paths removed | (a) must-change | `V13-API-ALIAS-PATHS` | `rullst::rullst_orm`, `rullst::security_runtime`, `rullst_mail::mail`, `rullst_mail::drivers::mock` and their `rullst::mail::` forms, in paths and in `use` trees (braced groups included); introduced in 13.0.0-alpha.5 |
| Hidden internals made private | (b) review | `V13-HIDDEN-INTERNALS-PRIVATE` | Module paths (`artisan::runner`, `server::dylib_loader`, `tenant::CURRENT_TENANT`, the three `schema::` statics, `passkey::cbor`, `client::DEFAULT_HTTP_CLIENT`, `rullst_connect::macros`) and distinctive names (`redis_cache_namespace`, `impl_standard_redirect_url!`, `get_real_rss_memory_mb`, `field_kind_sql`, the `test-util` helpers `claim_next_at` and `model_hash_key`, …); review because a bare name can be the application's own; a failed gate repeats the guidance; introduced in 13.0.0-alpha.5 |
| Security store collections | (b) review | `V13-SECURITY-STORE-COLLECTIONS`, `V13-SECURITY-GLOBAL-COLLECTIONS` | `.banned_ips`, `.honeypot_route_hits` and `.live_events` field accesses (not method calls) in files that name `SecurityStore` or `SecurityTelemetry`, review because another type can have such a field; `global_deception_routes`, `default_deception_traps` and `global_rate_limit_store` (`V13-SECURITY-GLOBAL-COLLECTIONS`), review because `contains` and `len` keep compiling; introduced in 13.0.0-alpha.5 |
| Connect JWKS key sets | (b) review | `V13-CONNECT-JWKS-KEY-SET` | `JWKS_CACHE`, `JwksCache`, `fetch_and_cache_jwks` and `fetch_and_cache_jwks_for_kid`; uses of the returned set are not followed; introduced in 13.0.0-alpha.5 |
| Rullst-owned error payloads | (b) review | `V13-ERROR-PAYLOADS` | `AiError::RequestError`, `AiError::SerializationError` and `TwinSyncError::Serialization`; the removed `From` conversions (`?` on `reqwest`, `serde_json`, `base64`, `jsonwebtoken` or `redis` errors) are not located, the compiler names them; introduced in 13.0.0-alpha.5 |
| AI provider HTTP errors | (b) review | `V13-AI-HTTP-STATUS` | `AiError::ApiError` paths (arms, `matches!`, constructions), which no longer see HTTP status failures; introduced in 13.0.0-alpha.5 |
| Wasm islands removed | (a) must-change, (b) review | `V13-ISLANDS-REMOVED`, `V13-ISLAND-COMMANDS-REMOVED` | `#[island]` however qualified and `rullst::island`/`rullst_core::island` paths, also in `use` groups and macro bodies, at every location; `make:island` or `build:client` in workflows, root scripts, Makefile and justfile (review); introduced in 13.0.0-alpha.5 |
| Live components removed | (a) must-change, (b) review | `V13-LIVE-REMOVED`, `V13-LIVE-COMMAND-REMOVED` | `#[live_component]`/`#[live_event]` however qualified and `rullst::live`/`rullst_core::live` paths (`LiveComponent`, `Live::mount`, `live_ws_handler`, `live::recovery`), also in `use` groups, `html!` and `routes!`, at every location; `make:live` in workflows, root scripts, Makefile and justfile (review); introduced in 13.0.0-alpha.5 |
| Typed server functions removed | (a) must-change | `V13-SERVER-FUNCTIONS-REMOVED` | `#[server_function]` however qualified and `rullst::rpc`, `rullst::client` and `rullst::client_contract` paths (also `rullst_core::`), also in `use` groups and macro bodies, at every location; calls of the generated `<name>_rpc_router()` are not located, the compiler names them; introduced in 13.0.0-alpha.5 |
| Frontend adapters removed | (a) must-change | `V13-FRONTEND-ADAPTERS-REMOVED` | `rullst::frontend`/`rullst_core::frontend` paths, also in `use` groups and macro bodies, at every location; introduced in 13.0.0-alpha.5 |
| htmx 2 client | (b) review | `V13-HTMX-2` | `static/htmx-1.9.12.min.js` as a regular file at the workspace root without `static/htmx-2.0.11.min.js`; nothing breaks, because Core's pages keep loading the vendored htmx 1.9.12; layouts of the application's own that name the file, `hx-delete` forms and `hx-on` attributes are not located; introduced in 13.0.0-alpha.5 |
| MongoDB and DuckDB adapters removed | (a) must-change | `V13-ORM-ADAPTERS-REMOVED` | The `orm-mongodb`/`orm-duckdb` (`rullst`) and `mongodb`/`duckdb` (`rullst-orm`) features in dependency declarations, renamed ones included, and in `[features]` entries; `MongoDbStore`, `DuckDbStore`, `AnalyticsRepository`, `AnalyticsRow`, `AnalyticsValue`, `AnalyticsTimeUnit` and `QueryLimit` only in files that name `polyglot`, so an application's own types with these names are left alone; `polyglot::mongodb`, `polyglot::duckdb` and `PolyglotError::Worker` paths, and `Backend::MongoDb`, `Backend::DuckDb` and `Capability::Analytics` in files that name the ORM, also in `use` groups and macro bodies, at every location; `cargo rullst new --mongodb`/`--duckdb` in scripts is not located (the command stops and names the recipe); introduced in 13.0.0-alpha.5 |
| SurrealDB read-only graph grammar | (c) none | — | Graph queries are usually built at run time, and `GraphQuery::read_only` returns the refusal |
| Qdrant adapter removed | (a) must-change | `V13-ORM-QDRANT-REMOVED` | The `orm-qdrant` (`rullst`) and `qdrant` (`rullst-orm`) features in dependency declarations and `[features]` entries; `QdrantStore`, `QdrantConfig`, `VectorRepository`, `VectorCollectionName`, `VectorDimensions`, `VectorPoint`, `VectorMatch` and `VectorQueryLimit`, and `Backend::Qdrant`/`Capability::Vectors`, in files that name `rullst_orm`, `orm::` or `polyglot` (an application's own type of such a name elsewhere is left alone), at every location; introduced in 13.0.0-alpha.5 |
| Billing generator on Turso projects | (c) none | — | CLI behaviour on new runs; billing code generated earlier is unchanged; introduced in 13.0.0-alpha.5 |
| Academy production preset removed | (a) must-change | `V13-ACADEMY-REMOVED` | The five distinctive `Academy*` type names and `ProductionPreset::academy`, also in `use` groups, at every location; `academy:doctor` in workflows, root scripts, Makefile and justfile, also must-change because the command exits with status 1; introduced in 13.0.0-alpha.5 |
| ERP and Portfolio examples removed | (c) none | — | Repository examples, not framework API; copied applications keep their code; introduced in 13.0.0-alpha.5 |
| DeepSeek and Ollama as OpenAI-compatible presets | (a) must-change | `V13-AI-PROVIDER-PRESETS` | `providers::deepseek` and `providers::ollama` paths, also in `use` groups, and the names `DeepSeekProvider` and `OllamaProvider` in files that name `rullst_ai` or `ai::providers` (an application's own type of that name elsewhere is left alone), at every location; the new construction errors and the Ollama `/v1` switch are not located; introduced in 13.0.0-alpha.5 |
| IoT OTA manager state | (b) review | `V13-IOT-OTA-STATE` | `.current_partition`, `.status` or `.firmware_version` read or assigned (not called) in a file that names `OtaManager`, at every location; introduced in 13.0.0-alpha.5 |
| IoT encoder errors | (a) must-change | `V13-IOT-CODEC-ERROR-MATCH` | A `match` whose arm patterns name `MqttCodecError` or `CoapCodecError` and that has no catch-all arm, at every location; the new `OtaError::AllocationFailed` and the verification order need no change, because `OtaError` was already `#[non_exhaustive]`; introduced in 13.0.0-alpha.5 |
| IoT sensor card HTML | (b) review | `V13-IOT-SENSOR-CARD-HTML` | `render_sensor_card` named in Rust source, at every location; introduced in 13.0.0-alpha.5 |
| Studio `local` feature | (c) none | — | Only direct `rullst-studio` dependencies without default features and without a driver profile, which the compiler reports; introduced in 13.0.0-alpha.5 |
| Access-log paths | (c) none | — | Log output in staging and production, not application source; introduced in 13.0.0-alpha.5 |
| Capital invoice minor units | (a) must-change | `V13-CAPITAL-INVOICE-MINOR-UNITS` | `Invoice { .. }` literals naming `total` and `InvoiceItem { .. }` literals naming `amount`, in files that name Capital (`rullst_capital` or `capital::`), so an application's own `Invoice` type is left alone; reads of `.total` and `.amount` are not located, the compiler names them; introduced in 13.0.0-alpha.5 |
| Mail Reply-To | (a) must-change | `V13-MAIL-MESSAGE-REPLY-TO` | `Message { .. }` literals with `subject` and `body_html`, without `reply_to` and without `..rest`, in files that name Mail (`rullst_mail` or `mail::`); introduced in 13.0.0-alpha.5 |
| Capital InfinitePay adapter | (c) none | — | `new` keeps compiling, and the mock answers that changed (portal, cancellation) surface in the application's own tests; introduced in 13.0.0-alpha.5 |
| Capital one-off checkout and unsigned notifications | (c) none | — | Opt-in additions; the new trait methods have defaults and the redirect check only accepts more URLs with mock keys; introduced in 13.0.0-alpha.5 |
| Labs outcomes and states | (a) must-change | `V13-LABS-NON-EXHAUSTIVE-MATCH` | A `match` whose arm patterns name `JobState`, `JobResult`, `CaseGrade`, `CaseOutput`, `TrapKind`, `WorkerOutcome`, `ExecutionFailure`, `ResultEvidence` or `ExecutionProfile` and that has no catch-all arm, in a file that names `rullst_labs`; reporting the wall limit as `TimeLimit` is a runner choice no rule locates; introduced in 13.0.0-alpha.5 |
| Privacy consent choices | (a) must-change | `V13-PRIVACY-CONSENT-CHOICE-MATCH` | A `match` whose arm patterns name `ConsentChoice` and that has no catch-all arm, in a file that names `rullst_privacy` or `rullst::privacy`; comparisons keep compiling; introduced in 13.0.0-alpha.5 |
| Supervision obscured camera and brightness statistics | (c) none | — | Opt-in additions to enums that were already `#[non_exhaustive]`; recording `Obscured` in an older store needs `upgrade_event_schema`, which the application calls at run time; introduced in 13.0.0-alpha.5 |
| Core scheduler cron fields | (b) review | `V13-SCHEDULER-CRON-FIELDS` | A string literal passed as the expression of `.task`, `.task_in_tz`, `.deferrable_task` or `.deferrable_task_in_tz` in a file that names `Scheduler`, with a field that starts or ends with `,`, `-` or `/`, which Core's evaluator refuses (the rule runs it), at every location; expressions in constants, configuration or built at run time are not located; registration fails with `SchedulerError::InvalidCron` before the task runs, so review rather than must-change; introduced in 13.0.0-alpha.6 |
| Mail deprecated constructors and tracking helpers removed | (a) must-change | `V13-MAIL-DEPRECATED-REMOVED` | `ResendDriver::new`, `AwsSesDriver::new` and the four `TrackingEngine::` helpers as paths, and `with_open_tracking`/`with_click_tracking` in files that name Mail (`rullst_mail` or `mail::`), at every location; introduced in 13.0.0-alpha.6 |
| IoT legacy OTA methods removed | (b) review | `V13-IOT-OTA-LEGACY-REMOVED` | `OtaManager::new` and `OtaError::LegacyApiUnsupported` paths (the variant alone in files that name `OtaError` or `rullst_iot`) and `.verify_signature(..)`/`.commit_update(..)` calls in files that name `OtaManager`, at every location; review because another type can have such a method, so a failed Cargo gate repeats its guidance; introduced in 13.0.0-alpha.6 |
| Nexus `build` and `into_router` removed | (b) review | `V13-NEXUS-INFALLIBLE-BUILD-REMOVED` | `.build()` and `.into_router()` calls without arguments in files that name `Nexus`, and `Nexus::build`/`Nexus::into_router` paths, at every location; review because another builder in the file can end in `.build()`; introduced in 13.0.0-alpha.6 |
| AI `structured_prompt` and `is_safe` removed | (b) review | `V13-AI-DEPRECATED-REMOVED` | `structured_prompt` in files that name `rullst_ai`, `ai::` or `AiClient`, and `.is_safe()` calls in files that name a `Guardrail` type, at every location; review because `is_safe` is a common method name; introduced in 13.0.0-alpha.6 |
| Security `with_distributed` and `AuditChain::new` removed | (a) must-change | `V13-SECURITY-DEPRECATED-REMOVED` | `AuditChain::new` paths and `.with_distributed()` calls in files that name `RateLimiter`, at every location; introduced in 13.0.0-alpha.6 |
| Queue `purge_completed_jobs` removed | (b) review | `V13-QUEUE-PURGE-COMPLETED-REMOVED` | `.purge_completed_jobs(..)` calls in files that name `Queue` and `Queue::purge_completed_jobs` paths, at every location; review because a `QueueDriver` keeps that method; `fn` definitions are not reported; introduced in 13.0.0-alpha.6 |
| Connect infallible `new` constructors removed | (a) must-change | `V13-CONNECT-INFALLIBLE-NEW-REMOVED` | `new` of the ten built-in providers (`GithubProvider::new`, …) in files that name Connect (`rullst_connect` or `connect::`), and `CredentialMode::Invalid`, at every location; the `new` of a type the package defines with `define_provider!` (in any of its files), at every location; `is_invalid()` calls are not located, the compiler names them; introduced in 13.0.0-alpha.6 |
| Connect `oauth_state` session fallback | (c) none | — | A deprecation warning at run time; an `"oauth_state"` string is also the key of an application's own manual state handling |
| `#[route]` marker removed | (a) must-change | `V13-ROUTE-MARKER-REMOVED` | `#[rullst::route]`, `#[rullst_core::route]` and `#[rullst_macros::route]`, a bare `#[route]` without arguments in a file that names Rullst, and those paths in `use` trees, at every location; `#[route(...)]` of other frameworks is left alone; introduced in 13.0.0-alpha.6 |
| ORM `schema_diff` removed | (a) must-change | `V13-ORM-SCHEMA-DIFF-REMOVED` | `rullst_orm::schema_diff` and `rullst::orm::schema_diff` paths, also in `use` trees, and `extract_tables_from_ast`, `ParsedTable` and `ParsedField` in files that name `schema_diff`, at every location; introduced in 13.0.0-alpha.6 (deprecated in 13.0.0-alpha.5) |
| ORM explicit save mode | (a) must-change | `V13-ORM-SAVE-MODE` | Each `#[derive(Orm)]` or `#[derive(TursoModel)]` struct with neither or both of a `RowSnapshot` field and `#[orm(full_row_save)]`, and each Turso-primary one with a `RowSnapshot` field or without `full_row_save`, at its name; introduced in 13.0.0-alpha.6 |
| Passkeys feature | (a) must-change | `V13-AUTH-PASSKEYS-FEATURE` | `rullst::auth::passkey` and `rullst_auth::passkey` paths (also through `auth::auth`, and `auth::passkey` in a file that names `rullst::auth` or `rullst_auth`) in `use` items, groups and code, at every location, when no workspace manifest enables `auth-passkeys`, `auth-sqlite` or `auth-passkey-postgres` on `rullst`, or `passkeys`, `sqlite` or `passkey-postgres` on `rullst-auth`, in a dependency or a `[features]` entry; introduced in 13.0.0-alpha.6 |
| Media processing states | (a) must-change | `V13-MEDIA-PROCESSING-MATCH` | A `match` whose arm patterns name `AwaitingUpload` and that has no catch-all arm, in a file that names `rullst_media`; comparisons and `matches!` keep compiling; introduced in 13.0.0-alpha.6 |
| Non-exhaustive enums and structs | (a) must-change | `V13-NON-EXHAUSTIVE-MATCH`, `V13-NON-EXHAUSTIVE-LITERAL`, `V13-NON-EXHAUSTIVE-LITERAL-GLOB` | A `match` without a catch-all arm whose arm patterns name one of the enums that became `#[non_exhaustive]` and one of its variants, other than inside a constructor that another unguarded arm matches whole (`Err(AgeError::MethodNotAllowed)` beside `Err(_)`, `Ok(Err(..))` beside `Ok(Err(_))`, `Failure { error: .., .. }` beside `Failure { .. }`), which covers the variants a later release adds; a struct literal (also inside `vec![...]`) of one of the structs that did, whose fields are all fields of that struct; and a call of the tuple structs `RagRetrievalError` and `RagAuditError`; each in a file that names the type's crate (`rullst_<crate>` or `<crate>::`, any `rullst` path for Core), so an application's own type of the same name is left alone; and, for review (`V13-NON-EXHAUSTIVE-LITERAL-GLOB`), such a literal or call in a file that names no such crate but imports a glob (`use super::*;`, `use crate::…::*;`, `use self::…::*;`), which can bring the type in unnamed; through `use super::*;` and explicit `use super::Name;` / `use super::super::Name;` imports, the rules follow the package's `mod` declarations (with `#[path]`) to the parent module, and further `use super::*;` links up the tree: when that module imports the name from the type's crate, by name or through a glob of a path naming the crate, the literal is `V13-NON-EXHAUSTIVE-LITERAL`, and when it defines the name or imports it from another crate, nothing is reported; introduced in 13.0.0-alpha.6 |
| Distributed tracing layer type | (a) must-change | `V13-TELEMETRY-LAYER-TYPE` | `OpenTelemetryLayer`, or one of its own builder methods called on `.layer()`, in a file that names `DistributedTelemetry` or `telemetry::distributed`, so an application's own OpenTelemetry pipeline is left alone; the `Send + Sync` bound on the subscriber has no rule; introduced in 13.0.0-alpha.6 |
| Validation field errors | (a) must-change | `V13-VALIDATION-FIELD-ERRORS` | A `ValidationError::ValidationError { .. }` pattern or value that names its `errors` field, in a file that names `rullst`; introduced in 13.0.0-alpha.6 |
| Studio OpenAPI documents | (a) must-change | `V13-STUDIO-OPENAPI-INFERRED` | `with_openapi(..)` or `api_playground::router(..)` whose argument is `Default::default()`, a `from_str`, `from_slice`, `from_value` or `from_reader` call without a turbofish, or ends in `.into()`; introduced in 13.0.0-alpha.6 |
| `chrono` replaced by `jiff` | (a) must-change | `V13-ORM-CHRONO-TYPES`, `V13-LOCALE-JIFF-DATES`, `V13-MAIL-JIFF-TIMESTAMPS`, `V13-CAPITAL-INVOICE-JIFF-DATE` | `V13-ORM-CHRONO-TYPES`: a field of a `#[derive(Orm)]` or `#[derive(Nexus)]` struct, unless `#[sqlx(skip)]`, typed with chrono's `DateTime<Tz>`, `NaiveDateTime`, `NaiveDate` or `NaiveTime` (under any path, inside `Option` or another generic, or through a type alias or `use … as` rename of the same file); `rullst::orm::chrono`, `rullst::db::chrono` and `rullst_orm::chrono` paths, also in `use` trees; `sqlx::types::chrono` when no manifest enables SQLx's `chrono` feature, and a bare `chrono::` path when no manifest declares `chrono` either; `RullstValue::DateTime`, `NaiveDateTime`, `Date` and `Time`; a chrono value (an expression that starts with a chrono path, a `let` binding, parameter or chrono-typed struct field of the file, or a call of a function of the file that returns one, and that no `.to_string()`, `.format(..)` or similar turns into another type) given to `RullstValue::from`, a `where_…` or `or_where…` method, `bind`, `on_eq` or the `…_raw_bindings` methods, where SQLx's own `bind` is left alone while a manifest enables SQLx's `chrono` feature; and, while none does, SQLx reads that decode a chrono type (`query_scalar`/`query_as` assigned to a chrono-typed `let`, a chrono turbofish on `query_scalar`, `query_as`, `get` or `try_get`) and chrono fields of a `#[derive(FromRow)]` struct. `V13-LOCALE-JIFF-DATES`: `format_date`, `format_time` and `format_datetime` calls given a `DateStyle` or `TimeStyle`, unless the value is a jiff one (since the 13.0.0-rc.1 CLI; see below). `V13-MAIL-JIFF-TIMESTAMPS`: `send_at` calls and reads and `with_scheduled_at` calls in a file that names `rullst_mail` or `mail::`, and `PasswordResetAt` or `EmailLoginAt` patterns or values that name `expires_at`. `V13-CAPITAL-INVOICE-JIFF-DATE`: `Invoice::new` with four arguments in a file that names `rullst_capital` or `capital::`, unless the date is a jiff value. A jiff value, which both rules leave alone since the 13.0.0-rc.1 CLI, is an expression that holds no chrono value and starts with a path through `jiff`, `civil`, `Zoned` or `Timestamp` or through Rullst's ORM types (`rullst::orm::Timestamp::now()`, `rullst_orm::Date`), a parameter, `let` binding or struct field of the file whose type is one of those or `Date`, `Time` or `DateTime` without a type argument, or a call of a function of the file that returns one, or that goes through a method only jiff has (`.in_tz(..)`, `.to_zoned(..)`). A read of a field that the file does not declare as chrono (`payment.paid_at`) is left alone too, and since the 13.0.0-rc.2 CLI so is one followed by `?`, `.clone()`, `.to_owned()`, `.cloned()`, `.copied()`, `.unwrap()`, `.expect(..)`, `.unwrap_or_default()`, or an `.unwrap_or(..)` or `.unwrap_or_else(..)` whose fallback is not chrono (`payment.paid_at.unwrap_or_else(Timestamp::now)`): a model's chrono field is reported where the model is declared (`V13-ORM-CHRONO-TYPES`), but a chrono field of a struct in another file that is not a model is reported by no rule, and the compiler reports the call. A fallback is not chrono when it holds no chrono value, names no chrono type and is not a function of the file that returns one; a closure counts only when its body holds a jiff value (`\|\| Timestamp::now()`). Any other value whose type the file does not show is still reported. Each at every location; an application's own chrono code is left alone; introduced in 13.0.0-alpha.6 |
| Messaging schedules use the scheduler's cron syntax | (a) must-change | `V13-MESSAGING-CRON-POSIX` | Each `RecurringDefinition::new` call in a file that names `rullst_messaging` or `messaging::`, except one whose expression is a string literal that means the same under both syntaxes (no weekday number, not both day fields restricted, accepted by Core's evaluator); a literal's finding carries a note with its POSIX form for a schedule not yet stored (weekday numbers moved down by one) or why there is none (both day fields restricted, a field joined with its neighbour or split, a form Core refuses); must-change because the call needs a review, and a schedule already stored keeps its expression; introduced in 13.0.0-alpha.6 |
| Labs pinned-runner names | (a) must-change | `V13-LABS-VARIANTS-RENAMED` | The identifier `LinuxExperimental` (in a path, a pattern, a `use` item or bare after a glob import) and `ResultEvidence::Experimental` paths, also in `use` trees, at every location; string literals are left alone, because a configuration keeps the stored `"LinuxExperimental"` name; introduced in 13.0.0-rc.1 |
| IoT simulator fixtures removed | (a) must-change | `V13-IOT-SIMULATORS-REMOVED` | `experimental-simulators` on each `rullst-iot` dependency that enables it (also renamed, in a dependency table or in `[workspace.dependencies]`) and at the first `[features]` entry that does (`rullst-iot/…` or `rullst-iot?/…`); `SimulatedHsmDevice`, `SimulatedHsmProfile`, `SimulatedPqcFixture` and `SimulatedMqttPayloadFormatter` in Rust code, at every location; introduced in 13.0.0-rc.1 |
| Empty settings in staging and production | (c) none | — | Only a staging or production deployment with a missing setting changes, and the setting is deployment configuration, not application source |
| Early configuration read | (c) none | — | An early `RullstConfig::global()` read keeps compiling; `Server` now replaces the defaults it returned and logs a warning, and a reference taken earlier still holds them |
| Nexus AI setup text | (c) none | — | Only the text Nexus shows changes; where the provider keys are read from is unchanged |
| Loopback environment at build time | (c) none | — | Only a debug build whose `.env` or `Rullst.toml` names staging or production changes, and that environment is deployment configuration, not application source |

## Planned simpler update experience

**Since 13.0.0-alpha.4** the CLI never downloads or replaces its own binary.
Install a newer CLI with Cargo and its exact version
(`cargo install cargo-rullst --version =VERSION --locked`). At most once a day,
in an interactive terminal, the CLI prints that command when crates.io has a
newer release of its major; see the
[CLI reference](../cli_reference.md#cargo-rullst-update-check-1210-working-source-unreleased).
The 12.1.0 to 13.0.0-alpha.3 self-updater (`update check`, `update verify`,
`update stage` and `update install`) was removed; the project commands below
remain.

`cargo rullst update project prepare --project PATH --json`
copies the Git working directory into private storage and edits only the
candidate's versioned workspace dependencies. It preserves dirty and untracked
source, tracked deletions and the root lockfile, including a legacy ignored
lockfile. Compare `before/` and `candidate/` at the reported location and review
`preparation.json`. Builds/tests are not executed and neither execution nor
application is authorized. See the [preparation limits and exclusions](../cli_reference.md#cargo-rullst-update-project-prepare-1210-working-source-unreleased).
Use `update project verify --prepared PATH --dry-run` to inspect its validation
commands. Only after reviewing the trusted project, use `--allow-project-code`
to authorize lockfile resolution, locked checks and tests in a fresh private
copy. This is not a sandbox; tests inherit your environment and can have
external effects. See the [verification options and limits](../cli_reference.md#cargo-rullst-update-project-verify-1210-working-source-unreleased).
Then `update project review --verified PATH --json` revalidates the verification
record and shows the full dependency diff with a review digest. Use the returned
`verified_directory`; the digest grants no apply authority. Explicit
`update project apply --verified PATH --approved-review SHA256` applies only
the reviewed manifests/root lockfile. The matching `recover` command restores
only that operation and refuses unrelated edits.

The [safe-update priority](https://github.com/Rullst/Rullst/blob/main/ROADMAP.md#later-13x-no-date)
proposes one guided flow for project preparation, validation and approved
application. `cargo rullst update guided --to VERSION --project PATH` composes
those commands. Each approval defaults to no and follows its complete review.
Version, directories and digests are carried between steps; separate prompts
govern trusted project execution/network and original-file application.
`--offline` keeps verification local. Since 13.0.0-alpha.4 the flow no longer
installs a CLI (`--scope` and `--root` were removed): install the target CLI
with Cargo first. See the [guided command](../cli_reference.md#cargo-rullst-update-guided-1210-working-source-unreleased).
File recovery does not replace database backups or application acceptance
tests, and updating the CLI alone never updates a deployed application.

The 12.1.0 update mechanism does not implement v13 migrations. The
v13 CLI (`13.0.0`) carries its own rule catalog
([v12 to v13: source findings](#v12-to-v13-source-findings)); `update guided`
offers a project update only within the installed CLI's major.

## Is this unique?

No. Assisted upgrades are an established framework practice: Rails documents
interactive `bin/rails app:update`, Angular provides `ng update`, and Dart
offers preview/apply analysis fixes through `dart fix`. Microsoft's .NET
Upgrade Assistant also analyzed and changed projects, although Microsoft now
marks it deprecated in favor of its modernization tooling.

Rullst's useful distinction is the bounded composition: Cargo-workspace-aware
TOML edits, a version-selected framework rule catalog, human and JSON plans,
controlled snapshots, default rollback, explicit recovery and Cargo gates in
one CLI flow. This is a testable design choice, not evidence that Rullst is the
first or universally the best updater.

Official references:

- [Upgrading Ruby on Rails](https://guides.rubyonrails.org/upgrading_ruby_on_rails.html)
- [Angular `ng update`](https://angular.dev/cli/update)
- [Dart `dart fix`](https://dart.dev/tools/dart-fix)
- [.NET Upgrade Assistant overview](https://learn.microsoft.com/en-us/dotnet/core/porting/upgrade-assistant-overview)
