# Rullst Studio 📊

> [!IMPORTANT]
> This page describes Rullst v13 (`13.1.0-rc.2`). The v12 line (`rullst-studio@12`) reached end of life on
> 16 October 2026; see the [release record](../v12.md). Use a path dependency only for checkout-local
> review.

`rullst-studio` is the built-in, local-first administration and monitoring
dashboard for Rullst. It exposes bounded database, queue, cache and telemetry
views from the sources explicitly supplied by the application.

## ✨ Features

- **Database inspector:** Read and filter configured SQLx tables, edit bounded
  primitive non-key values, delete one complete-primary-key-selected row with
  exact confirmation, and inspect a live ER diagram. Tables whose key includes
  a column outside the ASCII identifier boundary stay read-only, and each write
  commits only when exactly one row changed. Views show 25 rows, cut cell text
  to 256 characters in the database and accept search terms up to 256 bytes. SQLite, PostgreSQL, MySQL and
  MariaDB run executable mutation contracts; PostgreSQL runs under both the
  default `sqlx::Any` build and `strict-postgres`.
- **API reference:** Render the operations of an `OpenApi` document explicitly
  supplied by the application at `/studio/api` (server-side, no script or
  remote asset) and serve the document at `/studio/api/openapi.json`; Studio
  does not infer arbitrary Axum routes or send requests for you.
- **Worker queue monitoring:** Inspect up to 50 records exposed by a supplied
  Rullst queue and request retries. Records come from the bounded v13
  `list_job_previews` projection: at most 2 KiB of each payload and error
  leaves the SQLite or Redis store, and previews cut there are marked `…`.
  SQLite removes successful jobs, so the view is not durable completion
  history.
- **Safe configuration view:** Environment values are deny-by-default redacted;
  typed runtime configuration is projected without URLs, paths, or secrets.
- **Feature flags manager:** Toggle database-backed flags and immediately
  invalidate already-warm `DbFeatureDriver` caches in the same process. Studio
  never creates the `rullst_feature_flags` table; a missing table is reported
  with the schema to add in a migration.
- **Distributed diagnostics:** Visualize in-process sources plus bounded,
  attribute-free v1 spans from a separately mounted HMAC-authenticated push
  endpoint. Slow-query and repeated-label findings are heuristics; no SQL text,
  bindings, attributes, headers, bodies or error details are accepted.
- **Cache inspector:** An explicitly supplied memory or Redis `Cache` exposes
  bounded metadata and individual invalidation through opaque process-bound
  tokens. Values, exact keys and bulk flush remain unavailable in the UI.
- **Read-only SQL assistant (`/studio/sql`, added in 13.1):** Drafts one
  `SELECT` / `WITH ... SELECT` query from natural language when the optional
  `ai` feature (`studio-ai` on `rullst`) is enabled and an `AiClient` is
  supplied via `Studio::with_ai_client`, or screens SQL the developer typed.
  Drafting sends only bounded table and column names, never row values.
  Studio shows the screened statement with a 10-minute process-bound HMAC
  approval token and runs it only after explicit approval, read-only in the
  database itself, showing at most 200 rows and waiting 5 seconds. See
  [what `/studio/sql` enforces](#what-studiosql-enforces) for the two layers
  and their limits.
- **Local-first security:** The supported launcher binds to loopback, verifies
  the direct peer and local `Host` authority on every request, and requires a
  same-origin `Origin` header for mutations. These checks trust the TCP peer
  address: requests with a forwarding header or over HTTP/1.0 are refused, but
  a forwarder on the same machine that sends neither makes every client it
  forwards look local.
- **Self-contained interface:** Compiled CSS and the bounded request-stream
  client are served from the Studio router itself. The core operator pages do
  not require Google Fonts, HTMX, Mermaid, a browser-side CSS compiler, or a
  third-party CDN.

## 🚀 Quickstart

Install `rullst-studio`:
`cargo add rullst-studio`.

### Launching the Studio

The supported mode is a standalone debug server. `run_studio` and
`Studio::into_router(LocalStudioAccess::loopback_only())` reject release builds
and requests whose direct peer is not verified as loopback. Servers composing
the router manually must preserve Axum `ConnectInfo<SocketAddr>`. The access
capability also rejects DNS-rebinding-style non-local `Host` values,
cross-origin requests, and unsafe requests without an `Origin` header.
Responses use `Referrer-Policy: same-origin`, so browsers send the real origin
on Studio's own form posts. `Origin: null` passes only together with
`Sec-Fetch-Site: same-origin`, as browsers send it when a host layer imposes
`no-referrer`; a bare `null` origin or a same-site document on another local
port is rejected.

The loopback check trusts the TCP peer address and the `Host` header, and the
`Origin` check stops browsers, not other clients. It refuses a request that
carries one of the forwarding headers `Forwarded`, `X-Forwarded-For`,
`X-Forwarded-Host`, `X-Forwarded-Proto`, `X-Forwarded-Server`, `X-Real-IP`,
`Via`, `CF-Connecting-IP` or `True-Client-IP` (other names, such as
`X-Forwarded-Port`, `X-Forwarded-Prefix` or `X-Client-IP`, are not checked) or
arrives over HTTP/1.0, which is what
nginx's default `proxy_pass` sends, and a request whose application runs as
staging or production. A forwarder on the same machine that adds no forwarding
header and speaks HTTP/1.1, such as an SSH or container port forward, a TCP
tunnel, or nginx with `proxy_http_version 1.1` and no forwarding headers, still
makes every client it forwards look local. Never put a forwarder in front of
local Studio.
Database, queue, cache and feature-flag writes also require a crate-private
marker that only this capability installs, so raw subrouters mounted elsewhere
return `403` for them.

### Remote projects (added in 13.0.0-alpha.3)

The `rullst-studio` binary (`cargo install rullst-studio --no-default-features --features remote --locked`, then
`rullst-studio [--port PORT]`, or `cargo rullst studio --remote`; library
users enable the non-default `remote` feature; `--no-default-features` skips the
local Studio's `local` feature, which every driver profile enables, so since
13.0.0-alpha.5 the binary builds no ORM, database driver, Capital or Security
crate, only the SQLite store of its own history) serves
Studio on `127.0.0.1:5556` without an application process and reads the
read-only `/_rullst/monitor/v2` document (`/_rullst/monitor/v1` from an
application before 13.0.0-alpha.6) of the projects you add: overview, routes,
queues, N+1, traces and security pages with a project switcher. It keeps the loopback
`Host`, same-origin and marker checks above, adds a per-process form token,
and runs in release builds because it serves no local data: the data
browser, `.env` viewer, AI and API playgrounds and migration pages are not
mounted. Projects are stored owner-only in the user's configuration
directory, with each token AES-256-GCM encrypted under a key in the data
directory and bound to its name and base URL. Since 13.0.0-rc.1 every request
also needs this start's launch key, because other accounts of the machine can
connect to `127.0.0.1` too: the process prints
`http://127.0.0.1:<port>/studio?key=<64 hex digits>`, a `GET` carrying the
key receives an `HttpOnly`, `SameSite=Strict` cookie named
`rullst_studio_<port>` and a redirect to `/studio`, and anything else without
that cookie answers `403`. Open the printed address after each start. The key
is the access: anyone who can read the printed address (a shared terminal
log, for example) can use Studio until it restarts. The cookie carries the
key itself, and browsers do not keep cookies apart by port: every
`127.0.0.1` port is the same site, so the browser also sends the cookie to
any other server on `127.0.0.1` it visits, including one another account of
the machine runs, which can then use Studio with it. Close Studio when you
do not need it, and do not open other local servers you do not trust in the
same browser while it runs. Owner-only storage protects the files at rest,
not what the running process serves. Requests require `https://`
(or `http://` to loopback), follow no redirects, use a proxy only when the
Settings page selects one (the `HTTPS_PROXY`, `HTTP_PROXY`, `ALL_PROXY` and
`NO_PROXY` variables, or an explicit URL; SOCKS is not supported) and
read at most 1 MiB in 5 seconds. See the
[production monitoring guide](../production-monitoring.md#watch-your-projects-from-studio).

History and alerts: projects marked as watched are polled every 60 s while
the binary runs; their aggregates go to a bounded owner-only SQLite file
(seven days) charted on `/studio/history`, and per-project rules (unreachable,
5xx rate, p95, p99, pending jobs, queue failures, security events) fire with a
cool-down on `/studio/alerts`, optionally posted once to an encrypted
`https://` webhook and, once enabled on `/studio/settings` and allowed in the
browser, shown as desktop notifications (at most one per project per quiet
period).

Studio uses the ORM pool that the application initialized. When none exists,
its first database view initializes one from the resolver shared by `Server`
and Artisan (process `DATABASE_URL`, then `./.env`, then `[database].url` in
`Rullst.toml`). Without a configured database it reports the database tools as
unavailable and creates nothing; there is no SQLite fallback.

The earlier `StudioLayer` embedded-production idea was never implemented.
Keeping an authenticated shared Studio is worthwhile, but it needs its own
explicit identity/RBAC/TLS policy before it can become a supported mode.

Since 12.1.0, the raw `data_browser::router()` also serves the assets and
Cache routes its layout uses (`12.0.0` omits them; the full local builder is
not affected). When upgrading from 12.0 with application-level workaround
routes, see the
[12.1.0 composition fix and migration checklist](../3-rullst-studio.md#v1210-browser-composition-fix).

**CLI Launch:**

Inside a project, the CLI runs the application with the `studio` argument
(`cargo run -- studio`):

```bash
cargo rullst studio
```

Core's Artisan handler then serves a smaller local compatibility UI (database,
AI, telemetry, security, capital and span pages) on `127.0.0.1:5555`, not the
`rullst-studio` router described on this page.
Since 13.1.0 it answers only a direct request from a loopback client whose
`Host` (and `Origin`, when sent) is `localhost` or a loopback address such as
`127.0.0.1` or `[::1]`, on any port, which includes an SSH port forward
(`ssh -L`) opened under such a name. These get `403`: another host name,
`app.localhost` and `localhost.` (with a final dot) included; HTTP/1.0; and a
request that a proxy or tunnel marked with `Forwarded`, `X-Forwarded-For`,
`-Host`, `-Proto` or `-Server`, `X-Real-IP`, `Via`, `CF-Connecting-IP` or
`True-Client-IP`. The command does not start in the staging or production
environment. Unlike the
`rullst-studio` router, it also starts in a release build.

### Authenticated trace producers

```rust,no_run
use rullst_studio::distributed_traces::{
    DistributedTraceStore, TraceIngestionKey, TraceIngestor,
};
use rullst_studio::{LocalStudioAccess, Studio};

# fn build() -> Result<(), Box<dyn std::error::Error>> {
let store = DistributedTraceStore::new(2_048)?;
let key = TraceIngestionKey::new(std::env::var("RULLST_TRACE_INGESTION_KEY")?)?;
let ingestion = TraceIngestor::new(store.clone(), "api-1", key)?;
let _push_only_application_router = ingestion.router();
let _local_viewer = Studio::new()
    .with_distributed_traces(store)
    .into_router(LocalStudioAccess::loopback_only())?;
# Ok(())
# }
```

Each ingestor binds one exact producer name to one key; mount separate producer
endpoints over the same store when needed. `TraceBatchSigner::new` binds the
same pair and produces the byte-identical JSON body plus source,
timestamp, nonce and signature headers. Mount the push-only router under an
application path; it exposes no Studio reads or administrative mutations. The
application/deployment still owns TLS, network policy, key distribution and
rotation, clock synchronization, availability and label redaction. The store
is bounded process memory, not OTLP or durable trace storage.

## 🔐 Security Audit

`rullst-studio` currently supports verified-loopback development access, with
the limits above: a forwarder on the same machine that adds no forwarding
header and speaks HTTP/1.1 defeats the loopback check, and every user account
on the machine counts as local. It does
not provide a built-in shared-intranet or production authentication mode. Do not
expose raw subrouters publicly; a future shared mode must fail closed behind
application-owned authentication, administrator authorization, TLS, and network
policy.

The built-in migration page intentionally links to `cargo rullst db:*` commands.
The compatibility HTTP mutation handlers return `501 Not Implemented` because
the standalone Studio has no configured migration or seeder registry. Queue and
revenue panels likewise show only data supplied by the selected driver or
application; unsupported operations return errors instead of simulated success.

The SSE request view records method, URI, status and latency only. It does not
capture bodies or headers by default because those can contain authentication,
session, payment, and personal data. A successful Studio toggle invalidates all
already-warm `DbFeatureDriver` entries in the same process. Other processes and
direct database writers remain visible through the configured TTL unless the
application supplies distributed invalidation.

`Studio::with_cache` opts one `Cache` into metadata-only inspection. The page
shows a keyed opaque identifier, UTF-8 value byte length and remaining TTL for
at most 100 entries. It never returns the value or logical key, offers no bulk
flush, and requires the verified local mutation marker to invalidate one
entry. Memory and Redis implement this contract; custom drivers return an
explicit unsupported state unless they implement bounded inspection.

### What `/studio/sql` enforces

Two layers keep an approved statement from writing. The second does not rely
on the first.

**1. The guard screens the text.** It is a word scan, not a SQL parser. It
accepts a statement that starts with `SELECT`, or with `WITH` and contains
`SELECT`, and refuses:

- comments (`--`, `/* */`, `#`);
- a semicolon anywhere, inside a quoted literal too (one at the very end is
  dropped);
- `[`, `]` and a backslash anywhere, inside a quoted literal too, a `$` that
  is not a numbered parameter such as `$1`, and control characters other than
  tab and line feed. The engines disagree on what these mean (SQLite quotes
  identifiers with `[...]`, MySQL reads `\'` as an escaped quote, PostgreSQL
  reads `$tag$...$tag$` as a string), so Studio refuses them instead of
  guessing;
- a letter, `_` or `.` directly after a number with an exponent or a `0x`, `0o`
  or `0b` prefix (since 13.1.0-rc.2): the engines disagree on where such a
  number ends, so write a space there, and quote a name that starts like one
  (`4e10s`). Names such as `t1`, `utf8mb4` and `2fa_codes` are accepted
  unquoted;
- every bare word of its list of write, DDL, transaction, locking and session
  keywords (`insert`, `update`, `delete`, `replace`, `set`, `lock`, `release`,
  `into`, `pragma`, …).

Because it compares words and does not parse, the guard also refuses valid
read-only queries: a bare column named `update`, `into` or `lock`, a
`LIKE ... ESCAPE '\'` clause, or a literal that contains `;`. Since
13.1.0-rc.2 a listed word is accepted where all three engines can only read it
as a name: qualified by a table, schema or quoted identifier with nothing
between the name, the `.` and the word (`builds.release`, `b.set`,
`"b".lock`, but not `b. release` or `1.into`), or as a call of the string and
number functions `replace`, `insert` and `truncate` written with `(` straight
after the name (`REPLACE(email, '@', ' at ')`). A quoted identifier is
accepted as before. A listed word that only starts a statement of its own
(`release`, `set`, `commit`, `load`, …) is also accepted as an unqualified
column (`SELECT id, release FROM builds`, `MAX(release)`), except where a
statement could start: first, after `)` and, with more than the name, after
`(`. The words that act inside a query (`insert`, `update`, `delete`, `merge`,
`replace`, `upsert`, `into`, `lock`, `outfile`, `dumpfile`, `load_file`) stay
refused when unqualified. A qualified one is accepted
whatever the word, because the engines read it as a name: `t.into` is the
column `into` of `t`, and `s.load_file(...)` calls a function of schema `s`,
not the built-in `LOAD_FILE`. The guard does not vet functions, and a schema
function is one of them.

Line endings are stored as LF before the statement is checked and signed, so
a statement of several lines can be approved from a browser, which posts
every line break of a form field as CRLF.

**2. The database runs the statement read-only.** Text that contains `;` is
refused again here, whatever the guard decided: SQLite, PostgreSQL and MySQL
separate statements only at that character.

- **SQLite:** Studio opens its own connection to the database with
  `SQLITE_OPEN_READONLY`, `PRAGMA query_only` and (since 13.1.0-rc.2) a
  commit hook that turns every commit of that connection into a rollback. It
  sends the statement as
  `SELECT * FROM (<statement>) AS rullst_studio_rows LIMIT 201`, which SQLite
  can only parse as one `SELECT`, inside a transaction that it rolls back,
  stops it after 5 seconds and closes the connection. The application's pool
  is not used, so a cancelled request cannot leave a pooled connection
  read-only or inside Studio's transaction.
- **In-memory SQLite:** Studio reads an in-memory database that the
  connections of the application's pool share: `sqlite::memory:` with a
  `strict-sqlite` pool, which `sqlx-sqlite` names once for the whole pool,
  or, with any pool, a database named by a `file:` URI in shared-cache mode,
  `sqlite:file:<name>?mode=memory&cache=shared`. The statement goes through
  the same guard, row bound, 5-second limit and error pages as for a
  database file. SQLite does not apply `SQLITE_OPEN_READONLY` to a
  connection that joins a shared in-memory database a read-write connection
  opened, so there `PRAGMA query_only`, the commit hook and the rollback keep
  the statement from writing (a file it attaches is still opened read-only).
  Every other in-memory database is private to each connection, and
  `/studio/sql` answers `501` with a text that says how to name it:
  `sqlite::memory:` with the default `sqlx::Any` pool, which `sqlx-sqlite`
  names anew for every connection (so the application's own connections do
  not share it either), a name that is not a `file:` URI
  (`sqlite://<name>?mode=memory`), a private cache, and spellings whose
  sharing Studio cannot tell (`vfs` or `immutable` with `mode=memory`, a
  query or an authority inside the `file:` name). Under `strict-sqlite` a
  private cache cannot be seen from the pool's options: Studio then reads an
  empty database and answers that the database rejected the query.
- **PostgreSQL:** a pooled connection, a transaction opened with
  `BEGIN READ ONLY`, `SET LOCAL statement_timeout = 5000`, and the statement
  inside the same row-limited `SELECT`.
- **MySQL and MariaDB:** a pooled connection, a transaction opened with
  `START TRANSACTION READ ONLY`, `SET SESSION sql_select_limit = 201` and,
  since 13.1.0-rc.2, a server-side time limit for the time left until
  Studio's 5-second deadline: `SET SESSION max_execution_time` (milliseconds)
  on MySQL, `SET SESSION max_statement_time` (seconds) on MariaDB, chosen
  from `SELECT VERSION()`. The statement is sent as written, because a derived
  table refuses two columns of the same name.

On the three servers the connection is marked to be closed before anything is
sent and never returns to the application's pool, so nothing the statement
left on it (a session setting, a lock, an open transaction) reaches the
application. The transaction is rolled back; a rollback that fails answers
`500`.

What this does not cover:

- **Functions.** A `SELECT` may call every function the database role may
  execute, and a read-only transaction does not stop effects outside the
  transaction: on PostgreSQL `pg_advisory_lock`, `pg_terminate_backend` and
  `pg_sleep`, and for a superuser role `pg_read_file`, `lo_export` or
  `dblink`; on MySQL and MariaDB `SLEEP`, `BENCHMARK` and `GET_LOCK`. A
  session-level lock ends when Studio closes the connection. Develop with a
  role that is not a superuser, and read the statement before approving it.
- **Time.** Studio answers after 5 seconds on every backend, and the database
  stops the statement then by itself: SQLite through Studio's progress
  handler, PostgreSQL through `statement_timeout`, MySQL and MariaDB through
  the limit above (since 13.1.0-rc.2; earlier the server could keep working
  on the statement after Studio closed the connection). That limit is the
  time left until the deadline, rounded up to the millisecond, so it never
  expires before the deadline, and an answer complete only at or after the
  deadline is a `504` too: on MySQL an interrupted `SLEEP()` ends with the
  value 1 and no error, which would otherwise show as a result. MySQL applies
  `max_execution_time` only to read-only `SELECT` statements: a `SELECT` that
  calls a stored function which modifies data is not covered, so MySQL does
  not stop it at the deadline. The read-only transaction refuses the
  function's write, but whatever the function does before that write runs
  unbounded until the server reaches it. MariaDB's `max_statement_time` has
  no such exception.
- **Rows on MySQL and MariaDB.** `sql_select_limit` caps a top-level `SELECT`
  that has no `LIMIT`. With a larger `LIMIT` of its own the server produces
  those rows; Studio shows 200 and reads the rest before it rolls back, within
  the same 5 seconds.
- **Locks on in-memory SQLite.** SQLite locks a shared in-memory database
  per table, and a connection that waits for a lock keeps the locks it
  already holds. While a Studio statement runs on an in-memory database, an
  application write to a table the statement reads waits for it, and it can
  fail at once with a "database is deadlocked" error when the statement is
  itself waiting for a table that an application transaction is writing to.
  The progress handler does not run while a statement waits for a lock:
  Studio answers `504` at 5 seconds, but its locks are released only when
  the blocking transaction ends.
- **Studio opening an in-memory database first.** If Studio's connection is
  the first to open a named shared in-memory database, SQLite opens that
  database read-only, and it stays read-only for the application for as
  long as it lives. Open the application's pool before using Studio. The ORM
  keeps one connection open to an in-memory database, and Studio initializes
  the pool before it connects when none exists, so this needs the
  application to open the database after Studio did.
- **Replay.** The approval token is stateless: the same statement can be run
  again for 10 minutes.

CI runs the flow against SQLite (a database file and a named in-memory
database), PostgreSQL 15, MySQL 8.0 and MariaDB 11.3 with the default
`sqlx::Any` pool, against PostgreSQL, MySQL and MariaDB with their strict
drivers, and, since 13.1.0-rc.2, against a SQLite file, `sqlite::memory:` and
a named in-memory database with `strict-sqlite`.

## 📚 Documentation

For supported usage and security boundaries, see this book and the
[capability ledger](../capability-ledger.md#security-authentication-studio-and-nexus).
