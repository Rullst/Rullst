# Which security layer to use, and when

Rullst has two places for security code, and some of their controls look
alike:

- **`rullst-core`** (`rullst::security`) owns the **runtime baseline**: secure
  headers with a CSP nonce, CORS, a small WAF, double-submit CSRF, optional
  response PII masking, trusted-proxy client resolution, exact machine
  endpoints and tenant context. `Server` mounts the baseline for you in every
  environment; the WAF refuses requests in staging and production, only logs
  in development and is off in test.
- **`rullst-security`** (`rullst::security::runtime`, or the `rullst_security`
  crate that generated applications already depend on) is a toolbox of
  **opt-in** layers and helpers: RASP, response DLP, configurable headers,
  honeypots, CSWSH, JSON schema guards, rate limiters, the login jail, MFA,
  RBAC, audit chains, field encryption, SRI and more. Nothing in it protects
  traffic until you mount or call it.

This page tells you which one to pick for each job, gives one recommended
production stack and states what each layer does **not** protect against. It
summarizes the code in `rullst-core/src/security/` and `rullst-security/src/`;
the [security architecture](security-architecture.md) page holds the deeper
contracts, and both crates are in the Core [maturity tier](maturity.md).

## The short answer

1. Run your application through `Server` and configure `[security]` in
   `Rullst.toml`. That gives you headers, CORS, the WAF and CSRF without extra
   code: headers and CSRF in every environment, the WAF refusing requests in
   staging and production (set `RULLST_ENV=production`; without it the
   application runs as development, where the WAF only logs).
2. Behind a reverse proxy, set `Server::trusted_proxies` (or
   `[security] trusted_proxies`) to your proxy networks only.
3. Add from `rullst-security` only what your application needs: the honeypot
   and response DLP for every app, the CSWSH guard on WebSocket routes, a JSON
   schema guard on JSON write routes, and the login jail, MFA, RBAC and audit
   chain inside your handlers.
4. Do not stack two layers that do the same job and expect double protection.
   The pairs below explain which one wins and what each one misses.

## What generated applications already have

| Starter | Mounted for you | Not mounted |
| :--- | :--- | :--- |
| Every starter | `Server` applies the Core baseline: secure headers, CORS (only when `cors_allow_origins` is set), WAF and CSRF, as one middleware (two when CORS is set). PII masking stays off unless `enable_pii_masking = true`. Since 13.0.0-alpha.6 CSRF and the secure headers apply in **every environment**, development, test and the hot-reload server of `cargo rullst dev` included; outside staging and production `Strict-Transport-Security` is sent only over HTTPS, and the WAF only logs, in development, what it would refuse (in test it does not run). | No `rullst-security` middleware layer (RASP, DLP, `SecureHeadersLayer`, honeypot, CSWSH, schema guard) is mounted by any starter. No global rate limit or Traffic Shield is configured. Trusted proxies are configured only when `cargo rullst deploy` adds its Caddy proxy address to `[security] trusted_proxies`. |
| Blank (full stack), SaaS | Since 13.0.0-alpha.6 no CSRF or header layer of their own: `Server` applies both in every environment. Projects created earlier add `csrf_middleware` and `headers_middleware` to the router, which `cargo rullst upgrade` reports (`V13-ROUTER-BASELINE-LAYERS`). The LMS and Blog examples keep theirs. | — |
| API (Blank JSON API) | No header layer of its own since 13.0.0-alpha.6 (`Server` applies the headers). The example write route `POST /api/messages` is an exact machine endpoint (`Server::with_machine_endpoints`): clients send `Authorization: Bearer <API_TOKEN>` (a random value in the generated `.env`), requests with cookies are refused, and startup fails without `API_TOKEN`. | No CSRF layer on the router. The `Server` baseline requires CSRF on every other write route, in development too since 13.0.0-alpha.6, so add each new JSON write route to `machine_endpoints()` in `src/main.rs` (a `{id}` segment covers routes such as `PUT /api/posts/{id}`), or send the double-submit token from a browser. The CSRF check is not authentication: a client that is not a browser passes it by sending a `rullst_csrf` cookie and the same value in `X-CSRF-Token`, so a write route left out of `machine_endpoints()` is open to any client unless its handler authenticates the request. Since 13.1.0-rc.2 the example handler and the write handlers that `make:controller --api` writes take a `MachineCaller` argument, which answers `401` unless a machine endpoint authenticated the request, so a route missing from `machine_endpoints()` refuses every request. `make:controller --api` prints these lines. |
| SaaS (and the LMS example) | A Core token-bucket limit on the credential routes; the SaaS `[security]` section exempts the exact signed billing webhook path from CSRF. The LMS example uses `rullst_security::{UserContext, RbacGuard}`. | Login jail, MFA (add it with `make:mfa`), audit chain. |

A generated `Cargo.toml` does not list `rullst-security` or `axum`: it
depends on the `rullst` facade without its `security` feature. To add the
layers of the next sections, enable the facade's `security` feature (in
`Cargo.toml`, `rullst = { version = "…", features = ["security"] }` next to
the features the project already lists) and import them from
`rullst::security::runtime`. Everything the example below needs from Axum
comes from `rullst::web::axum`, `rullst::extract` and `rullst::middleware`, so
the project needs no dependency on `axum` itself.

Since 13.0 every generated project also has `src/security_tests.rs`, which
`cargo test` runs offline against the project's own `router()` wrapped in the
staging/production baseline (`apply_security_baseline`, as `Server` composes
it). It checks the security headers, that a write without the CSRF token is
refused and one with it passes, and that the WAF refuses an injection probe
but accepts the prose "Please select an option". SaaS adds the sign-in rate
limit and the API starter the bearer token of its machine endpoint; the LMS
example also checks the owner of its lesson routes. Keep these tests passing as you
change routes; they do not replace your own authorization tests.

## Recommended production composition

From the outermost layer to your handler:

| # | Layer | Owner | How you enable it |
| :---: | :--- | :--- | :--- |
| 1 | Trusted-proxy client resolution | Core | `Server::trusted_proxies` or `[security] trusted_proxies` |
| 2 | Secure headers and CSP nonce | Core baseline | Automatic in every environment since 13.0.0-alpha.6 (HSTS outside staging and production only over HTTPS); tune `[security] csp` and `coep` |
| 3 | CORS allowlist | Core baseline | `[security] cors_allow_origins` |
| 4 | WAF | Core baseline | Automatic: refuses in staging/production, only logs in development, off in test |
| 5 | CSRF (and exact machine endpoints) | Core baseline | Automatic; `Server::with_machine_endpoints` for API, webhook and mTLS routes |
| 6 | Readiness and drain, Traffic Shield, per-peer rate limit (with `behavior = "13.1"` Traffic Shield and the rate limit run between layers 3 and 4) | Core `Server` | `with_lifecycle`, `shield`, `rate_limit` |
| 7 | Honeypot trap paths and peer bans | `rullst-security` | `HoneypotLayer` |
| 8 | Response secret masking | `rullst-security` | `DlpResponseLayer` |
| 9 | Per-route guards | `rullst-security` | `cswsh_guard_middleware` on WebSocket routes (and lower the [message size](#websocket-message-size) on the upgrade), `json_schema_guard_middleware` on JSON write routes |
| 10 | Session, authentication, tenant and authorization | Your application | Your auth middleware, `TenantContext`, `RbacGuard` |
| 11 | Inside handlers | Both | `LoginGuard`, a `RedisRateLimiter` for credential routes, TOTP and recovery codes, `AuditChain`, `FieldEncryptor` |

`Server` composes layers 1 to 6 itself (see `rullst-core/src/server/stack.rs`);
you add 7 to 11 to your router. The [canonical production preset](security-architecture.md#canonical-production-preset)
is the full machine-readable ordering contract, including request-body
limits, request IDs and tracing.

With `[app] behavior = "13.1"` (the setting `cargo rullst new` writes) the
per-peer rate limit of layer 6 decides inside the baseline, after layers 2
and 3 and before layers 4 and 5: a request over its budget gets `429`, with
the secure headers and the CORS headers, before the WAF screens its path,
query, headers or body and before CSRF reads a form body. Every request the
limiter does not exempt takes a token and then passes the WAF and CSRF as
before, and counts against the budget even when they refuse it. The limiter
comes before the WAF's checks of the path, query and headers too: they cost
CPU time in proportion to the head's size, and a client sending refused
requests is then limited like any other. Since 13.1.0-rc.2 Traffic Shield
admits in the same place, just before the limiter: a request it sheds gets
its `503` before the WAF screens anything of it, before CSRF reads its body
and without taking a token, and an admitted request counts as active until
the layers and the handler inside are done with it (or it is dropped: a
panic, a client that goes away, a body deadline). A shed response carries
no CSRF cookie, because CSRF never ran. Because a request is admitted before
its body is read, one whose client is still sending its body counts as
active: use the shield with `Server::request_body_timeout`, and limit
connections per client address at the reverse proxy, so slow bodies cannot
hold the active count. Readiness and drain stay
after the baseline, so an overloaded server that is also draining answers
with Traffic Shield's `503`.

Without that setting (or with `behavior = "13.0"`) layers 2 to 5 run before
layer 6, as in 13.0.0: a request that the WAF or CSRF refuses never takes a
rate-limit token, and the WAF reads and screens a textual body of up to
1 MiB before Traffic Shield or the rate limiter sees the request, so a
request that Traffic Shield then sheds has cost that work.

Under either setting, the limiter and Traffic Shield exempt only a bare
health probe: an exact `GET` or `HEAD` of `/health` or `/ready` whose body
is empty (by end of stream, not by what its headers claim) and whose query
string and headers hold at most 4 KiB. Since 13.1.0-rc.2 a probe with a body
or a larger head takes a token and can be shed like any other request; until
then the WAF read and screened its body with no budget at all. A bare probe
is still screened without a token, which costs no more than a small request.

Things that come before the limiter whatever the setting: with a CORS policy
(`cors_allow_origins`), tower-http answers every `OPTIONS` request as a
preflight before it, and the trusted-proxy layer resolves the client before
it. A `429` sent before the body was read closes the connection, so a client
or proxy still sending the body may see a reset instead of the response.

A rate limiter that the application adds to its router or to a route (the
`credential_rate_limit` that `cargo rullst auth` and the SaaS starter put on
the sign-in routes, `rullst_security::rate_limit_middleware`) runs inside the
baseline whatever the setting says, after the WAF and CSRF: `Server` puts the
baseline around the router, and those limiters need the route that the
router matches. Only `Server::rate_limit` and the reverse proxy can refuse a
request before its body is screened.

Screening a body costs CPU time in proportion to its size. The slowest 1 MiB
body found took one screening slot 144 to 284 ms under the 13.1 rules and 21
to 44 ms under the 13.0 ones, on 32 hosted runners
([run](https://github.com/venelouis/rullst-ci/actions/runs/51342765282)). A body over
64 KiB is screened on Tokio's blocking pool, so the async workers keep
serving other requests meanwhile; the process screens at most one such body
per available CPU (at least two) at a time, and the others wait for a slot
in arrival order. A body that has waited five seconds when a slot reaches it
is refused with `503`, `Retry-After: 5` and the WAF rule
`body-screening-busy` (the access log says `refused by waf`; development
logs the rule and lets the request through), and the slot goes to the next
request in line. The deadline is checked when a slot frees, not by a timer,
so a request is refused at the latest when the first screening running at
its deadline ends. The wait starts once the body has arrived, so a client
sending its body slowly holds a connection and up to 1 MiB of memory, but no
slot; the WAF sets no time limit on reading a body.

An application that calls its own router (`app.clone().oneshot(request)`)
must keep polling those requests. A slot that frees belongs to the next
request in line until that request is polled, so a route that sends many
bodies over 64 KiB through `buffer_unordered` or `select!` and meanwhile
awaits something else can keep every slot. Large requests of all clients then
wait, without the `503` after five seconds, until the route polls its requests
again or its client leaves. If the route itself awaits another large request,
it never goes on by itself. Running each such request in a task of its own
(`tokio::spawn`) avoids it. The same holds for the places of
`RaspSecurityLayer` and `ai_firewall_middleware`. Requests that arrive through
the server are always polled.

The request head costs the same CPU time per byte. Since 13.1.0-rc.2, under
either `behavior`, a head whose screened parts (path and query,
`User-Agent`, `Referer` and cookies) add up to more than 64 KiB is screened
in one of the same slots (the URI and header values are shared, not
copied; only the `User-Agent` blocklist is), with the same five-second wait and the same
`503 body-screening-busy`; a smaller head is screened on the worker that
read it. The verdicts do not change. Limit header sizes in the reverse
proxy too. Since 13.1.0-rc.2
`Server` can set one for every reader, together with a connection limit
([connection and request limits](#connection-and-request-limits)).

What an attacker can still do: clients that send crafted bodies of up to
1 MiB faster than the slots screen them keep every slot busy, and other
bodies over 64 KiB then wait about five seconds and get `503`; smaller
bodies, screened on the worker that read them, and requests without a body
are not delayed by the slots. Compared with 13.1.0-rc.1, a sustained
overload holds less memory, but a short burst worth more than about five
seconds of screening work now turns the large bodies behind it into `503`
where rc.1 only delayed them. Limit request rates, body sizes and body read
times in the reverse proxy, and set the limits below in `Server`.

### WAF bodies in flight

The WAF holds each body it inspects in memory, up to 1 MiB, from its first
byte until its screening ends, and by default sets no bound on how many
bytes of bodies it holds at once. Since 13.1.0-rc.2
`[security] waf_max_body_bytes_in_flight` (unset by default) sets one,
process-wide:

```toml
[security]
# 256 MiB for request bodies under inspection.
waf_max_body_bytes_in_flight = 268435456

[server]
request_body_timeout_seconds = 30
```

What it bounds: the bytes of the bodies the WAF is reading, that wait for a
screening slot and that it is screening. A body is counted frame by frame as
its bytes arrive, so it costs what it has sent, not the length it declares.
A body whose next bytes would take the total over the setting is refused
with `503`, `Retry-After: 5` and rule `body-screening-busy`, and the rest is
not kept; development logs the rule and passes the request on with its
body not inspected. A body gives its bytes back when its screening ends,
when it is refused and when the request is dropped. Multipart uploads
(inspected field by field by `Multipart`), bodies of
`waf_body_exempt_paths` routes and verified signed webhooks are not counted.

How to size it: take the memory the process can spend on request bodies
under inspection, beyond what it needs otherwise. While that much is held,
every other inspected body that needs more room gets `503`; requests
without a body are not affected. The process holds more than the setting
under load, because the HTTP server buffers what arrives on each connection,
a body still arriving occupies up to about twice the bytes counted for it
(it is shrunk to its size once it has arrived),
and screening works on copies, so leave headroom.
`request_body_timeout_seconds` bounds how long one body that stops arriving
holds its bytes; it is off by default, and without it a body that stops
arriving keeps its bytes until its connection closes, so a filled bound
stays full (`cargo rullst doctor` warns when the bound is set without it).
Under `behavior = "13.0"` `Server::rate_limit` runs after the WAF, so one
address with enough connections can fill the bound; `behavior = "13.1"`
runs the limiter first. The connection limit (`max_connections`) bounds the
connections themselves.
`SecurityConfig::validate` accepts 1 MiB (one body of the WAF's limit) to
1 TiB. Applications in one process share the count, each comparing it with
its own setting.

### Connection and request limits

Since 13.1.0-rc.2 `Server` has five opt-in limits, none set by default.
Without them a client can keep a connection open without ever finishing its
request head, send part of a body and stop (the body read so far stays in
memory until the client or a proxy gives up), request a large response and
never read it, and open as many connections as the process has file
descriptors; and a shutdown waits for every request in progress however long
it takes.

| `[server]` key | Builder method | What it does |
| :--- | :--- | :--- |
| `request_head_timeout_seconds` | `request_head_timeout` | Closes, without a response, a connection that has not sent a complete request head within this time of being accepted or of its previous response (so it is also the keep-alive idle limit) |
| `request_body_timeout_seconds` | `request_body_timeout` | Answers `408` with `Connection: close` when a body is not complete this long after its head; it covers the whole body, so a large upload on a slow line is cut too. A client still sending may see a connection reset instead of the `408` (Windows clients discard the response when the reset arrives) |
| `response_write_timeout_seconds` | `response_write_timeout` | Closes a connection whose client has taken none of the bytes being written for this long. It times a stall, not a response: a download is not cut while the client takes about a third of the socket's send buffer within each limit (about 1.5 MiB on Linux at worst), but a slower reader of a large response is cut; a server-sent event stream or WebSocket with nothing to send is never timed. A WebSocket whose client stops reading what the server sends is closed. On every system, including Windows (which otherwise takes a large write whole), each write hands the system at most 256 KiB, so a client that never reads cannot leave a whole large response buffered by the system after its connection has ended |
| `max_connections` | `max_connections` | Stops accepting at this many open connections; the others wait in the system's listen queue. Keep-alive, server-sent event and upgraded WebSocket connections count |
| `shutdown_drain_timeout_seconds` | `shutdown_drain_timeout` | After the shutdown signal, gives the requests in progress this long, then closes their connections and returns |

Setting any of them makes `Server` accept connections with its own HTTP/1.1
loop: a client that opens with the HTTP/2 preface over cleartext, which
`axum::serve` can answer, is no longer served. Rullst does not terminate TLS,
so browsers reach it over HTTP/1.1 through a proxy anyway. A managed platform
can be set to speak HTTP/2 to the container: Cloud Run with `--use-http2`,
Azure Container Apps with the ingress `transport` `http2`. With these limits
leave the first out and set the second to `http`. The first connection that
the server closes for this reason is logged as a warning. Values of zero or
over a day (or 1,048,576 connections) stop start-up with an error naming the
setting; a key of `[server]` (since 13.1.0 also of `[security]` and
`[database]`) that Rullst does not know is ignored, with a warning naming it
at start-up. `cargo rullst doctor` reports both without starting
the application.

What the limits do not bound: they close connections that make no progress.
The `max_connections` limit needs the deadlines and the write-stall limit
beside it (alone, it lets a client that opens that many connections and sends
nothing hold every place), and even with all of them a client keeps its place
as long as it keeps moving: it completes a small request within every head
deadline, reads a small response a few bytes at a time, or holds a server-sent event
stream or WebSocket open. At the limit such connections stop every new accept,
health probes included. Limit connections per client address in the reverse
proxy (nginx `limit_conn`, HAProxy `maxconn` per source with a stick table),
which sees the real clients.

Two interactions to plan for:

- **Traffic Shield and the body deadline.** Set `request_body_timeout`
  whenever you use `Server::shield`. With `behavior = "13.1"` the shield
  admits a request before its body is read, so a client that stalls mid-body
  holds a place in the active count. Without that setting the shield decides
  after the security baseline, so the WAF and CSRF read up to 1 MiB of a body
  before the shield can shed the request. The body deadline sits outside the
  baseline and covers both: the stalled client gets `408`. Without it nothing
  in `Server` limits how long that read waits.
- **`cargo rullst doctor`.** It runs the checks `Server` runs on the `[server]`
  table (a value out of range is a failure, an unknown key a warning, as in
  `[security]` and `[database]`) without
  starting the application; see
  [Doctor: config and .env](cli_reference.md#doctor-config-and-env) for the
  full list of `Rullst.toml` checks.

Recommended starting values for production (a recommendation, not a default;
measure your own traffic):

```toml
[server]
# Behind a reverse proxy, above the proxy's idle time for its connections to
# the application, so the application never closes a connection the proxy is
# about to reuse, which can answer a form with 502: Caddy, which `cargo rullst
# deploy` sets up, keeps them for 2 minutes by default (`keepalive`), nginx
# for 60 s (`keepalive_timeout` in an `upstream` block). Without a proxy in
# front, 10 to 20.
request_head_timeout_seconds = 150
# Above the time your largest accepted body takes on the slowest connection
# you serve: 1 MiB at 256 kbit/s is about 33 s. A proxy that buffers bodies
# (nginx's default) delivers them at once, so this only bounds what slips past it.
request_body_timeout_seconds = 60
# A client that stops reading. Behind a proxy that reads responses at once
# this rarely triggers; set it above the longest pause a slow client's
# network can cause. Progress is seen when about a third of the socket's send
# buffer is free (Linux): plan for a client taking about 1.5 MiB per limit, so
# 30 s keeps clients reading about 100 KiB/s or more and cuts slower readers of
# large responses.
response_write_timeout_seconds = 30
# Above the proxy's connections to the application at peak, below the
# process's file-descriptor limit (`ulimit -n`) minus the database pool and
# other files, and within memory: each place can hold one buffered request
# body (up to 1 MiB where the WAF or CSRF check reads it) for as long as the
# body deadline allows, so 1024 places with a 60 s deadline can keep about
# 1 GiB in use.
max_connections = 1024
# Below the time the orchestrator waits before killing the process: 30 s in
# Kubernetes (`terminationGracePeriodSeconds`, so 20 fits), 10 s for
# `docker stop` (use 8), 90 s for systemd (`TimeoutStopSec`).
shutdown_drain_timeout_seconds = 20
```

They may become defaults in 14.0; in 13.x an application that sets nothing
behaves as before.

```rust,ignore
use rullst::extract::Extension;
use rullst::middleware::from_fn;
use rullst::security::TrustedProxyConfig;
use rullst::security::runtime::{
    CswsPolicy, DlpResponseLayer, HoneypotLayer, HoneypotState, cswsh_guard_middleware,
};
use rullst::web::axum::{Router, http::StatusCode};
use rullst::{RateLimitConfig, RateLimiter, Server};

/// `pages` holds the application routes, with session, authentication and
/// RBAC checks inside them; `live` holds the WebSocket upgrade routes.
async fn serve(pages: Router, live: Router) -> Result<(), Box<dyn std::error::Error>> {
    // Layer 9: reject cross-site WebSocket upgrades.
    let live = live
        .route_layer(from_fn(cswsh_guard_middleware))
        .layer(Extension(CswsPolicy::try_new(["https://app.example.com"])?));

    let app = pages
        .merge(live)
        // The layers below run on routes and on this fallback. Without it the
        // `/static` files that `Server` adds leave unmatched paths, and so
        // the trap paths, outside them (since 13.1.0 `Server` warns about it
        // at start-up when there is a `HoneypotLayer`).
        .fallback(|| async { StatusCode::NOT_FOUND })
        // Layer 8: mask private keys, AWS key IDs and database URL passwords.
        .layer(DlpResponseLayer)
        // Layer 7: refuse trap paths such as /.env and ban direct scanners.
        .layer(HoneypotLayer::new(HoneypotState::default()));

    Server::new(app.into())
        // Layer 1: accept forwarded client addresses only from your proxies.
        .trusted_proxies(TrustedProxyConfig::new(["10.0.0.0/8"])?)
        // Layer 6: process-local token bucket per IPv4 address or IPv6 /64.
        .rate_limit(RateLimiter::new(RateLimitConfig::per_minute(600.0)))
        .run(3000)
        .await?;
    Ok(())
}
```

The snippet is marked `ignore`: it shows the shape and the real API names, but
the book does not compile it. Replace the example origin and proxy network with
your own. `rullst::RateLimiter` (Core token bucket) and
`rullst::security::runtime::RateLimiter` (fixed window) are different types. The WAF,
RASP and schema guards buffer at most 1–2 MiB of a body themselves; set an
explicit limit on upload routes too (for example axum's `DefaultBodyLimit`).

Leave these out unless you have a specific reason:

- **`RaspSecurityLayer`** overlaps the Core WAF and buffers the same request
  body a second time. Add it when you need its extra signatures (cloud
  metadata hosts, JNDI lookups and every non-credential header) and accept
  more false positives. It does not read `[security] waf_body_exempt_fields`:
  a field exempted from the Core WAF is still inspected by this layer, and it
  refuses some text that the 13.1 WAF rules accept, such as
  `thread::sleep(Duration::from_secs(1))`.
- **Core PII masking** rewrites e-mail addresses and long digit runs in every
  textual response, including ones your users are meant to see, the values of
  edit forms and some identifiers
  ([details](#masked-edit-forms-and-identifiers)). Prefer redacting fields in
  your own serializers.
- **`SecureHeadersLayer` inside `Server`** only when you need values that
  `[security]` cannot express: the Core baseline then keeps every header the
  layer chose or omitted (see below).

### WebSocket message size

None of the `[server]` limits bounds the size of a WebSocket message. Rullst
sets no limit of its own: a `WebSocketUpgrade` uses the defaults of the
underlying WebSocket library (`tungstenite` 0.29, through Axum 0.8): a message
of up to **64 MiB**, sent as one frame or as fragments of up to **16 MiB**
each. The server buffers a message until it is complete, so one connection
that sends a large message in pieces holds up to 64 MiB, and
`rullst::ws::WebSocket::recv` then copies it into a `String`, so the peak is
about twice the message while it is delivered. The request body limit and
`request_body_timeout` do not apply once the upgrade is accepted (the body
deadline does not cover WebSocket messages), and a client that stops after a
partial message keeps what it sent for as long as the connection stays open.
`max_connections` counts upgraded connections, so the worst case is
connections times message size: a few hundred connections at the default can
exhaust a small host. The size a chat or live-update socket actually needs is
usually a few KiB.

Lower both limits on the upgrade, before `on_upgrade` (`rullst::extract::WebSocketUpgrade`,
the sizes are in bytes). A larger message or frame closes the connection with
an error from `recv`:

```rust,ignore
async fn live(upgrade: WebSocketUpgrade) -> Response {
    upgrade
        .max_message_size(64 * 1024)
        .max_frame_size(64 * 1024)
        .on_upgrade(|socket| async move {
            let mut socket = rullst::ws::WebSocket::new(socket);
            while let Some(Ok(message)) = socket.recv().await {
                // …
            }
        })
}
```

Do this on every WebSocket route, together with the origin check of layer 9
(`cswsh_guard_middleware`) and authentication before the upgrade. A default
limit in Rullst itself would change what existing applications accept, so it
is a candidate for 14.0, not 13.x.

## Overlapping layers compared

### Secure headers: Core baseline vs `SecureHeadersLayer`

| | Core `headers_middleware` | `rullst_security::SecureHeadersLayer` |
| :--- | :--- | :--- |
| Mounted by | `Server`, in every environment; most blueprints also mount it on the router | You, as a Tower layer |
| Configuration | `[security] csp` (template with `{NONCE}`), `coep` and the `hsts_*` settings; other values fixed | `SecureHeadersConfig`: every header value replaceable or omitted (`None`), CSP template or static CSP |
| Headers | HSTS (one year with `includeSubDomains`, no `preload`, by default), `X-Frame-Options: DENY`, `nosniff`, `X-XSS-Protection: 0`, `Referrer-Policy`, `Permissions-Policy`, COOP, CORP, COEP, CSP | The same set, from the config; the default HSTS value is the same |
| Existing values | Adds each header only when the response has none; leaves all of them alone after an inner `SecureHeadersLayer` | Replaces the handler's values with its configured ones |
| `Cache-Control` | Adds `no-store` when the handler set none | Not touched |
| CSP nonce | `CspNonce` request extension; the header carries it only for a response that can be an HTML document (since 13.0.0-alpha.6) | Same `CspNonce`, reused when one already exists |

Both layers reuse one `CspNonce` per request, so templates render a nonce that
matches the final header. Since 13.0.0-alpha.6 the Core baseline renders the
nonce into the policy only for a response whose `Content-Type` is `text/html`
or `application/xhtml+xml`, or that has none (a browser may sniff it); any
other response (JSON, plain text, images, files) gets the same policy without
a nonce, computed once: the configured `csp` when it has no `{NONCE}`,
otherwise the default directives with `script-src 'self'` and
`style-src 'self'`, which no inline script or style can satisfy. The nonce's
value (128 bits from `rand`'s thread-local ChaCha12 generator, seeded from the
operating system) is drawn on first use, when a handler or renderer reads it
or the header layer renders a document's policy, so a JSON or file response
whose handler never reads it costs no random draw; every request still gets
its own value, shared by the page and its header. The Core baseline is a fallback: it fills in a
security header only when the handler or an inner layer has not set it, so an
**explicit value set by the application wins over the baseline**.
`SecureHeadersLayer` marks its responses with
`rullst::security::SecurityHeadersApplied`; when the Core baseline (outermost
inside `Server` in staging and production) sees that marker it leaves every
security header to the layer, so the headers `SecureHeadersConfig` sets to
`None` stay absent. It still adds `Cache-Control: no-store` when no cache
policy was set. The trade-off: a weaker value that a handler sets on purpose
or by mistake (for example `Referrer-Policy: unsafe-url` or a CSP with
`'unsafe-inline'`) is no longer replaced, so review the headers your handlers
set. Use `[security]` settings to tune a `Server` application, and
`SecureHeadersLayer` when you need per-header values or omissions, or for a
plain Axum router that you serve without `Server`. An exact
`Referrer-Policy: no-referrer` from a handler survives both layers, normalized
to one value. `CspSecurityLayer` (in `sanitizer`) is a smaller variant: default
CSP, `X-Frame-Options`, `nosniff` and `Referrer-Policy` only; it does not set
the marker, so the Core baseline keeps those four and adds the rest.

#### Strict-Transport-Security

The Core baseline sends `Strict-Transport-Security: max-age=31536000;
includeSubDomains` unless the response already has the header. Three
`[security]` settings choose another value:

```toml
[security]
hsts_max_age_seconds = 63072000  # default 31536000 (one year); 0 clears the policy
hsts_include_subdomains = true   # default true
hsts_preload = true              # default false
```

`includeSubDomains` makes browsers refuse plain HTTP on every subdomain of the
host for the whole max-age, so leave it on only when all of them serve HTTPS.
`preload` asks to be listed in the HSTS preload list built into browsers once
the domain is submitted there, and leaving that list takes months, so it is
opt-in. Startup fails when `hsts_preload` is set without
`hsts_include_subdomains` or with a max-age below 31536000, the list's own
requirements. A handler that sets the header, or `SecureHeadersConfig::hsts`
in `SecureHeadersLayer`, still wins over these settings. 13.0.0-alpha.1 and
earlier always sent `max-age=63072000; includeSubDomains; preload`.

**Not covered:** headers reduce browser-side risks (framing, MIME sniffing,
inline script injection); they do not fix an XSS bug in a page that allows
`'unsafe-inline'` or a trusted script host that serves attacker content, and
HSTS has no effect until the first HTTPS response reaches the browser.

### Request inspection: Core WAF vs RASP

| | Core `waf_middleware` | `rullst_security::RaspSecurityLayer` |
| :--- | :--- | :--- |
| Mounted by | `Server` in staging/production; in development a report-only variant that logs instead of refusing | You |
| Signatures | Injection structure, not keywords. SQL: a quote followed by `or`/`and` and a comparison or by a comment (`' or '1'='1`, `admin'--`), a `;` followed by a statement (`; drop table`, `; delete from`, `; select *`), `union [all] select`, and probes (`sleep(`, `benchmark(`, `waitfor delay`, `pg_sleep(`, `information_schema`, `@@version`, `xp_cmdshell`, `load_file(`, `into outfile`). Shell: `;`, `\|`, `&&`, a backtick or `$(` followed by a command name (`sh`, `bash`, `cat`, `ls`, `id`, `curl`, `wget`, `nc`, `rm`, `python`…). XSS (`<script`, `javascript:`, `onload=`, `onerror=`, `document.cookie`) and traversal (`../`, `..\`, `/etc/passwd`, `win.ini`). Since 13.1.0 `javascript:` and `sleep(` each pass in [one context](#signatures-narrowed-in-131). With `[app] behavior = "13.1"` also `<svg` followed by a space, `/`, `>` or the end of the text, and `onload`/`onerror`/`onfocus`/`onmouseover` at the start of a word followed by optional spaces and `=` ([rules added in 13.1](#waf-rules-added-in-131)) | More specific phrases: SQL (`union select`, `' or '1'='1`, `sleep(`, `information_schema`…), traversal, SSRF hosts (`169.254.169.254`, `metadata.google.internal`), shell (`cmd.exe`, `/bin/sh`…), JNDI (`${jndi:`…) |
| Where it looks | Decoded path (traversal only), query, `Referer`, each cookie pair, `User-Agent` against a configurable blocklist (AI and SEO crawlers by default) | Full request target, every header except `Cookie` and `Authorization`, body; JSON keys and strings after decoding |
| Bodies | `text/*`, JSON, XML, URL-encoded forms; identity encoding only (others get `415`); at most 1 MiB (`413`); invalid UTF-8 gets `400`. Not the body of a [signed webhook that Core authenticated](#webhook-bodies) | Same media types and limits |
| Decoding | One percent-decoding pass, then lowercase with whitespace runs collapsed, checked with each closed `/* … */` comment in place and again with it replaced by a space. With `[app] behavior = "13.1"` also a second percent-decoding pass, the text with the content of MySQL executable comments (`/*!50000 … */`) in place of the comment, and the text with numeric HTML character references of printable ASCII decoded (`&#106;`, `&#x6a;`, with leading zeros or without the `;`). JSON bodies are checked key by key and string by string, with their escapes decoded; a body `serde_json::Value` cannot parse is checked as raw text and, since 13.1.0, string by string as well. Every rule reads a `+` as a space, as in a form, also in a JSON string, a text or XML body, a multipart field or a cookie, where it is a plus sign: there the rules of 13.1 judge an expression that holds one less exactly | Raw text plus one percent-decoding pass |
| Telemetry | None | `SecurityStore` interception counters, plus copies of its bans, honeypot route hits and events (`active_bans`, `honeypot_route_hits`, `live_events`) |

The Core WAF is intentionally a fast, low-false-positive first filter rather
than a ModSecurity ruleset. Ordinary text that names SQL or shell
words ("please select an option", "delete my account", "curl the API with your
token") passes; only injection syntax around those words is refused.
Strict nonce CSP and contextual `html!` output escaping are the primary
defenses against XSS, parameterized SQL is the real defense against SQL
injection, and shell-free process APIs against command injection.

#### WAF rules added in 13.1

Without `[app] behavior` in `Rullst.toml`, or with `behavior = "13.0"`, the
Core WAF applies the signatures and the one percent-decoding pass of 13.0.0,
so an application that upgrades from 13.0 keeps accepting what it accepted
(the two exceptions are a
[JSON body that cannot be parsed](#json-bodies-that-cannot-be-parsed) and a
[signed webhook](#webhook-bodies)), except that under overload a body or
head over 64 KiB can get `503`. `behavior = "13.1"`, which
`cargo rullst new` writes for new projects, adds these rules to the ones of
13.0.0. What 13.0.0 refused is refused under either setting, except the
[two signatures narrowed in 13.1](#signatures-narrowed-in-131).

| Added with `behavior = "13.1"` | Refuses | Also refuses ordinary content such as |
| :--- | :--- | :--- |
| `<svg` followed by a space, `/`, `>` or the end of the text | `<svg><animate …>`, `<svg/…>` (13.0.0 refused `<svg/onload=…>` by its `onload=`) | An inline SVG icon in a CMS or page-builder field; "wrap the icon in `<svg>`" in prose or Markdown |
| `onload`, `onerror`, `onfocus`, `onmouseover` at the start of a word, then optional spaces and `=` | `<img src=x onerror = alert(1)>`, `<input onfocus=…>` | Code samples: `window.onload = init`, `img.onerror = fallback`, JSX `<input onFocus={…} />` |
| Numeric character references of printable ASCII and of whitespace, `&Tab;` and `&NewLine;`, decoded before matching (whitespace since 13.1.0-rc.2) | `&#106;avascript:…`, `&#60;script>` | Text whose references decode to a signature: `&#39; or &#39;1&#39;=&#39;1` |
| A second percent-decoding pass (query, `Referer`, cookies, bodies, and the path for traversal) | `%253cscript`, `/files/..%252f..%252fetc%252fpasswd` | A pasted URL whose own encoding holds a signature, such as `?q=%22cats%22%20or%20dogs%20%3D%20love` in a form field |
| The content of a MySQL (`/*! … */`) or, since 13.1.0-rc.2, MariaDB (`/*M! … */`) executable comment, checked in place of the comment | `1 /*!50000 union*/ /*!50000 select*/ 1` | Text with such a comment that holds a signature |
| `sleep`, `benchmark` and `load_file` called with whitespace or comments (line comments and nested ones included) before the parenthesis, or named in backticks or double quotes (since 13.1.0-rc.2) | Every argument that is not recognised as prose: a number alone, a computed one, a string, a variable, a nested call or expression. Words alone, a number with its unit ("8h") and an amount ("$5") are refused when the text before the name is a SQL condition or `select`, because they are column names there. As the whole argument of `sleep` or `load_file`, a unit of the letters a to f and x alone ("3d", "10x") is refused whatever stands before the name | SQL samples that make these calls, and prose or code of the same shape: "sleep (5)", "sleep (7/10)", "sleep (n=42)", in a form "sleep (rest + recovery)", "benchmark (1000000, sorted)", `load_file ("config.toml")`. Words, a number with its unit, a range that rises, an amount of money and Markdown links pass: "enough sleep (7 to 9 hours)", "sleep (6-8)", "sleep (8h)", "sleep (R$ 50)", "our benchmark (see below)", "our benchmark (C++ and Rust)", "benchmark (10,000 requests)", "eat and sleep (well)", "load_file (path)". `sleep` inside a word passes. Whether a bare word is a column is a judgement from the surrounding text, not a guarantee |
| PostgreSQL's `pg_sleep`, `pg_sleep_for` and `pg_sleep_until` with whitespace, comments or double quotes before the parenthesis, and any identifier with Unicode escapes (`u&"…"`) before one (since 13.1.0-rc.2) | These calls with any argument; in backticks, which PostgreSQL does not read, by the arguments of the row above | SQL samples and text that calls these functions; "`pg_sleep` (a PostgreSQL function)" passes |
| A line comment or a nested comment between the words of a signature: `union` and `select`, `waitfor` and `delay`, `into` and `outfile` or `dumpfile`, and `;`, a statement's verb and what follows it, `exec` and `shutdown` included (since 13.1.0-rc.2) | What the same words are refused for without the comment. A comment that a server may execute (`/*! … */`, MariaDB's `/*M! … */`) counts both as executed and as skipped | SQL scripts with a comment line between two statements; a line that ends in "union" and a comment, before a line that starts with "select" |
| `union` directly behind a number, which MySQL and MariaDB end before the word (since 13.1.0-rc.2) | What `union` and `select` are refused for with a space before them | A number written into the word "union" before "select" |
| `; truncate` and table names without the word `table`, up to the end of the text, the next `;` or a comment (since 13.1.0-rc.2) | A chained `TRUNCATE` statement in the short form | A text that ends with "; truncate" and one name: "limit it; truncate output". With a full stop or more words it passes: "sort; truncate long names" |
| A statement chained behind `;` with the optional words that MySQL, MariaDB, PostgreSQL or SQLite let stand between its verb and what follows, or without a word that they do not need: `insert`, `replace`, `update`, `delete`, `select`, `with`, `drop`, `create` and `alter`, and the chained `merge`, `do` block, `copy` with a program and `values row` (since 13.1.0-rc.2) | `; create temporary table t (id int)`, `; insert ignore into t values (1)` | Text with "; create temporary table" or "; create unique index", a sentence with "; select distinct" and "from", and a text that ends with "; drop tables" and a single word or names the same thing twice ("; delete photos from old photos"), one with a constant after "values" ("; replace missing values (null) with zero"), and code that calls a function behind "; select", as Perl's `select name(…)` does. Where ordinary text shares the first words ("; update your profile", "; insert a value"), the rule reads on until what follows is SQL. The list of forms is not the whole grammar of a server: other chained statements pass |
| A text whose comments and statements would be read again and again (since 13.1.0-rc.2) | One that needs more than a fixed number of steps for its length, reported by the rule of the place it stands in (`body-signature`, `query-signature`, …) | None is known: over about 460 MiB of source code, documentation and web pages, line by line and whole, and the stylesheets of installed packages, the highest share of the steps that one text used was 25 %, by a minified stylesheet |
| A vertical tab read as a space by every signature (since 13.1.0-rc.2) | `union` and `select` separated by one | Text pasted from a word processor whose words match a signature once the character is a space |
| `javascript:` with a tab, line feed or carriage return between its letters, written as the character or as a character reference (`&#9;`, `&Tab;`, `&NewLine;`), which a browser removes from a URL (since 13.1.0-rc.2) | Such a scheme wherever `javascript:` itself is refused, and one whose colon is written `&colon;` | A word split across lines at that place; the scheme is judged in its context as `javascript:` is, so a sentence that breaks "Java" and "Script: closures" across two lines passes |

The two decoding rules do not refuse a value because it is encoded. They
decode it and apply the signatures to the result, so only a value whose
decoded text matches a signature is refused:

| Value in a form field | Decoded text | Result with `behavior = "13.1"` |
| :--- | :--- | :--- |
| `Tom &#38; Jerry` | `Tom & Jerry` | Passes |
| `&#60;script&#62;` | `<script>` | Refused |
| A pasted URL `https://example.com/?q=caf%C3%A9%20menu`, which the browser sends as `…caf%25C3%25A9%2520menu` | `https://example.com/?q=café menu` | Passes |
| A pasted URL `https://example.com/?q=%22cats%22%20or%20dogs%20%3D%20love` | `https://example.com/?q="cats" or dogs = love`: a quote followed by `or` and a comparison | Refused |

13.0.0 already matched `onload=` and `onerror=` anywhere in the text, treated
every closed comment as a separator (`union/**/select`, and
`union/*!99999 x*/select`, whose comment only a MySQL server of that version
executes), and decoded once; that is unchanged under both settings.

`Server` reads the setting from `Rullst.toml`. `waf_middleware` and
`apply_security_baseline` mounted by hand read it from a
`rullst::config::BehaviorVersion` request extension
(`.layer(Extension(BehaviorVersion::V13_1))` outside them), or, without that
extension, from `RullstConfig::global()`.

Before switching an existing application to `behavior = "13.1"`, run it in
development with the setting: the report-only WAF described below logs each
request the added rules would refuse. A body rule can be accepted for one
field with `waf_body_exempt_fields` or for a whole route with
`waf_body_exempt_paths`
([accepting false positives](#seeing-and-accepting-waf-false-positives)); a
match in the query string, the path, a cookie or the `Referer` has no
exemption.

#### Signatures narrowed in 13.1

13.0.0 matched `javascript:` and `sleep(` wherever they stood, so it refused
a sentence that names the language and Rust source that sleeps. Since 13.1.0
each of them has one context that passes, under both `behavior` settings:

| Signature | Passes since 13.1.0 | Still refused |
| :--- | :--- | :--- |
| `javascript:` | Inside a sentence: after a letter and one or more spaces, when whitespace or the end of the text follows the colon. "In JavaScript: use let", "Aprenda JavaScript: variáveis" | Every other position: at the start of a value (`javascript: alert(1)`, and a field that is only `JavaScript: The Good Parts`), after a quote, `=`, `(`, `<`, `>`, `:`, `;`, `,` or any other delimiter, after a digit, a tab or a line break, and whenever anything but whitespace follows the colon (`click javascript:alert(1)`) |
| `sleep(` | Before a Rust `Duration` constructor, written without whitespace: `thread::sleep(Duration::from_millis(10))`, `tokio::time::sleep(Duration::from_secs(1))`, also with `time::`, `std::time::`, `core::time::` or `tokio::time::` before `Duration` | Every other argument: `sleep(5)`, `sleep(if(1=1,5,0))`, `sleep(delay)`, `time.sleep(1)`, `Thread.sleep(1000)`, `DBMS_LOCK.SLEEP(5)`. `pg_sleep(`, `benchmark(` and `waitfor delay` are unchanged |

A browser reads a URL scheme at the start of a URL, and markup puts a URL
after a delimiter. After a word and a space the same characters belong to a
sentence, or to a relative URL (`x javascript: y`). In a URL-encoded form or
a query string the `&` of the next field follows the colon like any other
character, so a value that ends with `JavaScript:` passes only in the last
field. No SQL dialect runs `sleep(Duration::from_secs(1))`: where `::` is a
cast, `from_secs(1)` would have to be a type.

Two other signatures refuse ordinary text in the same way and are unchanged,
because their ordinary and their hostile forms are the same bytes: a shell
metacharacter before a command name (`cd app && ls src/`,
`git log --oneline | cat`) and `../`
(`include_str!("../static/page.css")` reads like the include directive of a
template injection). A route that takes such text lists the field in
[`waf_body_exempt_fields`](#seeing-and-accepting-waf-false-positives).

#### JSON bodies that cannot be parsed

A typed handler (`Json<T>`) still reads some bodies that `serde_json::Value`
refuses: a number out of range, a lone surrogate escape or more than 128
nested levels in a field the handler ignores, or a second document after the
first for a streaming reader. 13.0.0 inspected such a body only as raw text,
in which a string written with escapes (`\u003Cscript\u003E`, `\u0027 or …`) shows no
signature, so one extra field let any signature pass the WAF on a JSON route.
Since 13.1.0 the WAF also reads every JSON string of such a body, decodes its
escapes and inspects it, under both `behavior` settings (a security fix, not
an opt-in). A body is refused only when a decoded string carries a signature;
a body that is not JSON at all and holds none still passes.

#### Webhook bodies

A provider's event carries text typed by third parties (a payer's name, an
address line, a custom checkout field), and `"ACME; cat food"` or `x'--` in
one of them is a body signature. The provider redelivers the same bytes, so
the event would be refused every time. Since 13.1.0 a request that
`Server::with_machine_endpoints` (or
`apply_security_baseline_with_machine_endpoints`) matches as
`MachineEndpoint::signed_webhook` is authenticated before the body rules, in
the WAF step: when the verifier accepts it, its body is passed on without
inspection, because the signature authenticates those bytes; when the
verifier refuses it, it gets the machine endpoint's `401` and never reaches
the handler. Its path, query string, cookies, `Referer` and `User-Agent` stay
inspected, and the machine layer bounds the body at 1 MiB.

Every other body stays inspected:

- A path in `[security] csrf_signed_webhook_paths`, whose signature only the
  handler checks, so Core cannot tell an authentic delivery from any other
  `POST`. Register the route as a `MachineEndpoint::signed_webhook`, or list
  its path in `waf_body_exempt_paths` as well and rely on the handler's
  verification (anyone can then send that route a body the WAF has not
  inspected, as with every exempt path).
- `MachineEndpoint::address_token`, `bearer`, `verified_bearer` and
  `mutual_tls` endpoints: their credential authenticates the caller or the
  address, not the body.

#### Requiring the machine credential in a handler

The machine-endpoint policy authenticates only the routes it lists. A write
route left out of it, by omission or because its path changed in one place
only, falls back to the browser CSRF check, which is not authentication: a
client that sends a `rullst_csrf` cookie and the same value in
`X-CSRF-Token` passes it. Since 13.1.0-rc.2 a handler can require the
credential itself by taking a `rullst::security::MachineCaller` argument:

```rust,ignore
use rullst::security::MachineCaller;

async fn delete_post(_caller: MachineCaller, Path(id): Path<i64>) -> impl IntoResponse {
    // Reached only when a registered machine endpoint authenticated this
    // request (bearer token, webhook signature, address token or mTLS).
}
```

The extractor reads the proof that the machine layer attaches after it has
verified the credential (bearer tokens are compared in constant time); it
compares nothing itself and never sees the credential. The proof must name
the request's method and the path it arrived with (before a `nest` prefix is
removed). Apply the security baseline to the outermost router, as `Server`
does: an application that applies
`apply_security_baseline_with_machine_endpoints` to an inner router and then
nests it gets `401` for every request, because the proof names the inner
path. A handler reached by an in-application re-dispatch that rewrites the
URI still accepts the original request's proof, and `caller.route()` names
the pattern that matched the original path.
Without it the handler is not run and the answer is `401` with
`WWW-Authenticate: Bearer`, `Cache-Control: no-store` and the fixed body
`Machine request rejected`; the access log writes `refused by
machine-caller`. An application without a machine-endpoint policy refuses
every request to such a handler, in every environment. `caller.route()` is
the registered pattern that matched and `caller.authentication()` its
`MachineAuthentication` category.

#### Seeing and accepting WAF false positives

The WAF refuses requests only in staging and production. In development
`Server` mounts the same rules in report-only mode: each request they would
refuse passes, and a `tracing` warning from `rullst::security::waf` names the
rule and the path, for example `rule="body-signature" path="/lessons/answers"`.
The warning never includes the query, headers or body. The rules are
`user-agent-blocklist`, `path-traversal`, `query-signature`,
`referer-signature`, `cookie-signature`, `body-signature`, `body-encoding`,
`body-too-large` and `body-not-utf8`.

A field that must carry text the signatures refuse, such as code in a
profile bio or in a lesson answer (`../`, `document.cookie`, `| grep`), can
be exempted by route and field name (since 13.1.0):

```toml
[security]
waf_body_exempt_fields = { "/profile" = ["bio"], "/posts/{id}/edit" = ["body", "summary"] }
```

The body of those routes is still read and inspected. Only the value of a
listed field skips the body signatures, and only when the request leaves no
doubt about which bytes the application reads as that field:

| Body | What skips the signatures |
| :--- | :--- |
| URL-encoded form | The value of the pair whose name is written exactly as listed, when no other pair decodes to that name and the body holds only the bytes a form serializer writes (ASCII letters and digits, `-_.!~*'()`, `+`, `%`, `&`, `=`) |
| JSON | The string of a top-level key of a body that is one JSON object, when the object holds that key once |
| `multipart/form-data` read with `rullst::uploads::Multipart` | The value of a text field with that name, when the form holds the name once |

In every other case nothing is exempt and the whole body is inspected, as
without the setting: a name sent twice (`bio=…&bio=…`, also written
`b%69o`), a name in another case (`Bio`), a form body with a raw `;` or a
space, a JSON value that is an object or an array, a nested key, a body that
does not parse or does not match its `Content-Type`, and `text/*` or XML
bodies, which have no fields. The names of the fields, every other field,
the body's size, encoding and UTF-8 checks, the query string, cookies,
`Referer`, `User-Agent` and CSRF are unchanged. In development an exempt
value logs nothing, and what the exemption does not cover is logged like any
other request. A name is 1 to 64 ASCII letters, digits, `_` or `-`. List
only fields the application treats as plain text: stored with parameterized
SQL and rendered escaped, as `html!` renders every `String`.

A route whose whole body must be accepted can be exempted instead:

```toml
[security]
waf_body_exempt_paths = ["/lessons/answers", "/snippets/{id}"]
```

The WAF then neither reads nor inspects bodies sent to that route, so it
also stops checking their encoding and size; set a body limit on the route
(`DefaultBodyLimit`). A chat that sends its earlier messages back needs this
one: `waf_body_exempt_fields = { "/api/chat" = ["message"] }` covers the
question and not the same text in a `history` array. Its path, query string, cookies, `Referer` and
`User-Agent` stay inspected, and CSRF still applies.

In both settings a route is an absolute path of literal segments and, since
13.1.0, `{name}` parameters, as the router writes them. A parameter stands
for exactly one segment that is neither empty nor `.` or `..`, a literal
segment is compared byte for byte, and the request path is compared as it
was sent, without percent-decoding: `/posts/{id}/edit` is `/posts/42/edit`
and not `/posts/42/edit/`, `/posts//edit` or `/posts/42/x/edit`. Wildcards
(`{*rest}`, `*`), `:id`, queries, fragments, dot segments, a route without a
literal segment (`/{id}`), a repeated entry and two entries that one request
path can match fail validation, so the server refuses to start. The one
exception is a literal route beside a parameter route in
`waf_body_exempt_fields`: with `/posts/new` and `/posts/{id}` listed, a request
for `/posts/new` has the fields of `/posts/new` alone, as the router picks that
route. The choice is among the listed routes: with only `/posts/{id}` listed, a
separate `/posts/new` route has its fields too, so list every route that
overlaps a listed one and give it the fields it needs. A route with parameters,
and every route of `waf_body_exempt_fields`, holds no empty segment (`//`).
Each entry is a deliberate risk acceptance: for that route or field the handler alone (parameterized SQL,
output encoding, validation) must make the content safe.

**Not covered by either:** binary bodies, `multipart/form-data` file contents
and file names, multipart text fields that are not read with
`rullst::uploads::Multipart` (which applies the Core WAF signatures to each
field it reads; RASP does not inspect multipart at all; see
[form uploads](form-uploads.md#waf)),
triple-encoded or otherwise obfuscated payloads (double-encoded ones and
numeric HTML character references too without `[app] behavior = "13.1"`;
named HTML entities, Unicode escapes outside JSON strings, and in RASP double
encoding, HTML entities, and SQL comments between keywords),
payloads split across fields, injections that need no quote, `;` or
`union` (a bare numeric `1 or 1=1`), and every attack class without a listed
signature. Both still produce false positives: the Core WAF refuses text in
which a shell metacharacter precedes a command name (a Markdown cell
`| id |`, inline code such as `` `ls` ``) or a quote precedes `or` and a
comparison, text that holds `../`, and with `[app] behavior = "13.1"` inline SVG markup and
event-handler assignments in code samples
([rules added in 13.1](#waf-rules-added-in-131)); RASP refuses any field that
contains `../` or `/bin/sh`.
Parameterized SQL, output encoding, typed validation and URL allowlists remain
the actual defenses.

### Response masking: Core PII masking vs DLP

Both layers inspect **responses only**; neither looks at requests. (Prompt PII
masking for LLM calls lives in `rullst-ai`.)

| | Core `pii_masking_middleware` | `rullst_security::DlpResponseLayer` |
| :--- | :--- | :--- |
| Enabled by | `[security] enable_pii_masking = true` (staging/production) | You |
| Finds | E-mail addresses; card-like runs of 13 or more digits with at most two spaces or hyphens between them, whether or not they are a valid card number, except the digits of [recognized identifiers](#masked-edit-forms-and-identifiers) (since 13.1.0) | Complete PEM private-key blocks (PKCS#8, RSA, EC, DSA, OpenSSH, OpenPGP), `AKIA` access-key IDs, passwords in `postgres`, `postgresql`, `mysql`, `redis` and `rediss` URLs |
| Media types | `text/*` except `text/event-stream`, JSON (masked only inside string values), XML, `application/javascript` | `text/*` except `text/event-stream`, JSON, XML, YAML, `application/javascript` and its aliases |
| Bounds | Fixed-size, identity-encoded bodies up to 2 MiB; streams, unknown sizes, compressed and larger bodies pass unchanged; `HEAD`, `204` and `304` skipped | Same |
| `206 Partial Content` | A range that would change becomes `502` with `no-store`; a clean range passes | Same |
| `multipart/byteranges` | Split into parts (at most 256 parts, 8 KiB of headers per part); withheld with `502` when a textual part would change or the body cannot be split | Same |

**Not covered:** a value split across separately requested ranges, any
compressed or streamed response, other secret formats (temporary `ASIA` keys,
AWS secret keys, API tokens, JWTs, passwords outside a database URL), PII
other than e-mails and card-like numbers, and values encoded in a way the
pattern does not match. Core masking also hides legitimate phone numbers, order
numbers and e-mails ([edit forms and identifiers](#masked-edit-forms-and-identifiers)).
Neither layer stops a leak through logs, files or another
channel; use `redact_secrets` for log fields and keep secrets out of responses
in the first place.

#### Masked edit forms and identifiers

Core masking works on the finished response and does not know what a value is
for. Two consequences need attention before you set
`enable_pii_masking = true`.

**Edit forms, and JSON that a client sends back.** An input filled with
`ana@example.com` reaches the browser as `a**@example.com`. A handler that
saves every submitted field then stores the asterisks over the real address.
A number input shows a masked number as empty, so saving it can store `NULL`
or `0`.

- *Rullst Nexus* handles its own forms (since 13.1.0-rc.2): a value that comes
  back as the masked page showed it leaves the stored value unchanged, and an
  edited value or a new record that still holds masked text is refused with
  `422`. See [Nexus and response masking](4-rullst-nexus.md#response-masking).
- *The code Rullst generates* renders no stored value into an editable field,
  so it needs no change. Fields you add to it do.
- *Your own forms and JSON endpoints* need the check in the handler. While
  masking is active the request carries a `PiiMasking` extension, whose
  `review` compares the submitted value with the stored one:

```rust,ignore
use rullst::extract::Extension;
use rullst::security::{MaskedInput, PiiMasking};

// handler argument: masking: Option<Extension<PiiMasking>>
let review = masking.map_or(MaskedInput::Store, |Extension(masking)| {
    masking.review(&user.email, &form.email)
});
match review {
    MaskedInput::Store => user.email = form.email,
    MaskedInput::KeepStored => {} // sent back as shown: not changed
    MaskedInput::Refuse => return Err(StatusCode::UNPROCESSABLE_ENTITY),
}
```

  Call it before validating the value, and only with the row the user may
  edit. For a new row, or a form shown again without a stored value, pass
  `""` as the stored text. Show a long number in a text input, or leave the field out of the
  form. On an earlier version, keep e-mail addresses and long numbers out of
  edit forms, or leave masking off and redact fields in your own serializers.

`review` treats as masked text what the masker writes: asterisks directly
before the `@` of an address, or at least nine asterisks and four digits.
While masking is active such text cannot be told from text the user typed on
purpose, so a new value like `a**@example.com` is refused. Asterisks that the
stored value already holds are accepted, except where they may be masked
text: if the page showed the same masked text more often than the
stored value contains it, an edited value that holds it is refused.

If a user deletes or replaces so much of a masked value that less than that is
left (`a**nna@example.com`, `a**@localhost`, `********0123`), `review` answers
`Store`. For a field that holds one address or number, also refuse a submitted
value with more asterisks than the stored one. Nexus does so for every field
except textarea, JSON and enum fields. A stored text that holds both a value
and a masked copy of it can still lose the value: an edit may shorten the
masked text to exactly the copy that was stored.

**Identifiers.** Any 13 or more digits with at most two spaces or hyphens
between them are masked up to the last four, whatever they mean: a card
number, a long phone number, a bank account, but also a row ID or a time stamp
in milliseconds. A masked link or hidden field no longer works. JSON numbers
are not masked; the same ID in a JSON string is. Check the pages and API
responses that carry such numbers before you enable masking.

A number written beside another, separated only by a space, belongs to the same
run. Since 13.1.0 the whole run is masked up to its last four digits, so a card
number followed by a date or by another card is hidden in full, and so is the
start of the date; before, only the last 19 digits of the run were considered.

Since 13.1.0 the digits of these values are left alone, and a number next to
one is masked on its own. "Hexadecimal" means that no other letter or digit
touches the value:

| Value | Recognized by |
| :--- | :--- |
| UUID | 8-4-4-4-12 hexadecimal digits |
| Hash, signature, session token | At least 32 hexadecimal digits, four of them letters, in which letters and digits alternate at least twice |
| Hash in a static file name | Exactly 16 hexadecimal digits, one of them a letter, between two dots, before a static-asset extension (`app.<hash>.css`) |
| Shorter hexadecimal key | At least 16 hexadecimal digits in which letters and digits alternate at least three times, without 13 digits in a row |
| SVG shape | The numbers of a `points` attribute, or of path data (`M`, the two numbers of a point, and so on) in a `d` attribute or as the whole of a string or element, if none in the run has more than three digits. Decimals are not counted (`153.84615384615384`) |

Before, about 2 % of random UUIDs and 4 % of random 64-character hexadecimal
tokens changed. Of 100,000 random values each, none of these changes now, and
0.03 % of the 32-character tokens do.

Still masked, because a rule for them would let card or phone numbers through
(shares of 100,000 random values):

| Value | Masked |
| :--- | :--- |
| Key of 16 hexadecimal digits | 0.5 %; 1.3 % with a time stamp and a hyphen before it |
| MongoDB ObjectId (24 hexadecimal digits) | 1.2 %; 21 % of lists of 20 hold a masked one |
| `0x` before 40 or 64 hexadecimal digits | 2.4 % and 4.5 % |
| Hash in a static file name | 0.06 % (those without a letter) |
| Time stamp in milliseconds, or ID of 13 or more digits, outside JSON numbers | Always |
| Percentage or other number with 13 or more decimals outside an SVG shape, as Rust prints an `f64` | Nearly always; print fewer decimals |
| Pix payment code ("copia e cola") as text | Always: the code cannot be paid |

Test the values of your application with `mask_pii`. A letter that is not
hexadecimal does not protect a value; hyphens as in a UUID, or an encoding
without long digit runs, do.

*Pages that must keep such a value.* There is no setting that exempts a path
or a value. Leave `enable_pii_masking` off and put the middleware on the other
routes yourself; it then runs in every environment, and handlers still get the
`PiiMasking` extension:

```rust,ignore
use rullst::middleware::from_fn;
use rullst::security::pii_masking_middleware;

// `customers` and `pix_checkout` are two `rullst::Router`s.
let masked = customers.layer(from_fn(pii_masking_middleware));
let app = masked.merge_axum(pix_checkout.into_axum()); // not masked
```

The layer covers only the routes that `customers` holds at that point, nested
ones included. Add the others, such as Nexus, before it: a route added after
`.layer` is not masked.

A QR code sent as a PNG image is not text and is never masked.

What the exceptions let through:

- a card number written without any separator inside a hexadecimal value of 32
  or more characters, or with its first or last group touching the hexadecimal
  characters of a key of 16 or more, as in a dump of payment terminal data;
- a number of 13 to 15 digits that makes up 16 characters with hexadecimal
  letters in a file name such as `scan.<16 characters>.png`, the form of the
  server's hashed asset names;
- a number spelled in groups of one to three digits among the coordinates of an
  SVG shape, or written as the decimals of one (`12.4111111111111111`).

In those places the digits of a hash or a drawing look the same. In every other
form a card number is masked as before: with spaces or hyphens, next to a word
or punctuation, in HTML, attributes, URLs and JSON strings. No check digit
decides, so other long personal numbers stay masked too. The prompt masking of
`rullst-ai` uses the same function; `DlpResponseLayer` and `redact_secrets` do
not.

### Browser and abuse controls

| Control | Owner | Reduces | Mechanism | Does not protect against |
| :--- | :--- | :--- | :--- | :--- |
| Double-submit CSRF | Core | Cross-site form and fetch writes using ambient cookies; since 13.0.0-alpha.6 BREACH recovery of the token from compressed pages ([compressed pages](#compressed-pages-and-breach)) | `rullst_csrf` cookie must match `X-CSRF-Token` or the `_token` form field, which carry the token masked per response (`CsrfToken::as_str()`) or the cookie value itself, compared in constant time. A `GET` for a static file never mints the token; it only reuses an existing cookie's. Static files are the paths below `[security]` `csrf_static_prefixes` (default `/static/`, `/.well-known/`) and the exact `csrf_static_paths` (default `/favicon.ico`, `/robots.txt`, `/sitemap.xml`, `/manifest.webmanifest`, `/sw.js`); since 13.0.0-alpha.6 a file extension no longer counts, so a dynamic `/report.json` page gets a token ([static files and the CSRF token](#static-files-and-the-csrf-token)) | State changes in `GET` handlers; a sibling subdomain that can set cookies; an XSS bug that reads the token; WebSocket upgrades |
| Exact machine endpoints | Core | Webhook and API routes that must skip browser CSRF | Exact method and path, authenticated (bearer digest, signed-webhook, per-resource address-token or mTLS verifier) before the CSRF exemption applies | A weak verifier you supply; replay unless your verifier checks freshness; an unsigned address-token body, which the handler must confirm at the source |
| Trusted-proxy resolution | Core | Spoofed `X-Forwarded-For` choosing the client identity | Forwarded headers read only from listed proxy networks, right to left | A listed proxy that forwards client headers unchanged; any host inside a listed network |
| Tenant context | Core | Client-chosen tenant headers | Only tenant context inserted by your authentication middleware is used | Missing ownership checks in handlers |
| Rate limit (`Server::rate_limit`) | Core | Per-peer request floods | In-memory token bucket per IPv4 address or IPv6 /64, at most 100,000 keys (LRU) | Multiple instances (each has its own budget), botnets, network-level DDoS |
| `RedisRateLimiter` | `rullst-security` (`redis-rate-limit` feature; facade `security-redis`) | Budgets shared across instances | Atomic fixed-window Lua script in Redis | Redis outages and failover semantics; call `require_distributed()` so a mock URL fails at startup |
| `rate_limit_middleware`, `RateLimiter` | `rullst-security` | Per-peer floods in one process | Fixed window, 16,384 keys, fails closed for new keys when full; the middleware adds a ceiling of admitted requests per minute per IPv6 /48 (480 by default, 120 to 4,096 with `[security] rate_limit_ipv6_48_per_minute`) | Same as the Core limiter; prefer one limiter per policy. All IPv6 clients of one /48 share the ceiling, so clients behind a large shared prefix can receive `429` under ordinary load ([shared IPv6 prefixes](crates/security.md#shared-ipv6-prefixes)) |
| `LoginGuard` | `rullst-security` | Password guessing on one identity | Progressive delay and an in-memory jail per hashed identity; `try_begin_attempt` counts an attempt before it is verified | Distributed guessing across identities; restarts and other instances (state is local); concurrent attempts on one identity when the handler calls `is_jailed` and `record_login_failure` instead of `try_begin_attempt` (they are counted only after they fail); anyone who knows an identity can jail it |
| `RedisLoginGuard` | `rullst-security` (`redis-rate-limit` feature; facade `security-redis`) | Password guessing across instances | Progressive delay and an atomic Lua failure window + jail key in Redis; `try_begin_attempt` counts an attempt before it is verified | Distributed guessing across different identities; Redis outages (every method returns `Err`, and the caller must refuse the login to fail closed); the same concurrency and lockout limits as `LoginGuard`, cluster-wide; an unbounded number of Redis keys; call `require_distributed()` so a mock URL fails at startup ([RedisLoginGuard](crates/security.md#redisloginguard)) |
| Honeypot (`HoneypotLayer`) | `rullst-security` | Automated scanners probing well-known paths | Exact trap paths; direct hits ban the socket peer for 15 minutes by default; a load a page initiated or a navigation its user started is refused without a ban | Scanners that avoid the paths, rotate addresses, send the browser headers that avoid the ban or drive a real browser; bans are per process and per IPv4 address or IPv6 /64 |
| `deception_trap_middleware` | `rullst-security` | The same, without bans | Global registry of exact trap paths; `403` plus telemetry | Anything beyond recording the probe |
| [`FormGuard`](crates/security.md#form-guard) (since 13.1.0) | `rullst-security` | Simple automated submissions of a public form | Signed time stamp in a hidden field (3 seconds to 2 hours by default) and a honeypot value; reports only, the handler decides | Reuse of one token until it expires, programs that wait, people paid to send; combine it with a rate limit |
| CSWSH guard | `rullst-security` | Cross-site WebSocket hijacking with ambient cookies | Exact `Origin` allowlist, or same host/port/scheme when no allowlist is set; missing `Origin` rejected by default | Non-browser clients (they can send any `Origin`); authentication of the socket itself |
| TOTP and recovery codes | `rullst-security` | Stolen passwords | RFC 6238 TOTP, ±1 step; `verify_totp_step_after` rejects replayed steps; HMAC-verified single-use recovery codes | Real-time phishing proxies; replay unless you persist the last accepted step |
| `AuditChain` | `rullst-security` | Silent edits to stored audit records | HMAC-SHA256 chain over sequence, time, fields and predecessor | Deleting the newest records without an external checkpoint; a stolen HMAC key |
| `FieldEncryptor` | `rullst-security` | Readable sensitive columns in a stolen database copy | AES-256-GCM with AAD and key IDs | An attacker with the key or with application access; key custody is yours |
| SRI tags | `rullst-security` | A compromised CDN serving altered JS or CSS | SHA-384 `integrity` attributes | Assets that legitimately change without regenerating the tag |
| JSON schema guard | `rullst-security` | Oversized, deep, duplicate-key or off-schema JSON | Size (2 MiB) and depth (32) limits, duplicate-key rejection, optional JSON Schema 2020-12 policy | Business-rule validation; the global guard passes non-JSON content types through |

### Static files and the CSRF token

The CSRF middleware gives every `GET` or `HEAD` without a valid
`rullst_csrf` cookie a new token (in the response cookie and as
`CsrfToken` for the handler), except for static files, which never mint
one. Since 13.0.0-alpha.6 a static file is decided by where the
application serves it, not by its extension:

| Setting | Default | Matches |
| :--- | :--- | :--- |
| `csrf_static_prefixes` | `["/static/", "/.well-known/"]` | Any path that starts with an entry |
| `csrf_static_paths` | `["/favicon.ico", "/robots.txt", "/sitemap.xml", "/manifest.webmanifest", "/sw.js"]` | Exactly an entry |

The defaults are what `Server` (`static/` under `/static/`) and the CLI
(`make:pwa` adds `/sw.js` and `/.well-known/assetlinks.json`) serve. A list
in `Rullst.toml` replaces its default, so repeat the defaults you still use:

```toml
[security]
csrf_static_prefixes = ["/static/", "/.well-known/", "/assets/"]
csrf_static_paths = ["/favicon.ico", "/robots.txt", "/humans.txt"]
```

In code, `SecurityConfig::default().with_csrf_static_prefix("/assets/")`
and `.with_csrf_static_path("/humans.txt")` add to the defaults (for
`apply_security_baseline`, `apply_security_baseline_shared`, or an
`Extension(SecurityConfig)` / `Extension(Arc<SecurityConfig>)`), and
`SecurityConfig::is_csrf_static_path(path)` answers for one path. A prefix
starts and ends with `/` (so `/static/` never matches `/statics`); `/`,
wildcards, route parameters, dot segments and duplicates fail validation and
the server refuses to start.

Every other path gets a token on its first visit whatever its extension, so
a dynamic `/report.json` page can render a form. Until 13.0.0-alpha.5 any
path ending in `.txt`, `.xml`, `.ico`, `.json`, `.css`, `.js`, `.png`,
`.jpg`, `.jpeg`, `.svg`, `.webp` or `.wasm` counted as static, which left
such pages without a token on a first visit. A file you serve outside these
paths now gets the `rullst_csrf` cookie when the visitor has none, unless
its response may be stored by shared caches (`Cache-Control: public`), which
never carries the cookie. With `[app] behavior = "13.1"` that is any
response whose `Cache-Control` has neither `no-store` nor `private`, such as
`max-age=300` or `no-cache` alone; a response without `Cache-Control` gets
`no-store` from the secure headers and keeps the cookie. Since 13.1.0 a
`304 Not Modified` never gets the cookie, under either behavior, so a
single-page application whose cached shell is revalidated gets the cookie from
its next ordinary answer: let it read an endpoint that answers `200` with
`no-store` before its first `POST`. A withheld
cookie is logged at `debug` level with the path, so `RUST_LOG=rullst_core=debug`
shows which page a visitor without the cookie came from. The settings change only token issuance:
`POST`, `PUT`, `PATCH` and `DELETE` need the token on every path.

Under either behavior, give every page that renders a form or the
`CsrfToken` the default `no-store` or `private`
(`rullst::cache_control::private`), never a policy a shared cache may store.
That holds for every visitor, not only a first one: a shared cache that
stores the page hands the masked token in its body, which unmasks to the
visitor's cookie value, to everyone after them. Applications that keep
`behavior = "13.0"` should check their form pages for this in particular.
`Server` runs the CSRF middleware outside every application layer, so it
sees the final `Cache-Control`. A standalone `csrf_middleware` sees only
what is set inside it: apply a `cache_control::public` or `private` layer
inside it (before it in `.layer` order), or the response is labelled after
the decision and gets the cookie whatever its policy.

### Compressed pages and BREACH

BREACH recovers a secret from a compressed HTTPS response when the same
response also shows text the attacker chooses (a search term, a form value
sent back with an error): the attacker makes the victim's browser send
guesses and watches how many bytes each compressed response takes, because
a guess that matches the secret compresses better. It needs the secret to be
the same in every response.

Since 13.0.0-alpha.6 the CSRF token is never the same twice in a page.
`CsrfToken::as_str()` returns `mask || (token XOR mask)` in URL-safe base64,
with a fresh random mask for every request, so two responses embed
different values (86 characters for the generated 32-character token) that
both unmask to the `rullst_csrf` cookie. The
middleware unmasks a `_token` field or `X-CSRF-Token` header and compares it
with the cookie in constant time; it still accepts the cookie value itself,
for clients that read the cookie and send it in the header, and nothing
else. The cookie is unchanged. Code that reads the cookie to render a form
(the `get_csrf_token` helper that `make:auth` generated before alpha.6)
should pass the value through `rullst::security::mask_csrf_token`;
`cargo rullst upgrade` reports it (`V13-CSRF-COOKIE-IN-PAGE`).

The two random values have different jobs, so they come from different
sources. The cookie token is the secret: the middleware mints each one from
a generator seeded for that token alone from the operating system's random
source. The mask is not a secret worth protecting on its own; it is sent in
the page next to the masked token, so anyone who reads the page has both.
Its only job is to make the bytes of every response different, so that a
compressed length never reveals the token, and for that it must be
unpredictable to an attacker who cannot read the page and must never repeat.
A CSPRNG gives both: since 13.0.0-alpha.6 (after the first alpha.6 masking
change, which called the operating system for every response) each thread
draws masks from its own ChaCha12 generator, seeded from the operating
system and reseeded after every 64 KiB of masks (about 2,000 responses),
which saves a system call per response. An attacker who could predict that
generator's output would already be reading the server's memory, which
holds the cookie tokens themselves. If the operating system's source fails
to mint a token or to seed or reseed a generator, the request answers
`500 CSRF token unavailable`; a page never embeds the token unmasked.

That is why the `Caddyfile` that `cargo rullst deploy` writes compresses
pages (`encode zstd gzip`) since 13.0.0-alpha.6. Masking covers the CSRF
token only. Any other secret an application puts in a compressed page next
to attacker-controlled input stays exposed: an API key or session value
printed into a page, a reset or invitation token shown on a page that also
echoes a query parameter, a personal value reflected beside a search box.
Do not put such secrets in pages; when one must be there, serve that route
uncompressed (exclude it from `encode` with a path matcher), mask it per
response the same way, or keep attacker-chosen text out of the response.

## What none of these layers do

- **Authorization.** No layer knows who owns a record. Check ownership and roles
  in every protected handler (`RbacGuard::authorize_owner_or_role`) and test
  the denial.
- **Injection-proof data access.** Use SQLx parameters or
  `sanitize_identifier`; WAF and RASP signatures are a backstop, not a parser.
- **Network-level protection.** Volumetric DDoS, TLS termination, firewalling
  and host hardening belong to your proxy, provider and operating system.
- **Shared state.** Bans, jails and most counters are per process. Multiple
  instances need the Redis limiter or your own shared store.
- **Certification.** Mounting these layers does not make an application
  OWASP-, PCI- or SOC 2-compliant.

To collect static evidence of which of these layers a project mounts (headers
and CSP, CSRF, cookie attributes, rate limiting on credential routes), run
`cargo rullst audit --report`; the [security report guide](security-report.md)
explains each check and its OWASP ASVS 5.0 Level 1 mapping. The
[external audit kit](external-audit-kit.md) packages scope, threat models, a
sample application and tooling for a third-party reviewer.

See the [`rullst-security` crate page](crates/security.md) for module details
and the [security architecture](security-architecture.md) for the deployment
checklist.
