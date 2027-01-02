# 💡 Rullst CLI - Full Command Reference

The Command Line Interface (`cargo-rullst`) scaffolds projects, invokes build
tools, and provides bounded static-analysis and deployment helpers.

The CLI's `--help` output is authoritative for the installed version. This page
documents the principal commands of the version 13 CLI and their
security boundaries (the v12 line reached end of life on 16 October 2026):

```bash
cargo install cargo-rullst --locked
```

`cargo-rullst` is a Core package. Three commands carry their own **Maturity**
label below the command name, *Extension*: `make:iot`, `iot:keygen` and
`iot:sign`, which build on `rullst-iot`. The
[maturity tiers](maturity.md#cli-generators) page explains what each tier
promises.

## Machine-readable output

A command whose result is data accepts `--json`. The contract is the same for
all of them:

* Standard output carries exactly one JSON document and nothing else: no
  progress lines, banners, tables or ANSI escape codes, whether or not the
  terminal supports colour.
* The document has a top-level `schema` field naming its shape and version,
  `rullst.<name>.v1`. A new field is added without a new version; a removed or
  renamed field, or a changed meaning, gets `v2`. Documents that predate this
  contract also keep their `schema_version` field, with the same value.
* Human messages, progress and failures go to standard error. Exit statuses are
  the same with and without `--json`: a failed check or a refused request still
  exits non-zero, and the document is still printed when the command could
  compute one (`doctor` and `deploy:doctor` print their report and then exit
  with status 1 when a check fails).
* A request that has no JSON form (for example `pkg add --json`) is refused on
  standard error with a non-zero exit status and prints nothing on standard
  output.

| Command | `schema` |
| --- | --- |
| `cargo rullst info --json` | `rullst.cli-info.v1` |
| `cargo rullst doctor --json` | `rullst.cli-doctor.v1` |
| `cargo rullst audit --json` | `rullst.cli-audit.v1` |
| `cargo rullst inspect routes --json` | `rullst.cli-routes.v1` |
| `cargo rullst inspect models --json` | `rullst.cli-models.v1` |
| `cargo rullst inspect schema --json` | `rullst.cli-schema.v1` |
| `cargo rullst pkg list --json` | `rullst.cli-pkg.v1` |
| `cargo rullst upgrade --dry-run --json` | `rullst.upgrade-plan.v1` |
| `cargo rullst deploy:doctor --json` | `rullst.deployment-diagnostic.v1` |
| `cargo rullst update project prepare --json` | `rullst.project-preparation-result.v1` |
| `cargo rullst update project verify --dry-run` or `--json` | `rullst.project-verification-plan.v1` (dry run), `rullst.project-verification.v1` |
| `cargo rullst update project review --json` | `rullst.project-review-report.v1` |
| `cargo rullst update project apply --json` and `recover --json` | `rullst.project-application.v1` |
| `cargo rullst footprint --json` | `rullst.footprint.v1` |
| `cargo rullst bug-report --json` | `rullst.cli-bug-report.v1` |

`pkg list --json` prints `{"schema": "rullst.cli-pkg.v1", "table":
"dependencies", "packages": ["rullst-auth"]}`; `table` is
`workspace.dependencies` for a virtual workspace manifest. `audit --report json`
is a different interface: it writes `SECURITY_REPORT.json`
(`rullst.cli-audit-report.v1`) and cannot be combined with `--json`. The
files `cargo rullst generate:ai-context` writes (`rullst.project-context.v1`)
are described in [project context](project-context.md). `db:status` is
printed by your application, not by the CLI, and has no `--json` form yet.

---

## 🏗️ 1. Project Initialization & Maintenance

### `cargo rullst` (no arguments): home screen
Running the CLI without a subcommand opens the v13 home: the RULLST wordmark in
a blue → green → orange gradient, the slogan line with the installed version,
and a summary of where you are.

* **Inside a Rullst project** (the current directory or a parent has a
  `Cargo.toml` whose package depends on `rullst`): the package name, the
  enabled `rullst` features (`default` when default features are on), the
  database family and where it is configured (the process `DATABASE_URL`, then
  `.env`, then `[database].url` in `Rullst.toml`; `TURSO_DATABASE_URL` for a
  Turso-primary project), the number of `src/migrations` files and the latest
  one, and the Git branch. Connection URLs are never displayed. The menu leads
  with dev, dash, scaffolding, database, `doctor` and deploy, keeps every
  project operation of earlier releases, and offers **Footprint Report**
  ([`cargo rullst footprint`](#cargo-rullst-footprint)). Started from a
  subdirectory, menu
  commands run at the project root (except `new`). The migration count is the
  files on disk; run `cargo rullst db:status` for the applied state.
* **Outside a project**: the summary links the docs ([start here](start-here.md)
  and this reference) and the menu leads with project creation, followed by
  the operations for an existing project.

Both menus include **Search All Commands**, a fuzzy command palette over every
command, including the ones attached at runtime (`update ...`, `make:privacy`,
`deploy:doctor`, `completions`, ...). Type to filter by name, alias or
description; every word must match, names rank above descriptions, and ties go
to the shorter name, then alphabetical order. ↑/↓ (or Tab, Ctrl+P/N) move,
Enter runs the selection (asking first for its required arguments, as a menu
when the values are fixed), Esc returns to the home menu and Ctrl+C exits.
`cargo rullst --help` is the non-interactive equivalent.

The opening animates for about 0.7 s on every run; any key skips the
animation. `RULLST_OPENING=daily` animates only the first run of each day
(later runs draw the final frame instantly) and `RULLST_OPENING=static` never
animates. For `daily`, the day of the last animation is kept in the user cache
directory
(`$XDG_CACHE_HOME/rullst-ui-v1` or `~/.cache/rullst-ui-v1`;
`%LOCALAPPDATA%\rullst-ui-v1` on Windows), never in the project. If that file
cannot be read or written, the opening is static.

Colours use 24-bit RGB when `COLORTERM` is `truecolor` or `24bit` and the
nearest xterm 256-colour entry otherwise. `RULLST_REDUCED_MOTION=1` (or
`true`/`yes`) keeps the colours without animation. `NO_COLOR` prints the plain
line `RULLST v<version> · SECURE, FAST AND AI-NATIVE RUST FRAMEWORK` while the
menu stays interactive. When standard input, output or error is not a
terminal, `CI` is set or `TERM=dumb`, the CLI prints the plain line, the
summary and the equivalent commands, then exits successfully without
prompting.

In a terminal, at most once a day, the home (or any command, on standard
error after it finishes) prints `A newer cargo-rullst is available: cargo
install cargo-rullst --version =X --locked` when crates.io has a newer release
of the same major; the catalog is fetched in the background at most once a day
and cached privately, and nothing is installed. `RULLST_DISABLE_UPDATE_CHECK=1`,
`CARGO_NET_OFFLINE=true` or `CI=true` turns it off. See
[Update notice and installing a newer CLI](#cargo-rullst-update-check-1210-working-source-unreleased).

### Errors and exit codes
Every failure is printed on standard error by one shared report:

```text
error: Not inside a Rullst project
  What happened  `cargo rullst make:model` must run at the root of a Rullst project; ...
  How to fix     The project root is `../..`: run `cd ../..` and try again.
  Docs           https://rullst.github.io/Rullst/book/start-here.html
```

The common failures have their own title and fix: not inside a Rullst project
(pointing to an enclosing project root when there is one), a missing tool
(`cargo`, `rustc`, `rustup`, `git`, `docker`, `kubectl` or
`npm`), a missing Rust target (`rustup target add <target>`), an unreachable
database, a port already in
use, permission denied, a file that a generator would overwrite, invalid input, network failures, an interrupted
prompt and a starter that moved to the repository's examples (`new --blueprint
lms|blog|portfolio|erp`). Anything else gets a generic report naming the failed command.
Since 13.1.1, when the CLI is older than the `rullst` version in the project's
`Cargo.lock`, that report names both versions and the command that installs the
matching CLI, and `cargo rullst doctor` shows a warning.
Connection-string passwords (up to the host, even when they contain an
unencoded `@`), `*_KEY`/`*_SECRET`/`*_TOKEN`/`password` values (also under the
quoted keys of JSON or `Debug` maps), bearer tokens and well-known credential
formats (including Stripe `sk_live_`/`whsec_` secrets) are masked, and
terminal control characters are replaced, in every line of the report. The
whole message is redacted before a long one is cut to 4,096 characters.

A command started from the home menu or the command palette prints its own
report, and `cargo rullst` then exits with that command's status (for example
`2` for a usage error) without a second report.

`-v`/`--verbose` (accepted by every command) adds the underlying causes and
the error's `Debug` form, still redacted. A panic prints a short "Internal
error" report instead of the default panic message and backtrace unless `-v`
or `RUST_BACKTRACE` is set.

| Exit status | Meaning |
| :--- | :--- |
| `0` | Success (`doctor`: no failed check; warnings are allowed). |
| `1` | The command failed, including `doctor` with a failed (✗) check. |
| `2` | Usage error: an unknown command, invalid arguments or an argument that is not valid UTF-8. |

An unknown command lists the closest commands at the level where it was typed
(`cargo rullst make:modek` suggests `make:model`; `cargo rullst update projetc`
suggests `update project`; `cargo rullst db` lists the `db:*` group). Ranking
ignores case and separators (`make-model`), then uses edit distance with
transpositions, an exact `group:name` segment (`migrate`) and prefixes.

Colour follows the home screen rules on each stream: none for `NO_COLOR`, `CI`,
`TERM=dumb` or a stream that is not a terminal. When standard output is not
coloured, generator output is plain as well. Long steps (the first build of
`new`, the Cargo gates of `upgrade`) animate a spinner only when standard
output is a terminal without `NO_COLOR`, `CI`, `TERM=dumb` or
`RULLST_REDUCED_MOTION`; otherwise, as in CI logs and pipes, they print one
plain line without escape sequences or carriage returns.

After a generator succeeds, the CLI prints up to three concrete **Next steps**
(for example `cargo rullst db:migrate` after `make:model -m`). Generators that
already print their own instructions (`new`, `auth`, `deploy`,
`make:k8s`) add none, `make:migration:auto` adds one only when it wrote a
migration, and `--json` invocations never print them.

### `cargo rullst completions <shell>`
Prints a completion script for `bash`, `zsh`, `fish`, `powershell` or `elvish`
generated from the complete command tree, runtime-only commands included.
Scripts complete the `rullst` executable that `cargo install cargo-rullst`
installs beside `cargo-rullst` (Cargo's own completion does not delegate the
arguments of external subcommands); `--bin cargo-rullst` targets the other
executable.

```bash
cargo rullst completions bash > ~/.local/share/bash-completion/completions/rullst
cargo rullst completions zsh > ~/.zfunc/_rullst      # with fpath+=(~/.zfunc)
cargo rullst completions fish > ~/.config/fish/completions/rullst.fish
cargo rullst completions powershell >> $PROFILE
```

### `cargo rullst bug-report [--no-open] [--json]`
Collects what a bug report needs and opens a prefilled GitHub issue
(`https://github.com/Rullst/Rullst/issues/new?template=bug_report.yml`) in the
browser. It reads, from the current project, the versions in `Cargo.lock` and
the dependency declarations and features in `Cargo.toml` of the packages
Rullst publishes (the names in `.github/release-order.json`, carried in the
CLI; another package whose name starts with `rullst-` is left out), plus
the CLI version, the operating system, the architecture and the `rustc`
version. Version requirements and feature names are copied; `path` and `git`
values, source code and environment values are not.

By default it prints the summary and the URL and then opens the browser at
once, so the collected text reaches github.com before you have read it;
nothing is submitted until you send the issue form. `--no-open` only prints
the summary and the URL, and `--json` prints the same data as JSON
(`rullst.cli-bug-report.v1`) without opening anything.

### `cargo rullst info [--json]` (alias `version`)
Prints the CLI version, platform, `rustc`/`cargo` versions and the detected
project (name, root, `rullst` requirement, features, database family and
source, migration files, Git branch). It reads local files and runs
`rustc --version`/`cargo --version` only; connection URLs are never printed.
`--json` prints:

```json
{
  "schema": "rullst.cli-info.v1",
  "schema_version": "rullst.cli-info.v1",
  "cli": { "name": "cargo-rullst", "version": "13.1.0" },
  "platform": { "os": "linux", "arch": "x86_64" },
  "toolchain": { "rustc": "1.98.1", "cargo": "1.98.1" },
  "project": {
    "name": "shop",
    "root": "/work/shop",
    "relative_root": null,
    "rullst": "13",
    "features": ["default", "orm"],
    "database": { "status": "configured", "kind": "SQLite", "source": ".env" },
    "migrations": { "count": 2, "latest": "m20260101000000_create_users" },
    "git_branch": "main"
  }
}
```

`project` is `null` outside a project; `toolchain` values are `null` when the
tool is missing. `database.status` is `configured`, `not_configured` or
`unreadable` (with `reason`); `rullst` is the version requirement, or `path`,
`git` or `workspace`.

### `cargo rullst new <name>`
Creates a Rullst project from scratch. Since version 12, `new` intentionally
generates one audited application architecture: Active Record for
database-backed code and server-rendered `html!` views enhanced with HTMX for
full-stack pages.

In a terminal, `cargo rullst new` (with or without a name) runs the v13
create wizard; the home screen's **Create New Project** entry runs the same
wizard. It asks, one screen at a time:

1. the project name, when none was given (letters, digits, `_` and `-`,
   starting with a letter; Rust keywords and existing paths are refused). A
   name given on the command line is checked by the same package-name rules
   before the first question;
2. the **starter** — **Blank** (a server-rendered web page with HTMX),
   **API** (the Blank starter as a headless JSON API) or **SaaS**
   (authentication, Stripe billing and a pricing page) — each with a one-line
   description and a compact preview of the file tree it generates. The
   preview is rendered by the real project writers into a private temporary
   directory that is removed immediately; nothing is built and no network is
   used;
3. the **primary database** (Turso and *No database* only for Blank and API);
4. **optional features** (zero or more): AI, Redis adapters, Dockerfile
   and the Turso and SurrealDB add-ons;
5. a **review** of the answers, the file tree and the commands `new` will run
   (the initial migration, unless skipped or database-free), with *Create
   the project*, *Back* and *Cancel*.

↑/↓ (or `j`/`k`, or a digit) moves, Space toggles a feature, Enter confirms
and Esc, Backspace or ← returns to the previous question. On a terminal too
short for every choice, the list scrolls with the highlighted entry and counts
the hidden ones. Cancel and Ctrl+C
create nothing. Colours follow the home screen: `NO_COLOR` removes them and
24-bit colour needs `COLORTERM=truecolor`. Every question has a flag; a
question answered by a flag is skipped. When standard input, output or error
is not a terminal, `CI` is set or `TERM=dumb`, `new` never prompts: without
`--default` it exits with an error that names the flags instead.

After creation, `new` prints numbered next steps: `cd <name>`,
`cargo rullst dev` (which applies pending migrations) and the URL of the
generated welcome page (`http://127.0.0.1:<port>`, where the port comes from
`PORT`, the project's `.env`, `[app].port` in `Rullst.toml`, then 3000; JSON
APIs show a `curl` command instead).

The choices that materially change the generated application:
* **Starter:** Blank, API and SaaS (`--blueprint` values `blank`, `api` and
  `saas`; `api` is the Blank blueprint with `--api`). The LMS, Blog, Portfolio
  and ERP blueprints left the CLI in 13.0.0-alpha.4; LMS and Blog are complete
  applications in the repository's `examples/` directory; see
  [Starters that moved to the examples](#starters-that-moved-to-the-examples).
* **Persistence:** a primary relational backend (SQLite, PostgreSQL, MySQL,
  MariaDB, or bounded Turso-primary for blank/API) plus optional Turso/libSQL
  and SurrealDB capabilities. The optional selector
  accepts zero or more choices and omits capabilities already selected by the
  primary profile or flags. Specialized adapters remain separate from SQLx
  Active Record.
* **Application profile:** the Blank and SaaS starters use the audited `html!`
  SSR/HTMX path; API (`--api`) uses the headless JSON path. Repository,
  Pico.css and Tera foundations remain application-owned APIs and are not
  presented as equivalent generated profiles. HTML scaffolds write htmx
  2.0.11 to `static/htmx-2.0.11.min.js` and its SSE extension to
  `static/htmx-ext-sse-2.2.4.js` (with their licenses).
* **Arguments:**
  * `<name>`: The folder and package name (e.g., `my_startup`).
* **Optional Flags:**
  * `--api`: Scaffolds a headless JSON API from the Blank starter (no HTML view rendering), the same as `--blueprint api`; `--blueprint saas` rejects it instead of ignoring it. Its example write route, `POST /api/messages`, is a bearer machine endpoint: clients send `Authorization: Bearer <API_TOKEN>` with the random `API_TOKEN` written to `.env`, and the server does not start without it (see [which security layer to use](security-layers.md#what-generated-applications-already-have)). The interactive wizard then skips its starter question instead of letting its Blank default replace the flag.
  * `--docker`: Adds a multi-stage `Dockerfile` and `.dockerignore`. The
    `.dockerignore` mirrors the generated `.gitignore`: it excludes `.env` and
    `.env.*` (except `.env.example`), SQLite and DuckDB files
    (`*.db`, `*.sqlite`, `*.sqlite3`, `*.duckdb` and their journals, one list
    shared by both files) and the
    host-local `.cargo/config.toml` described below, so the builder's
    `COPY . .` never sends them to a (possibly remote) builder. An existing
    `.dockerignore` is kept unchanged. Since 13.0.0-alpha.3 the dependencies
    are built in their own cached layer without an extra tool: a `planner`
    stage copies only the manifests, `Cargo.lock` and `rust-toolchain(.toml)`,
    with `fn main() {}` standing in for every target (`src/main.rs`,
    `src/lib.rs`, `src/bin/*.rs`, explicit `path = "*.rs"` targets) and build
    script, and the builder runs `cargo build --release --locked` on that
    skeleton before `COPY . .`, touches the real `.rs` files and builds again
    with `--locked`. Docker reuses the dependency layer until a manifest, the
    lockfile or the set of targets changes; workspace members keep their
    paths. Since v13 the runtime
    stage is `gcr.io/distroless/cc-debian12:nonroot` (glibc, libgcc, libstdc++,
    CA certificates and tzdata; no shell or package manager). It runs as
    UID/GID 10001 with `HOME=/app`, sets the production bind address and copies
    local static/config assets when present. Since 13.0.0-alpha.5 a
    `static-assets` stage (the same `rust` image, with Debian's `brotli` and
    `zstd`) writes the `.br`/`.zst` siblings that `cargo rullst build` writes
    (the same file types and levels) next to the files in `static/`, and the
    runtime stage copies that directory, so the server sends them to browsers
    that accept them; siblings already in `static/` are written again from the
    files the image serves. The builder stage prepares the
    `/app` tree, so an explicit SQLite selection still uses the writable
    `/app/data` directory. Without a shell the image has no `HEALTHCHECK`;
    let the platform probe `/health` and `/ready` over HTTP. The migration job
    runs the binary directly (`/app/<name> db:migrate`). The image size of this
    template has not been measured yet; measure it with `docker image ls` in CI
    or on a machine with Docker. Secrets are never
    embedded and no anonymous volume is declared. Run schema migrations as one
    deployment job before starting or rolling multiple replicas; the generated
    image deliberately does not race migrations from every application process.
    Compose services, persistent-volume ownership, backup/restore and platform
    deployment hardening remain explicit project work. Every starter mounts
    `rullst::health::health_router()`, so the `/health` and `/ready` probes
    used by `make:k8s` manifests and the `deploy` Caddyfile answer `200`
    without authentication.
  * `--turso`: Adds Turso/libSQL as a side store beside the primary database: the direct Hrana HTTP v3 adapter, checked migrations and its real-SQL offline development fallback. It does not imply transparent replication.
  * `--surrealdb`: Adds SurrealDB as a side store: HTTP document CRUD and bounded read-only graph queries.
  * `--mongodb`, `--duckdb` and `--qdrant` were removed in 13.0.0-alpha.5 with their adapters: they are hidden from `--help`, and `new` stops with status 1 before writing anything and names the [MongoDB](recipes/mongodb.md), [DuckDB](recipes/duckdb.md) or [Qdrant](recipes/qdrant.md) recipe.
  * `--nix` and `--buildah` were removed in 13.0.0-alpha.4; see [Advanced deployment](advanced-deployment.md).
  * `--default`: Skips every question and uses deterministic defaults for anything no flag sets (name `app`, Blank, SQLite, no features), intended for CI and reproducible scaffolding.
  * `--blueprint <blank|api|saas>`: Selects the starter; the wizard skips that question. `lms`, `blog`, `portfolio` and `erp` still parse but fail before anything is written, naming the example that replaced them (exit status 1).
  * `--database <sqlite|postgres|mysql|mariadb|turso>`: Selects the primary database; the wizard skips that question. Network databases must be configured before migration bootstrap. The SQLx backends (`sqlite`, `postgres`, `mysql`, `mariadb`) work with every starter. `turso` is accepted only with the Blank starter (web page or `--api`) and has no Nexus, Studio database pages, `Schema` migrations or SQLx ORM; the wizard's choice, `--help` and the review/dry-run screen say so. See [Database Support](database-support.md).
  * `--no-database`: Generates the Blank or API starter without a primary relational database; it conflicts with `--database` and `--blueprint saas` rejects it. Such a project gets no `DATABASE_URL` and, with `--docker`, no SQLite `DATABASE_URL` in its Dockerfile.
  * `--ai`: Enables the umbrella AI facade in the generated manifest and, with the SaaS starter, the Nexus AI assistant (`nexus-ai`, since 13.0.0-alpha.4); without it the SaaS starter's Nexus has no assistant and no `rullst-ai` dependency.
  * `--redis`: Enables the umbrella Redis queue and cache capabilities and the Redis-structures side store (the direct ORM Redis feature).
  * `--skip-initial-migration`: Generates the project without running the best-effort initial database migration. `cargo rullst dev` applies pending migrations when it starts; run `cargo rullst db:migrate` explicitly otherwise.
  * `--dry-run` (v13): Prints the plan (the answers, a compact file tree with the exact number of files and the commands it would run) and exits without creating anything. With `--default` it never prompts; in a terminal without `--default` the wizard's review ends with *Finish the dry run*.
  * `--vcs <git|none>` (v13, default `git`): Like `cargo new`, initializes a Git repository in the new project when `git` is installed and the destination is not already inside a Git work tree; `none` skips it. The generated `.gitignore` keeps `.env`, `.env.*` (except `.env.example`) and `/target` out. Without Git, `new` prints a warning and keeps the project; `cargo rullst audit` checks committed secrets through Git.
  * `--no-ci` (since 13.0.0-alpha.5): Skips `.github/workflows/ci.yml` (formatting, Clippy with `-D warnings`, tests, a daily `cargo audit` and a TruffleHog secret scan, every action pinned by commit SHA) and `.github/dependabot.yml` (Cargo and GitHub Actions, monthly, grouped), which `new` writes otherwise. See [Testing your application](testing-your-app.md).

Since 13.1.0-rc.2, `new` passes each Rust source of the starter through the
installed `rustfmt` (edition 2024) before writing it, so a new project passes
the `cargo fmt --all -- --check` step of its workflow. A `rustfmt` run that
takes longer than 10 seconds is stopped, with the processes it started. When `rustfmt` cannot be started or
is stopped, `new` writes the remaining sources unformatted without starting
it again and prints one warning saying to run `cargo fmt --all` before the
first push. `make:oauth`, `make:age-gate` and `make:privacy` also format the
files they write; without a working `rustfmt` they stop before writing and
the error names `rustfmt` (`rustup component add rustfmt` installs it).

Since v13, `--blueprint`, `--database`, `--no-database`, `--ai` and `--redis`
no longer require `--default`: in a terminal they answer their questions and
the wizard asks the rest. `--api` selects the API starter; `--no-database` and
`--database turso` limit the starter question to Blank and API. The retired
`--hot-reload` still requires `--default` and is rejected.

When the generating Linux host has `mold` or `lld`, the project's
`.cargo/config.toml` selects it to speed up local linking. That file describes
the generating machine only: the generated `.gitignore` and `.dockerignore`
exclude it, so CI runners, teammates and the container builder (which has
neither linker) build with the toolchain default.

Since v13 the generated `Cargo.toml` also has a `[profile.release]` with
`lto = "thin"`, `codegen-units = 1` and `strip = "symbols"`; `panic` stays
`unwind` so one panicking handler cannot stop the server. Release builds take
longer and their backtraces lose symbol names; the [measured release defaults](resource-efficiency-roadmap.md#measured-release-defaults)
state the size and build-time effect on one starter. Since 13.0.0-alpha.4 it
has a `[profile.dev]` as well: the application keeps line tables (file:line in
panics and backtraces) and dependencies are built without debug information,
which shortens debug builds and rebuilds; see [Build times](build-times.md).

Without `--skip-initial-migration`, project creation performs the first Cargo
build before applying migrations. A clean first build can take several minutes,
especially for the larger SaaS profile; the animated status remains visible
while Cargo is working. Later migration and server runs reuse that project-local
build cache.

Preview a starter without writing anything:

```bash
cargo rullst new shop --default --blueprint saas --dry-run
```

For example, the release gate can generate a SaaS starter without prompts or
network-dependent bootstrap work:

```bash
cargo rullst new packaged-saas --default --blueprint saas --skip-initial-migration
```

A deterministic profile can pin the starter, database and optional features:

```bash
cargo rullst new operations-portal --default --blueprint saas \
  --database mariadb \
  --ai --redis --skip-initial-migration
```

Every generated manifest also declares `validator` 0.21 with its `derive`
feature. `#[derive(rullst::Validate)]` expands to `::validator::…` paths that
only a direct dependency resolves, so `ValidatedForm`/`ValidatedJson` DTOs
compile without adding it by hand; Rullst Core already builds that version.

Generated SQLx applications disable the default features of both the umbrella
`rullst` dependency and the direct `rullst-orm` dependency, and select exactly
one strict primary profile (`strict-sqlite`, `strict-postgres`, or
`strict-mysql`; MariaDB uses the MySQL protocol). This prevents an implicit
SQLite default from masking the chosen backend and keeps the other drivers,
including bundled SQLite, out of the build. Turso-primary projects enable
`rullst-orm`'s `turso` feature (which includes SQLx's SQLite driver), and
database-free projects depend on neither the ORM nor a SQLx driver.

#### Generated-project verification boundary

The repository does not treat template rendering as sufficient evidence. A
structural contract materializes 10 internal starter/profile shapes (five
public directly linked layouts plus five legacy DLL layouts retained for
regression) and checks paths, Rust syntax and manifests. A slower four-case
set crosses every starter, hot and non-hot layouts, database/API boundaries and
a SaaS release build, runs every generated test target, and constructs the
public router of each hot-reload project using offline-safe defaults. A
separate seven-case test invokes the public `cargo rullst new` binary and
verifies exact feature selection for SQLite, PostgreSQL, MySQL, MariaDB, AI,
Redis, Turso and SurrealDB across the Blank, API and
SaaS starters plus a polyglot profile. The invocation starts outside the source checkout, proving
that an unpublished pre-release CLI retains its exact matching checkout as a
path source instead of requesting unavailable registry packages.

The public polyglot profile uses `cargo check` in that CLI-level set because a
second test build adds no adapter behavior. SurrealDB and Turso
runtime behavior is exercised by their dedicated ORM matrices instead. These
gates prove reproducible local generation and bounded offline construction;
they do not prove provider accounts, production deployment, browser behavior
or application-specific authorization.

#### Starters that moved to the examples

Since 13.0.0-alpha.4 `cargo rullst new` offers three starters: Blank, API and
SaaS. The other blueprints left the CLI; complete applications in the Rullst
repository, tested in its workspace, replace them:

| Former `--blueprint` | Example | What it shows |
| :--- | :--- | :--- |
| `lms` | [`examples/lms`](https://github.com/Rullst/Rullst/tree/main/examples/lms) | Course catalog, modules and lessons, accessible player, enrollment, owner-bound progress, sign-in and a Nexus admin |
| `blog` | [`examples/blog`](https://github.com/Rullst/Rullst/tree/main/examples/blog) | The blog showcase (a larger application than the old starter) |
| `portfolio`, `erp` | [`examples/blog`](https://github.com/Rullst/Rullst/tree/main/examples/blog) | Their own examples were removed in 13.0.0-alpha.5; the blog example shows the same CRUD with a Nexus back office (their last version is in the `v13.0.0-alpha.4` tag) |

`--blueprint lms`, `blog`, `portfolio` or `erp` still parses but fails before
anything is written: the report names the example directory and its GitHub URL
and exits with status 1. The examples are applications to copy from, not
supported starters: there is no generator or upgrade path behind them. Each
README says how to run it and how to switch its workspace dependencies to the
published crates. Applications generated earlier from these blueprints keep
working: their code is theirs.

### `cargo rullst tour` (v13)
A short guided walkthrough of the main commands in seven skippable steps:
`new`, `dev`, `dash`, `make:*`, `db:*`, `doctor` and `generate:ai-context`.
Each step explains what the command family does, lists commands to try and
offers one read-only example that runs only when you pick it:
`cargo rullst new tour-demo --default --dry-run` for `new` and `--help` for the
others. Next,
Previous (or Esc) and *Quit the tour* move between steps. The tour needs no
network and never creates or changes a project.

```bash
cargo rullst tour          # guided, in a terminal
cargo rullst tour --list   # every step and its example, without prompting
```

Outside an interactive terminal (pipes, `CI`, `TERM=dumb`) `cargo rullst tour`
prints the same list as `--list` and exits successfully.

### `cargo rullst upgrade`
Plans or applies a transactional application upgrade. The target defaults to
the exact installed `cargo-rullst` version; `--to <VERSION>` accepts an exact
version in the same major release train as that CLI. The command fails before
writing anything when the target is older than a managed requirement's lower
bound or than a Rullst package locked in `Cargo.lock`, so an older CLI never
downgrades the project; install a CLI that is not older than the project.

```bash
# Human-readable plan; no writes or dependency resolution
cargo rullst upgrade --dry-run

# Versioned machine-readable plan
cargo rullst upgrade --dry-run --json

# Apply every source rule, not only those introduced after the project's version
cargo rullst upgrade --dry-run --all-rules

# Apply the rules introduced after 13.0.0-alpha.5, for a project already on alpha.6
cargo rullst upgrade --dry-run --from 13.0.0-alpha.5

# Backed-up apply + cargo fix + cargo check
cargo rullst upgrade

# Deliberately inspect a failed partial migration instead of auto-rollback
cargo rullst upgrade --keep-on-failure

# Recover a persisted snapshot, including after interruption
cargo rullst upgrade --restore target/rullst-upgrades/<run-id>
```

The CLI uses Cargo metadata to scope workspace manifests, preserves TOML
comments/order, updates normal, inline, workspace, target-specific and renamed
Rullst dependencies, and reports unversioned path/git entries. Before applying,
it snapshots workspace manifests, the root `Cargo.lock`, Rust sources and the
workflows whose `RULLST_CLI_VERSION` it rewrites under `rullst-upgrades/` in
Cargo's target directory (`target/` unless `CARGO_TARGET_DIR` or
`build.target-dir` moves it; the plan prints the directory before writing);
a failed Cargo gate restores them by default. The
reports use the `rullst.upgrade-plan.v1` schema and include version-selected
source findings.

The v13 CLI's `rullst-upgrade-rules-v4` catalog parses Rust sources
(with `syn`; comments, doc comments and strings never match an API rule), Cargo
manifests and generated project files, and reports each finding as
`MUST-CHANGE` (a compile-breaking or API-shape change) or `REVIEW` (changed
behaviour of an API, feature or configuration in use) with a stable `V13-*`
code, `file:line`, a one-line message and the title of its row in the
[v13 migration guide](migration-v13.md#changes-from-the-published-1210-source).
A rule is reported at every line it matches in Rust sources, scripts and
project files (since 13.0.0-alpha.6; the manifest rules whose rows say so
stay once per manifest): the plan lists a rule's lines in one file on one
entry, in line order (`src/ai.rs:12, 40, 77`), and `--json` has one finding
per location.
Must-change findings stop the command before it changes anything (the plan
and `--dry-run` say so, and the error names each rule's locations and
guidance) unless `--keep-on-failure` asks it to change the versions anyway and
keep the edited files for repair. Review findings do not stop the transaction;
a failed Cargo gate repeats the guidance of `V13-CAPITAL-REMOVED` and
`V13-MAIL-REMOVED` (removed APIs reported for review). A comment
`rullst-upgrade: reviewed V13-…` after the code on a review finding's line, or
alone on the line above it, records that the location was reviewed: the plan
leaves it out, still reports the rule's other locations in that file, and
counts the marked locations (`finding_counts.reviewed` in JSON). Must-change
findings ignore the marker. The plan ends with a link to the migration guide's
checklist for the project's version and the checklists of the later releases
up to the target, or to the table of changes.
Each rule records the release that introduced its change. The plan reads the
project's Rullst version (the oldest version a Rullst requirement admits or
`Cargo.lock` holds); for a project already on a 13.0 prerelease it applies only
the rules introduced after that version and prints how many earlier rules it
skipped and how many findings they would have added. `--all-rules` applies
every rule; a v12 project, or one whose version cannot be read, gets every
rule anyway. `--from <VERSION>` applies the rules introduced after that exact
version instead, to run again the rules of releases the project already moved
past (since the 13.0.0-rc.1 CLI); it cannot be newer than the project's
version or be combined with `--all-rules`. When the project already uses the
target version, the rules introduced in it were skipped too, and the plan says
so with a `WARNING:` line that suggests `--from` with the release before it
(`rule_selection.target_rules_skipped` in JSON).
For a 13.1 or later target the plan lists the defaults that `[app] behavior`
can opt in to when a `Rullst.toml` selects an earlier behavior, or when an
application has none; since 13.1.0-rc.2 it reads `Rullst.toml` at the
workspace root and in every package, names the file when it is not the
root's own, and names a `Rullst.toml` it cannot read instead of leaving the
section out, next to the files the version it shows comes from
(`13.1 (Rullst.toml); could not read app/Rullst.toml`; `behavior_version` in
JSON, with `sources` and `unreadable`).
`update project verify`/`review`/`apply` refuse a preparation with must-change
findings; preparations apply every rule. In JSON, each
`source_findings` element keeps `path`, `line`, `code`, `severity` (`BLOCKER`
or `REVIEW`) and `message` and adds `kind`, `introduced_in`, `migration_row`,
`migration_url` and `note` (what the location needs beyond the rule's
guidance, or `null`); the root adds `finding_counts`, `unscanned_sources`,
`migration_guide` and `rule_selection` (`current_version`, `from_version`,
`all_rules`, `skipped_rules`, `hidden_findings`, `target_rules_skipped`). See the [tutorial](tutorials/36-assisted-framework-upgrades.md#v12-to-v13-source-findings)
and its [rule classification](tutorials/36-assisted-framework-upgrades.md#v12--v13-rule-classification).

Since 12.1, managed requirements use exact `=VERSION` pins. The final
`cargo check --workspace --all-targets --locked` validates the lockfile produced
by `cargo fix` without resolving a different version. Broader dependency ranges
remain an application decision after reviewing the update.

Process-level fixtures upgrade v12 origins, reject retired pre-v12 origins with
v12-first guidance, verify restoration across multiple workspace
members, retain a deliberately failed edit only with `--keep-on-failure`, and
restore that retained snapshot on demand. Symlinked Rust sources are rejected
before a transaction begins. This is recovery evidence for the bounded file and
Cargo operation; it is not an automatic application, database or deployment
migration.

The command does not install the CLI globally, rewrite Axum/SQLx/Tokio imports,
run database migrations, modify secrets or authorization, validate live
providers, or replace the project's test suite. Follow the
[assisted upgrade tutorial](tutorials/36-assisted-framework-upgrades.md) and the
[v13 migration guide](migration-v13.md).

<a id="cargo-rullst-update-check-1210-working-source-unreleased"></a>

### Update notice and installing a newer CLI

The CLI never downloads, verifies or replaces its own binary. Install a newer
one with Cargo, using its exact version:

```bash
cargo install cargo-rullst --version =VERSION --locked
```

At most once a day, in an interactive terminal, `cargo rullst` tells you when a
newer release of its major is on crates.io: a newer stable release, or for a
prerelease CLI also a newer prerelease. The notice prints that exact command
(`A newer cargo-rullst is available: cargo install cargo-rullst --version =X
--locked`) on the home screen, or on standard error after a command finishes.
It never delays or fails a command:

- the crates.io catalog is fetched in a background thread at most once a day
  (one bounded HTTPS request, 4 seconds in total, no redirects) and kept in
  the private user cache (`$XDG_CACHE_HOME/rullst-update-v1`,
  `$HOME/.cache/rullst-update-v1` or `%LOCALAPPDATA%\rullst-update-v1`;
  unsafe owners, permissions or links make it unusable);
- the notice itself reads only that cache, and the day of the last notice and
  of the last request are small stamps in `rullst-ui-v1/` in the same cache
  base;
- `RULLST_DISABLE_UPDATE_CHECK=1`, `CARGO_NET_OFFLINE=true`, `CI`, and any
  standard stream that is not a terminal silence it completely: no request,
  no file and no output.

**Removed in 13.0.0-alpha.4:** the self-updater (`update check`,
`update verify`, `update stage` and `update install review|apply|recover`)
and the CLI half of `update guided` (`--scope`, `--root`, `--allow-major`,
`--prerelease`). The native CLI executables and their manifests stay
attached to each GitHub release and can be checked by hand as described in
[Verifying a release](https://github.com/Rullst/Rullst/blob/main/SECURITY.md#verifying-a-release).

<a id="cargo-rullst-update-guided-1210-working-source-unreleased"></a>

### `cargo rullst update guided` (since 12.1.0)

```bash
cargo rullst update guided --to VERSION --project ./my-app
cargo rullst update guided --to VERSION --project ./my-app --offline
```

This interactive entry point composes the isolated project commands described
below: prepare, verify, review and apply. `--to` must be in this CLI's major,
because the running CLI carries only its own major's migration rules; to move
to another major, install that CLI first and run its guided flow. Each complete
review appears before its own default-no confirmation. The flow reuses the
exact version, directories and review digest without shell commands or manual
copying. It reports elapsed milliseconds per executed stage, excluding time
spent answering prompts. Declining stops before the next operation; completed
steps and their recovery records remain available.

Project verification asks whether Cargo may use the network and requires
explicit consent to execute trusted build scripts, macros and tests.
`--offline` keeps it offline. Feature selection and command deadlines use the
same `--all-features`, `--features`, `--no-default-features` and
`--timeout-seconds` options as project verification. PATH, databases and
deployments are not changed.

Piped input/output rejects before I/O; use the explicit commands with JSON and
review digests for automation. This flow does not bypass ownership or recovery
checks.

<a id="cargo-rullst-update-project-prepare-1210-working-source-unreleased"></a>

### `cargo rullst update project prepare` (since 12.1.0)

Prepare dependency edits in a private source copy for review:

```bash
cargo rullst update project prepare --project ./my-app --to VERSION --json
```

The project must be a Git working directory containing `Cargo.toml`. The default
target is this CLI's exact version, within its major train. Tracked and
non-ignored untracked files are copied with their current contents, including
uncommitted edits and tracked deletions. The root `Cargo.lock` is retained even
when ignored by an older generator. Other ignored files are omitted; tracked
secrets are still tracked inputs. The original files and Git index are not
edited. Limits are 100,000 entries, 64 MiB/file and 512 MiB/source snapshot;
the two copies can consume about 1 GiB before any build.

The command rejects linked/special inputs, unsupported paths, unknown migration
origins, ambiguous/unversioned managed dependencies and version/lockfile
downgrades. It accepts source majors 12 and 13 and records the
`rullst-upgrade-rules-v4` source findings in the plan; verification, review and
application refuse a preparation with must-change findings (fix them in the
original project and prepare again), while review findings stay in the plan.
Older applications first upgrade to v12 with the v12 CLI. The
exact-version editor preserves TOML
comments. Offline, locked, dependency-free Cargo metadata enumerates workspace
members inside the copy. Rustup auto-installation is disabled using its
[documented environment setting](https://rust-lang.github.io/rustup/environment-variables.html);
Git and Cargo must already be installed on absolute trusted PATH entries.
Every Cargo/rustc invocation in a project copy (preparation, verification,
review and apply) runs with `RUSTUP_TOOLCHAIN` pinned to the caller's
toolchain: an inherited `RUSTUP_TOOLCHAIN` (rustup sets it for `cargo rullst`),
otherwise rustup's configured default. A `rust-toolchain`/`rust-toolchain.toml`
in the project, including a `path` toolchain, is therefore not honored. Run the
CLI from outside an untrusted project: invoking `cargo rullst` inside it lets
rustup select that project's toolchain for the CLI process itself.

The result points to `before/`, `candidate/` and `preparation.json` inside the
private update cache. JSON uses `rullst.project-preparation-result.v1`, with a
`rullst.project-preparation.v1` record of original file hashes and absences.
Compare the two trees and inspect the plan. Failed preparation removes its own
new staging directory. Successful preparations remain for review and can be
deleted by the caller after use.

Preparation executes no builds, procedural macros or tests, does not resolve a
new candidate lockfile, and authorizes neither execution nor application. The
copy is not a sandbox. Candidate verification, review, application and
recovery are described below. The existing `upgrade` command remains separate.

<a id="cargo-rullst-update-project-verify-1210-working-source-unreleased"></a>

### `cargo rullst update project verify` (since 12.1.0)

Review the commands and then explicitly authorize trusted project execution:

```bash
cargo rullst update project verify --prepared PATH --dry-run --all-features
cargo rullst update project verify --prepared PATH --allow-project-code --all-features --json
```

`PATH` is the private directory returned by preparation. The command validates
its records, before/candidate copies and current original files under an
exclusive operation lock. Unknown/stale inputs and unresolved migration findings
fail before project code runs. Fix findings in the original and prepare again.
Builds and tests use another fresh private copy, preserving the reviewed copy.

The sequence probes `rustc --version --verbose` and `cargo --version`, resolves
`Cargo.lock` with `cargo update --workspace`, checks all workspace targets, and
runs workspace tests with the resolved lockfile. That resolution keeps every
existing lock entry the edited manifests still accept and resolves only what
the dependency edits require; it does not upgrade unrelated pins (a missing
lockfile is resolved in full). Every managed Rullst package must resolve to the
exact target.
Default features apply unless `--all-features`, `--features names` or
`--no-default-features` selects another policy. This verifies that policy only;
application-specific service/browser/deployment tests remain separate.

Cargo is offline by default. `--allow-network` permits dependency retrieval but
cannot override `CARGO_NET_OFFLINE=true`. Rustup does not install missing
toolchains, and the project's toolchain file is ignored as described above; set
`RUSTUP_TOOLCHAIN` explicitly to verify with the project's pinned channel. `--timeout-seconds` bounds each command (default 900, range 1–3,600);
stdout/stderr are each capped at 8 MiB. Private logs retain failed Cargo output;
failure, cancellation or timeout never records acceptance. Builds/tests inherit
the caller's environment and can affect external files, databases or services:
this copy and process cleanup are not a sandbox. Use trusted projects only.

Success emits `rullst.project-verification.v1` and a private `verification.json`
with commands, log hashes and final file digests. Its verified candidate has the
resolved lockfile; original files are not edited. Source or baseline changes
during verification and unexpected candidate writes are rejected. Review the
complete diff and logs; compiler overrides/wrappers require separate review.
The report is not a reusable apply token and grants no application/deployment
authority. Final native application/recovery acceptance remains open.
Retained source copies can consume up to about 2 GiB, plus build outputs/logs.

### `cargo rullst update project review` (since 12.1.0)

```bash
cargo rullst update project review --verified PATH --json
```

Use `verified_directory` from the verification result. Review validates the
stored command policy, successful statuses, bounded logs, original/prepared
files and verified candidate again under operation locks. Changed evidence is
rejected. Git produces the full dependency diff with external helpers, text
conversion and paging disabled; output is bounded to 8 MiB. No build/test runs
and original files remain untouched.

JSON (`rullst.project-review-report.v1`) contains the `review` record
(`rullst.project-review.v1`) with before/after file hashes, the full `diff`
and `review_sha256` binding its evidence and contents. The digest is not
authorization to apply changes; review does not invoke the legacy in-place
upgrade command. The digest also binds the source access policies.

### `cargo rullst update project apply|recover` (since 12.1.0)

```bash
cargo rullst update project apply --verified PATH --approved-review SHA256 --json
cargo rullst update project recover --verified PATH --approved-review SHA256 --json
```

After reviewing the complete diff and logs, supply that exact `review_sha256`.
Stop editors/builds and other writers first. The CLI revalidates all evidence,
locks the canonical source within the configured private cache, stages every
replacement and persists an intent before changing any original. Only reviewed
workspace manifests and the root lockfile can change. Original hardlink aliases
are not truncated, and a newly created lockfile cannot overwrite a competing file.

Recovery checks every target before restoring any file. A changed file must match
this operation's before or after state and access policy; later conflicting edits
are refused. Unrelated files remain untouched. A root lockfile originally absent
is removed only if it still matches the recorded created file. Repeating recovery
is supported. Keep both private source copies and `application.json` until finished.

Replacement is atomic per file, not for the whole workspace. Partial failures
retain recovery evidence and report progress. Unix mode/owner/group and Windows
owner/group/DACL/integrity label are bound to the review (1 MiB total policy budget). Unix extended ACLs/xattrs and special
mode bits (except the SELinux `security.selinux` label, which the replacement
staged in the same directory receives like any new file there), Windows read-only/special attributes, alternate streams, resource/central-access
policies and policies that cannot be
recreated exactly require manual handling. Other updater cache configurations and
filesystem aliases do not share the lock. Forced termination during staging may
leave sibling `.rullst-update-stage-*` files. Timestamp and Windows audit-policy preservation are not implemented;
files that require them need manual handling. Native and process-interruption/power-loss acceptance remains pending.
Recovery does not undo application-code effects, databases or deployments.

### `cargo rullst pkg <action> [name]`
Adds or lists `rullst-*`/`rullst_*` crate dependencies in the local
`Cargo.toml`. It executes no package code, queries no registry and changes no
application routing; Cargo resolves the crate on the next build.
* **Subcommands:**
  * `add <package_name>`: Adds the dependency (e.g., `cargo rullst pkg add rullst-auth`) to `Cargo.toml` with this CLI's version as its requirement; an existing entry is left unchanged. In a virtual workspace manifest it adds the entry to `[workspace.dependencies]`, for members to use with `{ workspace = true }`.
  * `list`: Scans and lists all active `rullst-*` community extensions installed in your project (the workspace dependencies of a virtual workspace manifest).

An unknown action, or `add` without a package name, fails with a non-zero exit
status.

### `cargo rullst add`
`cargo rullst add <capability> [--dry-run]` (v13) enables a facade capability
in an existing project. Capabilities: `mail`, `auth`, `ai`, `nexus` and
`studio`; the frontend tools `tailwind` and `alpine` are described
[below](#frontend-tools-cargo-rullst-add-tailwind-and-cargo-rullst-add-alpine).

It runs only at the root of a Rullst project (a `Cargo.toml` whose
`[dependencies]` declare `rullst`), asks nothing and:

1. enables the capability's `rullst` feature in `Cargo.toml`. The edit keeps
   comments, formatting and the other features; a feature that already
   implies it (for example `mailer` or `auth-sqlite`) counts as enabled;
2. appends the capability's variables to `.env.example` under a
   `# ── <Capability> (added by cargo rullst add …) ──` heading, creating the
   file when it is missing. Values are placeholders, empty or `mock_*` (the
   offline mocks of AGENTS.md 3.5), never real secrets; a variable that is
   already assigned or commented out is not repeated. `.env` is changed only
   when it lacks a variable the application needs to start in development,
   and then receives the same mock value and is reported; none of the current
   capabilities needs one, so `.env` stays as it is;
3. prints the wiring code to paste and where it goes. Generated projects have
   no marked insertion points, so `add` never edits application source;
4. prints one to three next steps.

| Capability | `rullst` feature | `.env.example` | Next steps |
| :--- | :--- | :--- | :--- |
| `mail` | `mail` | `MAIL_FROM`, `# MAIL_DRIVER`, `# RESEND_API_KEY` | `make:mail Welcome`, `dev` |
| `auth` | `auth` | `APP_KEY` placeholder | `auth`, `make:mfa` |
| `ai` | `ai` | `OPENAI_API_KEY=mock_openai_key`, commented Anthropic, Gemini and Ollama entries | `make:chat-session`, `generate:ai-context` |
| `nexus` | `nexus` | empty `NEXUS_ADMIN_USERNAME` and `NEXUS_ADMIN_PASSWORD` (required by release builds unless Nexus uses the application's sign-in, `NexusAuthPolicy::application`) | `dev`, then `/nexus` |
| `studio` | `studio` | none | `dev`, then `http://127.0.0.1:5555` |

Running it again changes nothing and reports that the capability is already
enabled. `--dry-run` prints the planned diff of every file and writes nothing.
Outside a project it fails with the shared error report (exit status 1); an
unknown capability is a usage error (exit status 2).

```bash
cargo rullst add mail --dry-run
cargo rullst add mail
```

`cargo rullst add browser-tests` (since 13.0.0-alpha.5) enables no feature: it
writes pinned Playwright and axe-core checks under `tests/browser/` and
a `browser-tests.yml` workflow in the application's `.github/workflows/`, which open every page of the
`PAGES` list in `src/security_tests.rs` in Chromium, Firefox and WebKit. A
file that already exists with other content is kept and reported. See
[Testing your application](testing-your-app.md#browser-tests).

#### Frontend tools: `cargo rullst add tailwind` and `cargo rullst add alpine`

Since 13.0.0-alpha.5 `add` also takes two opt-in frontend tools. They change
no Cargo feature; each is a pinned download verified by checksum before
anything is written, and `--dry-run` downloads and writes nothing:

| Tool | Download (pinned) | Writes |
| :--- | :--- | :--- |
| `tailwind` | Tailwind CSS v4.3.3 standalone CLI for the host, SHA-256 checked, cached per user and re-checked before every use | `assets/css/app.css`; builds `static/app.css`; links it in the layout; `/static/app.css` in `.gitignore` unless tracked; BuildKit stages in a generated Dockerfile |
| `alpine` | `@alpinejs/csp` 3.17.5 npm tarball, checked against its `dist.integrity` (SHA-512) | `static/vendor/alpine-csp.min.js`, `static/js/alpine-components.js`; two deferred scripts in the layout |

The layout is edited only when exactly one `html!` in `src/` closes `<head>`
on its own line; otherwise the exact `html!` line (using
`rullst::assets::url`) and where it goes are printed. With `tailwind`,
`cargo rullst dev` runs `tailwindcss --watch` beside the server and
`cargo rullst build` writes the minified stylesheet before pre-compression.
The command stops, writing nothing, when `assets/css/app.css` exists without
importing `tailwindcss` or `static/app.css` exists and was not built by
Tailwind. See the [frontend guide](frontend.md) for the CSP rules, what the
Alpine CSP build cannot parse, and how to bump either pin.

```bash
cargo rullst add tailwind --dry-run
cargo rullst add tailwind
cargo rullst add alpine
```

### `cargo rullst ui add` and `cargo rullst ui list` (13.0.0-alpha.5)

`cargo rullst ui add <component>... [--all] [--force] [--dry-run]` copies UI
components into the project as Rust source the application then owns; `ui
list` prints them with their files. Components: `button`, `badge`, `alert`,
`card`, `form`, `table`, `pagination`, `dialog`, `menu`, `tabs`, `toast`.

| Writes | When |
| :--- | :--- |
| `src/ui/<name>.rs` | each named component, and the ones it uses (`dialog` and `menu` use `button`) |
| `static/ui/<name>.js` | `dialog`, `menu`, `tabs`, `toast`: a same-origin ES module their markup loads with `rullst::assets::url` |
| `src/ui/mod.rs` | created with `#![allow(dead_code)]` and a `pub mod` line per component, or extended with the missing lines |
| `mod ui;` | added to `src/main.rs`, or `pub mod ui;` to `src/lib.rs` when the project has one; printed when the crate root cannot be read |

It runs only at the root of a Rullst project. Running it again changes
nothing. A copied file whose content differs from this CLI's copy stops the
command before anything is written (exit status 1); `--dry-run` prints the
planned files and their diff and writes nothing, `--force` replaces the
differing copies, `--all` copies every component. When the project does not
use Tailwind CSS, an interactive terminal is asked whether to run `cargo
rullst add tailwind` first (Yes by default); in scripts, CI and with
`--dry-run` the components are copied and the command to style them is
printed. A project locked to a `rullst` older than 13.0.0-alpha.5 (no
`rullst::assets::url`) is told to run `cargo rullst upgrade` first. Each
component's options, accessibility and CSP notes are in the [frontend
guide](frontend.md#components).

```bash
cargo rullst ui list
cargo rullst ui add dialog menu --dry-run
cargo rullst ui add --all
```

---

## 🛠️ 2. Architecture Scaffolding (`make:*`)

Rullst generators write the files described under each command. Some commands
also register modules and refresh `.llms.txt`; this is command-specific, and a
failed best-effort context refresh does not roll back generated source.
`make:controller`, `make:model`, `make:middleware`, `make:worker`,
`auth`, `make:billing`, `make:cors` and `make:jwt` also refresh
the `generate:diagram` output `diagram.md` when the project has one: a
scaffold never creates it (run `cargo rullst generate:diagram` for that), and a
`diagram.md` the generator did not write is kept and reported instead of
replaced. Likewise, `.llms.txt` and `.rullst/context-map.json` are refreshed
only in a project that has them (`cargo rullst new` writes them). Review the
diff and run `cargo check` after scaffolding.

Since 13.1.0, the Rust that `auth`, `generate:models` and the `make:*` commands
write is formatted with the installed `rustfmt`, so a project that passed
`cargo fmt --check` still passes it right after the command. A file the project
already had is formatted only when it was formatted before the command;
otherwise the command adds its lines and leaves the layout alone. A file whose
lines end with CRLF keeps that ending. Without
`rustfmt` the files are written as rendered and the command says so.

`auth` and the generators for chat, billing, mail, workers and IoT enable the
`rullst` features their code needs. `make:model`, `make:resource`,
`make:migration` and `generate:models` do not choose a database driver for you:
in a project without the `orm` feature (a `--no-database` starter, for example)
they write the files and, since 13.1.0, name the features to add. The `db:*`
commands print the same hint before they run the application.

### The Rullst version check

The CLI generates code for its own minor release: the 13.1 CLI writes
`rullst::extract` and `rullst::middleware` paths, which Rullst 13.0 does not
have. Since 13.1.0-rc.2, every `make:*` command except `make:k8s` (which
writes no Rust) first reads the project's `rullst` requirement in
`Cargo.toml` and stops, before writing anything, when that requirement admits
a release older than the CLI's minor (`"13"`, `"13.0"`, `"=13.0.0"`,
`"~13.0"`, `">=12"`, …) and `Cargo.lock` does not already resolve `rullst`
to the CLI's minor or a newer one. The error names the requirement, the
locked version and the CLI's version, and gives the fix: `cargo rullst
upgrade --dry-run`, then `cargo rullst upgrade`, which moves every Rullst pin
to the CLI's version, or a `rullst = "<version>"` pin (`=13.1.0-rc.2` for a
release candidate CLI) followed by `cargo update`.

An earlier prerelease of the CLI's minor counts as older too, since a later
one may add items: `=13.1.0-rc.1` is stopped by the 13.1.0-rc.2 and 13.1.0
CLIs. A patch release is not: 13.1.0 is current for a 13.1.1 CLI. A `path`, `git` or workspace-inherited
(`workspace = true`) `rullst` dependency is not compared, since its version is
not in the project's `Cargo.toml`, and neither is a requirement that does not
parse. Outside a project the generator reports that itself. To generate
anyway, for example when you know the generator's output builds on your
release, add `--allow-older-rullst`; `cargo rullst doctor` keeps reporting the
older pin.

### `cargo rullst make:resource <name>`
Scaffolds the bounded starting files for a CRUD resource in one command: a
Model (`src/models/<name>.rs`), Migration
(`src/migrations/m<timestamp>_create_<plural>.rs`, for example
`create_categories` for `Category`), Controller
(`src/controllers/<name>_controller.rs`), and HTML view placeholders
(`views/<name>/index.html` and `views/<name>/form.html`; since
13.0.0-alpha.5 they use Tailwind utility classes only when the project uses
Tailwind, and plain markup otherwise). It does not infer
application fields, register routes, establish ownership/RBAC, or turn the
placeholder handlers into a complete authorized CRUD implementation. Like
`make:model --migration`, it keeps an existing model and does not add a second
create-table migration for it. Mount the
routes behind the canonical security baseline, render request-scoped CSRF
tokens in state-changing forms, complete validation/persistence, and run the
application's authorization-negative tests.
* **Arguments:** `<name>` (e.g., `Product` or `product`).
* **Optional Flags:**
  * `--api`: Scaffolds a headless JSON API resource controller instead of HTML views.

### `cargo rullst make:controller <name>`
Generates `src/controllers/<name>_controller.rs` (`posts` and
`PostsController` both produce `posts_controller.rs`) with placeholder CRUD
handlers (`index`, `show`, `store`, `update`, `delete`). It registers the
module in `src/controllers/mod.rs` and adds `pub mod controllers;` to
`src/main.rs` when that file exists; it does not add application routes
automatically.
* **Arguments:** `<name>` (e.g., `UsersController` or `users`). A name whose
  module or type would not be a non-keyword Rust identifier (for example
  `Bad.Name`) is rejected before any file is edited.
* **Optional Flags:**
  * `--api`: Instead of returning HTML Views via the `html!` macro, the generated methods will automatically extract/return `Json<T>`. The command prints the `routes!` lines (`/api/<name>` and `/api/<name>/{id}`) and the `MachineEndpoint::bearer` lines for `machine_endpoints()` in `src/main.rs`: a write route registered there requires the bearer API token. A write route left out of `machine_endpoints()` is guarded only by the browser CSRF check, which refuses a plain request with 403 but is not authentication: any client that sends a `rullst_csrf` cookie and the same value in `X-CSRF-Token` passes it. Register every write route. Since 13.1.0-rc.2 the generated `store`, `update` and `delete` handlers take a `MachineCaller` argument, so a write route left out of `machine_endpoints()` answers `401` instead of running (see [requiring the machine credential in a handler](security-layers.md#requiring-the-machine-credential-in-a-handler)).

### `cargo rullst make:model <name>`
Creates a model struct in `src/models/` with the ORM annotations. SQLx projects
receive `#[derive(Debug, Clone, Orm)]`, which also implements `FromRow` (since
13.0.0-alpha.4), and import only what it uses (`use rullst::db::{Orm,
RowSnapshot};`), so the new file compiles without warnings;
Turso-primary projects receive
`#[derive(rullst_orm::Orm)] #[orm(backend = "turso", full_row_save)]` (Turso
models write every column on `save()`, which every model must declare since
13.0.0-alpha.6) and an `i64` primary key. Backend detection reads the generated manifest and does not treat an
additive `--turso` integration as the primary ORM. Like `make:resource`, it
rejects a name whose module or type would not be a non-keyword Rust identifier
(for example `Match`, which would declare `pub mod match;`) before writing.
* **Arguments:** `<name>` (e.g., `BlogPost`).
* **Optional Flags:**
  * `--migration` or `-m`: Simultaneously generates a reversible migration with the correctly pluralized table name. An existing model file is kept, and the migration is skipped when the model already existed or a `*_create_<table>.rs`/`*_create_<table>_table.rs` migration exists, since a second create migration would drop the live table on rollback.

### `cargo rullst make:chat`

Scaffolds a tenant-isolated person-to-person realtime chat feature on Core's
realtime engine and the SQLx database layer (SQLite, PostgreSQL, MySQL or
MariaDB; distinct from `make:chat-session`, which scaffolds AI conversation
memory, so both can coexist in one project). A Turso-primary project is
refused before anything is written: the generated models and controller use
SQLx query builders, and there is no Turso version of them. It generates and
registers:

- `src/models/realtime_chat.rs` (`ChatRoom`, `ChatRoomMember`, `ChatRoomMessage`, `ChatMessageReport`),
- `src/controllers/realtime_chat.rs` (`ChatHub`, SSR `html!` room view, live `RealtimeSse::channel_revalidated` stream, `TenantRealtime`, `TenantPresence`, per-member `RateLimiter`, message reporting, and moderator/admin actions), and
- a reversible migration for `realtime_chat_rooms`, `realtime_chat_members`, `realtime_chat_messages`, and `realtime_chat_reports`.

```bash
cargo rullst make:chat
cargo rullst db:migrate
```

Every route checks `TenantContext` and the caller's own active, unbanned
room membership (`RbacGuard::authorize_owner_or_role` on the membership row it
loaded; membership is revalidated periodically while the SSE stream stays
open); moderation needs the room role `moderator` or the `admin` role
(`RbacGuard::authorize`). Like `make:chat-session`, the command enables the
required `orm` and `security` umbrella features if needed and refuses to
overwrite an existing scaffold. Since 13.1.0-rc.2 it prepares every file it
writes or edits (the three files above, `Cargo.toml`, the `mod.rs` files and
`src/migrations/mod.rs`) before writing any, refuses an existing output
(including a dangling symlink) or a symlink inside the project, and removes
what it wrote if a later write fails, so a refused or failed run leaves the
project as it was and can be run again.

The application adds three things itself, which the command prints:

- **Mounting.** Create one `ChatHub::new()`, keep a clone, and mount
  `controllers::realtime_chat::router(hub.clone())` behind your authenticated
  `TenantContext` and `UserContext` middleware.
- **Shutdown.** Serve with
  `Server::new(app).run_with_shutdown(3000, hub.shutdown_signal())`.
  `ChatHub::shutdown_signal` waits for Ctrl+C or `SIGTERM`, the signals
  `Server::run` drains on, then ends every open chat stream; with
  `Server::run` alone an open stream holds the graceful drain until its
  `max_lifetime`, 30 minutes by default. `ChatHub::end_streams_after(signal)`
  does the same after a future of your own.
- **Rooms and memberships.** Nothing creates a `ChatRoom` or a
  `ChatRoomMember` (role `member` or `moderator`); until your application
  does, every chat route answers `404` or `403`. There is no unmute, unban or
  unhide action.

`GET /chat/rooms/{id}` renders a page with Core's `render_page_with_head`,
which loads htmx, and adds `/static/htmx-ext-sse-2.2.4.js` with the request's
CSP nonce (both files are in the `static/` of a project created by
`cargo rullst new`); an htmx request gets the room fragment, which your own
layout can embed instead. A hidden message is removed from open pages by an
out-of-band delete sent on the stream. A user id that presence cannot hold
(over 128 bytes, or a character outside `[A-Za-z0-9._:/-]`, such as an e-mail
address) streams without being counted online.

The migration keeps one room per tenant and slug, one membership per member
and room, and one report per member and message (a second report answers
`409 Conflict`); it indexes the visible history of a room and the report queue,
and deleting a room deletes its members, messages and reports. Keyed text
columns are `VARCHAR`, because MySQL and MariaDB cannot index `TEXT`. A member
holds at most four live streams at once (`429 Too Many Requests` beyond that)
and files at most 10 reports a minute. `RealtimeSse` admits 1,024 streams per
process by default, shared by every tenant; raise it with
`RealtimeSseConfig::with_max_connections` in `ChatHub::new` when more members
are online at once.

### `cargo rullst make:chat-session`

Adds application-owned conversational memory for the project's primary ORM.
It generates and registers `ChatSession` and `ChatMessage`, a reversible
migration, and `StatefulChat`. SQLx and the bounded Turso-primary profile receive
backend-specific code; the command also enables the `orm` and `ai` umbrella
features if necessary.

```bash
cargo rullst make:chat-session
cargo rullst db:migrate
```

Save the generated `ChatSession` before constructing `StatefulChat`. Each
service instance serializes concurrent sends, restores the newest 100
messages in chronological order (since 13.1.0 with the newest 10 `system` rows
before them when those are older, so 110 rows at most; the migration creates
the index on `(session_id, id)` that both queries use), checks the user message with the AI guardrail,
persists it before provider dispatch and persists the assistant response only
after success. A message this check refuses is returned as an error and not
persisted; an earlier user or assistant message that the guardrail refuses when
it is sent again is replaced in the request by a fixed placeholder, and a
refused `system` row fails the call before anything is saved (since 13.1.0-rc.2; a service generated
earlier needs [an edit](migration-v13.md#stored-conversations)). This check
runs on Tokio's blocking pool without a limit of its own, so put a concurrency
limit on the route, such as tower's `ConcurrencyLimitLayer`; a rate limit
bounds how many chats start, not how many run at once. Database and
provider failures are returned as `StatefulChatError`; they are never silently
discarded. Multi-process ordering, tenant authorization, retention and deletion
remain application responsibilities. The command refuses to overwrite an
existing chat scaffold.

The service returns and stores replies without judging them, so that a paid
reply holding an HTML example is kept. The command generates no page: the page
that shows a reply must not load remote content from it. `html!` escapes a
`String` such as `{reply}`; a page that renders the reply's Markdown must
sanitize the HTML and drop images from other origins (Core's default CSP allows
images from the same origin and `data:` URLs only).

### `cargo rullst make:middleware <name>`
Generates a standard Axum/Rullst Middleware struct in `src/middlewares/`. Perfect for injecting headers, checking authentication, rate limiting, or logging.
A name whose module and function would not be a non-keyword Rust identifier is
rejected before any file is edited.

### `make:island`, `make:live` and `build:client` (removed)
These commands were removed in 13.0.0-alpha.5 with WebAssembly islands and
Live components. Running one, with any arguments, prints what replaces it and
exits with status 1; they are hidden from `--help` and completions. Use htmx
and native HTML, and `rullst::realtime::RealtimeSse` for server pushes; see the
[migration notes](migration-v13.md#upgrading-an-alpha4-application-to-alpha5).

### `cargo rullst make:worker <name>`
Creates an asynchronous background worker in `src/workers/` against the queue
backends currently implemented in Core (memory, SQLite, and optional Redis).
RabbitMQ is not generated by this command. The generated handler logs only the
job name and its number of payload fields, never the payload itself, because
jobs often carry addresses, tokens or other personal data. When the `rullst`
dependency enables no queue backend, the command enables `queue-sqlite`, and it
prints the startup lines: a SQLite queue in the application's `DATABASE_URL`
(read with `rullst::config::project_setting`, so `.env` counts), or a Redis
queue on `REDIS_URL` when `queue-redis` is enabled, then the worker started
before the server and `worker_handle.shutdown().await` after `Server::run`
returns. The printed code logs an error that `shutdown` returns rather than
returning it from `main`: `shutdown` also returns the first worker error not
yet read with `next_error()`, a job that failed earlier included, so `?` would
make every normal stop after such a failure exit with an error. The 13.0 CLI printed a handle kept alive for the application's
lifetime and never shut down: dropping it aborts the worker, so a job in flight
at a restart stays `processing` until its lease stalls (`stalled_after`, 600
seconds by default) and counts toward the five stalls that fail it.

### `cargo rullst make:migration <name>`
Generates a timestamped reversible Rust migration for the project's primary
backend. SQLx projects use the schema DSL; Turso-primary projects use
`TursoMigration` and parameterized `TursoStatement` values, and regenerate a
fallible typed migration registry. The name is lowercased with `-` mapped to
`_` and otherwise kept intact (`modify_users_email` produces
`m<timestamp>_modify_users_email`); names with other characters, such as
`add_index.v2`, are rejected. Regenerating `src/migrations/mod.rs` fails, naming
the file, when an `m*.rs` file there is not a valid Rust module name. Since
13.1.1, a file whose name does not start with `m` and a digit counts as a
migration only when it has a `MigrationImpl` or a `pub fn migration()`, so a
helper such as `my_helpers.rs` is left alone. The
generators that add migrations (`make:migration`, `make:model --migration`,
`auth`, `make:mfa`, `make:oauth`, ...) generate the `pub mod m...;` lines and
`get_migrations()` of that file again while both are as they wrote them; the
project's own items there, such as `pub mod seeds;`, are kept.

Once the project edited those lines or that function, the commands only append.
A migration that the file names nowhere goes to the end of the list, when
`get_migrations()` is one `vec![...]` or `Ok(vec![...])`, and to the end of the
`pub mod` lines. Since 13.1.1, one that the file names only in a comment, such as
a migration whose lines you commented out, stays unregistered, and the command
says so. Nothing there is changed or removed: the command prints what is
left to do by hand, such as the lines of a migration whose file is gone, or a
migration that the file names outside `get_migrations()`. With any other
`get_migrations()`, for example one that also calls
`all.extend(plugin::migrations())`, the file is left unchanged: the command
writes its other files, then fails with the code to add and the place for it.
Do not run it again then; follow the steps. When `mod.rs` has a syntax error,
the command stops before it writes anything.

### `cargo rullst make:migration:auto`
Takes no arguments and compares the `#[derive(Orm)]` models under `src/`
with the SQLite database named by `DATABASE_URL` in `.env`. Without a
`.env`, without a `DATABASE_URL` (a `--no-database` project), with a
non-SQLite URL or in a Turso-primary project there is nothing to compare: it
prints a "No migration generated" report naming the reason and exits with
status 1. When the database already matches the models it writes nothing and
exits with status 0; only a written migration is followed by the
`cargo rullst db:migrate` next step. It ignores framework tables
(`migrations` and `rullst_*`) and writes a migration only for
additive changes (new tables or columns), with drops of model-less tables or
columns included as commented-out code for review. When only such destructive
differences remain, it lists them and writes no migration. Column types follow
the field's Rust type: `i8`/`i16`/`i32` use `integer`, `i64` `big_integer`,
`f32`/`f64` `float`, `bool` `boolean`, `String`, `SecretString` and `Json`
use `string`, and the ORM's date/time types `Timestamp`, `DateTime`, `Date`
and `Time` (matched by the last path segment, also inside `Option`) use
`timestamp_tz`, `timestamp`, `date` and `time`. A `DateTime` with generic
arguments, such as a `chrono` `DateTime<Utc>` left in a model, is declared as
`timestamp_tz` with a warning that points to `V13-ORM-CHRONO-TYPES`. A new
table declares non-`Option`
fields `NOT NULL`. A required field added to an existing table is declared
`NOT NULL DEFAULT 0`, `0.0` or `''` (a commented backfill to review); a
required date, encrypted or JSON field added to an existing table has no
neutral value and is refused. Any other type (for example `Vec<u8>`, `Uuid` or
an application enum) is refused, naming the field, and nothing is written; add
such columns with `make:migration`.

### `cargo rullst make:billing`
Scaffolds a SaaS billing starting point with subscription models, authenticated
billing routes, and signed-webhook integration points. Provider credentials,
tenant policy, and deployment behavior still require application configuration.
It needs the SQLx database layer (SQLite, PostgreSQL, MySQL or MariaDB). Since
13.0.0-alpha.5 it refuses a Turso-primary project before writing anything;
Turso is supported only as the primary database of the Blank and API starters.
* **Optional Flags:**
  * `--model <MODEL>` (default `User`): The billable model; the subscription
    and customer tables reference it through a `<model>_id` column (`Team`
    gives `team_id`).

Empty or `mock_*` credentials select a local development fixture, which is
refused in production. Since 13.0.0-rc.1 staging refuses empty credentials too
(`BillingConfigError`, HTTP 503 from the billing routes), so only explicit `mock_*`
values keep the fixture there; the SaaS starter's development `.env` sets them
(`mock_billing_api_key`, `mock_billing_webhook_secret`) and its `.env.example`
leaves them empty. Other credentials select the real Stripe profile
(`BILLING_PROVIDER=stripe`, the only accepted value), which creates provider
customers, checkout sessions and portal sessions, persists the
owner/customer/attempt bindings and processes signed webhooks atomically. It
requires `BILLING_ACCOUNT_ID=acct_...`, an `sk_test_`/`rk_test_` or
`sk_live_`/`rk_live_` `BILLING_API_KEY`, a strong `BILLING_WEBHOOK_SECRET` and
an HTTPS `BILLING_REDIRECT_URL`; live keys additionally require
`BILLING_LIVE_ACKNOWLEDGEMENT=I_UNDERSTAND_REAL_CHARGES`. To bill through
another gateway, implement the Capital provider traits in application code; see
[Writing your own payment provider](capital-custom-provider.md).

Mixed mock/real credentials, incomplete configuration and any other
`BILLING_PROVIDER` value return HTTP 503. The generated `BILLING.md` lists the
permissions, webhook events, recovery procedures and remaining limits.

Hosted checkout also requires the submitting page's CSP to allow its exact
reviewed destination in `form-action`. The SaaS starter selects Stripe and
generates `form-action 'self' https://checkout.stripe.com` while retaining the
rest of Core's strict policy. `make:billing` prints this requirement and leaves
your existing policy for review. A custom provider requires its exact checkout
origin; do not allow `https:` or wildcard domains. Keep a single `form-action` directive in `security.csp` and
review proxy/CDN policies too: another restrictive CSP still applies.

Independently validate each returned URL (HTTPS, exact host/port, no embedded
credentials) and the session's owner, product and test/live mode before a 303.
Test the form submission in a real browser: a successful HTTP redirect alone
does not prove that CSP permits navigation. Before enabling live billing,
resolve an owner's persisted open attempt before charging the new-session
quota; resume only a retrieved, fully bound open session. Expired, completed
and uncertain outcomes require separate handling and reconciliation.

### `cargo rullst make:mail <Name>`
Scaffolds a registered transactional mailable. `--welcome`, `--reset`, `--otp`
and `--invoice` select the bounded built-in variants (at most one); without a
flag the command generates a custom message type. It enables the umbrella
`mail` feature, as `cargo rullst add mail` does, unless a feature that implies
it (such as `mailer`, the SMTP transport) is already enabled; it uses the
`rullst::mail` facade, escapes dynamic HTML and refuses invalid identifiers,
path traversal or an existing target. The mailable is `rustfmt`-clean, and
`pub mod mail;` joins the crate root's module declarations. Generated
mailables set no `from`, so the facade uses the `MAIL_FROM` (or `[mail] from`)
default sender, which new projects list in `.env.example` next to a
`MAIL_DRIVER` hint; staging and production must select a driver before
sending. Delivery credentials, URL
semantics, tenant policy and provider operation remain application
responsibilities.

### `cargo rullst make:mail-invoice [Name]`

Generates `PaymentReceiptEmail` by default and enables `mail`. The result is
a bounded commercial payment receipt (`international_receipt`, optional
`with_document_url`) that states it is not a tax authorization; it runs the
mail pre-flight before returning the message. A custom valid struct name may be
supplied positionally.

### `cargo rullst make:mail-dunning [Name]`

Generates `PaymentDunningEmail` by default with explicit gentle D+1,
action-required D+3, and service-status D+7 stages. The application remains
responsible for calculating the due state, scheduling delivery, enforcing its
disclosed billing policy, and reconciling payment. The generated build path
runs the mandatory pre-flight and rejects dangerous links.

<a id="cargo-rullst-makeage-gate-unpublished-v13-preview"></a>
<a id="cargo-rullst-makeage-gate-v13-prerelease-preview"></a>

### `cargo rullst make:age-gate`

Adds an explicit first-party declaration before each visit to the recognized
SaaS starter's `/dashboard`. Generation requires a server-owned policy version,
threshold and single-tenant deployment reference; it never chooses a universal
legal minimum age. The existing authentication and CSRF layers protect both
GET and POST. A successful answer remains declared, and authorizes only that
dashboard rendering after durable one-use consumption.

```bash
cargo rullst make:age-gate \
  --privacy-source /path/to/Rullst/rullst-privacy \
  --minimum-age 18 \
  --policy-version dashboard-v1 \
  --tenant-ref application-tenant-ref \
  --replay-store sqlite
```

The threshold above is an example for an application-assessed low-assurance
policy. Select `postgres` explicitly for a shared database across hosts.
Configure the required private key and replay database as described by the
generated `AGE_GATE.md`; missing state or configuration denies access. With
`postgres` (since 13.0.0-alpha.5) the command also writes `src/bin/age-init.rs`:
run `cargo run --bin age-init` once in a deployment step, with
`RULLST_AGE_REPLAY_DATABASE` exported, to create the replay schema that
application startup only connects to (`default-run` keeps `cargo run` on the
application). The
command defaults to the registry version matching this CLI; pass
`--privacy-source` (as shown above for a local checkout) or an archive patch
when testing unreleased changes. Generation refuses unknown
privacy dependencies or unrecognized authentication/route shapes before writing.
It composes with `make:privacy` when both use the same registry/local source;
both consumers' explicit dependency features are preserved.
Review the generated diff before deployment. It does not install facial models,
verified guardianship, reusable age flags or global compliance.

Since 13.1.0-rc.2 the generated `submit` limits the declarations assessed for
each signed-in account (`DECLARATIONS_PER_MINUTE`, six as generated, `429`
beyond it), keyed by the account id that the starter's `auth_middleware`
resolved; a request without a session never reaches it. The limit is kept in
each application process (lower it when several processes share the replay
store) and is per account: it does not bound all accounts together, and the
replay stores have no per-account quota. A controller generated by an earlier
CLI is reported by
[`cargo rullst upgrade`](migration-v13.md#code-the-130-cli-generated)
(`V13-AGE-GATE-ACCOUNT-LIMIT`).

It targets the recognized SaaS starter (`--blueprint saas`, the default) and
requires `--tenant-ref`. v13 removed the LMS target together with the complete
Academy scaffold. The tenant is compiled into the generated configuration; no
query parameter, header or form field is read to select it.

<a id="cargo-rullst-makeprivacy-unpublished-v13-preview"></a>
<a id="cargo-rullst-makeprivacy-v13-prerelease-preview"></a>

### `cargo rullst make:privacy`

Adds authenticated preferences at `/privacy`, an optional personalized greeting
at `/privacy/personalization`, and a private own-account JSON download at
`/privacy/export`. The concrete export projects only the authenticated account's
ID, name and email; it does not complete broader queued privacy requests or
export subscription, learning, guardian, backup or processor records.

```bash
cargo rullst make:privacy \
  --privacy-source /path/to/Rullst/rullst-privacy \
  --purpose-version greeting-v1 \
  --validity-seconds 86400 \
  --tenant-ref application-tenant-ref
```

The version and lifetime are explicit application choices; the engineering cap
of 365 days is not a legal retention rule. It targets the recognized SaaS
starter (`--blueprint saas`, the default), or an application's own sign-in
through the [authentication contract](#authentication-contract) (`require_account`,
`find_account` and `session_binding`: the routes use the contract's middleware,
the export its account and the forms its session binding), and requires
`--tenant-ref`; v13 removed the LMS target. The tenant is
compiled into the generated configuration. The privacy routes take no query
string: a request carrying one, or an `x-school-id` header, is refused rather
than allowed to select another tenant or account.
The generated consumer composes with `make:age-gate` in either installation order.
Omitting `--privacy-source` selects this CLI's matching registry version; pass
`--privacy-source` (as shown above) when targeting a local checkout override.
Unknown authentication, dependencies, routes or existing output files require
manual integration rather than overwriting application code.

The consent store is PostgreSQL (`PostgresConsentStore`, `consent-postgres`)
when the project's primary database is PostgreSQL (`strict-postgres`) and a
shared-local SQLite file otherwise; `--consent-store sqlite|postgres` chooses
explicitly (since 13.0.0-alpha.5). Follow generated `PRIVACY.md`: provision an
independent random `RULLST_PRIVACY_FORM_KEY_HEX` and initialize the store once
with `cargo run --bin privacy-init`, with `RULLST_PRIVACY_DATABASE` (the SQLite
file path or the PostgreSQL URL) exported into that process environment.
Ordinary opening never creates or repairs missing state. The generated SQLite
store (10,000 records) requires one trusted shared local file and does not
provide multi-host replication; the PostgreSQL store shares one authoritative
database across hosts. Preferences and personalization deny
unavailable state, while the authenticated export remains independent of that
store and form key.

Choices are initially unselected. Refusal and withdrawal produce a generic
greeting; an earlier positive form cannot undo a completed withdrawal. Forms
bind the displayed notice, revision, account, tenant and session and expire after
five minutes. The server checks current permission before the optional name
query. Add visible application navigation and review the documented backup,
retention and broader rights obligations before deployment. This bounded
consumer does not establish worldwide legal compliance or verify age.

### `cargo rullst make:jwt`
Injects a pre-configured boilerplate Middleware into your project for strict JWT Authentication (verifying Bearer tokens in the `Authorization` header).

It reads `JWT_SECRET`, `JWT_ISSUER` and `JWT_AUDIENCE` from the process
environment; a value only in `.env` is not seen. `Server` refuses a `POST`,
`PUT`, `PATCH` or `DELETE` without a CSRF token, also one with a valid JWT,
until its exact path is registered with `MachineEndpoint::verified_bearer`.
[Tutorial 12](tutorials/12-jwt-and-session-auth.md) shows both.

### `cargo rullst make:cors`
Generates and configures full CORS (Cross-Origin Resource Sharing) options in your project with recommended security defaults (blocking unused methods, restricting origins).

Projects generated by older CLI versions retain the middleware that was copied
into their source tree and must be reviewed manually. Follow the
[CORS scaffold security advisory](cors-scaffold-security-advisory.md) to detect
origin reflection/wildcards and migrate to the current fail-closed allowlist.

### `cargo rullst make:pwa` (13.0.0-alpha.3)

Makes an HTML application an installable Progressive Web App and wires it into
the starter's own router and page layouts:

```bash
cargo rullst make:pwa
cargo rullst make:pwa --name "Field Notes" --short-name Notes \
  --theme-color '#0f172a' --background-color '#020617' --lang pt-BR --start-url /
```

| Flag | Default | Meaning |
| :--- | :--- | :--- |
| `--name` | `[package].name` in words (`field-notes` → `Field Notes`) | 1-64 letters, digits, spaces, `.`, `-`, `_` |
| `--short-name` | the name when it has at most 12 characters, else its first word cut to 12 | label under the home-screen icon |
| `--theme-color`, `--background-color` | `#0f172a`, `#020617` | `#RRGGBB` |
| `--lang` | `en` | language tag such as `en` or `pt-BR` |
| `--start-url` | `/` | a path on this site that the installed app opens |
| `--android` | off | also write `android/twa-manifest.json` (Bubblewrap) and `PWA-ANDROID.md`; needs `--host` and `--package-id` |
| `--host` | none | with `--android`: the site's HTTPS host, such as `notes.acme.dev` |
| `--package-id` | none | with `--android`: the Android application ID you own (`com.example.*` is refused) |
| `--router` | search `src/` | the source file that builds the router, such as `src/routes.rs`: the routes are mounted there, after its one health merge, else right inside its one `headers_middleware` layer |

It writes `static/manifest.webmanifest` (`id` and `scope` `/`, `display`
`standalone`, icons 192 and 512 plus a maskable 512), four placeholder PNG
icons in `static/icons/` (the Rullst logo; replace them), `static/pwa.js`,
`static/pwa.css`, `src/pwa.rs`, the worker in `src/pwa/sw.js` and `PWA.md`. `src/pwa.rs` serves
`/sw.js` (`text/javascript`, `Cache-Control: no-cache`, scope `/`) and
`/offline` (`no-cache`, so the worker may store it), and its `head()` returns
the manifest link, `theme-color`, the apple-touch icon and the registration
script. `/offline` and the update prompt are written in the `--lang` language
when it is English, Portuguese or Spanish (English otherwise), with plain
markup (since 13.0.0-alpha.5 the offline page gets Tailwind utility classes
when the project uses Tailwind); the prompt is styled by the classes `pwa-update`, `pwa-update-text` and
`pwa-update-button`, whose default look `static/pwa.css` gives with
zero-specificity `:where()` rules. The existing source is edited in three
recognized places:

- the router: `.merge_axum(crate::pwa::router().into_axum())` follows the one
  `.merge_axum(rullst::health::health_router())` of the crate, in whichever
  module of `src/` holds it (a merge in a `return` expression, such as the
  fallback router of an application generated from the former ERP starter,
  does not count). When `src/` merges the probes in several places or not at
  all, `--router <file>` names the file instead: the routes follow its one
  health merge or, without one, go right before its one
  `.layer(...headers_middleware...)`, outside the CSRF layer. That file must
  be a source of the crate (not `src/bin/`, nor `src/main.rs` beside a
  `src/lib.rs`);
- every page layout in `src/`: `{crate::pwa::head()}` before the `</head>` of
  an `html!` document, the same tags before the `</head>` of a document
  written in a string, and `render_page_with_lang(...)` calls become
  `render_page_with_head(..., crate::pwa::head(), content)`. A head that
  already registers a worker (`crate::pwa::head()`, `pwa.js` or `/sw.js`) is
  left alone; one that links its own manifest receives only the registration
  script. E-mail templates (files under a `mail`/`email` module or named
  after one, and string documents of a file that sends mail), test code and a
  string holding only `</head>` are never edited;
- the crate root (`src/lib.rs`, else `src/main.rs`) declares `mod pwa` next to
  its other module declarations.

The registration script is a same-origin file, so the default
Content-Security-Policy (`script-src 'self' 'nonce-…'`, `worker-src 'self'`,
the manifest under `default-src 'self'`) allows it without a nonce. The worker
precaches `/offline` and the PWA's static files, goes to the network first for
navigations and unversioned static files, serves content-hashed static files
from the cache first, and never stores a non-GET request, another origin or a
response marked `no-store` or `private`; Rullst answers `no-store` by default,
so authenticated pages stay off the device. A new worker waits until the user
chooses **Reload** in the page's update prompt (`SKIP_WAITING`). The cache is
named after `[package].version`.

The generated router also serves `/.well-known/assetlinks.json` (Digital
Asset Links for the Google Play package) once `RULLST_ANDROID_ASSET_LINKS` or
`[[android.asset_links]]` in `Rullst.toml` names the app and its signing
certificate fingerprints; see `rullst::pwa::AssetLinks`.

The whole plan is checked before any write. Running the command again changes
nothing; a generated file that now differs (edited, or another `--name`) stops
the run without writing. `--android` can follow a plain run with the same
flags and adds only the Android files. The report counts only the layouts that
register the worker. Without a recognized layout (the JSON API starter has
none) or without exactly one health merge (and no `--router`), the files are
still written and the report prints each step left to do by hand, as the
[PWA guide](tutorials/43-progressive-web-apps.md) shows.

### `cargo rullst make:iot <DeviceName>`
**Maturity:** Extension · [tiers](maturity.md#cli-generators)

Scaffolds and registers a telemetry-only IoT module in `src/iot/` using the
public `rullst::iot::SensorTelemetry` facade, and enables the `iot` feature in
the application manifest. Unsafe identifiers/path traversal and existing target
files are rejected. It does not install an MQTT/CoAP transport, HAL, firmware,
or claim broker connectivity.

### `cargo rullst iot:keygen`
**Maturity:** Extension · [tiers](maturity.md#cli-generators)

```bash
cargo rullst iot:keygen --out <FILE> [--force] [--json]
```

Generates an Ed25519 key pair for a firmware publisher. The secret key is
written to `FILE`, created with mode `0600` on Unix (on Windows it inherits
the folder's permissions, so keep it in a folder only you can read), as a
comment line and the 32-byte seed in 64 hexadecimal digits; it is never
printed. The public key is written beside it in the forms a device embeds:
`FILE.pub` (hexadecimal), `FILE.pub.bin` (32 raw bytes, for `include_bytes!`)
and `FILE.pub.rs` (a `pub const OTA_PUBLIC_KEY: [u8; 32]`). The seed comes
from the operating system's random number generator. Existing key files are
never replaced without `--force`, which replaces them through a temporary file
with the same private mode. `--json` prints a `rullst.iot-keygen.v1` summary
(paths and the public key in hexadecimal, never the secret).

Keep the secret key out of version control and out of the devices: a device
holds only the public key, provisioned through a trusted manufacturing path.

### `cargo rullst iot:sign`
**Maturity:** Extension · [tiers](maturity.md#cli-generators)

```bash
cargo rullst iot:sign --key <FILE> --image <FILE> --target <TARGET> \
  --version <VERSION> --counter <N> [--out <FILE>] [--force] [--json]
```

Signs a firmware image for `rullst-iot`'s OTA gate. It hashes the image
(SHA-256, in chunks), builds the manifest with `rullst-iot`'s own
`OtaManifest::new` and `signing_bytes()`, and signs those bytes with the key
from `iot:keygen`. It writes the canonical manifest bytes to `--out` (default
`IMAGE.manifest`) and the 64-byte Ed25519 signature to `OUT.sig`. A device
parses the first with `OtaManifest::from_signing_bytes` and passes both to
`OtaManager::begin_update`, then streams the image through the returned
verifier. Before writing anything the command does exactly that itself, with
the same `rullst-iot` code and a manager trusting the key's public half, and
it writes nothing when that check fails.

* `--target` is the device class the device's `OtaManager` was built with.
* `--version` is the version text the device reports after the update
  (non-empty, without surrounding spaces or control characters).
* `--counter` is the anti-rollback counter, at least 1: a device accepts the
  update only when it is greater than the counter it last committed.

It refuses a key file that is not one line of 64 hexadecimal digits, a key
whose bytes are all equal (a placeholder), a key whose public half a device
would refuse as weak, an empty image and existing output files (unless
`--force`). It warns when the key file can be read by other users. `--json`
prints a `rullst.iot-sign.v1` summary: target, version, counter, image length
and SHA-256, the public key, both output paths with their bytes in
hexadecimal, and `verified: true`. See [signing firmware](crates/iot.md#signing-firmware-with-the-cli)
for the device side.

### `cargo rullst make:k8s`
Scaffolds cloud-native Kubernetes manifest files in the `k8s/` directory (`deployment.yaml`, `service.yaml`, `configmap.yaml`, `hpa.yaml`, `ingress.yaml`, and `all-in-one.yaml`) pre-configured with liveness (`/health`) and readiness (`/ready`) HTTP probes.
The command fails before writing anything when any of these manifests already
exists, and it does not write through a symlinked `k8s/` directory or file; move
customized manifests aside to regenerate the templates.
Object names, the image reference and the ingress host use the `[package]`
name as a lowercase RFC 1123 label: characters other than letters and digits
become `-` (`my_app` becomes `my-app`), and the label is capped at 55
characters so suffixed names such as `<name>-service` stay valid.
The manifests start two replicas without a volume. For a SQLite project the
command warns: each replica would keep its own database and lose it on restart.

### `cargo rullst make:scalar`
Scaffolds a Scalar API Documentation controller at
`src/controllers/docs_controller.rs`. The interactive view loads a pinned CDN
asset; its local fallback is status-only and final CSP/network policy belongs to
the application.

### `cargo rullst deploy`
Writes the files that run the application on any Linux VM with Docker or
Podman, each only when it is absent (existing files are kept, and nothing is
written through a link):

* `Dockerfile` and `.dockerignore`: the same multi-stage build as
  `dockerize`, with its dependency-cache (planner) stage and a distroless,
  non-root runtime image. When the `[database] url` in `Rullst.toml` (or,
  without one, `DATABASE_URL` in `.env.example`) is SQLite, the image sets
  `DATABASE_URL=sqlite:///app/data/rullst.db?mode=rwc`, so the database lives
  in the `app_data` volume; an existing Dockerfile without it gets a warning;
* `compose.yaml`: the app and a Caddy reverse proxy with automatic HTTPS for
  `DOMAIN`. Both containers have a read-only root filesystem, every capability
  dropped (Caddy keeps only `NET_BIND_SERVICE` for ports 80 and 443) and
  `no-new-privileges`; the app reads `.env.production` and keeps its data in
  the `app_data` volume; the app's `/health` endpoint is checked from the
  Caddy container, because the app image has no shell or HTTP client. It works
  with `docker compose` and `podman compose`;
* `Caddyfile`: proxies to the app, checks its `/health` every 5 seconds and
  stops routing to it while that fails, and holds each request for up to 15
  seconds while the app is down (a restart or an update) instead of answering
  `503` at once. Since 13.0.0-alpha.6 it compresses pages
  (`encode zstd gzip`), and its comment says why that is safe: the CSRF
  token in pages is masked per response, so compression next to reflected
  input does not reveal it (BREACH); no other secret should appear in a page
  next to text from the request. Static files are served pre-compressed and
  pass through unchanged. Until 13.0.0-alpha.6 it had no `encode` directive.

Caddy is pinned to `172.31.250.10` on a `172.31.250.0/24` compose network,
and the command adds that address to `[security] trusted_proxies` in
`Rullst.toml` (before a missing `Dockerfile` is scaffolded, so the image
copies it), so rate limits see each client instead of Caddy. An existing
`trusted_proxies` list is left unchanged with a warning. The command prints
the next steps: create `.env.production`, point DNS at the VM, run
`DOMAIN=example.com docker compose up -d --build` (or
`podman compose up -d --build`) and run `db:migrate` once per release.
Nothing is uploaded, started or deployed. A `Cargo.toml` package name that is
not a valid Cargo name is refused before anything is written, because the
Dockerfile names the binary after it.

Step by step: [Deploy to a Linux VM](vm-deployment.md), and the guides for
[Hetzner Cloud](deploy-hetzner.md), [DigitalOcean](deploy-digitalocean.md),
[Oracle Cloud](deploy-oracle-cloud.md) and [Google Cloud](deploy-google-cloud.md).

**Removed in 13.0.0-alpha.4:** the Fly.io, Railway and Render targets
(`--platform fly|railway|render` now fails before writing anything;
`--platform vps`, the former name of this path, is still accepted). Provider
files you already have keep working with the provider's own CLI. Nix,
Buildah, Podman Quadlet and Kubernetes are described in
[Advanced deployment](advanced-deployment.md). Credentials, migrations,
availability, DNS and rollback remain operator responsibilities.

### `cargo rullst auth`
Creates an authentication starting point in your codebase, including:
- User model and migration with asynchronous Argon2 password hashing and a
  `session_epoch` column.
- Auth Controllers (Login, Registration, Logout, and `logout_everywhere`, which
  increments the account's session epoch to end its session on every device).
- Server-side sessions (since 13.0.0-alpha.6): every sign-in is a row of
  `rullst_auth_sessions` in the application's database, created by a
  `m<timestamp>_create_rullst_auth_sessions_table.rs` migration (its rollback
  drops it; since 13.0.0-rc.1 it has a later stamp than the users migration
  and links `user_id` to `users (id)` with `ON DELETE CASCADE`, so an account
  deleted with SQL takes its sessions with it), through
  `rullst::auth::session_registry` over `Orm::pool()`. A
  row stores only a digest of the random secret in the encrypted cookie. The
  middleware
  (`src/middlewares/auth_middleware.rs`) checks that row on every request,
  inserts the signed-in user's id as `Extension<i32>` and the
  `AuthenticatedSession`, and refuses a cookie whose session epoch is no longer
  the account's. Logout deletes the session, so a copied cookie stops working.
- A "Your devices" controller (`src/controllers/sessions_controller.rs`):
  `GET /sessions` lists the account's sessions (sign-in time, hour of last use,
  browser and platform), `POST /sessions/revoke` signs out one and
  `POST /sessions/revoke-others` every other one.
- A password controller (`src/controllers/password_controller.rs`), a reset
  token model (`src/models/password_reset.rs`) and a
  `password_reset_tokens` migration: **change password** (signed in; checks the
  current password, keeps only the asking browser signed in) and **reset by
  email** (a 30-minute single-use token stored as a SHA-256 digest, one live
  token per account, the same answer for unknown emails; a reset signs out
  every device and redirects to `/login?reset=done`). Reset links use
  `RULLST_PUBLIC_ORIGIN`, never the request's `Host` header. Account emails
  are written in the request's language (the `rullst::i18n` locale, else
  `Accept-Language`) and name the product `APP_NAME` or the editable
  `APPLICATION_NAME` constant.
- HTML Views for Login, Signup, Forgot password, Reset password and Change
  password.

It targets the SQLx ORM: Turso-primary projects are rejected, and the project
needs exactly one strict database profile (`strict-sqlite`, `strict-postgres`
or `strict-mysql`, as `cargo rullst new --database ...` selects), whose session
registry feature (`auth-session-registry-sqlite`, `-postgres` or `-mysql`) it
enables. The command enables the `orm`, `auth` and `mail` umbrella features, registers the generated
`controllers`, `middlewares`, `models` and `pages` modules in `src/lib.rs` (or
`src/main.rs`), and refreshes the migration registry.

In a Blank or API database starter (SQLite, PostgreSQL, MySQL or MariaDB) the
unchanged starter migration `m20260601000000_create_users_table.rs` already
creates `users` with `id`, `name` and timestamps. The command keeps it and
writes `m<timestamp>_add_account_columns_to_users_table.rs` instead of a
second users table: in one migration transaction (MySQL/MariaDB commit each
DDL statement on its own) it adds `email` (`VARCHAR(255) NOT NULL DEFAULT ''`,
as SQLite adds a `NOT NULL` column only with a default), `password_hash`,
`oauth_provider`, `oauth_id`, `is_admin` and `session_epoch`, gives every
existing row the unique placeholder email `user-<id>@no-email.invalid` (a
reserved domain that never receives mail) and no password, and creates the
unique index `users_email_unique`. It therefore works before and after the
starter's first `db:migrate`, and no row is lost; its rollback drops only
those columns and the index. The starter's two-field `User` struct in
`src/main.rs` (or `src/lib.rs`) is replaced, while unchanged, by
`pub use crate::models::user::User;`.

When `src/models/user.rs`, `src/models/password_reset.rs`,
`src/controllers/auth_controller.rs`, `src/controllers/password_controller.rs`,
`src/middlewares/auth_middleware.rs` and `src/pages/auth.rs` all exist, as in
the SaaS starter or after an earlier run, the command reports that
authentication is already scaffolded, writes nothing and exits with status 0.
It fails before writing anything when only some of those files exist, when a
`*_create_password_reset_tokens_table.rs` or
`*_add_account_columns_to_users_table.rs` migration exists, or when a
`*_create_users.rs`/`*_create_users_table.rs` migration other than the
unchanged Blank/API starter one creates the users table (its columns are
unknown: add them with `make:migration`). It also refuses a project without a SQL migration runner (`pub mod
migrations;` in `src/main.rs` or `src/lib.rs` plus a
`rullst::artisan!(crate::migrations::get_migrations())` call, which database
starters include), such as a `--no-database` starter, because nothing would
compile or apply the users migration. Generated code names the ORM through the
`rullst::orm` facade, so no direct `rullst-orm` dependency is needed. Mounting
routes (including `POST /logout/everywhere`, `/password/change` and the three
`/sessions` routes behind `auth_middleware`, and `credential_rate_limit` on the
password submissions, which budgets each client and, since 13.1.0-rc.2, the
clients of each IPv6 /48 together; behind a reverse proxy it needs
`[security] trusted_proxies`),
the security baseline and the mail settings (`MAIL_DRIVER`, `MAIL_FROM`,
`RULLST_PUBLIC_ORIGIN`) remain application work, as does calling
`User::revoke_sessions` when you deactivate an account. The SaaS starter and
the LMS example (`examples/lms`) ship the same password flows already mounted.

### `cargo rullst make:mfa`
Adds two-step verification with an authenticator app (RFC 6238 TOTP): pages
to set it up and turn it off, the second sign-in step, and a reset command for
a lost phone. It writes `src/controllers/mfa.rs` (the handlers) with
`src/controllers/mfa/{factor,challenge,account,admin}.rs`, the pages in
`src/pages/mfa.rs`, and one reversible migration that creates
`user_mfa_factors` (one factor per account) and `mfa_challenges` (the second
step). It works with the accounts of `cargo rullst auth` and the SaaS starter
(the `User` of `src/models/user.rs` with `email`, `session_epoch`,
`current_session_epoch`, `find_by_email` and `revoke_sessions`, and
`auth_middleware`), or, for an application with its own sign-in, through the
[authentication contract](#authentication-contract).

Routes, all inside the CSRF layer:

| Route | Behind the sign-in middleware | What it does |
| :--- | :--- | :--- |
| `GET /account/security` | yes | status, and the setup or "turn off" form |
| `POST /account/security/mfa/setup` | yes | a new pending factor: its QR code and the key to type by hand |
| `POST /account/security/mfa/confirm` | yes (and the credential rate limit) | turns it on with a current code, signs out every other session and renews this one |
| `POST /account/security/mfa/disable` | yes (and the credential rate limit) | turns it off with a current code, counted with the sign-in codes but limited to two of the five |
| `GET`, `POST /login/mfa` | no: the challenge cookie names the account (rate limit on the POST) | the second sign-in step |

The secret is generated and kept on the server; a client never submits one.
The QR code is `rullst::security::runtime::build_mfa_qr_svg` inline in the page
(no `data:` URL, no script), labelled with the account's e-mail and the issuer
`MFA_ISSUER`, else `APP_NAME` (each read with `rullst::config::project_setting`:
the process environment, then `.env`), else the `APPLICATION_NAME` constant of
`factor.rs`, the package name. The pages style themselves with one `<style>`
that carries the request's CSP nonce; replace `card` in `src/pages/mfa.rs` with
your layout. Every response of these pages is `Cache-Control: no-store`.
Codes go through `verify_totp_step_after` and an atomic conditional update of
`last_accepted_step`, so each code is accepted at most once.

The second step: `controllers::mfa::second_step_at(account_id, epoch, target)`
runs right after the password check (and after a provider sign-in), with the
`session_epoch` of the account row that passed it. For an account with a
confirmed factor it stores a challenge and answers a redirect to `/login/mfa`
instead of a session. The browser holds only a random 160-bit id in the
`rullst_mfa_challenge` cookie (`Path=/login/mfa`, five minutes, `HttpOnly`,
`SameSite=Lax`, `Secure` in staging and production); the table keeps its
SHA-256, the account, the same-site path to land on, the attempts, the expiry
and the account's session epoch. Each account has one live challenge: signing
in again gives it a new id and a new expiry but keeps its attempts, also when
sign-ins arrive in parallel. A challenge accepts five codes (each counted
atomically before it is checked), and the sixth attempt, or a new sign-in after
the fifth wrong code, is refused until it expires; a valid code deletes it (one
use) and only then issues the session. Codes sent to
`/account/security/mfa/disable`, and those of your own `verify_step_up` checks,
count in the same row, so sign-ins and sessions together try at most five codes
in five minutes for each account. Sessions may use only the first two
(`STEP_UP_ATTEMPTS` in `challenge.rs`): once an account has two wrong codes,
from a sign-in or a session, those checks answer `429` before they read the
code. Every new sign-in starts the five minutes again, so these checks can stay
refused for as long as someone with the password keeps signing in; finishing a
sign-in clears the count. The five codes hold for each such window, so more can
fall in five minutes that span the end of one window and the start of the next.
Someone who has only a session of the account can therefore not use up the
codes of its owner's sign-in, which keeps at least three; "sign out everywhere"
from that session makes a sign-in that waits for its code start again, once,
because it ends that session too. Someone who has the account's password can
delay that sign-in: that person's wrong codes use up the five, for up to five
minutes each time, and each of their sign-ins replaces the challenge that is
waiting for the owner's code (the page then says that the sign-in expired). The
way out is a new password (the reset by
e-mail needs no second factor), after which the used-up codes last at most five
more minutes. A password change or reset, and "sign out everywhere", after that
row was read end the second step (not with the authentication contract, which
has no session epoch unless you [add
one](#session-epoch-with-the-authentication-contract): its sign-ins call
`second_step(account_id, target)`). When the database undoes a statement to end
a deadlock or a serialization conflict, it runs once more; a code is still
counted once. The log line carries only the SQLSTATE. Turning the factor on
ends the account's other sessions through its session epoch
(`User::revoke_sessions`, or `end_sessions` of the contract).

Wiring: in a `cargo rullst auth` or SaaS project the command adds the second
step to `login_submit` of `src/controllers/auth_controller.rs`; it adds it to
the shared flow of [`make:oauth`](#cargo-rullst-makeoauth-provider)
in either installation order. In the SaaS starter it also mounts the routes
after the password login route and links the page from the dashboard. When
`main` is async, declares `controllers` and calls `rullst::artisan!`, the
reset command runs first:

```bash
cargo run -- admin:mfa-reset member@example.com   # or ./my-app admin:mfa-reset ...
```

Turning two-step verification on asks for the signed-in session, not for the
password again, and a password reset by e-mail does not remove the factor. An
owner locked out that way also needs this command. It removes the account's
factor and the codes counted against it, signs out
every session and exits (0 done, 1
failed, 2 wrong usage); no route reaches it. Whatever it could not wire (a
router or sign-in handler it does not recognize, a custom `main`) is printed
as a step to do. For a step-up check before a sensitive action of your own,
call `controllers::mfa::verify_step_up(account_id, code)`, which counts the
code and refuses from the third on; `verify_second_factor` stays public and
counts nothing. Projects that ran `make:mfa` before 13.1.0 need the change in
[Preparing an application for v13](migration-v13.md#code-the-130-cli-generated).

The command targets the SQLx ORM (Turso-primary projects and projects without
a migration runner are rejected, as for `cargo rullst auth`), enables the
`orm` and `security` umbrella features (and `auth` for the starter's
accounts), refreshes the migration registry and refuses to overwrite any of
its files or an existing `*_create_user_mfa_factors_table.rs` migration.
Secrets are stored unencrypted in the database, so protect that table and its
backups like credentials. Recovery codes remain application work. A project
that ran the alpha.4 `make:mfa` keeps its JSON handlers; to get the pages,
move `src/controllers/mfa.rs` aside and add `mfa_challenges` with a new
migration, or compare with a fresh run in a copy.

<a id="authentication-contract"></a>

### Authentication contract for an application's own sign-in

`make:mfa`, `make:oauth` and `make:privacy` normally build on the account
files of `cargo rullst auth` or the SaaS starter. An application with its own
sign-in writes `src/auth_contract.rs` instead, declares `mod auth_contract;`
in each crate root that declares `controllers` (both `src/lib.rs` and
`src/main.rs` in a hot-reload layout), and the generators call it. They use
the starter's accounts when those are recognized, and the contract otherwise;
before writing anything each one checks, by name and `async`, the items it
calls and names any that are missing. Every error type only needs
`std::fmt::Display`.

| Item | Used by | Contract |
| :--- | :--- | :--- |
| `pub struct ContractAccount { pub id: i32, pub email: String, pub name: String }` | all (`name`: privacy) | the account as generated code sees it |
| `pub async fn require_account(request: Request, next: Next) -> Response` | mfa, privacy | route middleware: runs `next` with the signed-in account's id inserted as `Extension<i32>`, otherwise answers itself (a redirect to sign-in) |
| `pub async fn find_account(id: i32) -> Result<Option<ContractAccount>, E>` | all | the account with this id |
| `pub async fn find_account_by_email(email: &str) -> Result<Option<ContractAccount>, E>` | mfa, oauth | the account with this e-mail (passed trimmed and lowercase) |
| `pub async fn sign_in_cookie(id: i32) -> Result<String, E>` | mfa, oauth | the `Set-Cookie` value of a full session for the account, at its current session epoch |
| `pub async fn end_sessions(id: i32) -> Result<(), E>` | mfa | ends every session of the account (for example by bumping its session epoch) |
| `pub fn session_binding(headers: &HeaderMap) -> Option<String>` | privacy | an opaque value naming this browser's sign-in (the session cookie), bound into the privacy forms |
| `pub async fn create_account(transaction: &mut rullst::orm::db::Transaction<'static>, email: &str, name: &str) -> Result<i32, rullst::orm::Error>` | oauth | creates a passwordless account for a provider-verified e-mail inside the transaction that links the identity; returns its id |

`Request`, `Next`, `Response` and `HeaderMap` are those of `rullst::server`.
[Rullst Auth](crates/auth.md#authentication-contract-for-generators) shows a
complete version over an ORM `User` with a `session_epoch` column and the
`rullst_session` cookie.

<a id="session-epoch-with-the-authentication-contract"></a>

`ContractAccount` has no session epoch, so a second sign-in step that is
waiting for its code when the password changes can still finish, for at most
five minutes and only with a valid code. To end it at once, give the account a
number that a password change and `end_sessions` advance: add it to
`ContractAccount` (for example `pub session_epoch: i64`) and, since 13.1.0,
change `epoch: 0` to `epoch: account.session_epoch` in
`src/controllers/mfa/account.rs`. Commit the new number first and end the
sessions after it, in two steps and not in one transaction: a second step that
finishes between the two would otherwise keep its session. The generated
`sign_in_cookie` there then issues no session when the number changed. It
compares the number after it calls the `sign_in_cookie` of your contract, so if
yours stores a row for each session, a refused second step can leave a row that
no browser has the cookie of; it ends as your other unused sessions do. In a
project whose `make:mfa` ran before
13.1.0 that function ignores the epoch (its parameter is `_epoch`, or missing
before 13.1.0-rc.2), so those two changes have no effect until you replace it
with the function in
[Preparing an application for v13](migration-v13.md#code-the-130-cli-generated),
after the other steps there. A password that changes between your check of the
old one and the call of `second_step` is noticed only when your handler calls
`second_step_at` with the epoch of the row it checked.

What changes with the contract: the generators do not edit the application's
router, sign-in handler or sign-in page; they print the routes to mount, the
`second_step` call to add after the password check and the provider links.
`make:oauth` writes its own `controllers::oauth::credential_rate_limit`, a
small refusal page (replace it with your sign-in page) and an
`oauth_identities.user_id` column without a foreign key (delete an account's
identities when you delete the account); a verified provider e-mail that
already belongs to an account is always refused, because the contract cannot
remove that account's password. `make:privacy` exports the contract's
`find_account` and mounts its routes inside the router's single
`rullst::server::from_fn(rullst::security::csrf_middleware)` layer, or, in a
router without one (`Server` applies CSRF), before its single
`.merge_axum(rullst::health::health_router())`, or prints the line to add. `make:age-gate` stays a SaaS consumer: it replaces the
starter's `/dashboard` route and renders that handler after an allowed
declaration, which an application's own pages do not have.

<a id="cargo-rullst-makeoauth-v13-prerelease-preview"></a>

### `cargo rullst make:oauth <provider>`

Adds sign-in with Google, GitHub, Microsoft or Apple to the account model of
`cargo rullst auth` or of the SaaS starter (and of applications generated from
the former LMS starter, such as `examples/lms`). Run it once per provider;
other providers are refused until they have a generator and tests. It needs
the files `cargo rullst auth` generates: the `User` of `src/models/user.rs`
with `email`, `session_epoch`, `oauth_provider`, `oauth_id`,
`current_session_epoch` and `find_by_email`; the public `get_csrf_token`,
`get_csp_nonce`, `normalize_email`, `valid_email`, `utc_timestamp` and
`credential_rate_limit` of `src/controllers/auth_controller.rs`; and the public
`login_page` of `src/pages/auth.rs`. An application with its own sign-in
uses the [authentication contract](#authentication-contract) instead
(`find_account`, `find_account_by_email`, `create_account`,
`sign_in_cookie`); without either, a refusal names the parts that are missing.
With [`make:mfa`](#cargo-rullst-makemfa), in either order, an account with
two-step verification finishes a provider sign-in at `/login/mfa`.

```bash
cargo rullst make:oauth google      # or github, microsoft, apple
cargo rullst db:migrate             # once, after the first provider
```

The first provider writes `src/controllers/oauth/mod.rs` (shared flow, account
linking and sign-in), `src/models/oauth_identity.rs` and an
`oauth_identities` migration (provider and subject unique, the user id with
`ON DELETE CASCADE`, created at). Every provider writes
`src/controllers/oauth/<provider>.rs` (settings and the `/auth/<provider>`
and `/auth/<provider>/callback` handlers), registers it in the shared module
and documents its settings in `.env.example`; a second provider adds no
migration and shares the table, the flow and the linking policy. The command
enables the `oauth` umbrella feature and the challenge store of the project's
database (`oauth-sqlite`, `oauth-postgres` or `oauth-mysql`) and adds an
application feature `oauth-mock = ["rullst/oauth-mock"]`. In the SaaS starter
and LMS-starter applications it also mounts the routes after the password login, with the same
`credential_rate_limit`, calls `controllers::oauth::<provider>::initialize()?`
at the start of `router()` and adds a "Sign in with …" link to the login page;
for a `cargo rullst auth` project, whose router is the application's, it
prints the routes to mount.

The flow keeps the OAuth state, PKCE verifier and OIDC nonce in
`rullst_connect_login_challenges` (created on first use) and only an opaque id
in the `rullst_oauth_challenge` cookie (ten minutes, `HttpOnly`,
`SameSite=Lax`, `Path=/auth/<provider>`, `Secure` in staging and production);
see [Tutorial 42](tutorials/42-server-bound-oauth-sessions.md#store-backed-login).
Since 13.1.0-rc.2 the generated `start` stores a challenge only after two
budgets, kept in memory: one for all clients together (`STARTS_PER_MINUTE`,
derived from `MAX_LIVE_CHALLENGES` and the ten-minute lifetime) and one for
the clients of each IPv6 /48 (`NETWORK_STARTS_PER_MINUTE`), so that addresses
of one allocation use only a share of the first. Beyond either it answers
`429` with the login page, without using the database and without touching
the browser's challenge cookie; a refusal by the budget of all clients is
also written to standard error, at most once a minute and without client
addresses. A browser that starts again while its cookie still names an
attempt replaces that attempt, so it holds one for each provider. What an
operator should know: the budgets are per application process (lower the two
constants when several processes share the database); behind a reverse proxy
they and the per-client limit count client addresses only with `[security]
trusted_proxies`, otherwise every visitor counts as the proxy; IPv4 clients
have no network share; a /48 is the prefix commonly delegated to one site,
but on residential and mobile networks the subscribers of one operator can
share a /48, and then they share its budget; and clients spread over many
unrelated networks can still use up the budget of all clients, which refuses
new provider sign-ins with `429` while they keep sending. The password login
and signed-in sessions do not use these budgets, but a refused start has
spent one attempt of the client's own per-client limit, which the starter
shares between the provider routes and `POST /login`: a client that keeps
retrying can be refused there too until that limit refills. A flow
generated by an earlier CLI is reported by
[`cargo rullst upgrade`](migration-v13.md#code-the-130-cli-generated)
(`V13-OAUTH-START-LIMITS`), and a provider added to it is generated without
the client address, with a note.
The callback consumes the challenge once, checks the state and the PKCE
verifier and, for OpenID Connect providers, the ID token and its nonce, then:

- an identity already in `oauth_identities` (provider and subject) signs in to
  its account;
- otherwise the provider must have verified the email; an unverified email is
  refused;
- a verified email that belongs to no account creates one without a password,
  linked to the identity;
- a verified email that already belongs to an account is refused by default
  (`EXISTING_ACCOUNT_POLICY = ExistingAccountPolicy::Refuse` in
  `src/controllers/oauth/mod.rs`), because registration does not prove that
  whoever registered the address owns it. `LinkAndResetPassword` links it
  instead, removes the account's password and signs out every device in the
  same transaction; since 13.1.1 only when the stored address is exactly the
  verified one. The policy applies to every provider, including a second
  provider of an account that signed in with the first. A two-step verification
  factor stays on the linked account, also one set by whoever registered the
  address first; `admin:mfa-reset <email>` removes it after you checked who the
  owner is.

What counts as the subject and as a verified email differs per provider:

| Provider | Subject | Verified email |
| :--- | :--- | :--- |
| `google` (OpenID Connect) | ID token `sub` | `email` with `email_verified: true` |
| `github` (OAuth 2.0) | numeric account id of `GET /user`, never the login name | the `primary` address of `GET /user/emails` marked `verified`; the default `user:email` scope grants it |
| `microsoft` (OpenID Connect) | `<tid>:<oid>` (directory and object IDs) | `email` only with the optional claim `xms_edov: true`, which the app registration must request with `email` |
| `apple` (OpenID Connect, form POST) | ID token `sub` | `email` with `email_verified`; possibly a private relay address |

Sign-in issues the password login's cookie, `make_login_cookie_with_epoch` with
the account's current session epoch; an account whose session epoch the
password login refuses is refused the same way. The page to return to comes
from `?next=` on `/auth/<provider>`, and only a same-site absolute path is
kept.

Settings (process environment, then `.env`); setting none of a provider's
credentials turns it off and hides its link, a partial set stops startup:

- Google: `GOOGLE_CLIENT_ID`, `GOOGLE_CLIENT_SECRET`.
- GitHub: `GITHUB_CLIENT_ID`, `GITHUB_CLIENT_SECRET` of an OAuth App.
- Microsoft: `MICROSOFT_TENANT` (required with the credentials: `common`,
  `organizations`, `consumers` or a directory ID GUID; there is no default,
  because it decides who can create accounts), `MICROSOFT_CLIENT_ID`,
  `MICROSOFT_CLIENT_SECRET`.
- Apple: `APPLE_CLIENT_ID` (the Services ID), `APPLE_TEAM_ID`,
  `APPLE_KEY_ID` and `APPLE_PRIVATE_KEY`, the PEM text of the `.p8` key
  (newlines may be written as `\n`). Rullst Connect signs a five-minute ES256
  client secret with it for each code exchange; a key that cannot sign stops
  startup. Keep it in the environment or a secret store: the command never
  writes it to a file.
- `<PROVIDER>_REDIRECT_URL` defaults to `RULLST_PUBLIC_ORIGIN` followed by
  `/auth/<provider>/callback`, and to `http://localhost:3000/...` in
  development; staging and production without either stop at startup.
- `mock_*` values select the offline provider, which signs in
  `mock@example.invalid` without leaving the application; the command prints
  the exact settings, such as `GITHUB_CLIENT_ID=mock_github
  GITHUB_CLIENT_SECRET=mock_github cargo run --features oauth-mock`. Without
  that feature the application stops at startup with an error naming it, and
  staging and production refuse mock credentials.

Apple POSTs its callback from `appleid.apple.com`, so `make:oauth apple`
mounts `POST /auth/apple/callback` (plus a `GET` that only the offline mock
uses), makes the challenge cookie `SameSite=None; Secure`, and lists
`/auth/apple/callback` in `[security] csrf_signed_webhook_paths` of
`Rullst.toml` (creating the file when missing): instead of the CSRF token,
the handler requires the `state` of the login challenge that the browser's
challenge cookie names. Its name arrives only on the first authorization, in
the unsigned `user` form field, and only names a new account. Register the
`MAIL_FROM` domain with Apple's Private Email Relay service so account emails
reach relay addresses.

The command requires a strict single-database profile (`strict-sqlite`,
`strict-postgres` or `strict-mysql`, as `cargo rullst new --database ...`
selects), the `User` model with `session_epoch`, `current_session_epoch` and
`find_by_email`, the generated `auth_controller` helpers, `src/pages/auth.rs`
and a migration runner. It refuses Turso-primary projects, and it fails before
writing anything when any output exists or the provider is already installed.
It does not edit `auth_controller.rs` or `user.rs`.

---

## 🗄️ 3. Database and Migrations (`db:*`)

Every `db:*` command (including `cargo run -- db:migrate` and a deployed
binary's `db:migrate` job) and `studio` select the database exactly like
`Server`: the process `DATABASE_URL`, then `DATABASE_URL` in `./.env` (which
never overrides a variable already set in the process), then `[database].url`
in `Rullst.toml`, read with a TOML parser. A `Server::with_db` URL applies when
`Server::run` intercepts the command. Without a configured database, a `db:*`
command exits with status 1 instead of creating a SQLite file. Configuration
errors (reported without file content) and database initialization failures
also exit with status 1.

### `cargo rullst db:migrate`
Runs `cargo run -- db:migrate`, which the application's
`rullst::artisan!(crate::migrations::get_migrations())` call intercepts. It
applies, in one new batch, every migration registered in
`src/migrations/mod.rs` whose name is not yet recorded in the ORM's
`migrations` table, calling each migration's `up`.

### `cargo rullst db:rollback`
Reverts the last batch: it calls `down` for each migration recorded in the
latest batch, newest first, and removes their records.

### `cargo rullst db:status`
Lists every registered migration as `Applied` or `Pending` according to the
`migrations` table.

### `cargo rullst db:seed`
Runs the seeders (`rullst::db::Seeder` implementations) that `main` passes as
the second argument of `rullst::artisan!(migrations, seeders)`, for example an
initial administrator or development data.

Turso-primary starters handle `db:migrate`, `db:rollback` and `db:status` in
their generated `main.rs` through `TursoOrm` instead of `rullst::artisan!`.

### `cargo rullst studio`
Runs `cargo run -- studio`, which Core's Artisan handler serves as a smaller
local compatibility UI (database, AI, telemetry, security, capital and span
pages) on `127.0.0.1:5555` until it stops; it is not the full `rullst-studio`
router that debug builds of the generated starters start on the same port
(see [Rullst Studio](3-rullst-studio.md)). Treat it as a privileged
development tool; do not expose it publicly without an independently reviewed
authentication, authorization, and TLS boundary.

`cargo rullst studio --remote [--port PORT]` needs no project: it starts the
installed standalone `rullst-studio` binary
(`cargo install rullst-studio --no-default-features --features remote --locked`),
which serves Studio's remote-projects mode on `127.0.0.1:5556` (or `PORT`;
open the `…/studio?key=…` address it prints, whose key changes at every start)
and reads the [production monitoring endpoint](production-monitoring.md#watch-your-projects-from-studio)
of the projects you add. Without the binary it explains how to install it.

---

## 🧠 4. Analyzers and Code Generators (`generate:*`)

### `cargo rullst generate:openapi`
Reads recognizable route and Rustdoc patterns and writes an OpenAPI 3.0 draft to
`openapi.json` in the project root.
Dynamic routes, custom extractors, and semantic constraints may require manual
edits; validate the result with an OpenAPI validator before publishing it.

### `cargo rullst generate:ts`
Scans recognizable route declarations in `src/main.rs` and `src/lib.rs` and
emits `rullst-client.ts` with unchecked request/response placeholders. Axum
`{name}` and `{*name}` captures (and legacy `:name` segments) become method
arguments interpolated with `encodeURIComponent` (per segment for a wildcard).
State-changing requests (anything but `GET`, `HEAD`, `OPTIONS` and `TRACE`)
follow the CSRF middleware's double-submit contract: the client echoes the
`rullst_csrf` cookie in the `X-CSRF-Token` header and sends cookies with
`credentials: 'same-origin'`. The cookie is set by a `GET`/`HEAD` response, so
load a page or issue a `GET` before the first state-changing call. Outside a
browser, or for a cross-origin `baseUrl`, pass
`new RullstClient(baseUrl, { csrfToken: () => token, credentials: 'include' })`.
Review the output before use; route scanning does not establish DTO shapes,
serialization or authorization.

### `cargo rullst generate:api`
Consumes one explicit bounded OpenAPI 3.1 profile and generates Rust DTOs/codecs,
a typed TypeScript HTTP client and a canonical schema copy. Requires `--schema`
and `--output`; `--check` verifies freshness without writes. Unsupported shapes
fail before generation. See the [profile and executable acceptance](typed-api.md).

### `cargo rullst generate:diagram`
Analyzes primary and foreign keys defined in your Models and exports a `diagram.md` file containing Mermaid.js code, visually generating an Entity-Relationship (ER) diagram.
The file starts with a generator marker comment. An existing `diagram.md` is
replaced only when it carries that marker (or is the single unmarked Mermaid
block earlier releases wrote); the command refuses a hand-written file or a
symlink, so move it aside to regenerate the diagram.

### `cargo rullst generate:models` / `cargo rullst make:models-from-db`
Connects to an existing database and generates reviewable starter structs from
the tables and columns visible in SQLite or the current PostgreSQL/MySQL schema.
Table lookups are parameterized and SQL identifiers are allowlisted.
PostgreSQL and MySQL metadata columns are cast to text and aliased, so
PostgreSQL 12+ `sql_identifier` columns and MySQL 8 upper-case labels are read
portably; a missing or undecodable metadata column fails with an error rather
than a panic. Table module names are normalized, while collisions and database columns that would
require an unsupported ORM field remapping fail before the output directory is
written. Existing model files are never replaced: if any `<table>.rs` target
already exists, the command fails before writing anything. An existing
`mod.rs` keeps its content and receives only missing `pub mod` declarations.
The bounded type mapping falls back to `String`; review keys, relations, custom
types, schema selection and generated files before compiling them. Each model
declares a `#[serde(skip)] #[sqlx(skip)] pub snapshot: RowSnapshot` field, so
`save()` writes only the columns a loaded record changed; for a table with a
`snapshot` column the field is `row_snapshot`, and a table with both columns
gets `#[orm(full_row_save)]` with a comment instead.
* **Required Flags:**
  * `--driver`: `postgres`, `mysql`, or `sqlite`.
  * `--url`: The complete connection string.
* **Optional Flags:**
  * `--output`: Where to save the generated structs (Default: `src/models`).

### `cargo rullst generate:ai-context [--check]`
Writes a bounded `.llms.txt` and `.rullst/context-map.json`
with dependency metadata, configuration key names and source paths. It creates
`AGENTS.md` only when absent and preserves existing project instructions.
`--check` detects missing, altered or stale inventory without writing files;
since 13.1.0-rc.2 it also prints what differs: the CLI version that generated
the map, the entries that changed and up to ten source files.
See [project context](project-context.md) for limits, exclusions and legacy migration.

### `cargo rullst ai` (removed)
The terminal AI assistant of the earlier 13.0 prereleases (`ai`, `ai connect`,
`ai status`, `ai disconnect`, `ai upgrade`, `ai fix` and `ai review`) was
removed in 13.0.0-alpha.4. `cargo rullst ai …`, with any arguments, prints
what replaces it and exits with status 1; the command is hidden from `--help`,
completions, the command palette and the home screen.

Use your editor's or terminal's AI assistant instead, with the project's
`AGENTS.md` and `.llms.txt`
([`generate:ai-context`](#cargo-rullst-generateai-context---check) writes and
checks them) and the framework's published
[`llms.txt`](https://rullst.github.io/Rullst/llms.txt). The `rullst-ai` crate,
which applications use to call models, is unchanged. In place of
`ai fix <error-id>`, the development error page's "Ask your AI assistant"
panel gives a prompt to copy into your assistant and the path of the recorded
error context. Credentials that
`ai connect` saved stay in `~/.config/rullst/credentials.toml`
(`$XDG_CONFIG_HOME/rullst/`, or `%APPDATA%\rullst\` on Windows), and its git
checkpoints under `refs/rullst/ai-checkpoints/`, until you delete them. See
the [migration guide](migration-v13.md#upgrading-an-alpha3-application-to-alpha4).

### `cargo rullst eject [--force] [--output <path>]`
Writes a reviewable Axum/Tokio entry-point template (`src/ejected_main.rs`). It
is not a translation of the project's `main.rs`: it serves a placeholder route
from `application_routes()`, wraps it in the configured Rullst security
baseline (`apply_security_baseline` with `Rullst.toml`, as `Server` applies it)
and reaches Axum through `rullst::web::axum`, so it compiles without a direct
Axum dependency. Move the application's routes and module declarations into it
before use. Static files, rate limiting, lifecycle probes, hot reload,
sessions, authentication and authorization are not included.
* **Flags:**
  * `--force`: Replaces `src/main.rs` with the template after copying the original to `src/main.rs.rullst-backup` (an existing backup stops the command). Application routes are not carried over.
  * `--output <path>`: Specifies a custom output path below `src/` for the ejected file.

### `cargo rullst deploy:doctor`

Read-only inspection of a local deployment configuration snapshot:

```bash
cargo rullst deploy:doctor --env-file .env.production --json
cargo rullst deploy:doctor --config Rullst.production.toml --process-env
```

Reuses Core environment/security validation, catches obvious key/configuration
mistakes and identifies application-policy reviews without echoing values.
`--target <production|staging>` (default `production`) names the expected
environment; `--json` prints `rullst.deployment-diagnostic.v1`.
Explicit environment sources remain separate. Exit zero covers only the inspected
local profile; `deployment_verified` remains false. See the
[input and output contract](deployment-diagnostic.md) before using it in CI.

### `cargo rullst inspect [target]`
Scans source files and prints structural summaries in the terminal without
starting a server, expanding macros or connecting to a database.
* **Arguments:**
  * `[target]`: The item or file to inspect (default `routes`):
    * `route` or `routes`: Lists `get`/`post`/`put`/`delete` declarations written as `method("path" => handler)` on one line in the regular `.rs` files under `src/`. Like `audit` and `generate:diagram`, the walk does not follow symlinks and is bounded in depth and entries; it reports when a bound left the table incomplete.
    * `model` or `models`: Lists the structs, enums and `pub` fields declared in `src/models`.
    * `schema`: Prints, as JSON, the table, fields, Rust types and optionality of every `#[derive(Orm)]` struct under `src/` (the extractor `make:migration:auto` uses). It describes the models, not the live database. A project-provided `rullst-schema.json` is printed instead when present; Rullst does not generate that file.
    * `<path/to/file.rs>`: Displays the first 40 lines of any target Rust file with line numbers.
* **Optional Flags:**
  * `--json`: Prints `routes`, `models` or `schema` as one versioned document
    (`models` and `schema` since 13.0.0-alpha.4); another target with `--json`
    is refused.

`inspect routes --json` prints `rullst.cli-routes.v1`:

```json
{
  "schema": "rullst.cli-routes.v1",
  "schema_version": "rullst.cli-routes.v1",
  "complete": true,
  "incomplete_reason": null,
  "routes": [
    { "method": "GET", "path": "/posts/{id}", "handler": "controllers::posts::show" }
  ]
}
```

`complete` is `false` when the bounded source walk stopped early or `src/` is
missing, with the reason in `incomplete_reason`.

* `inspect models --json` prints `rullst.cli-models.v1`: `complete`,
  `incomplete_reason` and `files`, one entry per `src/models/*.rs` file (not
  `mod.rs`, no symlinks) with its public `struct` and `enum` items. A struct has
  `fields` (`name`, `type`); an enum has `variants`. A file that is not valid
  Rust is named in `incomplete_reason`.
* `inspect schema --json` prints `rullst.cli-schema.v1`: the same `source` and
  `models` as the human output (`struct`, `table`, `fields` with `name`,
  `rust_type`, `optional`), or, when the project provides `rullst-schema.json`,
  `source: "rullst-schema.json"` with the parsed file under `snapshot`.

---

## 🚀 5. Development, Infrastructure, and Build

### `cargo rullst dash`
Opens the Ratatui development control surface in an interactive terminal. The
dashboard reports the probed application port, supervised auto-reload
state, the child process exit state, and the configured database profile; it
does not label a database as connected merely because a URL exists. Logs and
input queues are bounded, ANSI control sequences are removed, terminal state is
restored on error, and the owned application process is stopped and reaped when
the dashboard exits.

**Live metrics (v13).** Once a second the dashboard reads
`GET /_rullst/dev-telemetry` from the application it started, on
`127.0.0.1:<port>`, and shows only what the application reports:

* requests per second over the last 10 s, from the application's exact request
  counters, and 4xx/5xx totals since the process started;
* errors: 5xx responses and their share of all requests over the last 60 s;
* p50/p95 latency over the last 60 s and a p95-per-poll sparkline (up to two
  minutes), computed from the individual requests the dashboard observed. They
  are marked `sampled` when more requests arrived between two polls, or before
  the first poll of a process, than the 64 newest the application returns;
* the newest requests with status, method, duration and path (never the query
  string);
* ORM queries since start and slow ORM operations (at least 100 ms);
* possible N+1 queries (see [N+1 query warning](#n1-query-warning));
* the pending jobs of a queue.

Counters, latency samples and slow operations restart with every new process
(a rebuild or `r`); the request list and the sparkline keep earlier entries.
Histories are bounded: 120 sparkline points, 50 requests, 16 slow operations and at most
4,096 latency samples. A response larger than 256 KiB, with another schema or
with inconsistent counters is rejected, and control or bidirectional-formatting
characters are replaced before anything reaches the terminal. A value the
application does not report is shown as `not reported`, never as zero. Only
the process the dashboard started is measured: a response carrying another
`RULLST_DEV_GENERATION`, for example from a second `dev`/`dash` already
listening on the port, replaces the metrics row with an **ANOTHER PROCESS ON
THE PORT** panel instead of showing that process's figures.

The endpoint exists only in a debug build running in Development under
`cargo rullst dev`/`dash`; see the
[telemetry guide](telemetry-guide.md#development-dashboard-endpoint). When the
application does not serve it, the metrics row is replaced by a **TELEMETRY NOT
AVAILABLE** panel with these steps:

1. Serve the application with `rullst::Server` from Rullst 13 or newer (the
   generated starters do).
2. Run a debug build in Development: leave `RULLST_ENV`/`APP_ENV` unset or set
   `RULLST_ENV=development`.
3. Press `r` (or save a file) to restart.

| Value | Reported when | To enable it |
| :--- | :--- | :--- |
| Requests, latency, errors | The endpoint answers. | The steps above. |
| ORM queries and slow operations | Rullst's default tracing subscriber is installed (`Server::run` installs it when the application has none) and keeps `rullst_orm` INFO spans. | Do not install another global subscriber first, and do not filter out `rullst_orm=info` with `RUST_LOG`. |
| Queue pending | The application passes its queue to the server. | `Server::new(router).with_dev_queue(queue)` (accepts a `Queue` or an `Arc<Queue>`). |

ORM queries count the outermost `rullst.orm.query` span of each ORM operation
(model queries, saves, deletes and `Orm::raw`). A `chunk`/`chunk_by_id`
traversal is not counted itself: each page it fetches and each operation its
handler runs counts separately. One operation can run several SQL statements,
and SQL executed directly through SQLx is not counted.

#### N+1 query warning

When the application reports that one request ran the same ORM operation at
least three times (the threshold Studio's trace view uses), a **POSSIBLE N+1
QUERIES** panel appears below the logs. Each line shows the request's method
and matched route (`GET /posts/{id}`), the operation fingerprint
(`Comment.select_many (comments)`, built from the ORM span's model, operation
and table labels; Rullst never records SQL text or bound values) and the
repetition count, followed by a hint to load the related rows eagerly or batch
the lookups into one query. Inspect the handler before changing it: repeating
an operation can be intentional. Raw statements (`Orm::raw`) and operations
started on another task (`tokio::spawn`) are not attributed to a request, so
they never produce a finding. The **VERIFIED PROJECT STATE** panel shows the
detection state in its `N+1 check` line: the number of findings since the
process started, `N+1 detection needs request-correlated ORM telemetry (Rullst
Core 13)` when the application's telemetry has no request-correlated ORM data
(an older Rullst Core), or `N+1 detection needs ORM query telemetry` when ORM
queries themselves are not reported (see the table above).

Performance note: a request that runs one ORM lookup per row (for example
loading each post's comments inside a loop over posts) makes one database round
trip per row. [Eager loading](crates/orm.md#query-row-cap) runs one
related-model query for all parents of a batch, and an `IN` query can fetch
the rows of several keys at once; measure the route before and after the
change.

Terminals at least 26 rows tall show the metrics row and terminals at least 105
columns wide add the recent-requests panel; shorter terminals show a one-line
summary in the header. The layout adapts to narrower terminals and provides
these keyboard controls:

* `r`: restart the application from the current build (no rebuild). It is
  refused, with a notice, while the application is still starting, while a
  migration runs and while a saved change is being rebuilt (a successful
  rebuild restarts the application itself). The notice clears once the
  restarted application is ready, or says that its readiness was not
  confirmed or that it exited.
* `o`: open the application.
* `s`: probe the loopback Studio endpoint and open it only when reachable.
* `d`: open existing Scalar docs. Missing files produce explicit
  `cargo rullst make:scalar` guidance rather than silently modifying the project.
* `m`: run `db:migrate` asynchronously and report its real exit result.
* `/`: search both log panes; `f` cycles all/warning+error/error filtering.
* `Tab`: switch the focused log pane; arrows and Page Up/Page Down scroll it.
* `c`: clear dashboard logs.
* `?`: keyboard and metrics help. Any key closes it; `q` still quits.
* `q` or `Esc`: exit (`Esc` closes the help first).

The footer lists `d` and `Tab` only on terminals at least 120 columns wide; the
help always lists every key.

The animated neon palette is enabled only for an interactive terminal. Set
`RULLST_REDUCED_MOTION=1` (or `true`/`yes`) to stop the animation and keep the
colors. `NO_COLOR` removes the colors only; set both for a color-free, static
interface. Non-interactive automation should use
`cargo rullst dev`; `dash` fails clearly when no terminal is attached.

### `cargo rullst dev`
Builds and starts a directly linked application. Saving source, static assets,
templates, `Cargo.toml`, `Cargo.lock`, `Rullst.toml` or `.env` schedules a
coalesced rebuild. A failed build leaves the current application running. A
successful build creates an owned executable snapshot, stops the previous
process and starts its replacement. The snapshot avoids locking Cargo's build
output on Windows. Initial migrations run before startup; later migrations
remain an explicit command.

The same-origin browser client polls an opaque process-generation marker and
refreshes only when a different generation serves successfully. This is enabled
only in debug/development. Readiness verifies that marker, not just an open port.
Changing the configured port requires restarting the CLI. In-memory state and
unsaved browser state reset during reload. The process receives a bounded
shutdown interval before forced termination; this is a development facility.
Ctrl+C, SIGTERM (an IDE stop button or `kill`) and SIGHUP (a closed terminal)
end `dev` and `dash` the same way: the application's process group is stopped
and its executable snapshot removed (on Windows, Ctrl+C and closing the console).

No scaffold question is required: `dev` and `dash` enable auto-reload, while
`cargo run` runs the application normally. The legacy `--hot-reload` scaffold
flag is rejected (since v12) because DLLs can split ORM/Tokio globals. Existing
legacy scaffolds can use their directly linked router; the supervisor removes
`HOT_RELOAD` from its child's environment.

See [Supervised Development Auto-Reload](tutorials/51-authenticated-hot-reload.md)
for limitations, failure recovery and the v13 architecture decision.

`dev` keeps its plain output; at startup it prints one line suggesting
`cargo rullst dash` for live requests, latency, errors and database metrics.

* **Optional Flags:**
  * `--ts-sync`: Regenerates the TypeScript client SDK (`rullst-client.ts`, as `generate:ts` writes it from the routes in `src/main.rs` and `src/lib.rs`) after the initial build and after every successful rebuild. A failed generation is reported and the application keeps running.

### `cargo rullst build`
Creates the monolithic final Production binary of the backend and writes Brotli
(`.br`) and Zstandard (`.zst`) siblings next to the `html`, `css`, `js`, `json`,
`svg`, `wasm`, `xml` and `txt` files under `static/`. The server prefers a
sibling over its source, so rerun the command after editing an asset and before
building an image; `cargo rullst dev` removes siblings that are not newer than
their source at startup and on every change (siblings without a source file are
kept).
* **Flags:** `--debug` (builds with Cargo's debug profile instead of `--release`).

### `cargo rullst footprint`
**Maturity:** Core, the CLI's tier, since 13.0.0-alpha.5 (Experimental
before). Part of the main CLI, so it needs no separate
install. It was `cargo rullst green` in 13.0.0-alpha.4 and was renamed in
13.0.0-alpha.5 without an alias (`cargo rullst upgrade` flags scripts that
still run `green`); the `footprint` of 13.0.0-alpha.1 to alpha.3 was a
different report.

Reports figures it measured for the app, each with its method: the release
binary size, a local container image's size (`--image`, through `docker` or
`podman image inspect`), the app's idle resident memory, the third-party
dependency count from `Cargo.lock` and, since 13.0.0-alpha.6, how many of those
packages Cargo compiles for the project (`cargo tree --edges normal,build`, the
host platform and the default features) and the start-up time of the binary it
starts (the median of up to five cold starts, each from the spawn to the first
answer to `GET --path`, probed every 5 ms; the report says how many starts it
timed); with `--bench`, the app process's CPU time
and the response bytes it served during a bounded closed-loop loopback load,
and both per request; with `--page-weight`, the bytes and requests of the
`--path` page and its same-origin resources on a first and a repeat visit
(honouring `Cache-Control`, `ETag` and `Last-Modified`) and the third-party
origins it references, listed and never fetched. Requests send
`Accept-Encoding: zstd, br, gzip` and bodies are counted as served. Idle
memory and CPU time are read on Linux (`/proc`), macOS (`proc_pidinfo`) and
Windows (`GetProcessMemoryInfo`, `GetProcessTimes`). Anything unavailable is
`NOT MEASURED` with the reason. In Git Bash (MSYS), `--path /` reaches the CLI
as `C:/Program Files/Git/`; run it as
`MSYS_NO_PATHCONV=1 cargo rullst footprint --path /`. It measures no energy: a
Software Carbon Intensity (SCI, ISO/IEC 21031:2024) figure appears only as an
estimate labelled `estimate`, computed from the measured CPU time, your
`--cpu-watts`, optionally the measured bytes and your `--network-kwh-per-gb`,
and your `--grid-intensity`, with every input shown. The report is a
measurement and an estimate, not a certification or an environmental claim;
an application that publishes its numbers is responsible for how it words
them.

With `--check-budget` it checks the figures against the limits of
`[footprint.budgets]` in `Rullst.toml` (`--budget FILE` reads that table from
another file): an exceeded limit exits with status 1 after the report, and a
limit whose figure was not measured is reported as skipped, never as passed.
With `--monitor-url` it also reads the response bytes the application served
in production per route from its monitor (`Server::with_monitor`), over HTTPS
with the token from `RULLST_MONITOR_TOKEN`, and shows the `--path` route
beside the lab's bytes per request.

Without `--url` it builds the release binary (reusing an existing build),
starts it with `RULLST_ENV=production` (or `--env staging`, which accepts the
starters' mock billing credentials) on a free `127.0.0.1` port, up to five
times to time its start-up, measures the last start and stops it. With an
`http://` `--url` it measures an app already running on loopback, whose
start-up time is not measured, and refuses any other host. Since
13.0.0-alpha.6 an `https://` `--url` weighs a published site's page as
visitors download it, with the server's compression: it needs
`--page-weight`, refuses `--bench` and `--image`, and reports the binary,
memory, start-up, dependency and CPU figures as not measured. The start-up
time is not the `startup_s` of the Rullst/Benchmarks suite, which times
containers at a 0.25 s probe interval; footprint times the local binary
([start-up time](footprint.md#start-up-time)). It makes no network calls beyond loopback, the `https://` origin
you pass, the local container engine and the `--monitor-url` you pass, and
never fetches grid intensity.

```bash
cargo rullst footprint --env staging --bench --page-weight --check-budget
cargo rullst footprint --image my-app:latest
cargo rullst footprint --url http://127.0.0.1:3000 --path /health --bench --json
cargo rullst footprint --page-weight
cargo rullst footprint --url https://app.example --page-weight
cargo rullst footprint --bench --cpu-watts 15 --network-kwh-per-gb 0.059 --grid-intensity 120
```

* **Flags:** `--url <http://127.0.0.1:PORT|https://ORIGIN>`, `--env <production|staging>`
  (default `production`; not with `--url`), `--path <PATH>` (default `/`),
  `--image <NAME>`, `--bench`, `--duration <10s|1m|1500ms>` (default `10s`,
  1 s to 10 min; needs `--bench`), `--concurrency <N>` (default 4, at most
  256; needs `--bench`), `--cpu-watts <W>` (needs `--bench`),
  `--network-kwh-per-gb <kWh/GB>` (more than 0, at most 100; needs
  `--cpu-watts`), `--grid-intensity <gCO2e/kWh>` (needs `--cpu-watts`),
  `--embodied <gCO2e>` (needs `--grid-intensity`), `--page-weight`,
  `--check-budget`, `--budget <FILE>`, `--monitor-url <https://ORIGIN>`
  (token from `RULLST_MONITOR_TOKEN`), `--json` (versioned
  `rullst.footprint.v1`).
* **Exit status:** `0` when the measurement ran, even with `NOT MEASURED`
  fields or skipped limits; `1` when the build failed or the app could not be
  started or reached, after the report (the JSON with `--json`) with the
  figures that need no running app and the failure in `failure`, when a budget
  limit was exceeded (after the report) or when the budget cannot be read;
  `2` for invalid arguments.

See [resource figures for an app](footprint.md) for what each figure means,
how page weight is loaded and how to choose the network and grid figures.

### `cargo rullst dockerize`

Writes the `Dockerfile` (plus `.dockerignore` when absent) into an existing
project, as `new --docker` does. It refuses to replace an existing
`Dockerfile`; move a customized file aside to regenerate the template. The
binary is named after `[package].name`, read with a TOML parser (`app` when
`Cargo.toml` has no package name). As in `deploy`, a project whose
`Rullst.toml` (or `.env.example`) names a SQLite database gets
`DATABASE_URL=sqlite:///app/data/rullst.db?mode=rwc` in the image. `cargo
rullst deploy` writes the same Dockerfile together with `compose.yaml` and the
`Caddyfile`.

**Removed in 13.0.0-alpha.4:** `nixify`, `generate:buildah`, `foundry:init`,
`foundry:deploy` and `make:grpc`. Files they generated stay yours; see
[Advanced deployment](advanced-deployment.md) for Nix, Buildah, Podman
Quadlet and Kubernetes.

## 🛡️ 6. Security, Compliance & System Diagnostics

### `cargo rullst audit`
Executes bounded automated checks across recognized source, configuration,
route, dependency, and local network patterns, and can invoke installed
dependency scanners. Static findings require human review and are not a
penetration test or compliance certification. When cargo-audit is installed,
the dependency check lists each advisory it reports with its ID and title,
the crate and version in `Cargo.lock`, and the fixed versions (at most 50,
then how many more).
* **Optional Flags:**
  * `--ai`: Prints fixed, rule-based remediation suggestions after the checks. It calls no AI model or network service; the flag keeps its legacy name.
  * `--compliance`: Writes `SECURITY_COMPLIANCE.md`, an evidence report. Each executed check is `NO FINDINGS`, `NO FINDINGS OUTSIDE EXCEPTIONS`, `FINDINGS`, `GENERATED`, `OBSERVED`, `NOT CHECKED`, or `ERROR`, and control families outside the command's scope are `NOT EVALUATED`. It never reports `PASS` and is not a SOC 2, ISO 27001, or transport certification.
  * `--idor`: Fails on parameterized routes without an explicit adjacent `// rullst-access: public|owner|role|admin|machine — reason` classification. `owner` requires `RbacGuard::authorize_owner_or_role`; `role` requires a recognized role guard; `admin` requires `RequireRoleLayer` or `NexusAuthPolicy::protect_router`; `public` is restricted to recognized GET routes; `machine` (since 13.0.0-alpha.5) requires a `MachineEndpoint` registration (`bearer`, `verified_bearer`, `signed_webhook`, `address_token` or `mutual_tls`) in the same crate with each of the route's write methods and the same path, given as a string literal or a `const` `&str`, so a provider callback such as `POST /payments/{reference}/{token}` keeps its parameters in the path. An unclassified route that a `MachineEndpoint` registers is pointed at `machine`. The marker goes on the route's line or the line above it; in a multi-line `.route(` call, on the line above the path literal. The guard may appear anywhere in the same crate's `src` tree outside comments and `#[cfg(test)]` items, so the check does not prove that the route is mounted behind it. Manual review and runtime negative tests remain required.
  * `--geiger`: Inventories `unsafe` in the dependency tree. Unsafe may be justified and requires review; the command does not prove a zero-unsafe invariant.
  * `--sbom`: Generates a standardized **CycloneDX 1.5 JSON** Software Bill of Materials (`sbom-cyclonedx.json`) from `Cargo.lock`, with the SHA-256 checksums the lockfile records. It contains no license metadata.
  * `--audit-ignore RUSTSEC-YYYY-NNNN`: Passes one explicit, repeatable advisory exception to `cargo audit`. A successful run is reported as **NO FINDINGS OUTSIDE EXCEPTIONS**, not “no findings”; the caller must separately version, own, review, and expire every exception.
  * `--network`: Checks a bounded list of local ports/bindings for potentially exposed services; it is not a comprehensive network scan. The TCP listener inventory runs `ss -ltnH` (Linux iproute2). Where it cannot run, as on macOS, Windows or a Linux image without iproute2, the check is reported as `ERROR` and the command exits non-zero instead of reporting a clean scan.
  * `--report [md|html|json]` (new in 13.0): Runs the static report checks
    below (mapped to OWASP ASVS 5.0.0 Level 1, with a personal-data inventory
    and accessibility heuristics) and writes `SECURITY_REPORT.md` (the default), `SECURITY_REPORT.html`
    or `SECURITY_REPORT.json` in the current directory; `--output <path>`
    chooses another file (its directory must exist). It reuses the `cargo audit`
    step with its `--audit-ignore` exceptions and the `--idor` scanner, and
    cannot be combined with `--json`, `--compliance`, `--sbom`, `--network`,
    `--geiger` or `--ai`. See [the security report guide](security-report.md).
  * `--json`: Moves the progress lines to standard error and prints one
    `rullst.cli-audit.v1` summary on standard output; the exit status is
    unchanged (non-zero for findings or incomplete requested checks):

```json
{
  "schema": "rullst.cli-audit.v1",
  "schema_version": "rullst.cli-audit.v1",
  "issues_found": 0,
  "checks": [
    { "id": "secret_scan", "status": "not_checked", "count": null, "exceptions": [], "detail": "no .env file was available to inspect" },
    { "id": "dependency_audit", "status": "no_findings_outside_exceptions", "count": null, "exceptions": ["RUSTSEC-2099-0001"], "detail": "..." }
  ]
}
```

Check ids are `secret_scan`, `dependency_audit`, `unsafe_scan`, `idor_scan`,
`sbom` and `network_scan`, always in that order; `status` is `no_findings`,
`no_findings_outside_exceptions`, `findings`, `generated`, `observed`,
`not_checked` or `error`, and `count` is set for `findings`, `generated` and
`observed`. Details are redacted like error reports.

In a package directory, the unsafe and IDOR/BOLA scans cover its `src` and the
`src` of every workspace member below it, as listed by `cargo metadata`; in a
directory without `src`, such as a virtual workspace root, the IDOR/BOLA scan
walks every `src` tree below it. The source scans (unsafe syntax, IDOR/BOLA
routes and listener bindings) do not follow symlinked files or directories and
skip `target/` and `.git/`. A walk
stops at 64 directory levels or 250,000 entries; reaching either bound is
reported as a finding, so the scan fails as incomplete instead of passing. The
route and listener scans skip each top-level `#[cfg(test)]` item (such as
`mod tests;` or an inline test module) on its own; code after it is still
scanned.

`cargo audit` and the SBOM read the project's own `Cargo.lock`. In a workspace
member, which has none, they read the lockfile of the workspace root that
`cargo metadata` reports, and `cargo audit` receives it as `--file`; the SBOM
then lists every package of that workspace lockfile.

SBOM components come from `Cargo.lock`. Only crates.io packages receive the
plain `pkg:cargo/<name>@<version>` purl; a package from another registry adds a
`repository_url` qualifier, a git package adds a `vcs_url` qualifier with the
locked commit, and path or workspace packages (including the application) have
no purl. Every component that is not from crates.io carries a
`rullst:cargo:source` property with its lockfile source, or `local`.

`SECURITY_COMPLIANCE.md` and `sbom-cyclonedx.json` are written in the current
directory and replace a previous regular file. Because an audit may run on an
untrusted checkout, the command refuses to write either file through a symlink.

#### Security report (`--report`)

The report maps each check to [OWASP ASVS 5.0.0](https://github.com/OWASP/ASVS/releases/tag/v5.0.0_release)
(release `v5.0.0_release`) Level 1 requirement IDs and section names, and
lists the Level 1 requirements no check relates to as `NOT EVALUATED`, by
chapter. A header states that it does not replace a manual review or a
penetration test; it never reports `PASS` or a certification.

| Check id | What it reads | ASVS 5.0.0 |
| :--- | :--- | :--- |
| `security_headers` | `Server::new` or a header layer in `src`; `[security] csp`/`coep` in `Rullst.toml` | V3.4.1 (L1); V3.4.3, V3.4.4, V3.4.6 (L2) |
| `csrf` | Single-line write routes; `Server`, `csrf_middleware`, `csrf_signed_webhook_paths` | V3.5.1 (L1) |
| `cookies` | `Set-Cookie`-shaped string literals, cookie builders, `csrf_same_site` | V3.3.1 (L1); V3.3.2, V3.3.4 (L2) |
| `auth_rate_limit` | Authentication write routes; a rate limiter or `LoginGuard` | V6.3.1 (L1) |
| `committed_secrets` | Files from `git ls-files` (not `target/`, binaries, symlinks or files over 2 MiB) | V13.3.1 (L2), chapter V13 |
| `dependency_audit` | `cargo audit` with the `--audit-ignore` exceptions | V15.2.1 (L1) |
| `idor` | The `--idor` route-classification scan | V8.2.1, V8.2.2 (L1) |
| `a11y_img_alt`, `a11y_form_labels`, `a11y_html_lang` | `html!` bodies and templates under `src/` and `templates/` | WCAG 2.2 1.1.1; 1.3.1, 3.3.2, 4.1.2; 3.1.1 |

Each check reports `no_findings`, `no_findings_outside_exceptions`,
`findings`, `not_checked` or `error` (shown as `NO FINDINGS`, `FINDINGS`, ...
in Markdown and HTML) with a one-line fix and a link to the guide. A
committed-secret finding shows only the file, the line and the first four
characters of the value followed by `…`. The personal-data inventory
(`#[privacy]`, `#[orm(encrypted)]`, `SecretString`, `#[orm(masked)]`, and
`review` for unclassified fields named like email, phone, cpf, cnpj, ssn,
birth, address, document or ip) is `observed` and never changes the exit
status.

**Exit status:** 1 when any check reports `findings` or `error`; 0 otherwise,
including when checks are `not_checked` (no `src/`, no Git work tree, no
`cargo-audit`). The terminal prints a grouped ✓/!/✗ summary, plain under
`NO_COLOR`, `CI`, `TERM=dumb` or a non-terminal stdout.

**Formats:** Markdown has one GitHub table per section; HTML is one
self-contained file (inline CSS with light and dark schemes, no script, no
external asset, every value escaped); JSON is the `rullst.cli-audit-report.v1`
document below, without ANSI sequences:

```json
{
  "schema_version": "rullst.cli-audit-report.v1",
  "generated_at": "2026-10-08T12:00:00+00:00",
  "tool": { "name": "cargo-rullst", "version": "13.1.0" },
  "notice": "This report records bounded static checks for a reviewer. ...",
  "standard": { "name": "OWASP Application Security Verification Standard", "version": "5.0.0", "level": 1, "source": "https://github.com/OWASP/ASVS/releases/tag/v5.0.0_release", "level1_requirements": 70, "level1_mapped": 7, "mapping_note": "..." },
  "accessibility_standard": "WCAG 2.2",
  "exit_non_zero": true,
  "checks": [
    { "id": "csrf", "group": "security", "title": "CSRF", "status": "findings", "count": 1, "exceptions": [], "detail": "...", "fix": "...", "docs": "https://rullst.github.io/Rullst/book/security-report.html#csrf", "asvs": [{ "id": "V3.5.1", "section": "V3.5 Browser Origin Separation", "level": 1 }], "asvs_chapter": null, "wcag": [], "findings": [{ "file": "src/lib.rs", "line": 12, "message": "...", "preview": null }] }
  ],
  "personal_data": { "status": "observed", "count": 2, "review": 1, "detail": "...", "docs": "...", "asvs_chapter": "V14 Data Protection", "fields": [{ "model": "User", "field": "email", "file": "src/models/user.rs", "line": 8, "classification": "review", "encrypted": false }] },
  "not_evaluated": [{ "chapter": "V1", "name": "Encoding and Sanitization", "status": "not_evaluated", "whole_chapter": true, "requirements": ["V1.2.1", "..."] }]
}
```

`checks` always holds the ten ids of the table above, in that order. A new
key or a changed meaning needs a new `schema_version`.

**Limits:** every check is a bounded static heuristic. Routes are recognized
only when declared on one line; limiter, guard and header evidence is
project-wide and does not prove a route is mounted behind it; untracked files
and Git history are not scanned for secrets; templates are not rendered and
includes are not followed. The source walks share the `audit` bounds (no
symlinks, 64 levels, 250,000 entries) and an incomplete walk turns the source
checks into `error`. Files over 2 MiB are not read.

### `cargo rullst hook:install`
Installs managed `pre-commit` and `commit-msg` wrappers. The first runs
`cargo fmt --all -- --check`, strict workspace Clippy, and
`cargo rullst audit --idor`; the second enforces Conventional Commits while
accepting the subjects Git itself writes for merges (`Merge branch`,
`Merge remote-tracking branch`, `Merge tag`, `Merge pull request`, ...),
reverts (`Revert "..."`) and `fixup!`/`squash!`/`amend!` commits. Existing
active hooks are moved to explicit `.rullst-original` backups and invoked first,
while reinstalling the managed wrappers is idempotent. The command supports
linked worktrees, fails clearly outside a Git worktree, and refuses a backup
collision instead of overwriting it. When `core.hooksPath` (local, global or
system Git configuration, as used by Husky or shared hook directories) selects
another directory, it fails before writing, because Git would never run wrappers in the
default hooks directory; call the checks from that hook manager instead. These local hooks are bypassable by design;
protected CI remains authoritative.

### `cargo rullst doctor`
Runs grouped health checks and shows each one as ✓ (pass), ! (warning),
✗ (failed) or · (information, optional or not applicable). Every warning and
failure carries a fix (one line, or a short configuration snippet) and a link
to its group below. The command
exits with status `1` when any check failed; warnings do not fail it.
`--fix` installs missing rustfmt/clippy components with
`rustup component add rustfmt clippy`, then checks again. Outside a project
only the toolchain, project, security (cargo-audit) and disk groups appear,
and the config group for a workspace root whose members have a `Rullst.toml`.
Checks are local and bounded: tool probes are `--version` calls run in
parallel, the database probe is a 2-second TCP connect (no credentials are
sent) and a SQLite file is opened read-only. Kani is only looked up as a
`cargo-kani` executable (in Cargo's `bin` directory or on `PATH`), never run:
`cargo kani` starts its first-time download and toolchain installation when it
is not set up yet. Values from `.env` are measured,
never printed.

#### Doctor: toolchain
`rustc` (✗ when missing or older than the 1.96.0 MSRV), Cargo, rustfmt and
clippy (fixable with `--fix`), Git, and one informational line for the optional
tools (cargo-deny, cargo-geiger, cargo-mutants, Kani, cargo-llvm-cov, Docker).

On Linux, `toolchain.linker` (v13) is a `!` hint, never a failure, when no
fast linker is selected: no `-fuse-ld=mold`, `-fuse-ld=lld` (or
`--ld-path=` naming one of them) and no `linker` entry in `[build]`, the host's
`[target.<triple>]` or a `[target.'cfg(..)']` table of any `.cargo/config.toml`
(or legacy `.cargo/config`) from the working directory up, or of
`$CARGO_HOME/config.toml` (`~/.cargo` by default), and none in `RUSTFLAGS`,
`CARGO_ENCODED_RUSTFLAGS`, `CARGO_BUILD_RUSTFLAGS` or the host's
`CARGO_TARGET_<TRIPLE>_RUSTFLAGS`/`_LINKER`. It says whether `mold` or `ld.lld`
is on `PATH` and shows the snippet to add, for example:

```toml
[target.aarch64-unknown-linux-gnu]
rustflags = ["-C", "link-arg=-fuse-ld=mold"]
```

If the file already has that table, add the two flags to its `rustflags`
instead of repeating the table. The check is skipped on other operating systems
and on x86_64-unknown-linux-gnu with Rust 1.90 or newer, where rustc already
links with its bundled LLD by default.

#### Doctor: project
The enclosing Rullst project (a `Cargo.toml` that depends on `rullst`) and its
`rullst` requirement compared with the CLI's major version; an older project
suggests `cargo rullst upgrade --dry-run`. Since 13.1, a requirement on the
CLI's major whose lowest admitted minor is older than the CLI's (`13.0.0` or
`13` with the 13.1 CLI) also warns: code that `make:*` generates may use items
added in the CLI's minor, so update the pins (`rullst = "13.1"`, or the exact
version such as `rullst = "=13.1.0-rc.2"` for a release candidate CLI, since
`13.1` admits no 13.1.0 prerelease) first. With the Tailwind kit of
`cargo rullst add tailwind`, `project.tailwind` warns when `static/app.css` is
missing or older than `assets/css/app.css` or a file under its
`@source "<dir>/**/*.<ext>"` lines: plain `cargo build`/`cargo run` never
rebuild it, `cargo rullst dev` and `cargo rullst build` do.

#### Doctor: config and .env
Whether `.env` parses, which keys listed in `.env.example` are set neither in
`.env` nor in the process environment (names only; since 13.1.0 a project
whose environment is set to development or test gets a note instead of a
warning for `NEXUS_ADMIN_USERNAME` and `NEXUS_ADMIN_PASSWORD` when neither is
set, because a debug build opens Nexus to loopback without them), and the environment
`Server` selects: the process `RULLST_ENV`, the process `APP_ENV`, the same
two in `.env`, then `[app].env` of `Rullst.toml` (✗ for a name Rullst does
not know, such as `live`; ! when none is set and
`[app] behavior = "13.1"`, since a release build then refuses to start).

`config.rullst_toml` runs the checks `Server` runs on `Rullst.toml` at
start-up, without starting the application, and fails (✗) with the error
start-up would stop on, which names the setting: a value that does not parse
(the line and column; `[app] behavior`, `access_log_paths` and a
non-boolean `[database] single_statement_save` are parse errors), a
`[database] sqlite_journal_mode` other than `"wal"` or `"delete"`, a
`[database]` pool setting out of range (`max_connections` of 0,
`query_timeout_seconds` above 86,400), a `[security]` setting Core refuses (CSP,
COEP, SameSite, CORS origins, CSRF and WAF exemption routes and fields, HSTS
preload, `rate_limit_ipv6_48_per_minute` outside 120 to 4,096,
`waf_max_body_bytes_in_flight` outside 1 MiB to 1 TiB, trusted proxies), and a `[server]` limit out of range (a timeout outside 1 to 86,400
seconds, `max_connections` outside 1 to 1,048,576). It uses Core's own
validation (`RullstConfig::from_toml`, `RullstConfig::validate`,
`ServerConfig::validate`). A `[server]` value that a `Server` builder method
replaces is not checked at start-up, but the doctor, which does not read code,
still reports it. Warnings (!) follow a valid file: `config.server_keys` and,
since 13.1.0, `config.database_keys` and `config.security_keys` name the keys
of `[server]`, `[database]` and `[security]` that Rullst does not know, which
start-up ignores with a warning, and `config.single_statement_save` reports
`single_statement_save = true` while the query timeout is on
(`query_timeout_seconds` unset, which keeps 30 seconds, or above 0): with a
timeout every `save()` keeps its transaction, so set `query_timeout_seconds = 0`
or remove the key, unless the application turns the timeout off in code
(`Orm::set_query_timeout(0)`; with the key set, only a call after the pool
starts replaces it).

The doctor checks the project's `Rullst.toml` and, in a Cargo workspace, the
workspace root's and each member's (literal `members` paths and `dir/*`
patterns, without `exclude`d ones), each named from the workspace root
(`app/Rullst.toml: valid`). A `Rullst.toml` it cannot read is named: ✗ for a
directory or a file that is not UTF-8 text or may not be read, which `Server`
cannot read either; ! for one larger than 1 MiB, which it does not check; and
! for one it cannot look up (a directory on the way that may not be searched),
which `Server` takes for no file and starts without.

#### Doctor: database
The primary database from `DATABASE_URL` (environment, then `.env`, then
`[database].url` in `Rullst.toml`): a SQLite file must exist or be creatable;
PostgreSQL and MySQL/MariaDB must accept a TCP connection (✗ otherwise).
`REDIS_URL` is probed the same way (! when unreachable). Turso/remote and
`mock_*` endpoints are not contacted.

#### Doctor: migrations
The `src/migrations/m*.rs` files and, for a local SQLite database, which of them
the ORM `migrations` table has not applied yet (`cargo rullst db:migrate`).
For server databases run `cargo rullst db:status`.

#### Doctor: security baseline
`cargo-audit` installed, `.env` and `.rullst_dev_key` (the development
`APP_KEY` file that `rullst::auth::get_app_key()` wrote into the project, a
`cargo test` run included, before 13.0.0-alpha.5; it is still read, and newer
versions keep the key in the user's state directory) neither tracked nor
unignored by Git when they
exist (✗ when tracked), `APP_KEY` set to at least 32 characters and not a
template placeholder, and a `Cargo.lock` for reproducible builds. Projects
generated by `cargo rullst new` ignore `.rullst_dev_key` in `.gitignore` and
`.dockerignore`.

#### Doctor: disk space
Free space on the filesystem of the project (or the working directory): ✗
below 1 GiB, ! below 5 GiB. Not measured on Windows yet.

`cargo rullst doctor --json` prints one document on standard output and keeps
the exit status rules:

```json
{
  "schema": "rullst.cli-doctor.v1",
  "schema_version": "rullst.cli-doctor.v1",
  "cli_version": "13.1.0",
  "ok": false,
  "summary": { "pass": 11, "warn": 5, "fail": 1, "info": 2 },
  "groups": [
    {
      "id": "database",
      "title": "Database",
      "checks": [
        {
          "id": "database.primary",
          "title": "Primary database",
          "status": "fail",
          "detail": "PostgreSQL at 127.0.0.1:5432: connection refused",
          "fix": "Start the server (for example `docker compose up -d`) or fix the URL in .env",
          "docs": "https://rullst.github.io/Rullst/book/cli_reference.html#doctor-database"
        }
      ]
    }
  ]
}
```

`status` is `pass`, `warn`, `fail` or `info`; `fix` and `docs` are `null` for
passing checks. Group ids are `toolchain`, `project`, `config`, `database`,
`migrations`, `security` and `disk`; check ids (`toolchain.rustc`,
`config.env_keys`, `security.app_key`, ...) are stable, but a check appears
only when it applies.

### `cargo rullst academy:doctor` (removed)
Removed in 13.0.0-alpha.5 with `ProductionPreset::academy()` and the
`Academy*` production types of `rullst-core`: the twelve-requirement checklist
described one application's boundaries (Rullst Academy, an external
application), not the framework's. Running it, with any arguments, prints this
and exits with status 1; it is hidden from `--help` and completions. Keep an
application's own production checklist in its tests or CI;
`ProductionPreset::middleware_order()` remains the framework's ordering
contract. See the
[migration notes](migration-v13.md#upgrading-an-alpha4-application-to-alpha5).

---

## 🛠️ Quick CLI Cheat Sheet

```bash
# Create a new project (the wizard asks for the starter, database and features)
cargo rullst new my_app

# Reverse-engineer ORM models from an existing database
cargo rullst generate:models --driver postgres --url "postgres://user:pass@localhost:5432/mydb"

# Statically inspect routes, models, or schemas in the terminal
cargo rullst inspect route
cargo rullst inspect model

# Open the local Studio compatibility UI on 127.0.0.1:5555
cargo rullst studio

# Map the project (AGENTS.md, .llms.txt) for your editor's or terminal's AI assistant
cargo rullst generate:ai-context

# Write the Dockerfile, compose.yaml and Caddyfile for a Linux VM (Docker or Podman)
cargo rullst deploy
```
