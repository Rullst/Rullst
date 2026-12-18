# What comes in the box: Rullst, Axum, Actix Web and Loco

Checked on 18 December 2026 against `rullst 13.1.0-rc.1`, `axum 0.8.9`
(with `tower-http 0.7.1`), `actix-web 4.24.2` (with `actix-session 0.12.2`)
and `loco-rs 1.4.0`, the latest release of each that day.

This table compares **scope**: what each project ships as part of the
framework or documents as its own. It does not compare quality, speed or
maturity. Axum and Actix Web are deliberately minimal HTTP frameworks: they
leave databases, sign-in, jobs and mail to the crates you choose, and that is
a design decision, not a gap. Rullst itself is built on Axum. Loco, like
Rullst, is a batteries-included framework. Each cell below comes from the
project's own documentation or source, linked under [Sources](#sources);
where a project does not document something, the cell says "—" instead of
guessing. Rullst's maintainer wrote this page; if a fact is wrong or out of
date, please [open an issue](https://github.com/Rullst/Rullst/issues).

The [rullst.win comparison](https://rullst.win/compare/) goes deeper, topic by
topic, for Rullst, Loco, Topcoat and Laravel for Rust, with the advantage and
the cost of each choice. [Why Rullst?](why-Rullst.md) and
[When another choice may be better](why-Rullst.md#when-another-choice-may-be-better)
give the wider picture.

## The table

✅ built in · ⚙️ built in, off by default · 🧩 through an add-on crate ·
— not part of the framework or its documentation. *Opt-in* marks a Rullst
Extension package or generator you enable ([maturity tiers](maturity.md)).

| In the box | Rullst | Axum | Actix Web | Loco |
| :--- | :--- | :--- | :--- | :--- |
| Project generator with starters | ✅ Blank, API, SaaS | — | — | ✅ SaaS (server or client rendering), REST API, lightweight service |
| Tests and a CI workflow in each new project | ✅ page smoke and security tests, CI with Clippy, `cargo audit` and a secret scan | — | — | ✅ tests and a CI workflow (fmt, Clippy, tests) in the new-project template |
| CSRF protection | ✅ on in every starter | — | — | ⚙️ off by default; on in the server-rendered starter |
| Secure headers | ✅ on, with a per-request CSP nonce | 🧩 headers you set, with `tower-http` | ⚙️ headers you set, with `DefaultHeaders` | ⚙️ `secure_headers`, off by default |
| Request filter (WAF) | ✅ refuses in staging and production, logs in development | — | — | — |
| ORM and migrations | ✅ SQLite, PostgreSQL, MySQL/MariaDB | — | — (the guide uses Diesel or SeaORM) | ✅ SeaORM: SQLite, PostgreSQL |
| Background jobs | ✅ SQLite or Redis queues, cron scheduler | — | — | ✅ in-process, Redis, PostgreSQL or SQLite |
| Sign-in | ✅ Argon2 sessions; opt-in passkeys, OAuth2/OIDC | — | 🧩 sessions with `actix-session` | ✅ JWT, Argon2id |
| Admin panel for your models | ✅ Nexus (opt-in) | — | — | — |
| Billing | ✅ Stripe, InfinitePay (opt-in) | — | — | — |
| Transactional mail | ✅ Resend, AWS SES, SendPulse, SMTP (opt-in) | — | — | ✅ SMTP |
| LLM client | ✅ OpenAI, Claude, Gemini, compatible endpoints (opt-in) | — | — | — |
| Resource and carbon report | ✅ `cargo rullst footprint` | — | — | — |
| Assisted upgrade | ✅ `cargo rullst upgrade` reports changes at `file:line` | — | — | upgrade guide and `cargo loco doctor` |

What the table leaves out: Loco also documents file storage on S3, Azure and
Google Cloud ([storage](https://loco.rs/docs/how-to/configure-storage/)) and a
cache ([cache](https://loco.rs/docs/how-to/use-cache/)); Actix Web and Axum have
large ecosystems of third-party crates for every row marked "—"; and Rullst's
integrations differ in how far they have been tested against real services
([integrations](https://github.com/Rullst/Rullst#integrations)). A ✅ says a
capability exists, not that it fits your application: read the boundaries in
the [capability ledger](capability-ledger.md) and
[scope and limits](scope-and-limits.md).

## Sources

**Rullst** (this book, at `13.1.0-rc.1`)

- Generator and starters: [CLI reference](cli_reference.md),
  [getting started](1-getting-started.md).
- Tests and CI in new projects: [testing your application](testing-your-app.md)
  and [what generated applications already have](security-layers.md#what-generated-applications-already-have).
- CSRF, secure headers with a CSP nonce and the WAF:
  [security layers](security-layers.md#what-generated-applications-already-have),
  [secure headers](security-layers.md#secure-headers-core-baseline-vs-secureheaderslayer).
- ORM and migrations: [rullst-orm](crates/orm.md),
  [database support](database-support.md).
- Background jobs: [tutorial 20](tutorials/20-background-jobs-queues.md),
  [rullst-core](crates/core.md).
- Sign-in: [rullst-auth](crates/auth.md),
  [authentication tutorial](tutorials/11-authentication-system.md).
- Admin: [rullst-nexus](crates/nexus.md). Billing: [rullst-capital](crates/capital.md).
  Mail: [rullst-mail](crates/mail.md). LLM client: [rullst-ai](crates/ai.md).
- Resource report: [footprint](footprint.md). Upgrades:
  [assisted framework upgrades](tutorials/36-assisted-framework-upgrades.md).

**Axum** `0.8.9`

- [docs.rs/axum](https://docs.rs/axum/0.8.9/axum/): "axum doesn't have its own
  middleware system but instead uses `tower::Service`"; the page documents
  routing, extractors and responses, and no ORM, sign-in, CSRF, jobs, mail or
  project generator.
- [tower-http `set_header`](https://docs.rs/tower-http/0.7.1/tower_http/set_header/index.html):
  "Middleware for setting headers on requests and responses", with the headers
  you configure.

**Actix Web** `4.24.2`

- [Middleware](https://actix.rs/docs/middleware): built-in `Logger`,
  `DefaultHeaders` (sets the default response headers you configure),
  `Compress` and `ErrorHandlers`; sessions through the
  [`actix-session`](https://crates.io/crates/actix-session) crate of
  [actix-extras](https://github.com/actix/actix-extras). No CSRF middleware is
  documented.
- [Databases](https://actix.rs/docs/databases): the guide uses Diesel or
  SeaORM; Actix Web has no database layer of its own.

**Loco** `1.4.0`

- Starters: the `loco new` wizard at the
  [1.4.0 release commit](https://github.com/loco-rs/loco/blob/34fe822243e8dff5420ac1afdde893e165e99b64/loco-new/src/wizard.rs)
  (1.4.0 has no Git tag) and [your first app](https://loco.rs/docs/tutorials/your-first-app/).
- Tests and CI: the new-project template's
  [CI workflow](https://github.com/loco-rs/loco/tree/34fe822243e8dff5420ac1afdde893e165e99b64/loco-new/base_template/.github/workflows)
  and [tests](https://github.com/loco-rs/loco/tree/34fe822243e8dff5420ac1afdde893e165e99b64/loco-new/base_template/tests).
- CSRF and secure headers: [middleware reference](https://loco.rs/docs/reference/middleware/)
  (`forgery_protection` and `secure_headers` both "Default: disabled"; "The
  server-rendered starter turns it on") and
  [forgery protection](https://loco.rs/docs/how-to/forgery-protection/). No
  WAF or rate-limit middleware is listed.
- ORM: SeaORM, with SQLite and PostgreSQL features, in the
  [1.4.0 `Cargo.toml`](https://github.com/loco-rs/loco/blob/34fe822243e8dff5420ac1afdde893e165e99b64/Cargo.toml).
- Jobs: [add a worker](https://loco.rs/docs/how-to/add-worker/) and
  [choose a queue backend](https://loco.rs/docs/how-to/choose-queue-backend/).
- Sign-in: [JWT authentication](https://loco.rs/docs/how-to/jwt-auth/) and
  [hash passwords](https://loco.rs/docs/how-to/hash-passwords/) (Argon2id).
- Mail: [send email](https://loco.rs/docs/how-to/send-email/) ("A mailer
  delivers over SMTP in the background").
- Upgrades: [upgrades](https://loco.rs/docs/extras/upgrades/): update the
  version, follow the changelog and run `cargo loco doctor`.
- Admin, billing, LLM client and resource report: not found in the
  [Loco documentation](https://loco.rs/docs/) on the date above.
