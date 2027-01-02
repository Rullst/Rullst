<div align="center">
  <p><i>All glory and honor to God יהוה in the name of Yeshua the Messiah (Jesus Christ).</i></p>
</div>

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/hero-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/hero-light.svg">
    <img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/hero-dark-static.webp" alt="Rullst — build secure apps in Rust without the suffering. Batteries included, secure by default, designed for humans and AI. (Without RULLST_ENV=production or staging, an application runs as development, where the WAF only logs.)" width="100%">
  </picture>
</p>

<h1 align="center">🌐🦀📜 Rullst 📜🦀🌐</h1>
<h3 align="center"><i>Intelligent, Security-Conscious, and Designed for Effortless Productivity — Because With Rullst, We Rule!</i></h3>

<p align="center">
  <b>A batteries-included web framework for Rust:</b> server-rendered pages, an ORM, sign-in, jobs, mail, billing and an admin panel,<br>
  with secure headers and CSRF protection on from the first request and a WAF in production — built on Axum, Tokio and SQLx.
</p>

<p align="center">
  <a href="https://crates.io/crates/rullst"><img src="https://img.shields.io/crates/v/rullst?style=for-the-badge&color=10b981&logo=rust" alt="Crates.io"></a>
  <a href="https://crates.io/crates/rullst"><img src="https://img.shields.io/crates/d/rullst?style=for-the-badge&color=blue" alt="Crates.io Downloads"></a>
  <a href="https://docs.rs/rullst"><img src="https://img.shields.io/docsrs/rullst?style=for-the-badge&logo=docsdotrs" alt="Docs.rs"></a>
  <a href="https://github.com/Rullst/Rullst/actions/workflows/ci.yml?query=branch%3Amain"><img src="https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/ci.yml?branch=main&event=push&style=for-the-badge&label=Main%20Build" alt="Main Rust CI"></a>
  <img src="https://img.shields.io/badge/License-MIT-yellow.svg?style=for-the-badge" alt="License: MIT">
</p>

<p align="center">
  <a href="https://codecov.io/gh/Rullst/Rullst"><img src="https://codecov.io/github/Rullst/Rullst/branch/main/graph/badge.svg" alt="Whole-repository coverage"></a>
  <a href="https://scorecard.dev/viewer/?uri=github.com/Rullst/Rullst"><img src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fapi.scorecard.dev%2Fprojects%2Fgithub.com%2FRullst%2FRullst&query=%24.score&label=OpenSSF%20Scorecard" alt="OpenSSF Scorecard"></a>
  <a href="https://www.bestpractices.dev/projects/13321"><img src="https://www.bestpractices.dev/projects/13321/badge" alt="OpenSSF Best Practices"></a>
  <a href="https://rullst.github.io/Rullst/book/compatibility-policy.html"><img src="https://img.shields.io/badge/MSRV-1.96.0-f74c00?logo=rust" alt="MSRV 1.96.0"></a>
</p>

<p align="center">
  <a href="#quickstart"><strong>Quickstart</strong></a> ·
  <a href="#why-rullst"><strong>Why Rullst</strong></a> ·
  <a href="https://rullst.github.io/Rullst/book/start-here.html"><strong>Start building</strong></a> ·
  <a href="https://academy.rullst.win/"><strong>Rullst Academy</strong></a> ·
  <a href="#live-examples"><strong>Live examples</strong></a> ·
  <a href="https://rullst.github.io/Rullst/book/"><strong>Documentation</strong></a> ·
  <a href="https://discord.com/invite/2ntKFtsSjw"><strong>Discord</strong></a> ·
  <a href="README.pt-BR.md"><strong>🇧🇷 Em português</strong></a>
</p>

<p align="center">
  <img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/terminal.svg" alt="Terminal: cargo rullst new asks for the project name, starter, database and optional features, creates a SaaS starter with SQLite, then cargo rullst dev builds it and serves it at http://localhost:3000." width="92%">
</p>

<a id="why-rullst"></a>

## 🧭 Why Rullst

Rust gives you excellent building blocks; Rullst puts them together for you.
One CLI generates a project whose security layers, tests and CI are already in
place, and the pieces a product needs (data, sign-in, jobs, mail, billing,
admin) come from one coordinated, versioned workspace. It is ordinary Rust on
Axum, so an `axum::Router` still mounts in it
([Axum and SQLx escape hatches](https://rullst.github.io/Rullst/book/axum-sqlx-migration.html)).

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/pipeline-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/pipeline-light.svg">
    <img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/pipeline-dark.svg" alt="What a request passes through in a new Rullst project: secure headers with a per-request CSP nonce, then the WAF (it refuses suspicious requests in staging and production and only logs in development), then CSRF protection, then your handler with your own authentication and ownership rules. Server applies these layers in every starter; CORS is added when you configure origins. Every generated project also has a smoke test of each page, security tests and a CI workflow with Clippy, tests, cargo audit and a secret scan (skip it with --no-ci)." width="100%">
  </picture>
</p>

How it compares with Loco, Topcoat and Laravel for Rust: [what comes in the box](#compare).

<a id="quickstart"></a>

## ⚡ Rullst in 30 seconds

With Rust installed ([rustup.rs](https://rustup.rs/)):

<!-- first-hour: quickstart -->
```bash
cargo install cargo-rullst --locked
cargo rullst new my_app    # choose the Blank, API or SaaS starter
cd my_app
cargo rullst dev           # rebuilds and restarts every time you save
```

That's it: a running application, generated as readable Rust you can change —
no hidden runtime magic. The first build compiles the framework's dependencies
and can take a few minutes; later rebuilds are much faster
([build times](https://rullst.github.io/Rullst/book/build-times.html)).
Want a bigger starting point? Copy an application from
[`examples/`](https://github.com/Rullst/Rullst/tree/main/examples): a complete
LMS or the blog showcase
([where the examples live](#where-the-examples-live)).

[Installation and prerequisites](https://rullst.github.io/Rullst/book/1-getting-started.html)
· [Zero-to-Hero tutorial](https://rullst.github.io/Rullst/book/tutorials/01-hello-world.html)
· [Build a JSON REST API](https://rullst.github.io/Rullst/book/tutorials/rest-api-quickstart.html)
· [CLI reference](https://rullst.github.io/Rullst/book/cli_reference.html)
· 🇧🇷 [Primeira hora em português](https://rullst.github.io/Rullst/book/pt-BR/index.html)

Stuck? `cargo rullst doctor` checks your toolchain and free disk space and,
inside a project, its configuration, database and migrations. `cargo rullst --help`
lists every command, `cargo rullst tour` walks through the main ones, and
`cargo rullst` alone opens an interactive menu.

Prefer an interactive dashboard? `cargo rullst dash` opens one in the
terminal, with the application's logs and development controls
([CLI reference](https://rullst.github.io/Rullst/book/cli_reference.html#cargo-rullst-dash)).

## 🦀 Code that says what it does

```rust
use rullst::{html, routes, Markup, Server};

async fn home() -> Markup {
    html! {
        <div class="min-h-screen bg-slate-900 text-emerald-400 flex flex-col items-center justify-center font-sans">
            <h1 class="text-5xl font-extrabold mb-4">"Hello, Rullst! 📜🦀"</h1>
            <p class="text-slate-400 text-lg">"Your first typed route is running."</p>
        </div>
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = routes![
        get("/" => home)
    ];

    Server::new(app).run(3000).await?;
    Ok(())
}
```

HTML lives in a compile-time `html!` macro, routes are typed and pages are
server-rendered — HTMX-ready, with no JavaScript bundle to build. This snippet
comes from the [Zero-to-Hero tutorial](https://rullst.github.io/Rullst/book/tutorials/01-hello-world.html),
and CI compiles it straight from that page.

**Why `html!`?** In plain words:

- **Page errors are caught when you build, before deployment.** The page's
  HTML is written inside your Rust code, so a misspelled variable or field, a
  value of the wrong type or malformed markup (a closing tag that does not
  match) is a build error, not a broken page a user finds. A template read at
  run time (a Tera file, for example) reports such a mistake only when that
  page is rendered.
- **Text from users stays text.** As in most template engines, every value you
  insert is escaped, so a comment containing `<script>` is shown as text
  instead of running in other visitors' browsers (XSS). HTML you trust must be
  marked as such (`Markup::from_trusted`).
- **No template language, no JavaScript build.** There are no template files
  read at run time and no Node.js or npm step: a page or component is an
  ordinary Rust function returning `Markup`, so your editor finds it like any
  function and renaming a field is checked everywhere it is used.
- **Logic stays readable:** `@if`, `@for`, `@match`, conditional attributes
  (`checked?={done}`) and htmx or Alpine.js attributes (`hx-post`,
  `@click`). Since 13.1.0-rc.1 a page is written into one `String` instead of
  one allocation per element.
- **What it costs:** a syntax close to HTML but not identical (text with
  characters such as `<`, `'` or `//` goes in quotes); a changed page needs a
  rebuild (`cargo rullst dev` rebuilds and restarts on save); people who only
  edit HTML and CSS have to touch Rust files; and rich in-browser behaviour
  still needs htmx, Alpine.js or your own JavaScript.

**Not locked in.** `html!` is the default of generated projects, not a
requirement: Rullst runs on Axum, so a route can return HTML from Tera or
MiniJinja (template files a designer can edit), Askama or Maud, or the API
starter can serve JSON to a React, Vue or Svelte frontend ([frontend choices](https://rullst.github.io/Rullst/book/architecture-decisions.html#frontend-profile)).

<details>
<summary><strong>Prefer a JSON API?</strong></summary>

```rust
use rullst::{Server, ServerError, routes, server::Json};
use serde::Serialize;

#[derive(Serialize)]
struct HealthResponse {
    status: &'static str,
    framework: &'static str,
}

async fn health() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok",
        framework: "Rullst",
    })
}

#[tokio::main]
async fn main() -> Result<(), ServerError> {
    let app = routes![
        get("/api/health" => health),
    ]
    .layer(rullst::server::from_fn(
        rullst::security::headers_middleware,
    ));

    Server::new(app).run(3000).await
}
```

```bash
curl http://127.0.0.1:3000/api/health
# {"status":"ok","framework":"Rullst"}
```

[Build your first REST API step by step](https://rullst.github.io/Rullst/book/tutorials/rest-api-quickstart.html).

</details>

<a id="features"></a>

## ✨ What you get

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/features-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/features-light.webp">
    <img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/features-dark.webp" alt="One framework, the whole product. Security built in: secure headers, CSRF and a WAF on every server; Argon2id sessions; passkeys, OAuth2/OIDC and login jail opt-in. Data that stays correct: Active Record, transactions, migrations and an outbox on SQLite, PostgreSQL and MySQL. Starters and examples: Blank, API and SaaS starters, plus LMS and blog examples, all ordinary Rust you own. Made for AI coding: explicit APIs, compile-time macros, typed errors, no runtime reflection. Payments and email: Stripe billing with signed webhooks; Resend, AWS SES, SendPulse and SMTP. AI built in: OpenAI, Claude, Gemini, DeepSeek and Ollama with prompt-injection filtering and PII masking. See inside your app: Studio telemetry and the Nexus admin with a security radar. Web first, installable: HTMX, JSON APIs, and installable PWAs for Google Play and the Microsoft Store." width="100%">
  </picture>
</p>

<a id="highlights"></a>

The SaaS starter adds password sign-in (Argon2id) with sessions and a rate
limit on the sign-in routes; passkeys, OAuth2/OIDC, two-step verification and
the login jail are opt-in ([what each starter mounts](https://rullst.github.io/Rullst/book/security-layers.html#what-generated-applications-already-have)).
Without `RULLST_ENV=production` (or `APP_ENV`, or `env` under `[app]` in
`Rullst.toml`) an application runs as development, where the WAF only logs;
the files `cargo rullst deploy` writes set `RULLST_ENV=production`.

- 🌱 **Resource figures:** `cargo rullst footprint` measures binary size,
  memory, CPU time per request and page weight, and estimates carbon with the
  SCI method; budgets can fail CI. A measurement and an estimate, not a
  certification ([footprint guide](https://rullst.github.io/Rullst/book/footprint.html)).
- 🧪 **Tests from the first commit:** a smoke test of every page, security
  tests and a CI workflow in each new project; `cargo rullst add browser-tests`
  adds Chromium, Firefox and WebKit with axe-core
  ([testing your application](https://rullst.github.io/Rullst/book/testing-your-app.html)).
- 🎨 **Frontend without a bundler:** htmx under a strict CSP with a nonce per
  request; Tailwind CSS (no Node.js), Alpine.js's CSP build and accessible
  `cargo rullst ui add` components are opt-in ([frontend guide](https://rullst.github.io/Rullst/book/frontend.html)).
- 🤖 **For AI assistants:** the site publishes [`llms.txt`](https://rullst.github.io/Rullst/llms.txt)
  and [`llms-full.txt`](https://rullst.github.io/Rullst/llms-full.txt); each new
  project gets `AGENTS.md`, `.llms.txt` and `.rullst/context-map.json`
  ([project context](https://rullst.github.io/Rullst/book/project-context.html)),
  and commands whose result is data accept `--json`.

[Capability ledger](https://rullst.github.io/Rullst/book/capability-ledger.html)
· [Why Rullst?](https://rullst.github.io/Rullst/book/why-Rullst.html)
· [An AI assistant's candid evaluation](https://rullst.github.io/Rullst/book/ai-evaluation.html)
· [What is new in v13](https://rullst.github.io/Rullst/book/whats-new-v13.html)

<a id="compare"></a>

## ⚖️ What comes in the box

Rullst, Loco, Topcoat and Laravel for Rust all build web applications in Rust
on Tokio, and each one is the better fit for some projects. What each one
documents, in short:

| You need | Rullst | Loco | Topcoat | Laravel for Rust |
| :--- | :--- | :--- | :--- | :--- |
| CSRF protection | On in every starter | Off by default; on in its server-rendered starter | An origin check, on by default | On by default for browser routes |
| Secure headers | On in every starter | Available, off by default | Not documented | Two on by default |
| Filter for hostile requests (WAF) | Refuses them in staging and production, logs in development | Not documented | Not documented | Not documented |
| Accounts and passwords | Argon2 and encrypted sessions; opt-in passkeys, OAuth2/OIDC | JWT and Argon2id; registration, login, email verification, password reset and magic links in database starters; opt-in sessions, OAuth2 | Sessions; authentication is on its roadmap | Sessions, bcrypt, password resets, social login; you write the sign-in pages |
| Payments and webhooks | Stripe, InfinitePay | Not documented; a signed-webhook extractor | Not documented | Not documented |
| Admin for your data | Nexus, for the models you register | Not documented | Not built in | Not documented |
| Background jobs | In-process, SQLite or Redis queues, cron scheduler | In-process, Redis, PostgreSQL or SQLite, scheduler | On its roadmap | Database, Redis, Amazon SQS or Laravel Cloud, scheduler |
| Mail services | Resend, AWS SES, SendPulse, SMTP (AWS SES tested offline only) | SMTP | SMTP | Resend, Amazon SES (no SMTP transport) |
| Databases | SQLite, PostgreSQL, MySQL/MariaDB | SQLite, PostgreSQL | SQLite, through Toasty (Toasty itself also supports PostgreSQL, MySQL and DynamoDB) | PostgreSQL, MySQL/MariaDB, SQLite |
| Browser behaviour written in Rust | No: htmx and Alpine.js | No: Tera templates or a React SPA | Yes: `$(...)` expressions become JavaScript | No: Inertia (React, Vue or Svelte) or Jinja |
| Stable release | 13.1.1; since 13.1.0 it has the fixes for the ten advisories of 17 December 2026, which 13.0.0 has | 1.x since July 2026 | No: 0.x | No: 0.x, which its documentation calls beta |
| Community | The smallest of the four; one maintainer | The largest of the four | Growing, in the tokio-rs organization | New, from the Laravel organization |

<sub>Checked on 17 December 2026 against `rullst 13.1.0-rc.1`, `loco-rs 1.4.0`,
`topcoat 0.12.1` and `laravel-rust 0.4.0`. "Not documented" means the
project's documentation does not describe it; you can still add it yourself.
Rullst's maintainer wrote this summary. Sources, topic-by-topic detail and
when to choose each one: [rullst.win/compare](https://rullst.win/compare/)
([em português](https://rullst.win/pt-br/comparar/)). See also
[when another choice may be better](https://rullst.github.io/Rullst/book/why-Rullst.html#when-another-choice-may-be-better).</sub>

<a id="integrations"></a>

## 🔌 Integrations

Each built-in integration says how far it has been tested: **used with real
accounts** (for example Stripe, InfinitePay, Resend, Gemini, PostgreSQL and
SQLite), **tested in CI against local containers** (for example MySQL, Redis
and S3-compatible storage) or **offline only**. Help move one up a level:
[issue #801](https://github.com/Rullst/Rullst/issues/801) lists one issue per
provider that has never run against a real account.

<details>
<summary><strong>See every integration and its evidence level</strong></summary>

| Status | Integrations |
| :--- | :--- |
| **Used with real accounts** | Stripe (real purchases in the maintainer's production SaaS, with no recorded acceptance run and no automated test against a live account); InfinitePay (a real Pix payment in the 13.0.0-alpha.5 acceptance run and a real credit card payment in a test application); Bunny Stream, Resend, SMTP mail, Google Gemini, Google sign-in and GitHub sign-in (used by the maintainer's production applications, with no automated test against a live account); SendPulse mail (a manual run on 22 December 2026 on its demo plan: a plain message and one with an attachment arrived); Discord sign-in (a manual run on 22 December 2026: two sign-ins, the profile with a verified e-mail address, renewing and revoking access, and a cancelled sign-in); PostgreSQL and SQLite (in production in the maintainer's applications, besides CI); the OpenAI-compatible AI adapter (validated with Groq, an OpenAI-compatible provider, not with OpenAI) |
| **Tested in CI against servers in local containers** | MySQL and MariaDB; Redis (cache, queues, rate limits, ORM data structures and Redis Streams messaging); SurrealDB; Turso/libSQL (the `libsql-server` image, which is `sqld`); Meilisearch search; pgvector; S3-compatible storage (a Garage server) |
| **Offline only: mock mode, local fixtures or a [conformance kit](https://rullst.github.io/Rullst/book/provider-conformance.html)** | AWS SES mail; OpenAI and Anthropic Claude, and the DeepSeek and Ollama presets of the OpenAI-compatible adapter; Microsoft, Apple, Auth0, AWS Cognito, Facebook, X (Twitter), LinkedIn and generic OpenID Connect sign-in; the S3/R2 adapter of `rullst-media` |

A successful run is recorded in the documentation and on the website with its
date. Questions and company are welcome in the
[Rullst community on Discord](https://discord.com/invite/2ntKFtsSjw).

</details>

Other services are application code: write an adapter on the provider trait
(payments, mail, video) or follow a
[recipe](https://rullst.github.io/Rullst/book/recipes/index.html) such as the MongoDB, DuckDB and Qdrant ones.

<a id="live-examples"></a>

## 🌍 Built with Rullst

Real applications running today, every one of them built with Rullst. Click to explore.

<table>
  <tr>
    <td width="50%" align="center" valign="top">
      <a href="https://rullst-showcase.redpond-24d9228d.eastus.azurecontainerapps.io/"><img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/demo-showcase.webp" alt="Showcase built with Rullst: SSR, HTMX, ORM, billing, security and AI demos" width="100%"></a>
      <br><b>🌐 Showcase</b> — SSR, HTMX, ORM, billing, security and AI demos · <a href="https://rullst-showcase.redpond-24d9228d.eastus.azurecontainerapps.io/">Open ↗</a>
    </td>
    <td width="50%" align="center" valign="top">
      <a href="https://rullst-lms.redpond-24d9228d.eastus.azurecontainerapps.io/"><img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/demo-lms.webp" alt="LMS built with Rullst: course catalog and learning platform" width="100%"></a>
      <br><b>🎓 LMS</b> — course catalog and learning platform · <a href="https://rullst-lms.redpond-24d9228d.eastus.azurecontainerapps.io/">Open ↗</a>
    </td>
  </tr>
  <tr>
    <td width="50%" align="center" valign="top">
      <a href="https://rullst-portfolio.redpond-24d9228d.eastus.azurecontainerapps.io/"><img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/demo-portfolio.webp" alt="Portfolio built with Rullst: projects, experience, Nexus and Studio" width="100%"></a>
      <br><b>💼 Portfolio</b> — projects, experience, Nexus and Studio · <a href="https://rullst-portfolio.redpond-24d9228d.eastus.azurecontainerapps.io/">Open ↗</a>
    </td>
    <td width="50%" align="center" valign="top">
      <a href="https://saas.rullst.win/"><img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/demo-saas.webp" alt="SaaS in production built with Rullst: real purchases with Stripe" width="100%"></a>
      <br><b>🛒 SaaS in production</b> — real purchases with Stripe · <a href="https://saas.rullst.win/">Open ↗</a>
    </td>
  </tr>
</table>

> Every demo runs in an Azure container that sleeps when idle, so the first load
> can take about 20–30 seconds — that is hosting startup, not Rullst's request
> time. The **SaaS checkout is live and charges real money**; the Showcase
> payment demos are not.

Also in production with Rullst: [Rullst Academy](https://academy.rullst.win/),
the free Rust and Rullst course; [Capoeira Vene](https://capoeira.vene.win/),
a capoeira school's website with sign-in and payments; and
[Tio Vené](https://vene.win/), a site for private technology classes.

▶️ **[Watch: how to build a SaaS with Rullst](https://www.youtube.com/watch?v=nDXLeNM327g)**

<a id="where-the-examples-live"></a>

### Where the examples live

- **The live demos above:** code and deployment recipes in
  [Rullst/examples](https://github.com/Rullst/examples), upgraded on their own
  schedule, so a demo can run an earlier Rullst release than this page describes.
- **[`examples/`](https://github.com/Rullst/Rullst/tree/main/examples) in this
  repository:** built and tested with the current source: the complete
  [LMS](https://github.com/Rullst/Rullst/tree/main/examples/lms), the
  [blog showcase](https://github.com/Rullst/Rullst/tree/main/examples/blog), a
  [WebGPU demo](https://github.com/Rullst/Rullst/tree/main/examples/webgpu) and
  the [SaaS recipe](https://github.com/Rullst/Rullst/tree/main/examples/saas)
  ([how to run each one](https://rullst.github.io/Rullst/book/examples.html)).

<a id="the-rullst-ecosystem"></a>

## 🏗️ Architecture

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/architecture-dark.webp">
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/architecture-light.webp">
    <img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/architecture-dark.webp" alt="Rullst architecture. Your app, from the Blank, API or SaaS starter or copied from an example (LMS, Blog), sits on four layers: Product (rullst-capital payments, rullst-mail email, rullst-ai AI and RAG, rullst-messaging queues, rullst-connect OAuth2/OIDC); Trust (rullst-auth identity and sessions, rullst-security WAF, headers, CSRF and RASP); Data (rullst-orm Active Record, migrations and transactions, rullst-orm-macros); Runtime (rullst-core HTTP runtime and routing, rullst-macros html!). Everything runs on Axum, Tokio, Tower and SQLx. Tools: cargo-rullst CLI, rullst-studio control room, rullst-nexus admin. One facade crate, rullst, enables only the features you need." width="100%">
  </picture>
</p>

Rullst is a family of focused crates in one versioned workspace: v13 publishes
20 packages with the same version, and the `rullst` facade compiles only the
features you select. *Core* packages are needed by every application;
*Extensions* are optional and supported ([maturity tiers](https://rullst.github.io/Rullst/book/maturity.html)).
Each package's documentation states what it is tested against and what has
never run against a live service; the S3/R2 adapter of `rullst-media`, for
example, is tested offline only.
[Specification](https://rullst.github.io/Rullst/book/spec.html)
· [Scope and limits](https://rullst.github.io/Rullst/book/scope-and-limits.html)
· [How Rullst is verified](https://rullst.github.io/Rullst/book/how-rullst-is-verified.html)

<details>
<summary><strong>Browse the 20 packages</strong></summary>

| Crate | Focus | Tier |
| :--- | :--- | :--- |
| [rullst](https://github.com/Rullst/Rullst/tree/main/rullst) | Public framework facade and feature selection | Core |
| [rullst-core](https://github.com/Rullst/Rullst/tree/main/rullst-core) | HTTP runtime, routing, lifecycle and telemetry | Core |
| [rullst-orm](https://github.com/Rullst/Rullst/tree/main/rullst-orm) | Relational models, transactions and capability-specific persistence | Core |
| [rullst-security](https://github.com/Rullst/Rullst/tree/main/rullst-security) | Defense-in-depth middleware, guards and audit helpers | Core |
| [rullst-macros](https://github.com/Rullst/Rullst/tree/main/rullst-macros) | Compile-time HTML and application macros | Core |
| [rullst-orm-macros](https://github.com/Rullst/Rullst/tree/main/rullst-orm-macros) | Typed ORM code generation | Core |
| [cargo-rullst](https://github.com/Rullst/Rullst/tree/main/cargo-rullst) | Project scaffolding, development and upgrade CLI | Core |
| [rullst-auth](https://github.com/Rullst/Rullst/tree/main/rullst-auth) | Passwords, sessions, passkeys and authorization helpers | Extension |
| [rullst-connect](https://github.com/Rullst/Rullst/tree/main/rullst-connect) | OAuth2/OIDC identity integrations | Extension |
| [rullst-ai](https://github.com/Rullst/Rullst/tree/main/rullst-ai) | Guarded local/cloud clients and tenant-aware retrieval | Extension |
| [rullst-capital](https://github.com/Rullst/Rullst/tree/main/rullst-capital) | Billing contracts, Stripe and InfinitePay adapters, webhooks | Extension |
| [rullst-mail](https://github.com/Rullst/Rullst/tree/main/rullst-mail) | Transactional email with Resend, AWS SES, SendPulse and SMTP transports, and delivery controls | Extension |
| [rullst-messaging](https://github.com/Rullst/Rullst/tree/main/rullst-messaging) | Broker-neutral contracts and durable local messaging | Extension |
| [rullst-studio](https://github.com/Rullst/Rullst/tree/main/rullst-studio) | Local developer control room | Extension |
| [rullst-nexus](https://github.com/Rullst/Rullst/tree/main/rullst-nexus) | Registered-model admin with explicit access policy | Extension |
| [rullst-iot](https://github.com/Rullst/Rullst/tree/main/rullst-iot) | Bounded no_std helpers and signed OTA verification, not device integration | Extension |
| [rullst-privacy](https://github.com/Rullst/Rullst/tree/main/rullst-privacy) | Proportional age-assurance policies and optional consent records | Extension |
| [rullst-supervision](https://github.com/Rullst/Rullst/tree/main/rullst-supervision) | Transparent exam and parental supervision contracts | Extension |
| [rullst-media](https://github.com/Rullst/Rullst/tree/main/rullst-media) | Private course video with Bunny Stream and an optional S3/R2 adapter | Extension |
| [rullst-labs](https://github.com/Rullst/Rullst/tree/main/rullst-labs) | Programming-exercise contracts; you bring the runner | Extension |

</details>

## 🛡️ Engineered like critical infrastructure

Rullst has one maintainer, and pull requests need no second reviewer
([governance](https://github.com/Rullst/Rullst/blob/main/GOVERNANCE.md)).
What CI checks:

| Check | What it enforces |
| :--- | :--- |
| 🚫 **No panics in production code** | `unwrap`, `expect`, `panic!`, `todo!` and `unimplemented!` denied by Clippy in the published crates (indexing, slicing and overflow are not linted); no new `unsafe` outside a reviewed OS/FFI allowlist |
| 📈 **Coverage and deep testing** | At least 90% line coverage on every push to `main` (pull requests do not run the coverage job); 42 fuzz targets, property tests, sanitizers and Kani/Miri checks on selected critical code |
| 🔗 **Supply chain** | RustSec and license policy on every change, SHA-pinned Actions, an SBOM with build-provenance attestation for every release; advisory exceptions expire in a [ledger](https://rullst.github.io/Rullst/book/security-advisory-exceptions.html) (one, `RUSTSEC-2026-0440`, an unmaintained dev-dependency of the integration tests that reaches no published crate) |
| 🖥️ **Platforms** | A fast Linux gate on every pull request; the complete Linux/macOS/Windows matrix every night and before every release |

No external security review has happened yet, and no automated test runs
against a live provider account
([what the checks do not prove](https://rullst.github.io/Rullst/book/how-rullst-is-verified.html)).

<p align="center">
  <img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/security-radar.webp" alt="Nexus SOC Threat Radar with WAF, honeypot, prompt-injection and audit counters" width="100%"/>
  <br>
  <sub>The Nexus security radar (recorded screenshot).</sub>
</p>

These results are evidence for their stated scope, not a security certification
of every application built with Rullst.

<details>
<summary><strong>🛡️ Open the verification dashboard (39 workflows)</strong></summary>

<p align="center">
  Badges are pinned to the <code>main</code> branch; they report the latest matching run, not a certification or deployment guarantee.
</p>

| Continuous or change-aware gate | Development `main` status | Actual scope |
| :--- | :---: | :--- |
| **Rust CI** | [![Rust CI](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/ci.yml?branch=main&style=flat-square&label=Rust%20CI)](https://github.com/Rullst/Rullst/actions/workflows/ci.yml?query=branch%3Amain) | Format, all-target/all-feature Clippy, a Linux gate on pull requests (the complete matrix on pull requests labeled `full-matrix`), every Linux shard after merge and the complete Linux/macOS/Windows matrix nightly; Cargo-aware doctests sourced from every tutorial and the main guides (blocks marked `ignore`, about a quarter of the tutorials' Rust blocks, are not compiled), strict DB boundaries, feature boundaries, generated-code checks, the generated deployment started with Docker and rootless Podman, the first-hour documentation run as written, the generated starters driven in Chromium, Firefox and WebKit (keyboard, CSP and axe-core checks), and MSRV 1.96.0. |
| **Declared MSRV** | [![MSRV 1.96.0](https://img.shields.io/badge/MSRV-1.96.0-f74c00?style=flat-square&logo=rust)](https://rullst.github.io/Rullst/book/compatibility-policy.html) | Every publishable manifest declares Rust 1.96.0, the oldest supported compiler; the latest stable Rust is recommended. A required CI job compiles the workspace with every feature on 1.96.0, and a nightly workflow runs the central crates' tests on it. |
| **GitHub Actions lint** | [![Workflow Lint](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/workflow-lint.yml?branch=main&style=flat-square&label=Workflow%20Lint)](https://github.com/Rullst/Rullst/actions/workflows/workflow-lint.yml?query=branch%3Amain) | Validates workflow syntax, expressions, embedded shell, and full-SHA third-party Action pins. |
| **Documentation** | [![Documentation](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/documentation.yml?branch=main&style=flat-square&label=Docs)](https://github.com/Rullst/Rullst/actions/workflows/documentation.yml?query=branch%3Amain) | Builds the mdBook and rejects broken local links and anchors; scheduled/manual runs also preserve an informational external-link report. |
| **End-to-end smoke** | [![E2E](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/e2e-smoke.yml?branch=main&style=flat-square&label=E2E)](https://github.com/Rullst/Rullst/actions/workflows/e2e-smoke.yml?query=branch%3Amain) | Boots the release blog example and verifies HTTP, security headers, form flow, and SQLite persistence. |
| **Codecov — whole repository** | [![Whole-repository coverage](https://codecov.io/github/Rullst/Rullst/branch/main/graph/badge.svg)](https://codecov.io/gh/Rullst/Rullst) | The badge reports the current branch aggregate. The repository floor is **≥90%** with zero tolerance, enforced on every push to `main`; pull requests to `main` do not run the coverage job. The [LLVM run](https://github.com/Rullst/Rullst/actions/runs/44801697110) on `b4a72832` (20 November 2026) measured **94.58%** (158,202/167,264 lines) before Codecov upload. |
| **Codecov — framework libraries** | [![Framework library coverage](https://codecov.io/github/Rullst/Rullst/branch/main/graph/badge.svg?component=framework_libraries)](https://codecov.io/gh/Rullst/Rullst) | Runtime libraries are enforced separately at **≥90%**; the same run measured **94.95%** (110,747/116,638 lines). The workflow's own check counts every runtime library, while the Codecov component leaves out `rullst-privacy`, `rullst-supervision`, `rullst-media` and `rullst-labs`. CLI and proc-macro components stay separately visible; [Coverage CI](https://github.com/Rullst/Rullst/actions/workflows/coverage.yml?query=branch%3Amain) uploads their real LCOV evidence with OIDC. |
| **Supply chain** | [![Supply Chain](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/supply-chain.yml?branch=main&style=flat-square&label=Supply%20Chain)](https://github.com/Rullst/Rullst/actions/workflows/supply-chain.yml?query=branch%3Amain) | Cargo Deny's advisory, license, ban and source policy; a RustSec Cargo Audit of the production and fuzz locks; and a check that every advisory exception has an owner and an expiry in the ledger. Runs on every push and pull request and twice a day; a failed scheduled run opens an issue. |
| **CodeQL SAST** | [![CodeQL](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/codeql.yml?branch=main&style=flat-square&label=CodeQL)](https://github.com/Rullst/Rullst/actions/workflows/codeql.yml?query=branch%3Amain) | Rust semantic analysis after an all-target/all-feature build, plus JavaScript/TypeScript analysis. |
| **OpenSSF Scorecard** | [![OpenSSF Scorecard](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fapi.scorecard.dev%2Fprojects%2Fgithub.com%2FRullst%2FRullst&query=%24.score&label=OpenSSF%20Scorecard&style=flat-square)](https://scorecard.dev/viewer/?uri=github.com/Rullst/Rullst) | The badge renders the score from the official public Scorecard JSON report; the pinned [Scorecard workflow](https://github.com/Rullst/Rullst/actions/workflows/scorecards.yml) publishes OIDC-authenticated results on each `main` push and weekly. A score is evidence, not a security certification. [Evidence and improvements](https://rullst.github.io/Rullst/book/openssf-scorecard.html). |
| **Cargo Machete** | [![Machete](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/machete.yml?branch=main&style=flat-square&label=Machete)](https://github.com/Rullst/Rullst/actions/workflows/machete.yml?query=branch%3Amain) | Unused direct dependency detection. |
| **SemVer checks** | [![SemVer](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/semver.yml?branch=main&style=flat-square&label=SemVer)](https://github.com/Rullst/Rullst/actions/workflows/semver.yml?query=branch%3Amain) | Supported library APIs are compared with the latest stable crates.io release of their own major line; 13.x is compared from 13.0.0 on, and until then each package reports that its prereleases have no baseline. Never-published packages and unsupported proc-macro/binary surfaces are reported explicitly. Each library's documented API must also match its committed listing in `.github/public-api/`. |
| **Zero-panics policy** | [![Zero Panics](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/zero-panics.yml?branch=main&style=flat-square&label=Zero%20Panics)](https://github.com/Rullst/Rullst/actions/workflows/zero-panics.yml?query=branch%3Amain) | Denies `unwrap`, `expect`, `panic!`, `todo!` and `unimplemented!` in published production targets and generated runtime templates; indexing, slicing and arithmetic overflow are not linted. |
| **Unsafe boundary** | [![Unsafe Policy](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/unsafe-policy.yml?branch=main&style=flat-square&label=Unsafe%20Policy)](https://github.com/Rullst/Rullst/actions/workflows/unsafe-policy.yml?query=branch%3Amain) | Denies new production unsafe code outside the reviewed OS/FFI allowlist. |
| **Secret scanning** | [![TruffleHog](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/trufflehog.yml?branch=main&style=flat-square&label=Secrets)](https://github.com/Rullst/Rullst/actions/workflows/trufflehog.yml?query=branch%3Amain) | Verified-secret scan across the configured Git history range. |
| **Spellcheck** | [![Spellcheck](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/spellcheck.yml?branch=main&style=flat-square&label=Spellcheck)](https://github.com/Rullst/Rullst/actions/workflows/spellcheck.yml?query=branch%3Amain) | Repository-wide typo detection. |
| **Crate architecture policy** | [![Architecture](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/architecture.yml?branch=main&style=flat-square&label=Architecture)](https://github.com/Rullst/Rullst/actions/workflows/architecture.yml?query=branch%3Amain) | Compares the real publishable-crate dependency graph with a versioned, reviewed repository policy. |
| **WebAssembly matrix** | [![Wasm](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/wasm-matrix.yml?branch=main&style=flat-square&label=Wasm)](https://github.com/Rullst/Rullst/actions/workflows/wasm-matrix.yml?query=branch%3Amain) | Compiles Core, the public facade and macros for browser Wasm and WASI Preview 1. |
| **Bare-metal `no_std` matrix** | [![no_std](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/no_std-build.yml?branch=main&style=flat-square&label=no_std)](https://github.com/Rullst/Rullst/actions/workflows/no_std-build.yml?query=branch%3Amain) | Builds IoT helpers for Cortex-M and RISC-V targets; this is compile evidence, not hardware testing. |
| **IoT integration** | [![IoT](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/iot-integration.yml?branch=main&style=flat-square&label=IoT)](https://github.com/Rullst/Rullst/actions/workflows/iot-integration.yml?query=branch%3Amain) | Host tests, signed OTA invariants, and a Cortex-M build. |
| **IoT and Vault crypto containment** | [![Crypto Containment](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/crypto-containment.yml?branch=main&style=flat-square&label=Crypto%20Containment)](https://github.com/Rullst/Rullst/actions/workflows/crypto-containment.yml?query=branch%3Amain) | Path-aware signed OTA, Vault, advisory, and no-unsafe checks; no PQC/HSM certification claim. |
| **PR security evidence** | [![PR-only evidence](https://img.shields.io/badge/trigger-PR--only-2563eb?style=flat-square)](https://github.com/Rullst/Rullst/actions/workflows/pr-security-evidence.yml?query=event%3Apull_request) | Pull-request-only bounded IDOR/RBAC heuristics and CycloneDX SBOM artifact. It intentionally has no continuous `main` status. |
| **PR mutation diff** | [![PR-only evidence](https://img.shields.io/badge/trigger-PR--only-2563eb?style=flat-square)](https://github.com/Rullst/Rullst/actions/workflows/mutants-pr.yml?query=event%3Apull_request) | Pull-request-only cargo-mutants run over the changed Rust lines; a missed mutant fails it. It is not a required status check, and it does not mutate the PostgreSQL, MySQL and Redis Streams code that only tests against disposable database or Redis servers reach (`.github/mutants-pr-exclude.txt`), nor `cargo-rullst` files outside `.github/mutants-pr-cli.txt`. It intentionally has no continuous `main` status. |
| **PR fuzz build** | [![PR-only evidence](https://img.shields.io/badge/trigger-PR--only-2563eb?style=flat-square)](https://github.com/Rullst/Rullst/actions/workflows/fuzz-build.yml?query=event%3Apull_request) | Compiles the fuzz packages that build a file the pull request changes; it runs no target and is not a required status check. |

Deep or irreversible workflows are intentionally not presented as continuously
green main gates:

| Deep evidence | Trigger and enforcement |
| :--- | :--- |
| [Benchmark regression](https://github.com/Rullst/Rullst/actions/workflows/bench.yml) | Weekly, `main` push, or manual; nine published groups backed by eleven Criterion benchmark binaries emit non-blocking alerts at a 20% regression, the generated application's production stack must keep its throughput ratio to the same routes without layers, and the 13.1 hot-path benchmarks (also run on pull requests that change them) must keep their same-run ratios within `.github/hot-path-benches/budget.toml`. |
| [Deep performance diagnostics](https://github.com/Rullst/Rullst/actions/workflows/perf-profile.yml) | Manual (`workflow_dispatch`); measures middleware layers one at a time, counts per-request heap allocations deterministically, and captures `perf` CPU hotspots under `bombardier` load (`docs/src/performance-diagnostics.md`). |
| [Property testing](https://github.com/Rullst/Rullst/actions/workflows/proptest.yml) | Weekly/manual release-mode invariant testing with `PROPTEST_CASES=10000`; properties that set their own count (some ORM ones run 512 or 2,048 cases) keep it. |
| [TSan and ASan](https://github.com/Rullst/Rullst/actions/workflows/sanitizers.yml) | Daily/manual package matrices on a pinned verifier-only nightly. |
| [MSRV tests](https://github.com/Rullst/Rullst/actions/workflows/msrv-tests.yml) | Daily/manual informational run of the Core, ORM (SQLite), Security, Auth, macro and facade tests on Rust 1.96.0. |
| [Fuzzing](https://github.com/Rullst/Rullst/actions/workflows/fuzzing.yml) | Forty-two manual libFuzzer jobs, one per declared target, required as release evidence. |
| [OWASP ZAP](https://github.com/Rullst/Rullst/actions/workflows/dast-zap.yml) | Manual baseline over four release surfaces: the generated REST API, the generated SaaS starter (public pages, then signed-in pages with a disposable account) and the LMS example are blocking: no alert is ignored, seven explained rules are reported as INFO (`.zap/*.tsv`), and the signed-in scan leaves out the sign-out and billing commands; the deliberately CDN-backed blog showcase remains an explicitly informational boundary. |
| [Kani](https://github.com/Rullst/Rullst/actions/workflows/kani.yml), [Miri](https://github.com/Rullst/Rullst/actions/workflows/miri.yml) | Weekly on `main` and dispatched for release admission: the selected Kani harnesses and Miri scopes are strict. Only the dispatched run on the exact candidate commit counts as release evidence. The Miri run also has informational `cargo careful test` jobs. |
| [Mutation testing](https://github.com/Rullst/Rullst/actions/workflows/mutants.yml), [cargo-udeps](https://github.com/Rullst/Rullst/actions/workflows/udeps.yml) | Manual mutation campaigns and weekly unused-dependency scans; their findings remain explicitly informational. |
| [Public dependency health](https://github.com/Rullst/Rullst/actions/workflows/dependency-health.yml) | Monthly/manual informational report on the crates the public API exposes: stale releases, newer incompatible lines, RustSec advisories (unmaintained ones included) and archived repositories; a flagged crate opens or updates an issue. |
| [PR maintenance sync](https://github.com/Rullst/Rullst/actions/workflows/sync-pr-maintenance.yml) | Manual dispatch on a pull-request branch (refusing protected branches) to update matching `Cargo.lock` files across the workspace, site generator, firmware fixtures and fuzz packages, and synchronize CLI template action pins. |
| [v13 Verus pilot](https://github.com/Rullst/Rullst/blob/main/.github/workflows/verus.yml) | Optional production-linked age-policy proof with pinned tooling and three negative controls. It has never run on GitHub Actions; no framework-wide correctness claim. |
| [GitHub Pages](https://github.com/Rullst/Rullst/actions/workflows/pages.yml) | Deploys development documentation and the benchmark dashboards from `main` under `/Rullst/`; the [rullst.win](https://rullst.win/) landing page is built from the same `docs/` sources by `Rullst/Rullst.github.io`. It is not a code-quality gate. |
| [Release and provenance](https://github.com/Rullst/Rullst/actions/workflows/release.yml) | Exact version tags only: exact-SHA admission of the full CI matrix, package-all, evidence bundle, checksums, GitHub build-provenance attestation, changelog-derived release notes, and ordered crates.io publication. This does **not** claim a project-wide SLSA level or independent certification. |

Scheduled events use the repository's default branch, so scheduled and
continuous development evidence refer to `main`; the frozen v12 line has its own branch.
The branch-protection profiles and the exact scope of all
39 workflow definitions in this source branch are documented in
[WORKFLOWS.md](https://github.com/Rullst/Rullst/blob/main/WORKFLOWS.md).

</details>

[CI/CD and security workflows](https://github.com/Rullst/Rullst/blob/main/WORKFLOWS.md)
· [How the repository is maintained](https://github.com/Rullst/Rullst/blob/main/MAINTAINING.md)
· [Capability status](https://rullst.github.io/Rullst/book/capability-status.html)
· [Per-commit quality scorecard](https://rullst.github.io/Rullst/book/quality-scorecard.html)
· [OpenSSF Scorecard evidence](https://rullst.github.io/Rullst/book/openssf-scorecard.html)
· [v12 release audit](https://rullst.github.io/Rullst/book/v12-release-audit.html)

<a id="versions"></a>

## 🚀 Versions: v13 (`13.1.1`)

| Line | Status | Install the CLI |
| :--- | :--- | :--- |
| **13.1** | `13.1.1`, stable, which fixes defects of `13.1.0` (26 December 2026); this README describes it | `cargo install cargo-rullst --locked` |
| **13.0** | `13.0.0` (4 December 2026), replaced by 13.1, which has the security fixes | Update to 13.1 ([what a 13.0 application can notice](https://rullst.github.io/Rullst/book/migration-v13.html#upgrading-a-130-application-to-131)) |
| **12.x** | End of life since 16 October 2026; the [`v12`](https://github.com/Rullst/Rullst/tree/v12) branch is frozen | Move to v13 with the [adoption guide](https://rullst.github.io/Rullst/book/migration-v13.html) |

13.1 is a compatible minor release: it changes no default of a 13.0
application unless the application opts in with `[app] behavior = "13.1"`,
apart from the documented security fixes and corrections
([upgrading a 13.0 application to 13.1](https://rullst.github.io/Rullst/book/migration-v13.html#upgrading-a-130-application-to-131)).
Projects generated by `cargo rullst new` already declare the framework version.
In a hand-written `Cargo.toml`, add `rullst`. It has no default features,
so name the database profile and capabilities you use
([feature matrix](https://rullst.github.io/Rullst/book/feature-matrix.html)):

```toml
[dependencies]
rullst = { version = "13.1.1", features = ["strict-postgres"] }
```

**Upgrading?** Run `cargo rullst upgrade --dry-run`, then `cargo rullst upgrade`:
it updates dependencies, reports needed source changes at `file:line`, backs up
the files it changes and runs compiler checks; it does not migrate production
data ([assisted upgrade tutorial](https://rullst.github.io/Rullst/book/tutorials/36-assisted-framework-upgrades.html)).

[What is new in v13](https://rullst.github.io/Rullst/book/whats-new-v13.html)
· [v13 roadmap](https://github.com/Rullst/Rullst/blob/main/ROADMAP.md)
· [Compatibility policy](https://rullst.github.io/Rullst/book/compatibility-policy.html)
· [v12 release record](https://rullst.github.io/Rullst/book/v12.html)

## ⚡ Performance you can inspect

The [benchmark hub](https://rullst.github.io/Rullst/benches/) publishes nine
Criterion groups backed by eleven benchmark binaries, and
[rullst.win](https://rullst.win/#performance) shows the latest cross-framework
run with its method and caveats. They measure specific workloads and
regressions, not universal speed or a ranking of frameworks; read the
[methodology](https://rullst.github.io/Rullst/book/tutorials/35-high-performance-benchmarking.html) alongside the
results.

### Rullst 13.1.0-rc.1 against Axum

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/benchmark-13.1.0-rc.1-dark.svg">
    <source media="(prefers-color-scheme: light)" srcset="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/benchmark-13.1.0-rc.1-light.svg">
    <img src="https://raw.githubusercontent.com/Rullst/Rullst/main/images/readme/benchmark-13.1.0-rc.1-light.svg" alt="Dot chart of Rullst 13.1.0-rc.1's scores relative to Axum (1.00) in run 50472175216 of Rullst/Benchmarks. Rullst as generated: Hello world 0.62, Database 1.02, Application 0.83. Rullst (minimal), the same application without Server and its middleware, a diagnostic: 1.03, 1.08 and 0.94. Axum with the connection test switched off: 1.24 in Database and 1.16 in Application. One mark per runner (Xeon 6973P-C, EPYC 7763, Xeon 6975P-C)." width="100%">
  </picture>
</p>

Score relative to Axum 0.8.9 measured on the same runner in alternating rounds
(1.00 = Axum; higher means more requests/s, or fewer server and PostgreSQL
CPU-seconds per request when either side was client-bound). Marks: one runner
each, by CPU model; bar: the category score, all jobs pooled. GitHub-hosted
4-vCPU runners, the server on the 2 SMT threads of one core, PostgreSQL 18.6
and wrk on the other 2, loopback, HTTP/1.1, no TLS. Rullst 13.1.0-rc.1,
[run 50472175216](https://github.com/Rullst/Benchmarks/actions/runs/50472175216),
19–20 December 2026. 13.1.0 and 13.1.1 answer up to about 5% fewer requests per
second as generated than builds of mid-December, depending on the processor
([#1190](https://github.com/Rullst/Rullst/issues/1190)).

- Rullst as `cargo rullst new` generates it scored 0.62× Axum in Hello world
  (0.58–0.63 per runner), 1.02× in Database (1.00–1.06, within the tie margin
  of Axum; see the connection-test note below) and 0.83× in Application
  (0.82–0.83).
- The same application without `Server` and its middleware scored 1.03×,
  1.08× and 0.94× on the same three CPU models.
- No errors or timeouts in 388.6 million requests to Rullst as generated
  (15 rounds on 3 runners).
- Overall positions 3–4 of 16 with the weights 2:2:2:1:1; other weights
  change the order, and the categories are the result.

<sub>Tie margins of Rullst's scores in this run: ±6.3% (Hello world), ±6.0%
(Database) and ±10.5% (Application); closer scores are reported as tied.
Axum, Actix Web and Loco test each pooled connection with a round trip before
use (SQLx's default); Rullst's ORM does so only for a connection idle for at
least 500 ms, and Axum with that test switched off scored 1.24× in Database
and 1.16× in Application. `/form` and `/me` use each framework's own CSRF
design and session store. Rullst as generated runs its WAF, CSRF protection
and secure headers on every route. Rullst's maintainer maintains the benchmark
and wrote every implementation in it. These are not measurements of any
application in production. A newer run can differ: the
[full results, method and limitations](https://rullst.win/Benchmarks/) are
updated with every measured release.</sub>

## 🎓 Learn with Rullst Academy

[Rullst Academy](https://academy.rullst.win/) is a free learning platform — built
with Rullst — where anyone aged 13 or over can learn Rust and Rullst from zero to
deployment, with the Git/GitHub, web and database basics an application needs,
through short lessons and practical projects, in Portuguese or English.

**[Start learning at Rullst Academy ↗](https://academy.rullst.win/)**

## 🤝 Build Rullst with us

Try a starter or an example, report a reproducible bug, improve a tutorial or contribute a
focused change with tests. Documentation, accessibility and integration feedback
matter as much as new features.

If a crate does not behave as documented, [open an issue](https://github.com/Rullst/Rullst/issues/new/choose)
with the Rullst version, enabled features, platform and a minimal reproduction,
without secrets or private data. Report security vulnerabilities privately as
described in [`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md),
never in a public issue.

Rullst is maintained by one person. If it helps you, you can support its work on
[GitHub Sponsors](https://github.com/sponsors/Rullst).

[Contributing](https://github.com/Rullst/Rullst/blob/main/CONTRIBUTING.md)
· [Issues](https://github.com/Rullst/Rullst/issues)
· [Good first issues](https://github.com/Rullst/Rullst/issues?q=is%3Aissue%20is%3Aopen%20label%3A%22good%20first%20issue%22)
· [Discord](https://discord.com/invite/2ntKFtsSjw)
· [Community links](https://rullst.win/#community)
· [Our story and philosophy](https://rullst.github.io/Rullst/book/philosophy.html)

<p align="center">
  ⭐ <b>If Rullst sparks your curiosity, a star helps more developers discover it.</b>
</p>

[MIT license](https://github.com/Rullst/Rullst/blob/main/LICENSE)
· [Report a vulnerability privately](https://github.com/Rullst/Rullst/security/policy)
· [Website privacy notice](https://rullst.win/privacy.html)

<div align="center">
  <p><i>All glory and honor to God יהוה in the name of Yeshua the Messiah (Jesus Christ).</i></p>
</div>
