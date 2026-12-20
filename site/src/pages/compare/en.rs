//! The English comparison page (`/compare/`): Rullst, Loco, Topcoat and Laravel for Rust topic by
//! topic.

use rullst::html;
use rullst::html::Markup;

use super::en_topics;
use crate::pages::blocks;
use crate::pages::{Context, Lang, made_with};

/// The English comparison page (`/compare/`): Rullst, Loco, Topcoat and Laravel for Rust topic by
/// topic.
pub fn page(cx: &Context, summary: Option<Markup>, results: Markup) -> Markup {
    html! {
        <!doctype html>
        <html lang="en">
            <head>
                <meta charset="utf-8" />
                <meta name="viewport" content="width=device-width, initial-scale=1" />
                <meta name="referrer" content="no-referrer" />
                <meta name="description" content="Rullst, Loco, Topcoat and Laravel for Rust side by side: rendering, data, authentication, jobs, mail, billing, admin, CLI, deployment, stability and maturity, with the version each fact was checked against." />
                <meta http-equiv="Content-Security-Policy" content="default-src 'self'; style-src 'self'; script-src 'none'; img-src 'self'; connect-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'" />
                <meta property="og:title" content="Rullst, Loco, Topcoat and Laravel for Rust compared" />
                <meta property="og:url" content="https://rullst.win/compare/" />
                <meta property="og:locale" content="en_US" />
                <meta property="og:locale:alternate" content="pt_BR" />
                <title>"Rullst, Loco, Topcoat and Laravel for Rust compared — Rullst"</title>
                {blocks::head_links("https://rullst.win/compare/", "https://rullst.win/compare/", "https://rullst.win/pt-br/comparar/", &cx.assets.css)}
            </head>
            <body>
                {blocks::static_nav(Lang::En, "/compare/", "/pt-br/comparar/", "/#performance")}
                <main id="main" class="shell section compare-page">
                    <p class="eyebrow"><span class="short-line" aria-hidden="true"></span>" Four Rust web frameworks. Checked facts."</p>
                    <h1>"Rullst, Loco, Topcoat and Laravel for Rust,"<br /><span class="accent-green">"what each one chose and what it costs."</span></h1>
                    <section id="in-one-minute" class="compare-minute" aria-labelledby="in-one-minute-heading">
                        <h2 id="in-one-minute-heading">"In one minute"</h2>
                        <ol>
                            <li>"Loco, Topcoat, Laravel for Rust and Rullst all build websites and web services in Rust. They differ in what is ready on day one and in how settled each one is."</li>
                            <li>"Every new Rullst project starts with its protections on: forged form submissions are refused, browsers receive safety headers, and once the site is live a filter blocks common attack patterns. None of the other three documents such a filter."</li>
                            <li>"Rullst also includes payments (Stripe, and Pix and credit card through InfinitePay), an admin screen where staff edit data, email sending and background jobs. Pages are built on the server in Rust, with no separate JavaScript project to maintain."</li>
                            <li>"What to weigh: one maintainer, a small community, no external security audit, and the fixes for ten security advisories of 17 December 2026 are only in a release candidate (a preview of the next version), 13.1.0-rc.1. The protections cost some speed on every request."</li>
                            <li>"Loco: a stable 1.x release and the largest community. Topcoat: browser interactivity written in Rust; early and experimental by its own README. Laravel for Rust: Laravel's conventions from the Laravel team; beta, and its default frontend needs Node.js."</li>
                        </ol>
                    </section>
                    <p class="compare-lede">"All four build web applications in Rust on "<a href="#term-tokio">"Tokio"</a>", and each one is the better fit for some projects. For every topic this page says in plain words what it is, then what each framework chose, the advantage of that choice and its cost. The choice comes from each project's own documentation; where a project does not document something, the page says so instead of guessing. The advantage and the cost are the author's reading of that choice, not a measurement."</p>
                    <p class="compare-checked" id="checked">"Checked on "<time datetime="2026-12-17">"17 December 2026"</time>" against Rullst "<code>"rullst 13.1.0-rc.1"</code>", Loco "<code>"loco-rs 1.4.0"</code>", Topcoat "<code>"topcoat 0.12.1"</code>" and Laravel for Rust "<code>"laravel-rust 0.4.0"</code>", the latest release of each that day (Rullst's latest stable release is 13.0.0). Laravel for Rust is a 0.x framework, first published on 29 November 2026; what this page says about it comes from its documentation, its README and its source at the 0.4.0 tag. Rullst's maintainer wrote this page. If a fact is wrong or out of date, please "<a href="https://github.com/Rullst/Rullst/issues">"open an issue"</a>"."</p>
                    <ul class="compare-jump" aria-label="Topics">
                        <li><a href="#fit">"Where each fits"</a></li><li><a href="#glance-caption">"At a glance"</a></li><li><a href="#topic-rendering">"Rendering"</a></li><li><a href="#topic-database">"Database"</a></li><li><a href="#topic-security">"Security"</a></li><li><a href="#topic-jobs">"Jobs"</a></li><li><a href="#topic-mail">"Mail"</a></li><li><a href="#topic-billing">"Payments"</a></li><li><a href="#topic-admin">"Admin"</a></li><li><a href="#topic-cli">"CLI"</a></li><li><a href="#topic-deployment">"Deployment"</a></li><li><a href="#topic-stability">"Stability"</a></li><li><a href="#topic-maturity">"Community"</a></li><li><a href="#benchmarks">"Performance"</a></li><li><a href="#not-covered">"Not covered"</a></li><li><a href="#ui-frameworks">"Leptos and Dioxus"</a></li><li><a href="#glossary">"Glossary"</a></li>
                    </ul>
                    <section id="fit" aria-labelledby="fit-heading">
                        <h2 id="fit-heading">"Where each one fits"</h2>
                        <p>"The cards say when each framework is the better choice, and the table after them sums up what the topics below document. Not documented means the project's documentation does not describe it; you can still add it yourself. Terms linked in the table lead to their plain explanation in the "<a href="#glossary">"glossary"</a>"."</p>
                        <ul class="compare-fit">
                            <li>
                                <h3>"Choose Rullst when"</h3>
                                <ul>
                                    <li>"you want CSRF protection and secure headers on from the first commit, a WAF that blocks suspicious requests in staging and production, and a generated test that verifies them;"</li>
                                    <li>"you charge customers through Stripe (signed webhooks and replay checks) or Pix and credit card through InfinitePay (each payment confirmed with InfinitePay);"</li>
                                    <li>"staff need an admin over your application's data (Nexus);"</li>
                                    <li>"you want SQLite, PostgreSQL or MySQL/MariaDB, and mail through Resend, SMTP, AWS SES or SendPulse (the last two tested offline only);"</li>
                                    <li>"you prefer staying in Rust without maintaining a separate Node.js/npm client build: server-rendered pages with "<a href="#term-html"><code>"html!"</code></a>" (escaped by default to help prevent script injection) and htmx plus the CSP build of Alpine.js already wired."</li>
                                </ul>
                                <p>"Keep in mind: Rullst 13.0.0 was published in December 2026 (the project itself in May 2026) by its sole maintainer, it has had no external audit, ten "<a href="https://github.com/Rullst/Rullst/security/advisories">"security advisories"</a>" published on 17 December 2026 are fixed only in the 13.1.0-rc.1 release candidate, and every request pays for those security layers (see "<a href="#benchmarks">"Performance"</a>")."</p>
                            </li>
                            <li>
                                <h3>"Choose Loco when"</h3>
                                <ul>
                                    <li>"you need a stable 1.x release today;"</li>
                                    <li>"you want Rails-style conventions and generators for models, scaffolds, workers and deployment files;"</li>
                                    <li>"you prefer Sea-ORM, or JWT authentication for API clients;"</li>
                                    <li>"you want job queues on PostgreSQL as well as Redis or SQLite, and the largest community of the four."</li>
                                </ul>
                                <p>"Keep in mind: payments and an admin UI are not part of its documentation, its secure headers stay off until you enable them, and its CSRF protection is on only in the server-rendered starter."</p>
                            </li>
                            <li>
                                <h3>"Choose Topcoat when"</h3>
                                <ul>
                                    <li>"you want browser behaviour written in Rust: its "<code>"$(...)"</code>" expressions run in the browser as generated JavaScript, with no "<a href="#term-wasm">"Wasm"</a>" bundle and no client build step;"</li>
                                    <li>"you want strict session cookies and a cross-origin check on by default, or OpenAPI generation for your API;"</li>
                                    <li>"you want a small framework maintained in the tokio-rs organization."</li>
                                </ul>
                                <p>"Keep in mind: its README calls it early-stage and experimental; authentication and background jobs are on its roadmap, and so are its deployment docs."</p>
                            </li>
                            <li>
                                <h3>"Choose Laravel for Rust when"</h3>
                                <ul>
                                    <li>"you know Laravel's conventions and want them in Rust: guards and policies, mailables, queues, notifications and broadcasting, with models checked at compile time;"</li>
                                    <li>"you want an Inertia interface in React, Vue or Svelte without writing a separate JSON API;"</li>
                                    <li>"you want queues on a database, Redis, Amazon SQS or a managed service, with a scheduler and durable workflows;"</li>
                                    <li>"you want a managed host from the same team (Laravel Cloud)."</li>
                                </ul>
                                <p>"Keep in mind: its documentation calls it beta, and it has been on crates.io since 29 November 2026; the default frontend needs Node.js; SMTP, payments and an admin UI are not part of its documentation, and you write the sign-in pages (a starter kit that has them is pinned to 0.1)."</p>
                            </li>
                        </ul>
                        <p class="compare-glance-caption" id="glance-caption">"At a glance: what each framework documents, checked on 17 December 2026."</p>
                        <div class="compare-glance" role="region" aria-labelledby="glance-caption" tabindex="0">
                            <table aria-labelledby="glance-caption">
                                <thead><tr><th scope="col">"You need"</th><th scope="col">"Rullst"</th><th scope="col">"Loco"</th><th scope="col">"Topcoat"</th><th scope="col">"Laravel for Rust"</th></tr></thead>
                                <tbody>
                                    <tr><th scope="row"><a href="#term-csrf">"CSRF"</a>" protection"</th><td>"On in every generated starter"</td><td>"Off by default; on in its server-rendered starter since 1.4.0"</td><td>"An origin check, on by default; CSRF tokens are not documented"</td><td>"On by default for browser routes: an origin check, otherwise a session token"</td></tr>
                                    <tr><th scope="row"><a href="#term-headers">"Secure headers"</a></th><td>"On in every generated starter"</td><td>"Available, off by default"</td><td>"Not documented"</td><td>"Two on by default ("<code>"X-Frame-Options"</code>", "<code>"X-Content-Type-Options"</code>")"</td></tr>
                                    <tr><th scope="row">"Filter for hostile requests ("<a href="#term-waf">"WAF"</a>")"</th><td>"On: refuses them in staging and production, only logs them in development, off in tests"</td><td>"Not documented"</td><td>"Not documented"</td><td>"Not documented"</td></tr>
                                    <tr><th scope="row">"User accounts and passwords"</th><td>"Argon2 and encrypted "<a href="#term-session">"sessions"</a>"; opt-in passkeys and OAuth2/OIDC"</td><td><a href="#term-jwt">"JWT"</a>" and Argon2id; every app generated with a database has registration, login, email verification, password reset and magic links (as API endpoints); opt-in sessions and OAuth2"</td><td>"Sessions with storage you provide; authentication is on its roadmap, password hashing is not documented"</td><td>"Sessions and bcrypt, password resets, email verification; social login with Google, GitHub and Microsoft; you write the sign-in pages (a starter kit pinned to 0.1 has them)"</td></tr>
                                    <tr><th scope="row">"Payments and their webhooks"</th><td>"Stripe (signed webhooks, replay checks) and InfinitePay for Pix and credit card (each notification confirmed with InfinitePay)"</td><td>"Not documented; a signed-webhook extractor since 1.4.0"</td><td>"Not documented"</td><td>"Not documented"</td></tr>
                                    <tr><th scope="row">"Admin for your data"</th><td>"Generated for the models you register (Nexus)"</td><td>"Not documented"</td><td>"Not built in (an admin demo app exists)"</td><td>"Not documented"</td></tr>
                                    <tr><th scope="row">"Background jobs"</th><td>"In-process, SQLite or Redis "<a href="#term-queue">"queues"</a>" and a "<a href="#term-scheduler">"cron scheduler"</a>"; retries and dead-letter queues in rullst-messaging"</td><td>"In-process, Redis, PostgreSQL or SQLite, with a scheduler"</td><td>"On its roadmap"</td><td>"Database, Redis, Amazon SQS or Laravel Cloud queues, with a scheduler and durable workflows"</td></tr>
                                    <tr><th scope="row">"Mail services"</th><td>"Resend, AWS SES, SendPulse, SMTP (AWS SES and SendPulse tested offline only)"</td><td>"SMTP"</td><td>"SMTP"</td><td>"Resend, Amazon SES (no SMTP transport included)"</td></tr>
                                    <tr><th scope="row">"Databases"</th><td>"SQLite, PostgreSQL, MySQL/MariaDB"</td><td>"SQLite, PostgreSQL"</td><td>"SQLite, through Toasty (Toasty itself also supports PostgreSQL, MySQL and DynamoDB)"</td><td>"PostgreSQL, MySQL/MariaDB, SQLite"</td></tr>
                                    <tr><th scope="row">"Browser behaviour written in Rust"</th><td>"No: "<a href="#term-htmx">"htmx and Alpine.js"</a></td><td>"No: Tera "<a href="#term-template">"templates"</a>", or a React "<a href="#term-spa">"SPA"</a></td><td>"Yes: "<code>"$(...)"</code>" expressions become JavaScript"</td><td>"No: "<a href="#term-inertia">"Inertia"</a>" with React (or Vue or Svelte), or Jinja templates"</td></tr>
                                    <tr><th scope="row">"Real-time updates"</th><td><a href="#term-sse">"Server-sent events"</a>" and WebSockets; broadcasts stay within one process"</td><td>"Turbo Streams over server-sent events within one process (since 1.4.0); no built-in WebSocket layer"</td><td><code>"live!"</code>" page regions, updated over the response or a WebSocket; server-sent event and WebSocket routes; Datastar over server-sent events"</td><td>"WebSockets through Reverb: a local server for development, Laravel Cloud's managed Reverb in production"</td></tr>
                                    <tr><th scope="row">"Stable release"</th><td>"13.0.0 since 4 December 2026, but ten security advisories of 17 December 2026 are fixed only in 13.1.0-rc.1, a "<a href="#term-rc">"release candidate"</a>" (a preview of the next version, published for testing before the final release); it is the version to install"</td><td>"Yes: 1.x since July 2026"</td><td>"No: 0.x, which its README calls experimental"</td><td>"No: 0.x, which its documentation calls beta"</td></tr>
                                    <tr><th scope="row">"Community"</th><td>"The smallest of the four; one maintainer"</td><td>"The largest of the four"</td><td>"Growing, in the tokio-rs organization"</td><td>"New: 0.x since 29 November 2026, from the Laravel organization"</td></tr>
                                </tbody>
                            </table>
                        </div>
                    </section>
                    {en_topics::topics()}
                    <section id="benchmarks" aria-labelledby="benchmarks-heading">
                        <h2 id="benchmarks-heading">"Performance"</h2>
                        {summary}
                        <p>"These numbers are not written by hand. The benchmark measures each new Rullst release once, and each daily build of this site inserts its latest results from the "<a href="/Benchmarks/">"Rullst/Benchmarks"</a>" suite for the four frameworks, Actix Web, Gin and the frameworks of other languages it measures (Phoenix, ASP.NET Core, Spring Boot, Ruby on Rails, Laravel, Django, FastAPI, NestJS and Fastify), plus a minimal Rullst configuration. Rullst's maintainer also maintains that benchmark and wrote every implementation in it, in each framework's documented production setup; read each score with that in mind. Its results page says whether these results pass the benchmark's own publication gate. The results below give the date of the run and, in each row, the version it measured, which can be older than the versions the topics above were checked against; the next run measures the newer releases."</p>
                        <div class="benchmark-howto">
                            <h3>"How to read these numbers"</h3>
                            <ul>
                                <li><strong>"1.00× is Axum."</strong>" Every score divides a framework's result by the result of "<a href="#term-axum">"Axum"</a>", a small Rust framework used as the reference, measured on the same machine in alternating rounds. 0.50× is half of Axum's result and 2.00× twice. Higher is better in every score: for memory and start-up time the ratio is turned around, so a higher score means less RAM or a faster start. Axum is a bare, very fast Rust engine, with no ORM, no sessions and no security layers."</li>
                                <li><strong>"Ties and ±."</strong>" The machines are shared cloud machines, so results vary from run to run. \"±6%\" next to a score is the tie margin: two scores closer than that are reported as tied, because this run cannot show that the difference is real (it does not show that they are equal either). Scores that close share a range of positions, such as \"3–7\": those implementations are in positions 3 to 7 in no particular order."</li>
                                <li><strong>"The categories answer different questions."</strong>" Hello world: what a framework costs per request when the page is trivial. Database: how it reads, writes and renders rows. Application: how it handles small requests shaped like an application's (path or query input, JSON or form validation, one write, a form with CSRF protection, a signed-in user). Memory: how much RAM it needs under load. Startup: how fast it starts. Stability (pass or fail): whether it keeps working under heavier load."</li>
                                <li><strong>"A note on databases."</strong>" Hello world shows a framework's own cost per request, which matters when one server answers many requests; Database and Application add the reading, writing and checking that most pages also do. Read the categories together. How much the database, rather than the framework, sets the pace of a given application depends on its queries and where its database runs, which this benchmark does not measure."</li>
                                <li><strong>"The overall score is a summary."</strong>" It combines the five category scores, with Hello world, Database and Application counted twice and Memory and Startup once, for quick reading. The categories are the real result: other weights change the order, as the full results show."</li>
                                <li><strong>"Rullst appears twice."</strong>" \"Rullst\" is the application that "<code>"cargo rullst new"</code>" generates, with "<code>"Server"</code>"'s production stack on: the WAF, CSRF protection, secure cookies and secure headers (its access log, also on by default, is off in the benchmark, as per-request logging is for every implementation); it is the Rullst with a position. \"Rullst (minimal)\" is the same router, ORM and "<code>"html!"</code>" templates served by Axum's own server, without "<code>"Server"</code>", like the Axum app; it is a diagnostic, with scores and without a position. The two are the same application except for "<code>"Server"</code>" and the middleware it adds, so the gap between the two rows is what that stack, "<code>"Server"</code>" itself included, cost on the benchmark's servers; how it splits between its parts was not measured, and where \"Rullst (minimal)\" is itself behind Axum, the stack does not account for the whole gap."</li>
                                <li><strong>"Database pools differ."</strong>" Since 13.0.0-rc.1, Rullst's pool pings a PostgreSQL connection before handing it out only when it has been idle for at least 500 ms. The Axum reference, Actix Web and Loco ping on every acquisition (SQLx's default, which SeaORM 2.0.4 under Loco keeps). Laravel for Rust's documentation gives its pool size and timeouts but does not say whether it checks a connection before handing it out. Each Database and Application score includes its pool setting; the full results give the scores of Axum with the ping switched off ("<a href="/Benchmarks/diagnostics/#pool">"database-layer defaults"</a>")."</li>
                            </ul>
                        </div>
                        <div class="benchmark-results" data-benchmark-results>
                            {results}
                        </div>
                    </section>
                    <section id="not-covered" aria-labelledby="not-covered-heading">
                        <h2 id="not-covered-heading">"What this page leaves out"</h2>
                        <p>"The eleven topics and the table leave out features some of the frameworks document at these versions. Laravel for Rust documents a cache, full-text search, feature flags, S3-compatible file storage, general rate limiting and mail failover; Loco documents S3, Azure and Google Cloud storage, a cache and, since 1.4.0, an "<code>"OutboundGuard"</code>" that refuses outbound requests to private addresses; Topcoat documents localization with Fluent translation files, server functions the browser can call, and Tailwind CSS without Node.js. Rullst's other packages (AI, IoT, privacy, labs and supervision) are listed on the home page."</p>
                    </section>
                    <section id="ui-frameworks" aria-labelledby="ui-frameworks-heading">
                        <h2 id="ui-frameworks-heading">"Why not Leptos or Dioxus?"</h2>
                        <p class="compare-checked" id="checked-ui">"Checked on "<time datetime="2026-11-27">"27 November 2026"</time>" against Leptos "<code>"leptos 0.8.23"</code>" and Dioxus "<code>"dioxus 0.7.10"</code>", their latest stable releases that day."</p>
                        <p>"Leptos and Dioxus are full-stack in a different sense: they are UI frameworks. The same Rust components can render HTML on the server and then run in the browser as WebAssembly, which hydrates that HTML, and server functions let the browser call Rust code that runs only on the server. Dioxus also targets desktop and mobile."</p>
                        <p>"As UI frameworks, neither ships an ORM, migrations or authentication, and neither documents mail, background jobs or an admin panel. The Leptos book says Leptos itself provides neither the HTTP server nor the database; the Dioxus documentation says Dioxus does not provide a built-in way of managing authentication, and its database tutorial uses "<code>"rusqlite"</code>" and names SQLx and SeaORM among the alternatives. Applications assemble these parts from other crates: the Leptos authentication example and the Dioxus authentication guide both use "<code>"axum_session_auth"</code>" with SQLx."</p>
                        <p>"They are not in the Performance section because it measures equivalent applications serving HTTP requests. The server side of a Leptos application runs on Actix Web or Axum through Leptos's integrations, and Dioxus Fullstack is built on Axum, which is already the benchmark's baseline; an equivalent application would also need its ORM and authentication assembled by hand. The approaches are complementary: a Leptos or Dioxus interface can call a Rullst HTTP API."</p>
                    </section>
                    {en_topics::glossary()}
                    <section id="sources" aria-labelledby="sources-heading">
                        <h2 id="sources-heading">"Sources"</h2>
                        <ul>
                            <li>"Rullst: "<a href="https://github.com/Rullst/Rullst#integrations">"README integrations"</a>", "<a href="/Rullst/book/maturity.html">"maturity tiers"</a>", "<a href="/Rullst/book/compatibility-policy.html#supported-release-window">"supported release window"</a>", "<a href="/Rullst/book/database-support.html">"database support"</a>", "<a href="https://crates.io/crates/rullst">"crates.io"</a>", "<a href="/Rullst/book/security-layers.html">"security layers"</a>", "<a href="/Rullst/book/capability-ledger.html">"capability status"</a>" (server-sent events and WebSockets) and "<a href="/Rullst/book/scope-and-limits.html#external-accounts-and-providers">"scope and limits"</a>"."</li>
                            <li>"Loco: "<a href="https://loco.rs/docs/">"documentation"</a>", "<a href="https://github.com/loco-rs/loco/tree/34fe822243e8dff5420ac1afdde893e165e99b64">"repository at the 1.4.0 release commit"</a>" (1.4.0 has no Git tag), its "<a href="https://github.com/loco-rs/loco/blob/34fe822243e8dff5420ac1afdde893e165e99b64/CHANGELOG.md">"changelog"</a>", "<a href="https://crates.io/crates/loco-rs">"crates.io"</a>", the "<a href="https://loco.rs/docs/reference/middleware/">"middleware reference"</a>", "<a href="https://loco.rs/docs/how-to/forgery-protection/">"forgery protection"</a>", "<a href="https://loco.rs/docs/how-to/verify-webhooks/">"signed webhooks"</a>", "<a href="https://loco.rs/docs/how-to/jwt-auth/">"JWT authentication"</a>", the "<a href="https://loco.rs/docs/tutorials/saas-with-auth/">"authentication tutorial"</a>", "<a href="https://loco.rs/docs/how-to/live-updates/">"live page updates"</a>", "<a href="https://loco.rs/docs/how-to/websockets/">"WebSockets"</a>" and the "<a href="https://github.com/loco-rs/loco/blob/34fe822243e8dff5420ac1afdde893e165e99b64/Cargo.toml">"1.4.0 feature flags"</a>"."</li>
                            <li>"Topcoat: "<a href="https://github.com/tokio-rs/topcoat/tree/v0.12.1">"repository at v0.12.1"</a>" (README, "<code>"docs/"</code>", changelog), "<a href="https://docs.rs/topcoat/0.12.1">"docs.rs"</a>", "<a href="https://crates.io/crates/topcoat">"crates.io"</a>", the "<a href="https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/session.md">"session guide"</a>", "<a href="https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/mail.md">"mail guide"</a>", "<a href="https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/view/live.md">"live regions"</a>", "<a href="https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/datastar.md">"Datastar"</a>" and "<a href="https://github.com/tokio-rs/topcoat/blob/v0.12.1/docs/l10n.md">"localization"</a>" guides, the "<a href="https://github.com/tokio-rs/topcoat/tree/v0.12.1/examples/sse">"server-sent events"</a>" and "<a href="https://github.com/tokio-rs/topcoat/tree/v0.12.1/examples/websocket">"WebSocket"</a>" examples, and "<a href="https://github.com/tokio-rs/toasty/tree/toasty-v0.11.0">"Toasty 0.11"</a>", the version it uses."</li>
                            <li>"Laravel for Rust: "<a href="https://laravel.com/rust/docs">"documentation"</a>", "<a href="https://github.com/laravel/rust-framework/tree/v0.4.0">"repository at v0.4.0"</a>" (README, "<code>"docs/"</code>", changelog, "<a href="https://github.com/laravel/rust-framework/blob/v0.4.0/CONTRIBUTING.md">"contribution guide"</a>"), "<a href="https://docs.rs/laravel-rust/0.4.0">"docs.rs"</a>", "<a href="https://crates.io/crates/laravel-rust">"crates.io"</a>", the "<a href="https://laravel.com/rust/docs/middleware">"middleware"</a>", "<a href="https://laravel.com/rust/docs/csrf">"CSRF"</a>", "<a href="https://laravel.com/rust/docs/authentication">"authentication"</a>", "<a href="https://laravel.com/rust/docs/queues">"queues"</a>", "<a href="https://laravel.com/rust/docs/mail">"mail"</a>", "<a href="https://laravel.com/rust/docs/broadcasting">"broadcasting"</a>", "<a href="https://laravel.com/rust/docs/websockets">"WebSockets"</a>" and "<a href="https://laravel.com/rust/docs/deployment">"deployment"</a>" guides."</li>
                            <li>"Leptos: "<a href="https://book.leptos.dev/">"the Leptos book"</a>" ("<a href="https://book.leptos.dev/ssr/22_life_cycle.html">"the life of a page load"</a>", "<a href="https://book.leptos.dev/server/25_server_functions.html">"server functions"</a>", "<a href="https://book.leptos.dev/server/26_extractors.html">"extractors"</a>"), "<a href="https://github.com/leptos-rs/leptos/tree/v0.8.23/projects/session_auth_axum">"authentication example at v0.8.23"</a>", "<a href="https://crates.io/crates/leptos">"crates.io"</a>"."</li>
                            <li>"Dioxus: "<a href="https://dioxuslabs.com/learn/0.7/">"documentation for 0.7"</a>" ("<a href="https://dioxuslabs.com/learn/0.7/guides/platforms/web/">"web"</a>", "<a href="https://dioxuslabs.com/learn/0.7/essentials/fullstack/axum/">"router and state"</a>", "<a href="https://dioxuslabs.com/learn/0.7/essentials/fullstack/authentication/">"authentication"</a>", "<a href="https://dioxuslabs.com/learn/0.7/tutorial/databases/">"databases"</a>"), "<a href="https://crates.io/crates/dioxus">"crates.io"</a>"."</li>
                        </ul>
                    </section>
                </main>
                {made_with::page_footer(cx, Lang::En, "/compare/", ("/", "Rullst home"), "Contact the team")}
            </body>
        </html>
    }
}
