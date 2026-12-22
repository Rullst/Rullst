//! The topics of the English comparison page: what Rullst, Loco, Topcoat and Laravel for Rust
//! each chose, with the advantage and the cost of each choice; and the page's glossary.

use rullst::html;
use rullst::html::Markup;

use crate::pages::Lang;
use crate::pages::blocks::{self, Choice};

/// The "Topic by topic" section of `/compare/`.
pub fn topics() -> Markup {
    html! {
        <section id="topics" aria-labelledby="topics-heading">
            <h2 id="topics-heading">"Topic by topic"</h2>
            {blocks::topic(Lang::En,
                "topic-rendering",
                "Rendering model",
                html! { <strong>"In plain words: "</strong>"how a page reaches the browser: as finished HTML built on the server, or as a program that builds the page in the browser. It decides how much JavaScript you write and ship. "<strong>"With Rullst's "<a href="#term-html"><code>"html!"</code></a>", mistakes in a page are caught when you build, before deployment:"</strong>" a misspelled variable or field, a value of the wrong type or a closing tag that does not match is a build error, where a "<a href="#term-template">"template"</a>" read at run time reports it only when the page is rendered. Separately, and as in most template engines, the data a page inserts is escaped by default, so text a visitor typed is shown as text instead of running as a script ("<a href="#term-xss">"XSS"</a>"). The cost is a rebuild for every change and a syntax close to HTML but not identical." },
                [
                    Choice {
                        chose: html! { "Server-rendered HTML from the "<code>"html!"</code>" macro, escaped by default, with htmx and the CSP build of Alpine.js for interactivity. No client bundle by default. Since 13.1.0-rc.1, "<code>"html!"</code>" writes a page into one "<code>"String"</code>" instead of allocating one for every element. "<strong>"Not locked in:"</strong>" "<code>"html!"</code>" is the default of generated projects, not a requirement; a route can return HTML from Tera, MiniJinja, Askama or Maud, or the API starter can serve JSON to a React, Vue or Svelte frontend." },
                        plus: html! { "The interface is written in Rust without Node.js, npm or a separate frontend build; pages work with little or no JavaScript, and escaping by default helps prevent script injection (XSS) unless you mark content as trusted." },
                        minus: html! { "Rich in-browser behaviour beyond htmx and Alpine is more work." },
                    },
                    Choice {
                        chose: html! { "Server templates with Tera 2 behind a swappable renderer. Also a client-side SPA mode (React) and an option to embed assets in the binary. Since 1.4.0, live page updates in the style of Turbo Streams, sent over server-sent events within one process." },
                        plus: html! { "A familiar template language, and a choice between server pages and a React SPA when you create the project." },
                        minus: html! { "A React SPA needs its own JavaScript tooling, so the two styles are a decision to make early; live updates do not reach other processes yet." },
                    },
                    Choice {
                        chose: html! { "Server rendering with the "<code>"view!"</code>" macro and async components. "<code>"$(...)"</code>" expressions are type-checked Rust, also translated to JavaScript for reactivity in the browser, with no Wasm bundle and no client build step. Optional htmx, Alpine AJAX and Datastar integrations." },
                        plus: html! { "Browser behaviour written in Rust, without a separate client build." },
                        minus: html! { "Its README calls it early-stage and experimental: expect breaking changes." },
                    },
                    Choice {
                        chose: html! { "New applications build their interface with Inertia and React, TypeScript, Tailwind and Vite Plus (Inertia also supports Vue and Svelte); optional server-side rendering of those pages runs a Node.js process. Server-rendered views in Jinja syntax (MiniJinja), escaped by default, for HTML pages (htmx included) and mail." },
                        plus: html! { "A single-page-style interface without writing a separate JSON API, and Jinja templates when you want plain server-rendered pages." },
                        minus: html! { "The default frontend needs Node.js and npm next to Cargo, and server-side rendering of Inertia pages needs a Node.js process in production." },
                    },
                ])}
            {blocks::topic(Lang::En,
                "topic-database",
                "Database and ORM",
                html! { <strong>"In plain words: "</strong>"most applications keep their data in a database. An ORM maps tables to Rust types so you write less SQL, and the databases it supports decide where you can run." },
                [
                    Choice {
                        chose: html! { "Its own ORM ("<code>"#[derive(Orm)]"</code>") on SQLx for SQLite, PostgreSQL and MySQL/MariaDB, with "<code>"Schema"</code>" migrations. Turso/libSQL, SurrealDB and Redis data structures through separate adapters." },
                        plus: html! { "One ORM and one migration system from SQLite on your machine to PostgreSQL or MySQL/MariaDB, with parameterized SQLx queries." },
                        minus: html! { "An ORM written for Rullst rather than an established third-party one, so you learn its API, and it has one maintainer." },
                    },
                    Choice {
                        chose: html! { "Sea-ORM 2.0 with migrations. Loco 1.4.0 has database driver features for SQLite and PostgreSQL ("<code>"db-sqlite"</code>", "<code>"db-postgres"</code>")." },
                        plus: html! { "It builds on an ORM that is a project of its own." },
                        minus: html! { "MySQL has no driver feature in Loco 1.4.0, although Sea-ORM itself supports it." },
                    },
                    Choice {
                        chose: html! { "No ORM in the "<code>"topcoat"</code>" crate. "<code>"topcoat new --database toasty"</code>" generates an app that uses Toasty on SQLite, with Toasty's migrations." },
                        plus: html! { "A new project starts with a database layer and migrations already wired." },
                        minus: html! { "Documented only for SQLite through Toasty (Toasty itself also supports PostgreSQL, MySQL and DynamoDB); better Toasty integration is on its roadmap." },
                    },
                    Choice {
                        chose: html! { "Its own ORM ("<code>"#[model]"</code>" structs), a query builder and raw SQL, for PostgreSQL (the default of new applications), MySQL/MariaDB and SQLite, each a Cargo feature, on the "<code>"tokio-postgres"</code>", "<code>"mysql_async"</code>" and "<code>"rusqlite"</code>" drivers. Migrations use a schema builder and are compiled into the binary." },
                        plus: html! { "Column names, relationships and types are checked at compile time, and the three common SQL databases share one ORM." },
                        minus: html! { "An ORM written for this framework, in a 0.x release whose documentation warns of breaking changes before 1.0." },
                    },
                ])}
            {blocks::topic(Lang::En,
                "topic-security",
                "Authentication and security defaults",
                html! { <strong>"In plain words: "</strong>"hashing stores passwords so a stolen database does not reveal them (Argon2 and bcrypt are deliberately slow ones). An encrypted session means a stolen cookie cannot be read or changed. A passkey replaces the password with a key on your device. RBAC lets roles decide who may do what, and OAuth2/OIDC is \"sign in with Google\". Secure headers, CSRF protection and a WAF (a filter for hostile requests) block common attacks. A protection that is on for every request also costs time on every request." },
                [
                    Choice {
                        chose: html! { "Argon2 password hashing and encrypted sessions in "<code>"rullst-auth"</code>"; passkeys, RBAC and OAuth2/OIDC sign-in when you need them. In every generated starter, "<code>"Server"</code>" mounts secure headers and double-submit CSRF protection in every environment, and a WAF that refuses suspicious requests in staging and production and only logs them in development (it does not run in the test environment); "<code>"rullst-security"</code>" adds a login jail and more layers." },
                        plus: html! { "Every generated app starts with secure headers, CSRF protection and a WAF wired in, and a generated test that fails if they are removed; password login, passkeys, RBAC and OAuth2/OIDC ship in the same release." },
                        minus: html! { "Every request pays for them, which lowers throughput (see "<a href="#benchmarks">"Performance"</a>"). One maintainer, no external audit, and the authorization rules of your application stay yours." },
                    },
                    Choice {
                        chose: html! { "JWT by default, with Argon2id hashing and API keys. Every app generated with a database ships registration, login, email verification, password reset and magic links, as JSON API endpoints under "<code>"/api/auth"</code>". Opt-in sessions, kept in a signed or encrypted cookie or, since 1.3.0, in a database or Redis store with remember-me, and OAuth2 with GitHub and Google presets. Secure-headers middleware (presets such as "<code>"github"</code>" and "<code>"owasp"</code>") exists but is disabled by default. Since 1.4.0, "<code>"forgery_protection"</code>" middleware refuses cross-site state-changing requests (by "<code>"Sec-Fetch-Site"</code>", or "<code>"Origin"</code>" against "<code>"Host"</code>", with an optional token mode); it is off by default and on in the server-rendered starter. On by default: a payload limit, panic catching, ETag, request ids, logging, an "<code>"X-Powered-By"</code>" header and, outside production, a fallback page." },
                        plus: html! { "Sign-up, sign-in, email verification, password reset and magic links work from the first run of an app with a database, stateless tokens suit API clients, the server-rendered starter refuses cross-site form posts, and secure headers have ready presets you can switch on." },
                        minus: html! { "Secure headers stay off until you enable them, other starters and existing applications get no CSRF check until you enable it, and no WAF is documented." },
                    },
                    Choice {
                        chose: html! { "Session tokens with storage you provide (sign-in and sign-out, sliding expiration and token rotation), in "<code>"__Host-"</code>", Secure, HttpOnly, SameSite=Lax cookies. A default origin policy rejects cross-origin state-changing requests. Authentication is on the roadmap; password hashing, secure headers and CSRF tokens are not documented." },
                        plus: html! { "Strict cookie settings and an origin check that is on by default, in a small surface." },
                        minus: html! { "No user accounts or password handling yet: you bring the session storage, the password handling and the headers. The origin policy does not protect a state-changing GET request." },
                    },
                    Choice {
                        chose: html! { "Session authentication with remember-me cookies, bcrypt password hashing (cost 12 by default), password resets, email verification, login throttling and policies for authorization; social login with Google, GitHub and Microsoft; API tokens through a request guard you write. On by default: encrypted cookies, sessions (stored in the database in new applications), CSRF protection on web routes (a same-origin "<code>"Sec-Fetch-Site"</code>" check, otherwise the session's token), "<code>"X-Frame-Options: SAMEORIGIN"</code>" and "<code>"X-Content-Type-Options: nosniff"</code>" on every response, and a trusted-hosts check. A WAF is not documented." },
                        plus: html! { "Password sign-in, resets, email verification and CSRF protection are part of the framework, and CSRF protection is on by default for browser routes." },
                        minus: html! { "New applications have no sign-in, registration or logout pages: you write those routes (the Laravel organization publishes a starter kit with registration, login, logout and password reset, "<a href="https://github.com/laravel/laravel-rust-flux-react">"laravel-rust-flux-react"</a>", pinned to "<code>"laravel-rust"</code>" 0.1 and not offered by "<code>"laravel new"</code>"). Two security headers are on by default (a Content-Security-Policy is middleware you write), and no WAF is documented." },
                    },
                ])}
            {blocks::topic(Lang::En,
                "topic-jobs",
                "Background jobs",
                html! { <strong>"In plain words: "</strong>"work that should not make a visitor wait, such as sending email or running a nightly task. A queue stores these jobs and runs them in the background, retrying when one fails." },
                [
                    Choice {
                        chose: html! { "Queues in "<code>"rullst-core"</code>" (in-process, SQLite and Redis). "<code>"rullst-messaging"</code>" adds retries, dead-letter queues, an outbox relay and Redis Streams messaging." },
                        plus: html! { "In-process and SQLite queues need no extra service, and "<code>"rullst-messaging"</code>" retries failed jobs and keeps the ones that keep failing in dead-letter queues for inspection." },
                        minus: html! { "Redis Streams is the only remote broker adapter, and the outbox relay does not make the database and the broker one atomic transaction." },
                    },
                    Choice {
                        chose: html! { "Queues on Redis, PostgreSQL or SQLite, in-process modes, and a cron-like scheduler." },
                        plus: html! { "A scheduler for recurring jobs, and a choice of three queue stores." },
                        minus: html! { "Other brokers are not documented." },
                    },
                    Choice {
                        chose: html! { "Not built in. Background jobs are on the roadmap." },
                        plus: html! { "Nothing to configure if you need no jobs." },
                        minus: html! { "Bring your own queue, or wait for the roadmap item." },
                    },
                    Choice {
                        chose: html! { "Queues on a database table (the default), Redis, Amazon SQS or Laravel Cloud's managed queues, with failed jobs kept to retry, job batches and unique jobs; a scheduler, durable workflows and in-process background tasks." },
                        plus: html! { "A database queue needs no extra service, the same API reaches Redis, SQS or a managed queue, and durable workflows are built in." },
                        minus: html! { "Queue workers are a separate process to run and restart on every deploy, and the scheduler needs a cron entry running every minute (or Laravel Cloud)." },
                    },
                ])}
            {blocks::topic(Lang::En,
                "topic-mail",
                "Mail",
                html! { <strong>"In plain words: "</strong>"password resets and receipts are email. A mail engine fills a template and hands the message to a sending service." },
                [
                    Choice {
                        chose: html! { <code>"rullst-mail"</code>": templated mail through Resend, AWS SES, SendPulse or SMTP, delivered in the background, with recipient suppression and a conformance kit for your own transport." },
                        plus: html! { "Switching between Resend, SMTP, AWS SES and SendPulse is configuration, recipient suppression stops sends to blocked or opted-out addresses, and staging and production fail closed when a provider key is missing instead of faking delivery." },
                        minus: html! { "Resend and SMTP are used by the maintainer's production applications; SendPulse has one manual run on its demo plan (22 December 2026), and AWS SES has only been tested offline." },
                    },
                    Choice {
                        chose: html! { "A built-in SMTP mailer that sends through the job queue, with a stub mode for tests. An opt-in notifications feature adds Slack and webhooks." },
                        plus: html! { "Mail goes through the job queue, and the stub makes tests easy." },
                        minus: html! { "SMTP is the transport documented for real delivery." },
                    },
                    Choice {
                        chose: html! { "An opt-in mail feature with SMTP, file (.eml) and in-memory transports." },
                        plus: html! { "The file and in-memory transports let you test mail without sending any." },
                        minus: html! { "SMTP is the only one of the three that sends real mail." },
                    },
                    Choice {
                        chose: html! { "Mailables rendered from views and sent through Resend or Amazon SES, now or through the queue; the default "<code>"log"</code>" mailer writes each email to the log instead. Notifications add text messages through Telnyx and Slack." },
                        plus: html! { "Resend needs only an API key, and a mail fake records email in tests." },
                        minus: html! { "No SMTP transport is included: SMTP or another provider means writing a transport." },
                    },
                ])}
            {blocks::topic(Lang::En,
                "topic-billing",
                "Payments and billing",
                html! { <strong>"In plain words: "</strong>"charging customers, receiving the payment provider's notifications (webhooks) safely, and tracking what each customer may use." },
                [
                    Choice {
                        chose: html! { <code>"rullst-capital"</code>": Stripe and InfinitePay adapters, verified webhooks with replay protection, quotas, entitlements and invoices." },
                        plus: html! { "Stripe (verified webhook signatures, replay protection) and Pix and credit card through InfinitePay (each payment confirmed with InfinitePay) are ready to use, with quotas, entitlements and invoices in minor units." },
                        minus: html! { "Stripe has real purchases in the maintainer's SaaS but no automated test against a live account; InfinitePay was validated with a real Pix payment and a real credit card payment. Another gateway means writing an adapter." },
                    },
                    Choice {
                        chose: html! { "Not documented. Since 1.4.0, a "<code>"SignedWebhook"</code>" extractor verifies HMAC-SHA256 webhook signatures (GitHub-style and Stripe-style timestamped) with a constant-time comparison and a replay window." },
                        plus: html! { "Incoming webhooks, a payment provider's included, can be verified with a built-in extractor." },
                        minus: html! { "You build the payment integration itself." },
                    },
                    Choice {
                        chose: html! { "Not documented." },
                        plus: html! { "No payment code in the framework: use any provider's own library." },
                        minus: html! { "You build and secure the integration, webhooks included." },
                    },
                    Choice {
                        chose: html! { "Not documented. Its CSRF guide shows how to exclude a Stripe webhook route and says to verify the provider's signature instead." },
                        plus: html! { "No payment code in the framework: use any provider's own library." },
                        minus: html! { "You build and secure the integration, webhooks included." },
                    },
                ])}
            {blocks::topic(Lang::En,
                "topic-admin",
                "Admin and observability",
                html! { <strong>"In plain words: "</strong>"an admin screen lets staff edit data without code. Observability is how you see what the running application is doing: logs, health checks and traces." },
                [
                    Choice {
                        chose: html! { "Nexus, an admin generated for registered models; Studio, a local developer control room; OpenTelemetry export for distributed traces, tested in CI against an OpenTelemetry Collector in a local container." },
                        plus: html! { "Staff get an admin (Nexus) for the models you register, Studio shows tables, queues, requests and security events while you develop, and traces export as OpenTelemetry." },
                        minus: html! { "Studio is a local development tool, not a production dashboard, and the admin is one more surface to protect with roles." },
                    },
                    Choice {
                        chose: html! { "No admin UI documented. Logging with "<code>"tracing"</code>", "<code>"/_ping"</code>", "<code>"/_health"</code>" and "<code>"/_readiness"</code>" endpoints, and "<code>"cargo loco doctor"</code>"." },
                        plus: html! { "Health endpoints a load balancer can use, and a command that checks your setup." },
                        minus: html! { "No admin UI: you build or add one." },
                    },
                    Choice {
                        chose: html! { "No admin framework (an admin demo app exists). Logging and a built-in health endpoint are not documented (its examples write a "<code>"/api/health"</code>" route by hand); OpenAPI generation arrived in 0.12.1." },
                        plus: html! { "It can generate an OpenAPI description of your API." },
                        minus: html! { "No admin, logging guidance or built-in health endpoint is documented." },
                    },
                    Choice {
                        chose: html! { "No admin UI documented. Structured logging (standard error or daily files, as text or JSON), OpenTelemetry trace export behind the "<code>"opentelemetry"</code>" feature, a "<code>"/up"</code>" health route and a detailed error page in debug mode." },
                        plus: html! { "Requests, commands, jobs and database queries emit spans without manual instrumentation once the exporter is on." },
                        minus: html! { "No admin UI: you build or add one." },
                    },
                ])}
            {blocks::topic(Lang::En,
                "topic-cli",
                "CLI and generators",
                html! { <strong>"In plain words: "</strong>"a command-line tool creates a project and writes repetitive code (models, controllers) so that you start from a working structure." },
                [
                    Choice {
                        chose: html! { <code>"cargo rullst new"</code>" (Blank, API and SaaS starters) and "<code>"make:*"</code>" generators for models, migrations, controllers, resources, workers, mail, billing, MFA, OAuth and more; "<code>"dev"</code>", "<code>"doctor"</code>" and assisted "<code>"upgrade"</code>"." },
                        plus: html! { "One command creates a Blank, API or SaaS app with tests and CI, "<code>"make:*"</code>" writes plain Rust into your repository, and "<code>"cargo rullst upgrade"</code>" lists each change an upgrade needs, line by line." },
                        minus: html! { "Many commands to learn, and the generated code is yours to maintain." },
                    },
                    Choice {
                        chose: html! { <code>"loco new"</code>" (server-rendered and client-rendered SaaS, REST API, lightweight and advanced templates) and "<code>"cargo loco generate"</code>" for models, migrations, scaffolds, controllers, tasks, workers, mailers and deployment files." },
                        plus: html! { "Rails-style generators for most pieces, deployment files included." },
                        minus: html! { "Generators run only in debug builds, and "<code>"loco new"</code>" has no template flag: it asks for one unless "<code>"--db"</code>", "<code>"--bg"</code>" and "<code>"--assets"</code>" are all given." },
                    },
                    Choice {
                        chose: html! { <code>"topcoat new"</code>", "<code>"dev"</code>", "<code>"fmt"</code>", "<code>"ui"</code>" (copies components into the project), "<code>"asset bundle"</code>" and "<code>"l10n check"</code>". Model or controller generators are not documented." },
                        plus: html! { "Components copied into your project are code you own, and translation files can be checked." },
                        minus: html! { "You write models and controllers by hand." },
                    },
                    Choice {
                        chose: html! { "The Laravel CLI, installed with a script from laravel.com, has three commands: "<code>"laravel new"</code>" downloads the latest release of the "<code>"laravel/rust"</code>" starter (Inertia, React, TypeScript and Tailwind, on PostgreSQL by default), "<code>"laravel dev"</code>" runs it, and any other name runs one of the application's own commands ("<code>"migrate"</code>", "<code>"route:list"</code>", "<code>"queue:work"</code>" and more). The CLI has no "<code>"make:*"</code>" generators; the application's only one is "<code>"make:migration"</code>". Every new application ships an "<code>"AGENTS.md"</code>" and eight Agent Skills for coding agents, and the starter has tests and a CI workflow." },
                        plus: html! { <code>"laravel dev"</code>" runs the server, a queue worker and Vite Plus together and rebuilds the application when its code changes; the bundled skills tell a coding agent the framework's conventions." },
                        minus: html! { "No generators for models, handlers or policies: you or a coding agent write them." },
                    },
                ])}
            {blocks::topic(Lang::En,
                "topic-deployment",
                "Deployment guidance",
                html! { <strong>"In plain words: "</strong>"putting the application on a machine people can reach: a build, a server, HTTPS and a way to restart it." },
                [
                    Choice {
                        chose: html! { "Guides for DigitalOcean, Hetzner, Oracle Cloud and Google Cloud, and a generated Dockerfile, Compose and Caddy setup. CI tests the generated VM deployment of the Blank and SaaS starters, on SQLite, with Docker and Podman on an x86_64 runner only. The maintainer's production applications, Academy, capoeira and vene.win, run on one Oracle Ampere A1 Arm machine behind a shared Caddy with Let's Encrypt certificates; no CI test runs on Arm. The provider guides were written from the providers' documentation, not followed end to end on real accounts." },
                        plus: html! { "Projects generate a Dockerfile, Compose and Caddy setup (automatic HTTPS) for an ordinary VPS, the container flow is tested in CI with Docker and Podman, and the maintainer's production applications run the same setup." },
                        minus: html! { "Arm machines, real domains and Let's Encrypt, provider accounts, reboots and PostgreSQL or MySQL deployments are not tested in CI, and the provider guides have not been tried on real accounts." },
                    },
                    Choice {
                        chose: html! { "A release binary, plus generated Docker, nginx or AWS Lambda setups, and "<code>"loco doctor"</code>" before going live." },
                        plus: html! { "Generated deployment files, and a command that checks the setup." },
                        minus: html! { "Its CI builds the generated Docker image every night for a new SQLite application; none of its workflows runs that image or deploys the nginx or Lambda setups." },
                    },
                    Choice {
                        chose: html! { "Deployment docs are on the roadmap. A Cloudflare Workers example, and custom hosting through "<code>"serve()"</code>" or "<code>"Router::handle"</code>"." },
                        plus: html! { "An example runs it on Cloudflare Workers, and you can host it in your own way." },
                        minus: html! { "No deployment guide yet." },
                    },
                    Choice {
                        chose: html! { "A deployment guide: a release binary with its migrations compiled in, run next to "<code>"public/"</code>", "<code>"resources/views/"</code>" and "<code>"storage/"</code>" under a process manager such as systemd, behind a load balancer for HTTPS, with a cron entry for the scheduler. Laravel Cloud, a managed platform from the team behind Laravel, is the documented recommendation. No Dockerfile or other deployment files are generated." },
                        plus: html! { "Push-to-deploy on a managed platform from the same team, or one binary on your own server, with graceful shutdown and connection limits built in." },
                        minus: html! { "On your own servers, HTTPS, the reverse proxy and containers are yours to set up; Laravel Cloud is a commercial service." },
                    },
                ])}
            {blocks::topic(Lang::En,
                "topic-stability",
                "Stability, versioning and support window",
                html! { <strong>"In plain words: "</strong>"how much an upgrade may break your code, and for how long a version keeps receiving fixes." },
                [
                    Choice {
                        chose: html! { "13.0.0 is stable (published on 4 December 2026), keeping the same Rust code as 13.0.0-rc.2 after the 13.0.0-alpha.6 freeze and two release candidates. 13.1.0-rc.1, the first release candidate of the compatible 13.1 minor release, was published on 17 December 2026; a 13.0 application keeps the 13.0 defaults unless it sets "<code>"[app] behavior = \"13.1\""</code>". Ten "<a href="https://github.com/Rullst/Rullst/security/advisories">"security advisories"</a>" published on 17 December 2026 affect versions up to 13.0.0 and are fixed only in 13.1.0-rc.1; one is rated high (machine endpoints with path placeholders skipped authentication for dot and empty segments), and one is a Core WAF bypass (escaped strings in JSON bodies that "<code>"serde_json::Value"</code>" cannot parse were not inspected). Its security policy says 13.0.0 is not patched for them, so the version to install today is 13.1.0-rc.1, a release candidate. The maintainer intends to keep 13.x the active line for 12 months, then give it security fixes for 1 to 3 more months after 14.0.0 (an intention, not a guarantee). Semantic Versioning; MSRV Rust 1.96." },
                        plus: html! { "A written support window (an intention, not a guarantee), Semantic Versioning, a v12-to-v13 migration checklist and "<code>"cargo rullst upgrade"</code>"." },
                        minus: html! { "13.0 is the line's first stable release, and the fixes for the 17 December advisories are only in a release candidate. crates.io shows 54 releases of "<code>"rullst"</code>" since 25 May 2026 (44 of them before 13.x), across majors 0, 1, 2, 3, 4, 5, 12 and 13: 1.0.0 on the first day, and 12.x from 13 September 2026 to its end of life on 16 October 2026." },
                    },
                    Choice {
                        chose: html! { "1.0.0 (July 2026) was its first stable release; 1.4.0 was published on 30 November 2026. Upgrade notes list breaking changes; a semver statement and a support window are not documented. MSRV Rust 1.94." },
                        plus: html! { "A stable 1.x line with upgrade notes, and an older compiler requirement than the others." },
                        minus: html! { "No support window is documented, and minor releases can still break code: 1.4.0 changed the signature of "<code>"OAuthHandler::on_failure"</code>"." },
                    },
                    Choice {
                        chose: html! { "Its README says: early-stage and experimental, expect breaking changes. Its changelog says it follows Semantic Versioning and marks breaking changes. No support window documented. MSRV Rust 1.99." },
                        plus: html! { "The changelog marks what breaks." },
                        minus: html! { "Expect breaking changes, and it needs a very recent Rust compiler." },
                    },
                    Choice {
                        chose: html! { "Its documentation says it is in beta: releases before 1.0 may include breaking changes to APIs and configuration. Ten releases from 0.1.0 (29 November 2026) to 0.4.0 (16 December 2026). Each release carries its upgrade log inside the crate, and new applications include an Agent Skill that guides a coding agent through upgrades. A semver statement and a support window are not documented. MSRV Rust 1.99." },
                        plus: html! { "The upgrade notes for the exact version you install travel with the crate." },
                        minus: html! { "Expect breaking changes and frequent releases before 1.0, and it needs a very recent Rust compiler." },
                    },
                ])}
            {blocks::topic(Lang::En,
                "topic-maturity",
                "Maturity and community",
                html! { <strong>"In plain words: "</strong>"a bigger community means more answers, examples and people fixing bugs; a smaller one means you may be on your own." },
                [
                    Choice {
                        chose: html! { "First published on 25 May 2026. MIT license. 21 GitHub stars and 8 contributors on 17 December 2026: the maintainer, two AI coding agents (one of them a bot account), two bot accounts (Dependabot and GitHub Actions) and three other people. The maintainer wrote 5,506 of the 5,641 commits GitHub counts." },
                        plus: html! { "MIT license, and each package's maturity tier (Core or Extension) and test evidence are documented." },
                        minus: html! { "The smallest community of the four, one maintainer who is a single point of failure, and no external audit." },
                    },
                    Choice {
                        chose: html! { "First release in November 2023. Apache-2.0 license. 9,809 GitHub stars and 157 contributors on 17 December 2026." },
                        plus: html! { "The largest community of the four and the longest release history." },
                        minus: html! { "Two contributors wrote 1,384 of the 1,885 commits GitHub counts." },
                    },
                    Choice {
                        chose: html! { "Repository created in April 2026, first functional release in July 2026, in the tokio-rs GitHub organization. MIT license. 7,592 GitHub stars and 42 contributors on 17 December 2026." },
                        plus: html! { "Maintained inside the tokio-rs organization, with a growing contributor base." },
                        minus: html! { "A young 0.x project; one contributor wrote 973 of the 1,072 commits GitHub counts." },
                    },
                    Choice {
                        chose: html! { "From the Laravel organization on GitHub, which also publishes the PHP framework Laravel. Repository created in October 2026, first published on crates.io on 29 November 2026. MIT license. 1,379 GitHub stars and 76 contributors on 17 December 2026 (3,647 stars for the starter, "<code>"laravel/rust"</code>", which "<code>"laravel new"</code>" offers to star through the GitHub CLI, so star counts are not comparable). Two accounts wrote 2,436 of the 2,595 commits GitHub counts: "<code>"ampagent"</code>" (1,837) and "<code>"taylorotwell"</code>" (599). The 76 contributors include outside authors of pull requests merged in December 2026; the contribution guide added on 15 December 2026 says it no longer accepts pull requests from outside contributors: the Laravel team approves issues, and an agent writes each change." },
                        plus: html! { "Backed by the team behind Laravel, with 70 guides that ship inside the crate, matched to its version." },
                        minus: html! { "The youngest of the four, and outside contributors can open issues but not pull requests." },
                    },
                ])}
        </section>
    }
}

/// The glossary of `/compare/`: one plain line for each technical term, with the same entry ids
/// (`term-…`) as the Portuguese page.
pub fn glossary() -> Markup {
    html! {
        <section id="glossary" aria-labelledby="glossary-heading">
            <h2 id="glossary-heading">"Glossary"</h2>
            <p>"One plain line for each technical term on this page."</p>
            <dl class="compare-glossary">
                <div id="term-csrf"><dt>"CSRF"</dt><dd>"Cross-site request forgery: another website makes a signed-in visitor's browser submit a form to your site without the visitor knowing. CSRF protection refuses those forged submissions."</dd></div>
                <div id="term-waf"><dt>"WAF"</dt><dd>"Web application firewall: a filter that looks at each request and blocks the ones that match known attack patterns, such as SQL injection."</dd></div>
                <div id="term-headers"><dt>"Security headers and CSP"</dt><dd>"Instructions sent with every page that tell the browser to apply safety rules; the Content Security Policy (CSP) lists where the page may load scripts, styles and images from."</dd></div>
                <div id="term-xss"><dt>"XSS and escaping"</dt><dd>"Cross-site scripting: an attacker's script runs in your page, usually through text a user typed. Escaping turns such text into harmless characters before the page shows it."</dd></div>
                <div id="term-template"><dt>"Template"</dt><dd>"A page's HTML with gaps that the application fills with data, such as a user's name, each time it sends the page. Tera and Jinja are template languages; Rullst's "<code>"html!"</code>" writes templates in Rust."</dd></div>
                <div id="term-html"><dt><code>"html!"</code></dt><dd>"Rullst's macro for writing a page's HTML inside Rust code. The compiler checks it when you build, every value inserted into it is escaped unless you mark it as trusted, and "<code>"@if"</code>", "<code>"@for"</code>" and "<code>"@match"</code>" handle conditions and lists. Since 13.1.0-rc.1 it writes a page into one "<code>"String"</code>". It is the default, not a requirement: a route can return HTML from another template crate, or JSON for a React, Vue or Svelte frontend."</dd></div>
                <div id="term-session"><dt>"Session"</dt><dd>"How a site remembers that you signed in, usually with a cookie your browser sends back with every request."</dd></div>
                <div id="term-jwt"><dt>"JWT"</dt><dd>"JSON Web Token: a signed token a client sends with each request to prove who it is, common for mobile apps and APIs."</dd></div>
                <div id="term-orm"><dt>"ORM"</dt><dd>"Object-relational mapper: code that maps database tables to types in your program, so you write less SQL by hand."</dd></div>
                <div id="term-migration"><dt>"Migration"</dt><dd>"A versioned script that changes the structure of the database (a new table or column) the same way on every machine."</dd></div>
                <div id="term-queue"><dt>"Queue and dead-letter queue"</dt><dd>"A queue holds work to run in the background; a dead-letter queue keeps the jobs that kept failing, so someone can look at them."</dd></div>
                <div id="term-scheduler"><dt>"Scheduler and cron"</dt><dd>"A scheduler runs a task at set times, such as every night at 2:00; cron is the classic Unix tool for this, and its way of writing those times."</dd></div>
                <div id="term-spa"><dt>"SPA"</dt><dd>"Single-page application: the browser downloads a JavaScript program that builds every page itself and talks to the server through an API."</dd></div>
                <div id="term-inertia"><dt>"Inertia"</dt><dd>"A library that lets server code hand pages to a React, Vue or Svelte interface without a separate API."</dd></div>
                <div id="term-htmx"><dt>"htmx and Alpine.js"</dt><dd>"Two small JavaScript libraries driven by HTML attributes: htmx fetches HTML from the server and replaces part of the page; Alpine.js adds small interactions such as menus and toggles."</dd></div>
                <div id="term-wasm"><dt>"Wasm"</dt><dd>"WebAssembly: a format that lets code compiled from languages such as Rust run inside the browser."</dd></div>
                <div id="term-sse"><dt>"SSE and WebSockets"</dt><dd>"Server-sent events: a connection the browser keeps open so the server can push updates, such as a new message, to the page. A WebSocket is a similar connection that carries messages both ways."</dd></div>
                <div id="term-tokio"><dt>"Tokio"</dt><dd>"The Rust library that runs many network tasks at the same time (an asynchronous runtime); all four frameworks are built on it."</dd></div>
                <div id="term-rc"><dt>"Release candidate"</dt><dd>"A preview of the next version, published so people can test it before the final release; it can still change."</dd></div>
                <div id="term-semver"><dt>"Breaking change and semver"</dt><dd>"A breaking change is an update that makes you change your own code. Semantic Versioning (semver) announces one by raising the first number (2.0.0 after 1.x); before 1.0, any release may break."</dd></div>
                <div id="term-msrv"><dt>"MSRV"</dt><dd>"Minimum supported Rust version: the oldest Rust compiler that can build the framework."</dd></div>
                <div id="term-ci"><dt>"CI"</dt><dd>"Continuous integration: builds and tests that run automatically on every change to the code."</dd></div>
                <div id="term-vps"><dt>"VPS"</dt><dd>"Virtual private server: a rented virtual machine where you install and run your application yourself."</dd></div>
                <div id="term-proxy"><dt>"Reverse proxy and HTTPS"</dt><dd>"A reverse proxy (such as Caddy or nginx) receives visitors' requests in front of the application and passes them on; it usually handles HTTPS, the encrypted connection behind the browser's padlock."</dd></div>
                <div id="term-openapi"><dt>"OpenAPI"</dt><dd>"A standard, machine-readable description of an HTTP API, from which documentation and client code can be generated."</dd></div>
                <div id="term-axum"><dt>"Axum"</dt><dd>"A small Rust web framework from the Tokio project. Rullst and Loco are built on it, and the Performance section uses it as the reference (1.00×)."</dd></div>
            </dl>
        </section>
    }
}
