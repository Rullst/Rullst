# What is new in v13

This page lists the main changes of the v13 line since 12.x, and what v13
removed. It moved here from the repository README in December 2026, unchanged.
The [changelog](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md)
and the [v13 adoption guide](migration-v13.md) list every change.

## New since 12.x

- **Three starters and complete examples:** `cargo rullst new` offers Blank,
  API and SaaS through a wizard that previews the files and commands before
  writing anything (`--dry-run` without prompts) and initializes a Git
  repository (`--vcs none` skips it). The LMS and blog applications are in
  [`examples/`](https://github.com/Rullst/Rullst/tree/main/examples) to copy
  from.
- **A friendlier CLI:** `cargo rullst tour` (a guided walkthrough of the main
  commands), a searchable command list on the `cargo rullst` home screen, live
  request metrics in `cargo rullst dash`, toolchain, project, database,
  migration and disk checks with fixes in `cargo rullst doctor`,
  `cargo rullst completions <shell>`, and `cargo rullst add <capability>` to
  enable mail, auth, AI, Nexus or Studio in an existing project.
- **One deployment path:** `cargo rullst deploy` writes a Dockerfile,
  `compose.yaml` and `Caddyfile` for any Linux VM with Docker or Podman. CI
  builds and starts them with both engines for the Blank and SaaS starters on
  SQLite, on an x86_64 Ubuntu runner; Arm machines and PostgreSQL/MySQL
  deployments are not tested. The guides for Hetzner Cloud, DigitalOcean,
  Oracle Cloud and Google Cloud were written from the providers'
  documentation, not followed end to end on real accounts
  ([guide](vm-deployment.md)).
- **Security evidence report:** `cargo rullst audit --report` writes a
  Markdown, HTML or JSON report mapped to OWASP ASVS 5.0 Level 1, with a
  personal-data inventory and accessibility checks — evidence for a reviewer,
  not a certification ([guide](security-report.md)).
- **Resource figures:** `cargo rullst footprint` reports
  measured binary and image size, idle memory, dependency count, CPU time and
  bytes per request, and a page's weight on a first and a repeat visit (on
  Linux, macOS and Windows), each with its method, and a carbon figure only as
  a labelled SCI estimate from your own inputs: a measurement and an estimate,
  not a certification or an environmental claim ([guide](footprint.md)).
- **For AI assistants:** every `--json` output follows one contract with a
  `schema` id, the site publishes `llms.txt` and `llms-full.txt`, and the
  development error page gives your own assistant a ready prompt.
- **Faster development builds:** generated projects get a development profile
  that shortened their first build by 15 to 19 % and a rebuild after an edit by
  about half on the measuring machine, and they no longer compile SQLx's
  macros, which took another 15 % (Blank) and 10 % (SaaS) off the first build
  ([build times](build-times.md)).
- **A stable 13.x API:** each crate's documented API is recorded and checked
  in CI, and the compatibility policy names the third-party crates the API
  exposes and the intended 13.x support window
  ([compatibility policy](compatibility-policy.md)).
- **One TLS provider:** aws-lc-rs is the rustls crypto provider for every TLS
  connection Rullst makes, with the post-quantum hybrid `X25519MLKEM768` key
  exchange among its default groups (no post-quantum signatures); ring remains
  only for primitives such as HMAC and digests
  ([cryptography providers](security-architecture.md#cryptography-providers)).
- **Progressive web apps:** `cargo rullst make:pwa` (manifest, service worker,
  offline page), a Google Play Trusted Web Activity configuration and a
  Microsoft Store guide ([guide](tutorials/43-progressive-web-apps.md)).
- **Frontend tools, opt-in:** `rullst::assets::url("app.css")` links static
  files under a content-hashed name served `immutable`; `cargo rullst add
  tailwind` sets up Tailwind CSS v4 through its pinned, checksum-verified
  standalone CLI (no Node.js) in `dev`, `build` and the Dockerfile; `cargo
  rullst add alpine` vendors Alpine.js's CSP build for client-only state under
  the strict CSP; `cargo rullst ui add` copies accessible `html!` components
  (button, form fields, table, dialog, menu, tabs, toasts and more) styled
  with Tailwind into `src/ui/` ([guide](frontend.md)).
- **Studio production monitoring:** a read-only monitoring endpoint, and a
  standalone Studio for remote projects with a project switcher, history and
  alerts ([guide](production-monitoring.md)).
- **OAuth login:** a login challenge store and `cargo rullst make:oauth` for
  Google, GitHub, Microsoft and Apple.
- **Two-step verification:** `cargo rullst make:mfa` adds authenticator-app
  setup pages with a QR code, a second sign-in step after the password and
  provider sign-ins, and a reset command; it and `make:oauth`/`make:privacy`
  also work with an application's own sign-in through a small
  [authentication contract](cli_reference.md#authentication-contract).
- **i18n:** translations, CLDR plural rules and number, currency and date
  formatting.
- **Typed transactions:** `Orm::transaction` returns the error of its closure.
- **Minimal default features:** `rullst` and `rullst-orm` compile no database
  code until you select a profile.
- **Views and data:** `html!` returns `Markup` and has `@if`, `@for` and
  `@match`; `#[derive(Orm)]` also implements `FromRow`; dirty-tracking
  `save()`; `Schema` constraints and date/time columns; revocable sessions;
  multipart uploads.
- **Nexus AI is opt-in:** the admin's AI assistant is the `nexus-ai` feature,
  so Nexus builds without `rullst-ai` unless you choose it.
- **Assisted upgrades:** `cargo rullst upgrade` reports v12 → v13 source
  findings at `file:line` and applies per-release rules.
- **Opt-in features:** email login, scoped API tokens, active-session
  management with remote logout, private S3/R2 storage with resumable uploads,
  durable outgoing webhooks and recurring publications, Redis Streams
  messaging and distributed tracing are behind their own features. They have
  their package's tier and its 13.x stability promise; each guide states what
  is tested and what is not (S3/R2 storage and Redis Streams, for example, run
  in CI against local containers, not against a hosted service).

## What v13 removed from 12.x

- The Omni Tauri shells (`make:omni`, `omni`) and `offline-sync`: use a PWA.
- `rullst-capital` providers other than Stripe and InfinitePay, payouts and
  NFS-e: use those or an application-owned adapter on
  the provider traits.
- `rullst-mail` providers other than Resend, AWS SES, SendPulse and SMTP: write
  a `MailDriver` in your application.
- The `orm-polyglot` and `polyglot` features, which enabled every storage
  adapter at once: name the adapters you use.
- The MongoDB, DuckDB and Qdrant adapters of `rullst-orm` (`orm-mongodb`,
  `orm-duckdb`, `orm-qdrant`): use the official client as the
  [recipes](recipes/index.md) show.
- The CLI's Foundry (`foundry:init`, `foundry:deploy`), Nix (`nixify`,
  `new --nix`), Buildah (`generate:buildah`, `new --buildah`) and gRPC
  (`make:grpc`) generators: files they wrote stay yours, and the
  [Advanced deployment](advanced-deployment.md)
  page shows Nix, Buildah, Podman Quadlet and Kubernetes setups.
- The Fly.io, Render and Railway targets of `cargo rullst deploy`: it writes
  the Dockerfile, `compose.yaml` and `Caddyfile` for a Linux VM; existing
  provider files keep working with the provider's own CLI.
- The self-updater's download and binary replacement (`update check`,
  `update verify`, `update stage`, `update install`): install a newer CLI with
  `cargo install cargo-rullst --locked --force` (or `--version =<version>`
  for a specific release), which a daily notice prints.
- The LMS, Blog, Portfolio and ERP starters of `cargo rullst new`: LMS and
  Blog are applications in [`examples/`](https://github.com/Rullst/Rullst/tree/main/examples);
  the Portfolio and ERP examples were removed in 13.0.0-alpha.5, and the blog
  example shows the same CRUD with Nexus.
- WebAssembly islands (`#[island]`, `make:island`, `build:client`): the
  default CSP does not allow browsers to compile WebAssembly. Use htmx and
  native HTML.
- The typed browser RPC (its attribute, the `rpc` module, the versioned
  client envelope and its `wasm32` caller): it existed so islands could call
  the server. Use an ordinary route registered with `routes!`, returning an
  HTML fragment for htmx or JSON for Alpine.
- The unused `rullst_core::frontend` response wrappers (`HtmlAdapter`,
  `PicoAdapter`, `LiveViewAdapter`, `WasmIslandAdapter` and the rest): return
  `Markup` or `Html` from the handler.
- Live components (`LiveComponent`, `#[live_component]`, `make:live`,
  `rullst::live::recovery`): use htmx with `rullst::realtime::RealtimeSse`
  (Server-Sent Events) or `rullst::ws` WebSockets.
- The Turso variant of `make:billing`: billing is generated for SQLx projects
  only.

The [v13 adoption guide](migration-v13.md)
gives each change its replacement, and `cargo rullst upgrade --dry-run`
reports the ones your application uses.

See also the [v13 roadmap](https://github.com/Rullst/Rullst/blob/main/ROADMAP.md),
the [compatibility policy](compatibility-policy.md) and the
[v12 release record](v12.md).
