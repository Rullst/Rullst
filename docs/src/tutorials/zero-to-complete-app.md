# Zero to a complete app

**What you will build:** *Notes*, a small web app where people register, sign
in and keep private notes. Along the way you will add a model and its
migration, CRUD pages with HTMX and form validation, routes that only a note's
owner can open, tests, a security report, a development loop and a production
build. Plan for about an hour, most of it waiting for the first build.

This page is one path from an empty folder to a working app. Each step links
to the tutorial that explains it in depth.

> **How this page was recorded.** The commands and outputs come from a run on
> 8 October 2026 with the 13.0 development CLI (`13.0.0-alpha.1`), SQLite and
> Linux. On 29 October 2026 the steps that need no build were repeated with
> `13.0.0-alpha.4`: creating the app, the two generators, the security report
> and the IDOR check printed what this page shows, and the files under
> `zero-to-complete-app/` follow that release's SaaS starter. The test list in
> step 6 is taken from the alpha.4 sources; build times and sizes are from the
> first run. Output is shortened with `…`, and your timestamps will differ.

## 1. Install Rust and the CLI

Install Rust from [rustup.rs](https://rustup.rs/), then the v13 CLI, as
described in [Getting Started](../1-getting-started.md#1-installation):

```bash
cargo install cargo-rullst --version =13.1.0-rc.2 --locked
```

## 2. Create the app from the SaaS starter

The SaaS starter already has registration, sign-in, a session middleware,
CSRF protection, security headers and Stripe billing that runs offline until
you add real keys, so you can focus on your own feature. Create it with SQLite, which needs no database
server:

```bash
cargo rullst new notes --default --blueprint saas --database sqlite
cd notes
```

The first build compiles every dependency and takes several minutes (see
[Build times](../build-times.md) for measured figures). It ends with:

```text
📦 Bootstrapping Database...
  ✅ Database tables created successfully.
  ✅ Initialized a Git repository (.gitignore keeps .env and target/ out).
✨ Project 'notes' created successfully!
  Application profile: Zero-Bundle HTMX (html! SSR)
  ORM profile: Active Record

Next steps
  1  cd notes
  2  cargo rullst dev             builds, applies migrations and serves with live reload
  3  open http://127.0.0.1:3000   your generated welcome page
  Prefer a live dashboard? cargo rullst dash · new to Rullst? cargo rullst tour
```

Commit the generated files now. The security
report in step 7 reads the files Git tracks, and the generated `.gitignore`
already leaves out `.env` and the SQLite database:

```bash
git add -A
git commit -m "Generated SaaS starter"
```

## 3. Add a model with a migration

```bash
cargo rullst make:model Note --migration
```

```text
🛠️ Generating Rullst model: Note...
✨ Model 'Note' successfully created at 'src/models/note.rs'!
✨ Rust migration successfully created at 'src/migrations/m20261008071503_create_notes.rs'!
…
Next steps
  → cargo rullst db:migrate             apply the new migration
  → cargo rullst make:controller Note   serve the model over HTTP
```

Give the model its fields in `src/models/note.rs`. `user_id` records who wrote
the note; it always comes from the session, never from the form. Keep the
`snapshot` field the generator added: with it, `save()` of a loaded note
writes only the columns that changed:

```rust,ignore
{{#include zero-to-complete-app/note.rs}}
```

Add the same columns to the generated migration,
`src/migrations/m<timestamp>_create_notes.rs`:

```rust,ignore
{{#include zero-to-complete-app/create_notes.rs}}
```

Apply it:

```bash
cargo rullst db:migrate
```

```text
⏳ Running 'cargo run -- db:migrate'...
…
Migrating: m20261008071503_create_notes
Migrated:  m20261008071503_create_notes
```

More on models and schema changes:
[Active Record CRUD](03-active-record-crud.md) and
[migrations](05-migrations-and-seeds.md).

## 4. CRUD pages with HTMX and validation

Generate the controller. Its form checks use the derive macro of the
`validator` crate, which the starter already declares at the version Rullst
uses, 0.21:

```bash
cargo rullst make:controller Notes
```

Replace the generated placeholder in `src/controllers/notes_controller.rs`
with the complete controller:

```rust,ignore
{{#include zero-to-complete-app/notes_controller.rs}}
```

What it does:

- `index` lists only the signed-in user's notes and renders a form. `store`,
  `update` and `destroy` save, change and delete notes; `show` opens one.
- `ValidatedForm<NoteForm>` rejects an empty or overlong title before the
  handler runs. For an HTMX request it answers with an error fragment, which
  `hx-target="#errors"` places under the form; the REST status travels in
  the `X-Rullst-Validation-Status` header.
- After a successful write, HTMX receives an `HX-Redirect` back to the list,
  and a plain form post a `303` redirect, so the forms work without
  JavaScript too.
- `html!` escapes the values it interpolates: a note titled `Buy <milk>` is
  rendered as `Buy &lt;milk&gt;`. It returns `Markup`, so `note_form` and
  the collected list items are inserted into the page as HTML, and the
  handlers return the page directly.

If you later set `[security] enable_pii_masking = true` (it is off by
default), the edit form shows asterisks instead of e-mail addresses and long
numbers, and `update` needs
[one more check](../security-layers.md#masked-edit-forms-and-identifiers) so
that it does not save them.

Now mount the routes in the `router()` function of `src/main.rs`, next to the
starter's own routes, and wrap each one in the starter's `auth_middleware`.
`Server` checks the CSRF token that the pages include on every form post:

```rust,ignore
{{#include zero-to-complete-app/main.rs:62:72}}
```

The whole file is in [`zero-to-complete-app/main.rs`](zero-to-complete-app/main.rs).
More on [HTMX rendering](06-htmx-zero-bundle.md),
[forms and validation](07-forms-and-validation.md) and
[routing](08-routing-and-middlewares.md).

## 5. Sign-in and owner-only routes

Sign-in comes from the starter: `/register` and `/login` set an encrypted
session cookie, and `auth_middleware` turns it into the user id that the
handlers read as `Extension<i32>`. Anyone else is redirected to `/login`. The
cookie carries the account's session epoch: the dashboard's *Sign out
everywhere* button (`POST /logout/everywhere`) increments it, which ends the
session on every device. The starter also has *Change password*
(`/password/change`), which keeps only the current browser signed in, and
*Forgot your password?* (`/password/forgot`), which emails a single-use link
that expires in 30 minutes (`RESET_TOKEN_LIFETIME_MINUTES`, from 10 minutes
to 24 hours); see
[Tutorial 11](11-authentication-system.md#what-the-scaffold-currently-enforces).

Being signed in is not enough to open a note, though: `/notes/{id}` must
check that the note belongs to that user. Otherwise anyone could read another
user's note by changing the number in the URL (an IDOR). `find_owned` loads
the note and calls `RbacGuard::authorize_owner_or_role`; another user's note
answers `404`, so it does not even reveal that the note exists.

The `// rullst-access: owner — reason` comment above each route with an `{id}`
records that decision. `cargo rullst audit --idor` and the security report in
step 7 fail when a route with a path parameter has no such comment, or when a
non-public classification has no matching guard in the code.

With two accounts, Alice and Bob, the recorded run observed:

| Request | Result |
| --- | --- |
| `GET /notes` without signing in | `303` to `/login` |
| Alice: `GET /notes/1` (her note) | `200` |
| Bob: `GET /notes/1` | `404` |
| Bob: `POST /notes/1/delete` | `404`, and the note is kept |
| `POST /notes` without the CSRF token | `403` |
| Alice: create with an empty title (HTMX) | `200` with `X-Rullst-Validation-Status: 422` and the message *Give the note a title (1 to 120 characters).* |

More on [authentication](11-authentication-system.md) and
[ownership, RBAC and IDOR](13-rbac-authorization.md).

## 6. Run the tests

Every new project ships `src/security_tests.rs`. Its tests
build the app from `router()`, wrap it in the baseline that `Server` adds in
production, and check offline that responses carry the security headers, that
a write is refused without the CSRF token and accepted with it, and that the
WAF refuses an injection probe but accepts ordinary prose. The SaaS starter
also checks that repeated sign-in attempts are rate limited. The tests request
`/health`, `/logout` and `/login`; your notes routes sit behind the same
baseline because they are part of `router()`. The starter's sign-in
controller and its Nexus access check have unit tests of their own.

The notes controller adds two unit tests: one proves that only the owner
passes `authorize`, the other that an empty title fails validation. None of
these tests needs a database or the network:

```bash
cargo test
```

```text
running 9 tests
test controllers::auth_controller::tests::length_limits_count_what_the_form_counts ... ok
test controllers::auth_controller::tests::registration_timestamps_are_current_utc_instants ... ok
test controllers::notes_controller::tests::only_the_owner_may_open_a_note ... ok
test controllers::notes_controller::tests::an_empty_title_is_rejected ... ok
test middlewares::nexus_access::tests::a_request_without_a_session_is_sent_to_sign_in ... ok
test security_tests::production_responses_carry_the_security_headers ... ok
test security_tests::the_waf_refuses_injection_and_accepts_prose ... ok
test security_tests::csrf_refuses_a_write_without_the_token ... ok
test security_tests::repeated_sign_in_attempts_are_rate_limited ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in …
```

The order of the lines can differ from run to run.

## 7. Check the app with the security report

```bash
cargo rullst audit --report
```

```text
Rullst security report (OWASP ASVS 5.0.0 Level 1 mapping)
Evidence for a reviewer; it does not replace a manual review or a penetration test.
Security checks
  ✓ Security headers and CSP — no findings
  ✓ CSRF — no findings
  ✓ Session and auth cookies — no findings
  ✓ Rate limiting on authentication routes — no findings
  ✓ Committed secrets — no findings
  ✓ Vulnerable dependencies — no findings
  ✓ IDOR / BOLA route classification — no findings
Personal data
  ! Inventory — 2 field(s) listed, 2 need review (name heuristic)
Accessibility checks
  ✓ Images have a text alternative — no findings
  ✓ Form controls have a label — no findings
  ✓ Pages declare their language — no findings
NOT EVALUATED: 63 of 70 ASVS Level 1 requirements are outside these static checks.
Report written to SECURITY_REPORT.md
```

`SECURITY_REPORT.md` lists the two fields to review: the `email` columns of
the starter's `User` and `BillingCustomer` models. The vulnerable-dependency
check needs `cargo-audit` installed. To see the IDOR check work, delete one
`rullst-access` comment and run `cargo rullst audit --idor`: it fails and
names the route. See [the security report guide](../security-report.md).

## 8. Develop with live reload

```bash
cargo rullst dev
```

```text
Tip: run `cargo rullst dash` for live requests/s, latency, errors and database metrics.
Building the application...
Running initial db:migrate...
Nothing to migrate.
📊 Rullst Studio running on http://127.0.0.1:5555
🚀 SaaS server starting on port 3000...
…
Rullst framework serving on http://127.0.0.1:3000
…
Auto-reload: watching source, assets and configuration; successful builds restart the application.
```

Open `http://127.0.0.1:3000/register`, create an account, then go to
`http://127.0.0.1:3000/notes`. Saving a source file rebuilds and restarts the
app; a failed build keeps the previous one running. `cargo rullst dash` runs
the same loop inside a terminal dashboard with live requests, latency, errors
and database metrics. When one request repeats the same ORM
operation three or more times, the dashboard adds a **POSSIBLE N+1 QUERIES**
panel with the route, the operation and the count; see the
[N+1 query warning](../cli_reference.md#n1-query-warning). Stop either with
`Ctrl+C`. See
[supervised auto-reload](51-authenticated-hot-reload.md) and the
[`dash` reference](../cli_reference.md#cargo-rullst-dash).

## 9. Build for production and deploy

```bash
cargo rullst build
```

```text
🚀 Starting Rullst production build pipeline (Release Mode: true)...
⚙️ Executing cargo build --release...
    Finished `release` profile [optimized] target(s) in 5m 48s
📦 Pre-compressing static assets in static/ directory...
…
✨ Pre-compression finished: processed 2 files, generated 2 .br files and 2 .zst files.
🎉 Rullst production build completed successfully!
```

The release binary is `target/release/notes` (15.3 MiB in the recorded run).
Cargo builds it with the `[profile.release]` that
`cargo rullst new` wrote into `Cargo.toml`: thin LTO, one codegen unit and
stripped symbols. `panic` stays `unwind`, so one panicking handler cannot stop
the server.

The build also writes Brotli and Zstandard copies of the files in `static/`,
which the server prefers; run it again after changing an asset. The
`/static` mount also sets cache headers. A file name with a content
hash, such as `app.3f9a2c1b.css`, is cached for a year as `immutable`; other
files, such as the starter's `rullst.css`, get `Cache-Control: no-cache` and
are revalidated with their `ETag`. Started with the development `.env`, the
binary answered `200` on `/health`, redirected `/notes` to `/login`, and served
`/static/rullst.css` Brotli-compressed with `no-cache` and an `ETag`.

Measure the build with `cargo rullst footprint`.
On its own, `cargo rullst footprint --path /health` starts the release binary with
`RULLST_ENV=production`, which the SaaS starter refuses until the production
billing settings exist:

```text
error: App could not be started
  What happened  the app exited during start-up (exit status: 1).
                 Last stderr lines:
                 Error: BillingConfigError("production billing requires real credentials, a strong webhook secret, an HTTPS redirect URL, and an explicit plan allowlist")
```

Until then, either pass `--env staging`, which the starter accepts with its
mock billing credentials, or start `./target/release/notes` with the
development `.env` and measure it from a second terminal:

```bash
cargo rullst footprint --url http://127.0.0.1:3000 --path /health --bench
cargo rullst footprint --url http://127.0.0.1:3000 --path /login --page-weight
```

The report lists what it measured, each with its method: the binary size of
the running executable, the idle resident memory, the number of third-party
packages in `Cargo.lock` and, because of `--bench`, the app's CPU time and the
response bytes it served during a 10-second loopback load, each per request.
With `--page-weight` it loads the sign-in page and the same-origin stylesheet,
scripts and images it references, and reports their bytes and requests on a
first visit and on a repeat visit that reuses what the cache headers allow.
The container image size is `NOT MEASURED` until you name an image with
`--image`. The figures describe one run on one machine, with the load
generator on the same machine; compare runs only on the same setup. footprint
measures no energy: a carbon figure appears only as an SCI estimate from your
own `--cpu-watts` and `--grid-intensity`, and the report is not a
certification or an environmental claim. See
[resource figures for an app](../footprint.md).

Before it serves real users:

- create a production environment file with `RULLST_ENV=production`, a new
  `APP_KEY` and the billing settings described in the generated `BILLING.md`;
  never reuse the development `.env`;
- check that file with
  `cargo rullst deploy:doctor --env-file .env.production`. Run against the
  development `.env`, it fails with `[FAIL] environment_target`, because that
  file does not set `RULLST_ENV=production`;
- choose a platform: [guided container deployment](26-one-click-paas-deploy.md)
  (`cargo rullst deploy` writes a `Dockerfile`, `compose.yaml` and `Caddyfile` for a Linux VM; see [Deploy to a Linux VM](../vm-deployment.md)),
  [Kubernetes](25-kubernetes-deployment.md), or a container from
  `cargo rullst dockerize`. Run migrations once per release, before starting
  the new version.

## Where next

- Read the generated `AGENTS.md` before asking an AI assistant to change the
  app, and see [the CLI reference](../cli_reference.md) for every command.
- Add [background jobs](20-background-jobs-queues.md),
  [email](../crates/mail.md) or [real billing](19-saas-billing-capital.md).
  Work that can wait, such as reports and exports, can be
  [deferred to an allowed time window](../crates/core.md#deferrable-jobs-and-time-windows).
- Before launch, read the [security architecture](../security-architecture.md)
  and check each crate's [maturity tier](../maturity.md).
