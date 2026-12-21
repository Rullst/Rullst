# Maintaining Rullst

This guide is for the maintainer and for any AI assistant that maintains the
framework. It records how the work is actually done: the operating rules of a
small workstation, how changes are packaged and merged, what each CI gate
expects and how to satisfy it, and how a release is admitted. It does not
replace the documents it links to:

| Topic | Source of truth |
| :--- | :--- |
| Framework behaviour and APIs | [`docs/src/spec.md`](docs/src/spec.md) |
| Coding rules for agents | [`AGENTS.md`](AGENTS.md) |
| Release phases and tags | [`RELEASE_GUIDE.md`](RELEASE_GUIDE.md) |
| Workflow inventory and evidence boundaries | [`WORKFLOWS.md`](WORKFLOWS.md) |
| Mutation campaign status and accepted equivalent mutants | [`docs/src/mutation-testing.md`](docs/src/mutation-testing.md) |
| Plans and release lines | [`ROADMAP.md`](ROADMAP.md) |
| User-facing changes | [`CHANGELOG.md`](CHANGELOG.md), [`docs/src/migration-v13.md`](docs/src/migration-v13.md) |
| Governance and succession | [`GOVERNANCE.md`](GOVERNANCE.md) |
| Vulnerability handling | [`SECURITY.md`](SECURITY.md) |

When this guide and one of those documents disagree, the document in the table
wins; fix this guide.

## 1. Lines and versions

- `main` is the v13 line. Releases and prereleases are published from
  reviewed tags (`v13.0.0-alpha.N` for 13.0, `v13.1.0-rc.N` and `v13.1.0` for
  13.1); a merge never publishes anything.
- `v12` reached end of life on 16 October 2026 with 12.3.0. The branch is
  frozen: do not push to it, port fixes to it or keep Dependabot entries for it.
- Every package in [`.github/release-order.json`](.github/release-order.json)
  shares one version. Prerelease internal requirements are exact
  (`=13.0.0-alpha.N`, `=13.1.0-rc.N`): `html!` in `rullst-macros` emits code that only the
  matching `rullst-core` understands, and a caret requirement would let Cargo
  pair different alphas. The CLI writes the same exact pin into generated
  projects.
- The website at `https://rullst.win/` (English at `/`, Brazilian Portuguese at
  `/pt-br/`) is written by the Rust program in `site/` (Rullst's `html!` macro,
  with `docs/site.css`, `docs/site.js` and `docs/flags/`) in this repository,
  but deployed by the `deploy.yml` workflow of `Rullst/Rullst.github.io`
  (daily, or run it by hand after a site change). `pages.yml` here deploys the book and the
  benchmark dashboards under `/Rullst/`. See
  [website maintenance](docs/src/website-maintenance.md).

## 2. Workstation operating rules

The maintainer's workstation has about 3.4 GiB of RAM and limited disk. These
rules come from real failures; follow them on any similar machine.

- **One Cargo command at a time.** Before starting one, wait until no `cargo`
  or `rustc` process runs (`while pgrep -x cargo || pgrep -x rustc; do sleep 20; done`).
  Use `CARGO_BUILD_JOBS=2` and `-- --test-threads=2`.
- **Shared target directory.** All worktrees use
  `CARGO_TARGET_DIR=<repository>/target`, so artifacts are reused. Cargo can
  occasionally run a test binary built from another worktree's copy of a crate
  (most visible with proc macros such as `rullst-orm-macros`). If a test fails
  in a way the source cannot explain, `touch <crate>/src/lib.rs` and rerun.
- **Temporary files.** `/tmp` is a small tmpfs: set `TMPDIR` to a directory on
  the main disk, and never build there.
- **Disk.** Follow AGENTS.md section 3.8: intervene at 15 GiB available, stop
  at 12 GiB. The usual reclaimable space is `target/debug/incremental` (safe to
  delete when no Cargo process runs), old artifacts under `target/debug/build`
  (and `target/debug/deps`, which only Cargo 1.99 and earlier write) and
  worktrees whose branches are merged (`git worktree remove`).
- **Prefer hosted CI** for cold all-features builds, the generated-project
  suites, Windows and macOS, sanitizers and mutation runs. Locally, run the
  crate you changed with `-p` and a test filter.
- **Docker.** Tests that need PostgreSQL, MySQL or Redis are ignored or gated
  by `RULLST_*_URL` variables, and wrapper scripts in `.github/` start disposable
  containers in CI (for example `check-passkey-postgres.py`,
  `check-connect-sql.py`). Run them locally only when needed, remove the
  containers afterwards, and set `DOCKER_HOST=unix:///nonexistent` for ordinary
  test runs so nothing reaches a daemon by accident.
- **Long sessions.** Background shells can be killed under memory pressure.
  Run builds in the foreground, keep a running log of what was done, and push
  small commits so interrupted work can resume.

## 3. Packaging work

- **One package, one worktree, one branch.** Create a worktree per package
  (`git worktree add -b <type>/<topic> <dir> origin/main`) so parallel work
  never shares a checkout. Branch names follow the conventional-commit type:
  `feat/`, `fix/`, `test/`, `docs/`, `chore/`, `ci/`.
- **Commits** follow AGENTS.md section 3.10. Commit and push after each
  self-contained item.
- **Documentation travels with the change.** Update the spec section, the
  crate README or guide, and add a changelog fragment under
  [`changelog.d/`](changelog.d/README.md). A breaking
  change also gets a row in `docs/src/migration-v13.md` and, when the old usage
  can be detected in an application, a `cargo rullst upgrade` rule
  (`cargo-rullst/src/generators/build/upgrade/rules/`). In
  [tutorial 36](docs/src/tutorials/36-assisted-framework-upgrades.md), the
  new row gets a line in the classification table, and a new rule is listed
  on its row there and in the open release's row of "Rules by release". The
  page states no row or rule totals, so there is no count to update; the
  CLI's unit tests (`upgrade/rules/tests/docs.rs`) check both tables against
  the guide and the catalog.
- **Changelog fragments.** A user-visible change adds one file,
  `changelog.d/<slug>.md`: a `### Added`, `### Changed`, `### Deprecated`,
  `### Removed`, `### Fixed` or `### Security` line, then the bullets as they
  will read in `CHANGELOG.md` ([format and example](changelog.d/README.md)).
  Pull requests do not edit `## [Unreleased]` in `CHANGELOG.md`, so they no
  longer conflict there. The `Changelog fragment policy` job of
  `workflow-lint.yml` validates the fragments and fails when a pull request adds
  lines under `## [Unreleased]`; it is not a required check, but the merge
  rule below applies to it. Release-preparation branches
  (`chore/v<major>-release-<version>`) are exempt; Dependabot pull requests need
  no fragment.
- **Merging.** Merge a pull request only when every check, including the
  mutation gate, is green on its latest commit. Branch protection does not
  require an up-to-date branch, so after merging one pull request, merge
  `main` into the others that touch the same files and let CI run again
  rather than merging a combination nobody tested.
- **Dependabot** groups compatible updates for the root and every fuzz
  lockfile (`.github/dependabot.yml`; `validate-fuzz-targets.py` checks the
  directory list). If Dependabot cannot rebase or recreate a pull request,
  apply the same `cargo update -p <crate>@<version>` in the root and the
  affected `*/fuzz` directories on a fresh branch, run
  `.github/check-fuzz-locks.sh`, and close the old pull request with a link.
- **SQLx updates.** The ORM pool's release hook (`rullst-orm/src/pool/release.rs`)
  calls SQLx's `Connection::flush`, which SQLx marks `#[doc(hidden)]`, so a
  0.9.x release may change what it does without a compile error. On every SQLx
  update, re-read that method in `sqlx-mysql` (it must still only read the
  answers owed to the connection) and check that the MySQL and MariaDB
  driver-contract cases in `rullst-orm/tests/driver_contract/cancelled_begin.rs`
  still pass.
- **Dependabot action updates** change only `.github/workflows`. The
  workflows that `cargo rullst new` and `cargo rullst add browser-tests`
  write (`cargo-rullst/src/generators/project/ci/.github/workflows/ci.yml`,
  `cargo-rullst/src/generators/browser_tests/assets/browser-tests.yml`) must
  pin the same SHAs with the same `# vX.Y.Z` comments, so such a pull request
  fails `workflow-lint.yml` and the cargo-rullst pin tests until someone runs
  `python3 .github/sync-template-action-pins.py` on its branch and pushes the
  result (`--check` only reports). It stays manual on purpose: a
  Dependabot-triggered workflow gets a read-only token, and pushing back
  would need either `pull_request_target` or `workflow_run` with a write
  token, or a stored credential, in a job that handles the pull request's
  files; a commit pushed with the workflow token would not run CI again
  either.
- **Dogfooding reports.** Applications built on a prerelease are read-only
  inputs: read their reports, reproduce in this repository and add the items
  to the next prerelease plan in `ROADMAP.md`; never edit those applications.

## 4. CI gates and how to satisfy them

### Mutation gate on pull requests

`mutants-pr.yml` runs [`.github/mutants-pr.sh`](.github/mutants-pr.sh), which
mutates the production lines a pull request changes, with `--all-features`,
and fails on any surviving mutant.

- Kill a survivor with a test that fails under the mutation. Assert exact
  values with literals, never with the constant or function being mutated.
- Code compiled only without some feature is invisible to the gate; code in
  `*_tests.rs`, `tests.rs`, `tests/` and the paths in
  [`.github/mutants-pr-exclude.txt`](.github/mutants-pr-exclude.txt) is not
  mutated. Of `cargo-rullst`, only the files in
  [`.github/mutants-pr-cli.txt`](.github/mutants-pr-cli.txt) are mutated, and
  their mutants run against the CLI's library unit tests only, so a CLI test
  that kills one must live in the library (`src/`), not in `tests/`.
- A redundant condition produces an equivalent mutant (for example
  `a == X || b == X || a != b`, where the middle term never changes the
  result). Simplify the code instead of documenting the mutant.
- A proc macro's generated code is only exercised when another crate compiles
  it. Add a unit test in the macro crate that asserts on the generated tokens
  (`generate_…(&parsed).to_string()`), next to the existing ones.
- Tests that change process-wide state (environment variables, the current
  directory, global registries) go in their own integration-test binary.
- Every wait in a test needs a deadline, or a mutant that freezes a clock
  becomes a timeout.
- A truly equivalent mutant needs a row in
  [`docs/src/mutation-testing.md`](docs/src/mutation-testing.md#accepted-equivalent-mutants)
  **and** its exact cargo-mutants name in
  [`.github/mutants-pr-equivalents.txt`](.github/mutants-pr-equivalents.txt).

### Other gates that catch maintainers out

- **IDOR audit** (`cargo rullst audit --idor`, run by `pr-security-evidence.yml` and
  the `scaffold_contracts` test): every route with a path parameter, test
  fixtures included, needs a `// rullst-access: public|owner|role|admin — reason`
  comment on the line above. `public` is accepted only when `get(` appears on
  the same line as the route path, so keep `.route("/x/{id}", get(handler))`
  on one line (use a named handler if rustfmt would split a closure).
- **Upgrade-rule fixtures.** New rules can add findings to unrelated test
  fixtures. Give fixtures exactly what their test is about (for example
  `default-features = false` on a `rullst` dependency that is not testing the
  default-features rule) instead of loosening assertions.
- **Site validation** (`.github/validate-site.py`): the README workflow counts
  and the WORKFLOWS.md inventory must match the files in `.github/workflows/`,
  and every badge or link to a workflow in the READMEs, WORKFLOWS.md,
  MAINTAINING.md and the book must name an existing file. Renaming, merging or
  removing a workflow means updating all of them.
- **Public API snapshot** (`semver.yml`, job `Public API snapshot`). A pull
  request that changes the documented API of a library crate must commit the
  regenerated listing: install the pinned nightly once
  (`rustup toolchain install nightly-2026-08-21 --profile minimal`), then run
  `python3 .github/public-api.py <package>…` on Linux x86_64, the docs.rs
  target, and commit `.github/public-api/<package>.txt`. Without arguments it
  rewrites every listing; `--check` is what CI runs, and `--no-build` reuses the
  rustdoc JSON of the previous run. Both fail when a listed enum, or a struct
  whose fields are all public, is neither `#[non_exhaustive]` nor documented
  with a line "Exhaustive on purpose: <why>"
  ([compatibility policy](docs/src/compatibility-policy.md#semantic-versioning-contract)). Hide helpers that only generated code calls
  with `#[doc(hidden)]`; they are then not listed. To move the pin, change
  `TOOLCHAIN` in `.github/public-api.py` and the job's toolchain together (and
  `FORMAT_VERSION` when rustdoc's JSON format changed; the script refuses
  another format), regenerate every listing and check that the diff only
  changes how items are rendered.
- **Public dependencies** (`supply-chain.yml`, job "Check Dependencies
  (Licenses, Vulnerabilities)"): a release library may not move a
  [public dependency](docs/src/compatibility-policy.md#public-dependencies)
  off its 13.x line in `.github/public-dependencies.json`
  (`.github/check-public-dependencies.py`). A crate newly exposed in the API
  gets a row there and in the policy table. A security exception changes both in
  the same pull request, and the CHANGELOG marks it.
- **Public dependency health** (`dependency-health.yml`, monthly and manual;
  informational). `.github/public-dependency-health.py` reads crates.io, the
  rustsec/advisory-db repository and the GitHub API for every crate in
  `.github/public-dependencies.json`, and flags one with no release for 12
  months, a newer incompatible line (a newer major, or a newer 0.x minor), an
  advisory (unmaintained, unsound and notice ones included) that the newest
  release of its 13.x line does not escape, or an archived repository. A run
  from `main` opens the "Public dependency health needs review" issue
  (`dependency-health` label), or updates its description with the new
  report, and comments only when the set of flags changed; a clean run closes
  it. A flag is a reason to plan, not a failure: an abandoned public
  dependency forces a breaking change (as chrono did in November 2026), so
  plan its replacement before a release freezes the line, or record why it
  stays. To record that a crate stays, add the maintainer's decision to
  `.github/public-dependency-reviews.json`: the crate, the flag kinds it
  covers (`stale`, `newer-line`, `archived`, …), the reason, the reviewer, the
  review date and an expiry at most 12 months later. Its flags are then
  listed as "reviewed until <date>" and do not open the issue, until the
  review expires or the crate gets a flag of another kind. An advisory can
  never be reviewed. Locally, `python3 .github/public-dependency-health.py`
  prints the same report (`GITHUB_TOKEN` is optional; the offline tests are
  `.github/test-public-dependency-health.py`).
- **Offline-fallback inventory** (`workflow-lint.yml`, step "Keep
  offline-mock fallbacks fail-closed"): `.github/check-fail-closed.py` scans
  the non-test source and the generated-project templates for the signals of
  a mock or local fallback chosen from a setting (a `mock` prefix check, a
  credential-mode helper, a credential setting that defaults to empty, a local
  SQLite default, …) and fails when a site is missing from
  `.github/fail-closed-sites.json` or an entry matches nothing
  ([AGENTS.md section 3.5](AGENTS.md)). Each entry is classified
  `refuses-in-secure-environments` (with the identifier of its refusal, so
  removing the staging/production check fails too; its file may not resolve
  the environment with `Environment::detect(None)` or an
  `Environment::resolve` without `[app] env`, which miss settings `Server`
  reads), `explicit-mock-only`,
  `caller-provided-values` or `documented-exception` (with the documents that
  state it). `python3 .github/check-fail-closed.py --sites` prints what the
  scan finds; a new credential-mode helper goes in its `HELPERS` list so its
  callers are found too.
- **Feature matrix** (`.github/check-feature-matrix.py`) and feature
  boundaries (`.github/check-feature-boundaries.sh`) must list every facade
  feature.
- **Advisories.** Every exception must appear in `deny.toml`, the ledger
  [`docs/src/security-advisory-exceptions.md`](docs/src/security-advisory-exceptions.md)
  and the `--ignore`/`--audit-ignore` flags of every scanner: `supply-chain.yml`,
  `crypto-containment.yml` and
  [`.github/release-evidence-audit.sh`](.github/release-evidence-audit.sh), the
  release evidence audits that `release.yml` runs, with an expiry; the
  governance job in `supply-chain.yml` compares the three. The `Release
  evidence audit` job of `supply-chain.yml` runs that script on pull requests
  that change it, `release.yml`, `deny.toml`, the ledger, the CLI's audit code
  or `Cargo.lock`, so a missing flag fails there rather than on the tag.
  (`pr-security-evidence.yml` installs no cargo-audit, so its dependency check
  reports NOT CHECKED and takes no flags.) Prefer an upgrade; an exception is
  temporary and time-bounded.
- **Scheduled advisory alerts.** `supply-chain.yml` also runs at 08:00 and
  20:00 UTC (GitHub often starts scheduled runs hours late). When a scheduled
  run fails, its last job opens an issue titled "Scheduled supply-chain check
  failed" with the `supply-chain-alert` label, or comments on the open one,
  with the failed jobs and the RustSec IDs from their logs. Fix it with an
  upgrade or a governed exception; the next scheduled run that passes closes
  the issue.
- **CodeQL.** Rust results go through
  `.github/filter-codeql-test-fixtures.py` before upload, which drops the
  listed rules in test code only. Real findings in production code are fixed,
  not filtered.
- **Windows and macOS** run nightly on `main`, on manual dispatch and release
  admission, and on a pull request labeled `full-matrix` (add the label when a
  change touches paths, processes or platform-specific code, so the matrix
  runs before merge). Avoid path-separator assumptions and POSIX-only file
  behaviour in tests; never `Box::leak` in tests (the AddressSanitizer job
  reports it).

### Starter footprint budgets

The `Starter footprint budgets` job of `ci.yml` (not a required check) runs
[`.github/check-starter-footprint.py`](.github/check-starter-footprint.py):
it generates the Blank, SaaS and API starters with the checkout's CLI, builds
each in release mode (its generated `[profile.release]`, the toolchain of
`rust-toolchain.toml`) and runs `cargo rullst footprint --env staging
--page-weight --bench` with the limits in
`.github/starter-footprint/<starter>.toml`.

- **What fails it:** a figure above its limit (release binary size, idle
  memory, the `Cargo.lock` and compiled dependency counts, bytes per request
  of `GET /`, and that page's first-visit bytes, repeat-visit bytes, requests
  and third-party origins); a
  limited figure that was not measured; a starter that does not build, start
  or answer. CPU time per request and the start-up time are in the job
  summary but never limited, because they vary between shared runners.
- **When it runs:** ready pull requests that change a framework crate,
  `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, the starter templates,
  `footprint` or the check; nightly; full manual runs; and the
  `starter-footprint` diagnostic shard. A failure also fails the full manual
  run that release admission needs.
- **Raising a limit on purpose:** in the pull request that causes the
  increase, copy the job summary's "Suggested limit" (the measured figure
  plus its margin: binary +15 %, idle memory +20 %, dependencies +5 %, bytes
  per request and page bytes +10 % but at least 1 KiB, page requests and
  third-party origins +0) into the starter's file, update the measured value
  beside it and the run in its header, and say why in the pull request.
  Never raise a limit to pass an increase nobody can explain. When a change
  shrinks a starter by more than its margin, lower the limit the same way so
  the next increase is caught.
- **A new starter** needs its own budget file: the offline test
  [`.github/test-check-starter-footprint.py`](.github/test-check-starter-footprint.py)
  requires one per starter. Measure it first with the script's
  `--report-only` flag, which prints suggested limits without checking any.

### Gating evidence and fork runs

Evidence that gates a merge or a release comes only from runs in
`Rullst/Rullst`, and the official benchmark publication only from
`Rullst/Benchmarks`: the required checks of a pull request, release
admission, the release fuzz evidence and the published Benchmarks figures.
Never substitute a run from anywhere else for them.

Heavy work that gates nothing may run in a maintainer's fork of the
repository: mutation campaigns, calibrations, diagnostic probes and benchmark
trial runs. In the fork:

- enable only the workflow the work needs and keep the others disabled;
- sync the fork to the exact commit being measured first, and dispatch from
  it;
- record each run's URL and the measured commit SHA in the evidence document
  (for mutation campaigns,
  [`docs/src/mutation-testing.md`](docs/src/mutation-testing.md#campaign-status)),
  so the result can be checked against the source it measured.

A fork run is a measurement, not a gate: a test or a limit it leads to is
still checked by the gates in `Rullst/Rullst`.

## 5. Fuzzing evidence

Release mode of `fuzzing.yml` covers all 42 targets
(`python3 .github/validate-fuzz-targets.py`) in three waves of about five and
a half hours each, about 17 hours in total. Evidence from an earlier run is
reused only for targets whose inputs did not change. A fuzz package's inputs
are its build graph ([`docs/src/fuzz-evidence.md`](docs/src/fuzz-evidence.md)):
every crate it reaches through path dependencies, files those crates
`include_str!`/`#[path]` from elsewhere, and a few global files (root
`Cargo.toml`, toolchain, `.cargo/**`, every `.gitattributes`, inventory and
fuzz scripts). Docs, changelog, READMEs outside reached crates, `cargo-rullst`,
examples and other CI files no longer rerun anything; a change to a shared
crate reruns only the packages that reach it. A global or toolchain change
always reruns everything.

The rule guards against accidental drift (refactors, new dependencies, new
includes), not deliberately obfuscated file access: a maintainer who wanted to
skip fuzzing could simply not run it. It fails closed (that package's input
becomes the whole repository, the old behaviour) on patterns it does not
model: a build script or build-dependency, proc-macro I/O or a proc macro with
a path dependency or a registry dependency outside `syn`, `quote`,
`proc-macro2` and `toml`, known file-reading macros (`migrate!`,
`include_dir!`, `#[folder]`, …), a `..`, absolute or `$VAR` path passed to a
macro whose code is not scanned, and includes it cannot resolve. The receipt's
`whole_repository_inputs` says which package fell back and why. The fuzz
workflow also runs `.github/check-fuzz-build-graph.py`, which fails when
`cargo metadata --locked` resolves a path package, build script or proc macro
the scope misses.

Plan releases around this: freeze the code first, then start the release-mode
run on that exact commit. Adding a build script or build-dependency to a
fuzzed crate makes every package that reaches it rerun on any change until
the policy models it. If a reviewed proc-macro reader in `REVIEWED_COMPILE_IO`
(`.github/fuzz_build_graph.py`) changes, review the new blob and add it with a
test, or the packages that reach it keep falling back; do the same before
adding a registry macro to `REVIEWED_PLAIN_MACROS` or a crate to
`REVIEWED_PROC_MACRO_DEPENDENCIES`.

## 6. Mutation campaigns

Full measurements run on hosted runners with `mutants.yml`
(`gh workflow run mutants.yml --ref <branch> -f mode=targeted -f file=<path>
-f test_scope=package [-f shard=k/n]`), in this repository or in a
maintainer's fork ([fork runs](#gating-evidence-and-fork-runs)). A dispatch
from a branch runs that branch's version of the workflow. Download each run's `outcomes.json`, list
the `MissedMutant` and `Timeout` entries, and kill them with tests as in
section 4. Measure `cargo-rullst` files with `-f test_scope=lib` and
`-f timeout_seconds=900`, the scope and test timeout the pull-request gate
uses for them (the default 300 s is below some runners' baseline); a file
reaches the gate's
`.github/mutants-pr-cli.txt` once that run leaves only accepted equivalents. Record campaign status (what is measured, what remains) in
[`docs/src/mutation-testing.md`](docs/src/mutation-testing.md#campaign-status);
mutants that only a live provider response reaches stay with provider sandbox
testing.

## 7. Releasing a prerelease

[`RELEASE_GUIDE.md`](RELEASE_GUIDE.md) is the procedure. In practice:

1. Prepare the release commit on a `chore/v<major>-release-<version>` branch:
   version of every package in `release-order.json`, exact internal pins, the
   CLI's generated pins, `Cargo.lock`, every fuzz lockfile and the two
   lockfiles of `.github/fixtures/iot-microbit-v2` (they record the
   `rullst-iot` version). Run
   `python3 .github/assemble-changelog.py --release <version> --date <YYYY-MM-DD>`:
   it merges the `changelog.d/` fragments into the `[Unreleased]` subsections,
   opens the dated version section below the `[Unreleased]` introduction and
   deletes the fragments. Then write the version's short summary and its
   `### Known limitations` subsection below the new heading. Preflight and
   `release.yml` refuse a release while `changelog.d/` has unmerged fragments.
2. Run an independent skeptic review before asking for that approval: an
   assistant without the release work's context reads the public
   documentation (README, website, scope and limits, maturity tiers, security
   architecture, crate READMEs) and the code, tests and CI, and reports what
   they claim but do not support. Fix each finding or state it in the known
   limitations. A published benchmark or comparison gets the same review of
   what it does not measure.
3. Show the maintainer the known limitations and get an explicit approval for
   this publication. An approval for an earlier release does not carry over.
4. On the exact candidate commit on `main`, every workflow in
   [`.github/release-required-workflows.json`](.github/release-required-workflows.json)
   must succeed: the push-triggered ones run on merge; dispatch the manual
   ones (`ci.yml` with all platforms and shards, `fuzzing.yml` in release
   mode, `dast-zap.yml`, `kani.yml`, `miri.yml`, `proptest.yml`,
   `sanitizers.yml`). `python3 .github/release-preflight.py v<version>` and
   `.github/check-release-admission.py` report what is missing.
5. Tag only when admission is complete. The release workflow packages,
   verifies and publishes in topological order; the `crates-io` environment
   waits for a reviewer's approval.
6. Never bypass a failing gate to publish. Fix the cause and admit the new
   commit. A tag whose release published nothing may be deleted and recreated
   only with the maintainer's approval; a published version is never
   reused — release the next version instead. While the tag exists,
   `release-preflight.py` refuses; when no package has that version on
   crates.io, it prints the commands for this case. It never deletes a tag.
7. Record the publication in `ROADMAP.md` (release lines) and
   `docs/src/v13-delivery-plan.md`.

Upstream surprises happen: crates.io yanks, new RustSec advisories and new
toolchains have each blocked an admission. Check `cargo audit` and fresh
dependency resolution early in a release week.

## 8. What needs the maintainer

Assistants may commit, push work branches, open and merge pull requests whose
checks are green, and dispatch workflows. These need the maintainer's explicit
approval each time:

- publishing to crates.io or creating a release tag;
- deleting remote branches or tags, and force-pushing a shared branch;
- adding or changing an advisory exception;
- anything involving secrets, signing keys or repository settings.

Never put a secret in the repository, an issue or a pull request, and never
ask the maintainer to paste one into a chat.

## 9. Working with AI assistants

- Give each assistant one package with a written brief: worktree and branch,
  the items with file references and the evidence behind them, what other
  packages are changing at the same time (files to avoid), the verification
  commands, and the expected final report.
- Ask for a running log in a scratch file and small pushed commits, so a
  usage limit or a crash never loses work.
- Review every report before merging: the decisions an assistant made, what it
  could not verify locally, and the CI result of the merged combination.
- A security-relevant pull request (WAF, guardrails, authentication, sessions,
  rate limiting, cryptography, tenant isolation, generated security code) gets
  an independent review by an assistant or a person who did not write it. The
  reviewer runs code on the pull request's head, not only reads it: the changed
  crates' tests, and a throwaway test for each bypass or defect hypothesis that
  reading cannot settle. The review says in its first line whether code was
  run, and marks each claim of the pull request as proved by a test or as not
  verified.
- If the author changes the design after that review (not only wording or
  tests), the changed files are reviewed independently again before merging.
  The coordinator's own reading of the new version does not replace it.
- Public text of a fix (changelog fragment, migration guide, upgrade rule
  message, pull request body) says what the new code does and what an operator
  must do. It does not explain how to attack an application built with an
  earlier release.
- Usage limits are part of planning: estimate packages before starting them,
  and finish and merge work in progress before starting new work when a limit
  is close.
