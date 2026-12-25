# Rullst Security 🛡️
### *"Defense-in-Depth RASP, Cryptographic Vault & Runtime Protection for Rust"*

`rullst-security` provides authenticated field encryption, bounded defensive
middleware, local abuse controls, and security telemetry. Its RASP/DLP rules are
defense-in-depth heuristics: they reduce specific risks but do not establish
complete OWASP coverage, replace parameterized SQL/authorization, or certify the
application that mounts them. [Which security layer to use, and when](../security-layers.md)
compares these layers with the Core baseline and gives one recommended
production stack.

---

## ⚡ Capability & Lifecycle Matrix

| Subsystem | Lifecycle Status | Description |
| :--- | :---: | :--- |
| **Rullst Vault** | 🟢 `[Implemented]` | Authenticated AES-256-GCM encryption with 96-bit nonces, AAD, versioned envelopes, and keyring rotation. Key custody remains external. |
| **Bounded RASP** | 🟢 `[Implemented: defense in depth]` | ASCII signature matching plus one decoding pass for URI, headers, and bounded textual/JSON/XML/form bodies. Body media types are classified case-insensitively, with `+json`/`+xml` suffixes and prefixed form types, so every body axum's `Json` or `Form` extractor accepts is inspected. A stock PowerShell `User-Agent` product token (`PowerShell/7.4.1`, `WindowsPowerShell/5.1…`) is not treated as the `powershell` command keyword; execution syntax still blocks. Decoding and body inspection may allocate. |
| **Login Guard Tarpit** | 🟢 `[Implemented: local]` | Progressive delay decisions and bounded, expiring in-memory jails keyed by a hashed identity. `try_begin_attempt` counts an attempt before the password is verified, so at most `max_failures` attempts on one identity are verified per jail period, also when they arrive at once; `is_jailed` followed by `record_login_failure` counts only after a failure. The caller performs the returned delay. Telemetry names a jailed identity by a 12-digit SHA-256 prefix, never by the identity. |
| **Fixed-Window Rate Limiter** | 🟢 `[Implemented: local]` | In-memory limiter keyed from the verified socket peer: per IPv4 address and per IPv6 /64 (120 req/min default, IPv4-mapped IPv6 keyed as IPv4) plus an aggregate IPv6 /48 cap (480 admitted req/min by default, 120 to 4,096 with `[security] rate_limit_ipv6_48_per_minute` or `PeerRateLimiter`) in `rate_limit_middleware`, preventing a single /48 allocation from filling the 16,384-key peer table. Every IPv6 client inside one /48 shares that cap, and a /48 can hold many unrelated subscribers; a request its own /64 limit refuses is not counted against it. The per-client 120 is fixed ([shared IPv6 prefixes](#shared-ipv6-prefixes)). Each table tracks at most 16,384 keys and fails closed for new keys while full. It does not coordinate multiple processes. |
| **Redis Rate Limiter** | 🟢 `[Implemented: feature-gated foundation]` | `redis-rate-limit` uses an atomic fixed-window Lua script, namespace validation, hashed client keys and TTL-derived retry metadata. A limiter and its clones share one lazily opened multiplexed connection instead of connecting per check; the connection is replaced after a command that broke it, that got no reply within the client's response timeout (500 ms) or that Redis refused with `READONLY` (a primary demoted to replica), so the failing check returns its error and the next one reconnects. Empty/`mock_*` URLs select an explicit process-local test mode that tracks at most 16,384 client keys and denies new keys while all tracked windows are active; call `require_distributed()` at production startup. Windows must be at least 1 ms. A live contract proves independent clients share one Redis budget; cluster/failover remains application evidence. |
| **DLP & Secret Masking** | 🟢 `[Implemented: bounded]` | Masks complete PEM private-key blocks (PKCS#8 plain or encrypted, RSA, EC, DSA, OpenSSH and OpenPGP), AWS access-key patterns, and credentials in supported textual database URLs (`postgres`, `postgresql`, `mysql`, `redis` and `rediss`, the scheme in any ASCII case; an apostrophe in the password, raw or as `&#x27;`/`&#39;`, is masked with it unless the URL itself is written inside apostrophes). Textual responses are `text/*`, JSON, XML (including `+xml`), YAML and `application/javascript`. A `206` range that would need masking is withheld with `502` instead of losing its `Content-Range`; a `multipart/byteranges` response is checked part by part and withheld the same way when a textual part would need masking or the body cannot be split exactly (at most 256 parts, 8 KiB of headers per part). Each range is inspected on its own. Binary, compressed, streaming, unknown-size, and oversized bodies are not rewritten. |
| **Local SIEM Journals** | 🟢 `[Implemented: bounded local]` | `DurableSiemSpool` preserves synchronized unsigned SHA-256 frames. On Unix both spools create their file with mode `0600` and open it without following a symbolic link in the last path component. The opt-in `AuthenticatedSiemSpool` adds HMAC-SHA256 sequence/predecessor integrity, one active plus seven historical zeroized keys, byte/record quotas and fail-closed restart/forgery/ordering/external-change behavior. Whole-tail checkpoints, multi-writer coordination, retention, delivery, retry, acknowledgement and external adapters remain operator work. |
| **TOTP Multi-Factor Auth** | 🟢 `[Implemented: foundation]` | Six-digit SHA-1 TOTP generation/verification with a ±1 time-step window, percent-encoded `otpauth` URI builder, and subject-bound single-use recovery-code verifiers. Enrollment, transactional persistence, rate limits, and account policy remain application concerns. |
| **CSWSH Guard** | 🟢 `[Implemented]` | Exact normalized scheme/host/port validation for WebSocket origins, with a fail-closed default for missing origins. Without an allowlist, the Origin must match the `Host` (or HTTP/2 `:authority`) and, when known from a trusted proxy or HTTP/2 `:scheme`, the request scheme. |
| **HTML Sanitizer** | 🟢 `[Implemented: allowlist]` | `ammonia`'s default allowlist for user-supplied HTML; `sanitize_text` escapes for HTML text and quoted attributes only. Allowed links and images can still reference external sites. |
| **JSON Schema Guard** | 🟢 `[Implemented: bounded]` | Rejects malformed, duplicate-key, over-2 MiB and over-32-level JSON; a route-scoped JSON Schema 2020-12 policy checks shape, not business rules. The global guard passes non-JSON media types through. |
| **Honeypot and Decoy Routes** | 🟢 `[Implemented: local]` | Exact trap paths are refused; `HoneypotLayer` bans the direct peer's IPv4 address, or its whole IPv6 /64 (since 13.1.0; 13.0 banned the exact IPv6 address), for 15 minutes by default, and `deception_trap_middleware` only records. Bans are per process and avoided by rotating across wider ranges or hosts; clients that share an IPv6 /64 (including proxies or load balancer nodes numbered from one /64, when the application sees their addresses) share its ban, while peers under the well-known NAT64 prefix `64:ff9b::/96` are banned per embedded IPv4 address (a translator on any other prefix puts its IPv4 clients in one /64). Behind a reverse proxy, set `[security] trusted_proxies` so bans apply to visitors' addresses; behind a stateless translator on a network-specific prefix, do not mount `HoneypotLayer`, since every IPv4 visitor would share one ban. The telemetry ban record and the `warn` line name the range a ban covers. A hit a page initiated, and a navigation the person at the browser started (a link opened from a mail, a chat or a QR code, a typed address: `Sec-Fetch-Mode: navigate` with `Sec-Fetch-User: ?1`), are refused but not banned. This holds only over HTTPS: over plain HTTP browsers send no `Sec-Fetch-*` headers, so a lure without a referrer bans the visitor. The headers are client-sent: a scanner that sends them, or one that drives a real browser, is refused and recorded but not banned. |
| **Form Guard** | 🟢 `[Implemented: heuristic]` | Since 13.1.0, opt-in per form. A signed time stamp in a hidden field and a honeypot value show public form submissions that look automated; the guard reports and the application decides. Stateless, so a token can be sent again until it expires; a patient program or a person passes ([form guard](#form-guard)). |
| **LLM Prompt Filter** | 🟡 `[Implemented: heuristic]` | Fixed English phrase, chat-token, Markdown-beacon and invisible-character checks on `prompt`/`content`/`message` JSON fields. Zero-width joiners and non-joiners (emoji sequences, Persian, Indic scripts) are accepted and removed before matching; flag emoji whose tag characters spell a listed ISO 3166-2 subdivision code (England, Scotland, Wales, Texas and about 5,000 others) and one ideographic variation selector directly after a CJK ideograph (a Japanese name variant) are accepted since 13.1.0; Unicode tag characters and ideographic variation selectors anywhere else, bidirectional overrides, zero-width spaces and the other invisible controls are refused. Rephrased, translated or encoded instructions and indirect injection pass; legitimate text can be refused (any Markdown image beside a web URL). Raw HTML images are not inspected by this filter; `rullst-ai`'s guardrail inspects them. Since 13.1.0 the middleware inspects a body over 64 KiB on Tokio's blocking pool, at most one per available CPU at once (at least two, counted together with `RaspSecurityLayer`). |
| **Session Fingerprint (`zero_trust`)** | 🟡 `[Implemented: helper]` | HMAC of `User-Agent`, `Accept-Language` and the client /24 or /64. All inputs are client-controlled or shared; expect false mismatches after browser or network changes. Not a zero-trust architecture. |
| **Timing Guard** | 🟡 `[Implemented: coarse]` | Pads responses to a minimum duration with jitter. Slower paths are not padded and the synthetic CPU work does not match a real password hash. |
| **Canonical Server security stack** | 🟡 `[Partial]` | CSP nonce identity is shared across Core and extended layers, but Core still owns the default Server CSRF/WAF/header/PII stack. Explicit composition is required. |
| **Distributed Rate Limiting Evidence** | 🟡 `[Partial]` | The Redis adapter is implemented, and the two-process [deployment acceptance](../deployment-acceptance.md) behind a Caddy proxy shares one Redis budget; eviction, failover and trusted-proxy deployment evidence remain required. The legacy no-argument `RateLimiter::try_with_distributed` still returns `DistributedBackendUnsupported` rather than guessing configuration. |

---

## 🔐 1. Rullst Vault (Authenticated AES-256-GCM)

`FieldEncryptor` provides authenticated encryption at rest (AEAD) with a
versioned envelope and keyring-assisted rotation. Applications can keep prior
keys readable while writing with a new key; deployment coordination, key
custody, data re-encryption, and retirement remain operator responsibilities.

### Usage Example

```rust
use rullst_security::vault::FieldEncryptor;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let master_key = [0x42u8; 32]; // 256-bit cryptographic key
    let sensitive_data = "user_ssn_123-45-6789";

    // Encrypt with key ID and Additional Authenticated Data (AAD)
    let encrypted = FieldEncryptor::encrypt_with_key_id(
        sensitive_data,
        master_key,
        "key-2026-v1",
        b"tenant-organization-id-42",
    )?;
    println!("Ciphertext Envelope: {}", encrypted);

    // Decrypt and verify authentication tag and AAD
    let decrypted = FieldEncryptor::decrypt_with_aad(
        &encrypted,
        master_key,
        b"tenant-organization-id-42",
    )?;
    assert_eq!(decrypted, sensitive_data);

    Ok(())
}
```

---

## 🛡️ 2. Runtime Application Self-Protection (RASP)

The RASP request inspector scrutinizes incoming requests before they reach your controllers:

```rust
use rullst_security::RaspInspector;

let is_sqli = RaspInspector::inspect_text("admin' OR '1'='1");
assert!(is_sqli);

let is_traversal = RaspInspector::inspect_uri("/files/../../../etc/passwd");
assert!(is_traversal);
```

Mount `RaspSecurityLayer` explicitly when the extended inspector is desired.
The default `rullst-core::Server` currently mounts the smaller Core WAF rather
than this layer; consolidation remains roadmap work.

The inspector matches case-insensitive signatures, raw and after one
percent-decoding pass, in the request target, every header except `Cookie`
and `Authorization`, and identity-encoded textual bodies up to 1 MiB. It does
not inspect multipart or binary bodies, does not undo double encoding, HTML
entities or SQL comments, and refuses ordinary text that contains a signature
(`../`, `sleep(`, `/bin/sh`). It reduces exposure to known payloads; it is not
an injection defense on its own.

---

<a id="shared-ipv6-prefixes"></a>

## 🚦 Rate limiting and shared IPv6 prefixes

`rate_limit_middleware` limits each IPv4 address and each IPv6 /64 to 120
requests per minute, and since 13.1.0 all IPv6 clients of one /48 together
to 480 admitted requests per minute unless configured. The /48 ceiling stops
a client that rotates /64s inside its allocation from filling the
16,384-key table, which would refuse every new client.

- **Who shares a /48.** A /48 is the prefix commonly delegated to a whole
  site: a campus or an office behind one prefix, the /64s of one IPv6 VPC,
  or a pool an operator numbers many unrelated subscribers from. At the
  default, four /64s at their own limit use the 480 up; the other clients of
  that prefix then receive `429` until the window ends.
- **What does not use it up.** A request that its own /64 limit refuses is
  not counted against the /48, so one client sending far past its limit
  spends at most its own 120.
- **When to come back (since 13.1.0).** The `429` of a used-up budget carries
  `Retry-After`: the seconds until its window ends, at the /48 ceiling the
  later of the two windows when the client's own is used up too. When the
  table is full the `429` has no `Retry-After`, because no window of the
  refused client says when a place is free.
- **Setting the ceiling (since 13.1.0).** Set it in `Rullst.toml`:

  ```toml
  [security]
  rate_limit_ipv6_48_per_minute = 960  # default 480; 120 to 4096
  ```

  The middleware reads it from the configuration a `Server` published
  (`RullstConfig::global()`), once, at the first request it handles; a
  `Server` refuses to start with a value outside 120 to 4,096 and names the
  setting. Without a `Server`, publish the configuration with
  `RullstConfig::set_global` before the first request, or build the limiter
  in code and mount it with `peer_rate_limit_middleware`:

  ```rust
  use rullst::web::axum::Router;
  use rullst_security::{PeerRateLimiter, RateLimitError, peer_rate_limit_middleware};

  fn limited(app: Router) -> Result<Router, RateLimitError> {
      // Or `PeerRateLimiter::from_security_config(&config.security)?`.
      let limiter = PeerRateLimiter::new().try_with_ipv6_48_per_minute(960)?;
      Ok(app.layer(rullst::middleware::from_fn(move |req, next| {
          peer_rate_limit_middleware(limiter.clone(), req, next)
      })))
  }
  ```

  `try_with_ipv6_48_per_minute` returns
  `RateLimitError::Ipv6PrefixCeilingOutOfRange` outside the same range. A
  published configuration that skipped validation with a value outside it
  makes `rate_limit_middleware` log an error naming the setting and answer
  `500` to every request.
- **Why 120 to 4,096.** The ceiling is never below the per-client limit of
  120: lower, one IPv6 client would be refused by its /48 before its own
  limit. A ceiling of exactly 120 lets one client of a /48 use the whole
  budget of its prefix. The upper bound keeps one /48 to about half of the
  16,384-key table: a client's key lasts one minute from its first request
  and the /48 window restarts on its own, so a /48 can hold keys of two
  windows, about 8,192 at 4,096. Between those bounds the ceiling admits
  ceiling / 120 clients of one /48 at their full limit. Both limits use
  fixed one-minute windows, without burst. The per-client limit of 120 is
  not configurable.
- **No way to turn it off.** There is no setting without a ceiling: with
  none, one routed /48 (65,536 /64s, which some hosting providers and tunnel
  brokers hand out to a single customer) fills the 16,384-key table within
  a minute, and every new client is then refused until the keys expire. If
  your clients share prefixes larger than 4,096 requests per minute can
  serve, do not mount `rate_limit_middleware`: write your own middleware on
  `RateLimiter::new(max, window)` and `check(key)` with the key you need, or
  use Core's limiter (`Server::rate_limit`, or `rullst::rate_limit_middleware`
  with a `rullst::RateLimiter`), which keys per IPv4 address or IPv6 /64, has
  no /48 ceiling and does not read this setting. Its table evicts the least
  recently used keys instead of refusing new clients.

---

<a id="login-guard"></a>

## 🚫 3. Anti-Bruteforce Login Guard & Tarpit

Count the attempt **before** the password is verified. `try_begin_attempt`
checks the jail and counts the attempt under one lock, so at most
`max_failures` attempts on one identity are verified per jail period, also
when they arrive at the same time. The attempt that reaches the limit is
still verified and creates the jail; a correct password clears it.

```rust,no_run
use rullst_security::{LoginAttempt, LoginGuard};

/// `verify` is the application's password check.
async fn login(guard: &LoginGuard, account: &str, verify: impl FnOnce() -> bool) -> bool {
    // Defaults: 5 attempts in 10 minutes, then a 15-minute local jail.
    match guard.try_begin_attempt(account) {
        LoginAttempt::Jailed { .. } => false,
        LoginAttempt::Admitted { failure_delay, .. } => {
            if verify() {
                guard.record_login_success(account);
                return true;
            }
            // The attempt is already counted: only wait the tarpit delay.
            tokio::time::sleep(failure_delay).await;
            false
        }
    }
}
```

`is_jailed`, verify, `record_login_failure` (the only order before 13.1.0)
still works, but it counts an attempt only after it failed: every attempt of
a parallel burst that passed `is_jailed` is verified, and the jail stops only
the requests that arrive later. Per address, a rate limit on the login route
bounds such a burst; per account, only `try_begin_attempt` does.

What the guard does not do:

- **Victim lockout.** Anyone who knows an identity can jail it for
  `jail_duration` with `max_failures` wrong passwords. Keying the guard by
  account and client address together limits this to one address.
- **Reset by success.** `record_login_success` removes the counter and the
  jail of its identity. A guard keyed only by client address is therefore
  reset by a successful login to any account from that address.
- **Canonical identities.** The identity is hashed as given after trimming:
  `Alice@example.com` and `alice@example.com` are two identities. Pass the
  canonical form your account lookup uses.
- **Telemetry.** A new jail is recorded as `LOGIN_JAIL_TRIGGERED` with the
  first 12 hexadecimal digits of the identity's SHA-256 digest, not the
  identity (an identity that is an IP address is the event's client
  address). The prefix hides the identity from a reader of the event; it can
  be matched against a list of known identities.

### RedisLoginGuard

For multi-instance deployments that need shared failure counters and jails,
enable the `redis-rate-limit` feature (or `security-redis` on the `rullst`
facade) and use `RedisLoginGuard`, calling `require_distributed()` at
production startup. The methods are the same, asynchronous and fallible:

```rust,ignore
use rullst_security::{LoginAttempt, LoginGuardError, RedisLoginGuard};

async fn login(
    guard: &RedisLoginGuard,
    account: &str,
    verify: impl FnOnce() -> bool,
) -> Result<bool, LoginGuardError> {
    // `?` fails closed: while Redis is unreachable the login is refused.
    match guard.try_begin_attempt(account).await? {
        LoginAttempt::Jailed { .. } => Ok(false),
        LoginAttempt::Admitted { failure_delay, .. } => {
            if verify() {
                guard.record_login_success(account).await?;
                return Ok(true);
            }
            tokio::time::sleep(failure_delay).await;
            Ok(false)
        }
    }
}
```

- **Redis outages.** While Redis is unreachable every method returns
  `Err(LoginGuardError::Backend)`, after at most the client's connection
  timeout (1 s) or response timeout (500 ms). The in-process `LoginGuard`
  fails closed by itself; here the caller chooses, and
  `guard.is_jailed(id).await.unwrap_or(false)` turns the guard off for as
  long as the outage lasts. Propagate the error and refuse the login. After
  a timed-out reply or a `READONLY` reply the guard opens a new connection
  on the next call, so it recovers when Redis does.
- **One script per attempt.** The jail check, the counter and the jail are
  one atomic Lua script, so the limit holds across instances. A jail and a
  lockout are cluster-wide too: the victim-lockout and reset-by-success
  points above apply to every instance at once.
- **Identity limits.** After trimming, an identity must be 1 to 1,024 bytes;
  anything else is `LoginGuardError::InvalidIdentity`. The identity usually
  comes from the request, so answer it as a failed login, not as a server
  error.
- **Redis memory.** Each identity with a counted attempt holds one key for
  `window_duration` (10 minutes by default) and each jail one key for
  `jail_duration`. Key length is bounded (your prefix plus a SHA-256
  digest), the number of keys is not: `LoginGuard` keeps at most 100,000
  identities, Redis keeps what it is sent. Under `maxmemory` with a
  `volatile-*` or `allkeys-*` eviction policy a flood of identities can
  evict jails; with `noeviction` the script fails and the guard returns
  `Err`. Put a rate limit in front of the login route to bound the number
  of identities.
- **What is tested against a live server.** The live contract in CI runs
  against a disposable Redis 7.4: three sequential failures, the jail, a
  clear, two clients sharing one jail, a parallel burst of 40 attempts over
  two clients (five admitted) and the counter expiring with its window.
  Replacing the connection after a silent host or a `READONLY` reply is
  tested against an in-process fake server. Failover between real servers,
  Redis Cluster and eviction under memory pressure are not tested.

---

<a id="form-guard"></a>

## 📨 Spam in public forms (since 13.1.0)

A contact, waitlist or feedback form receives messages that CSRF, the WAF and
rate limits let through, because nothing in the request is an attack.
`FormGuard` adds two signals without a cookie, JavaScript, a database or
another service: how long the form was open (a time stamp signed with
HMAC-SHA256 in a hidden field) and whether a field that people do not see was
filled in. It is opt-in: no generated project or `Server` setting uses it.

```rust
use rullst::extract::{Extension, Form};
use rullst::response::{IntoResponse, Redirect, Response};
use rullst::security::CsrfToken;
use rullst::security::runtime::SecurityError;
use rullst::security::runtime::form_guard::{FormCheck, FormGuard, contains_link};
use rullst::{Markup, html};

#[derive(serde::Deserialize)]
struct Contact {
    message: String,
    #[serde(default)] // a missing field is an empty string: `Invalid`
    form_stamp: String,
    #[serde(default)]
    leave_empty: String,
}

/// Call it once at start-up, with `rullst::auth::get_app_key()?` for example,
/// and add the guard to the routes: `.layer(Extension(guard))`.
fn contact_guard(app_key: &[u8]) -> Result<FormGuard, SecurityError> {
    // 3 seconds to 2 hours; change them with `try_with_times(min, max)`.
    FormGuard::try_new(app_key, "contact")
}

fn contact_form(csrf: &CsrfToken, stamp: &str, message: &str, notice: &str) -> Markup {
    html! {
        <form method="post" action="/contact">
            <input type="hidden" name="_token" value={csrf.as_str()} />
            <input type="hidden" name="form_stamp" value={stamp} />
            <p id="contact-notice">{notice}</p>
            <label for="message">Message</label>
            <textarea id="message" name="message" required
                aria-describedby="contact-notice" autofocus?={!notice.is_empty()}>{message}</textarea>
            <div class="form-extra" aria-hidden="true">
                <label for="leave_empty">Leave this field empty</label>
                <input id="leave_empty" name="leave_empty" tabindex="-1" autocomplete="off" />
            </div>
            <button>Send</button>
        </form>
    }
}

async fn show_contact(
    Extension(csrf): Extension<CsrfToken>,
    Extension(guard): Extension<FormGuard>,
) -> Markup {
    contact_form(&csrf, &guard.issue(), "", "")
}

async fn send_contact(
    Extension(csrf): Extension<CsrfToken>,
    Extension(guard): Extension<FormGuard>,
    Form(form): Form<Contact>,
) -> Response {
    let looks_automated = match guard.check(&form.form_stamp, &form.leave_empty) {
        FormCheck::Accepted => false,
        FormCheck::Expired | FormCheck::Invalid => {
            // The text comes back with a new time stamp.
            let notice = "This page was open for too long. Please send your message again.";
            return contact_form(&csrf, &guard.issue(), &form.message, notice).into_response();
        }
        // `Suspicious`, and any result a later version adds.
        _ => true,
    };
    let marked = looks_automated || contains_link(&form.message);
    save_message(&form.message, marked).await;
    Redirect::to("/contact/thanks").into_response()
}

/// Your storage: a person reviews the marked messages later.
async fn save_message(message: &str, marked: bool) {
#   assert_eq!(message, "Hi <there>");
#   assert!(!marked);
    // INSERT INTO messages (body, marked_as_spam) …
}
#
# #[rullst::runtime::main]
# async fn main() -> Result<(), Box<dyn std::error::Error>> {
#     use rullst::web::axum::{Router, body::Body, http::Request, routing::get};
#     use rullst::web::tower::ServiceExt;
#     use std::time::{Duration, SystemTime};
#     let guard = contact_guard(b"0123456789abcdef0123456789abcdef")?;
#     let app = Router::new()
#         .route("/contact", get(show_contact).post(send_contact))
#         .layer(Extension(guard.clone()))
#         .layer(rullst::middleware::from_fn(rullst::security::csrf_middleware));
#     let page = app.clone().oneshot(Request::get("/contact").body(Body::empty())?).await?;
#     let cookie = page.headers()["set-cookie"].to_str()?.split(';').next().unwrap_or("").to_string();
#     let token = cookie.split_once('=').ok_or("cookie")?.1.to_string();
#     let html = rullst::body::to_bytes(page.into_body(), 65_536).await?;
#     let html = std::str::from_utf8(&html)?;
#     assert!(html.contains(r#"<input type="hidden" name="form_stamp" value="aaaa"#), "{html}");
#     assert!(!html.contains("style="));
#     let post = |stamp: String| {
#         Request::post("/contact")
#             .header("cookie", &cookie)
#             .header("content-type", "application/x-www-form-urlencoded")
#             .body(Body::from(format!(
#                 "_token={token}&message=Hi+%3Cthere%3E&form_stamp={stamp}&leave_empty="
#             )))
#     };
#     let ago = |seconds| guard.issue_at(SystemTime::now() - Duration::from_secs(seconds));
#     let saved = app.clone().oneshot(post(ago(60))?).await?;
#     assert_eq!(saved.status(), 303);
#     let again = app.oneshot(post(ago(3 * 60 * 60))?).await?;
#     assert_eq!(again.status(), 200);
#     let again = rullst::body::to_bytes(again.into_body(), 65_536).await?;
#     let again = std::str::from_utf8(&again)?;
#     assert!(again.contains("autofocus>Hi &lt;there&gt;</textarea>"), "{again}");
#     assert!(!html.contains("autofocus"));
#     Ok(())
# }
```

The strict CSP needs no exception. Hide the extra field in your stylesheet:

```css
.form-extra {
  position: absolute;
  width: 1px;
  height: 1px;
  overflow: hidden;
  clip-path: inset(50%);
}
```

- **The honeypot field.** It is an ordinary text field, because many
  programs skip `type="hidden"`. `aria-hidden` on the wrapper and `tabindex="-1"` keep it
  from screen readers and the keyboard, the label tells what to do where the
  stylesheet did not load, and `autocomplete="off"` asks browsers not to fill
  it in. Some ignore that, so do not call the field `email`, `phone`, `url`
  or another name they know.
- **What it stops.** Simple automated submissions: programs that post without
  loading the form, within seconds or with every field filled in.
- **What it does not stop.** Nothing is stored, so one token can be sent any
  number of times until it expires: put a [rate limit](#shared-ipv6-prefixes)
  on the route too. A program that waits and leaves the field empty, or a
  person paid to send messages, is `Accepted`.
- **Keep suspicious messages.** Password managers and autofill can fill in the
  hidden field or let a person submit within three seconds. `Suspicious` is a
  reason to mark a message, not to discard it.
- **Showing the form again.** After `Expired` or `Invalid`, issue a new token;
  sending that page again within three seconds is `Suspicious(TooFast)`, so
  the message is stored, marked. After a validation error of another field,
  send the token that came in back instead of a new one, for the same reason.
  The notice describes the message field, which receives the focus, because a
  live region such as `role="status"` that is already filled when a page loads
  is usually not announced. This form was not tested with screen readers.
- **PII masking.** With `[security] enable_pii_masking = true`, staging and
  production also mask e-mail addresses and long digit runs in the text shown
  again (13 or more digits with at most two spaces or hyphens between them,
  which includes `+55 11 99999-0000`), and the person must type them again. To
  refuse a message that still holds the masked form instead of storing it,
  take `Option<Extension<PiiMasking>>` as a handler argument, call
  `masking.review("", &form.message)` when it is present, and show the form
  again for `MaskedInput::Refuse`
  ([masked edit forms](../security-layers.md#masked-edit-forms-and-identifiers)).
  The token has no digits, so masking leaves it unchanged.
- **Clocks and caches.** A time stamp later than the server's clock (the clock
  stepped back, or two instances disagree) is `Suspicious(IssuedInFuture)`,
  and a difference between instances counts towards the age. Do not let a
  shared cache keep the page: every visitor would get the same old token.
- **Links.** `contains_link` is a separate function for plain text. It
  recognises `scheme://…`, `www.…` and a domain followed by a path when it
  ends in `.com`, `.net`, `.org` or two lowercase letters other than `js` and
  `ts` (`bit.ly/abc`). What it recognises may change between versions. It
  does not report `example.com` alone, other endings without a scheme, file
  names or e-mail addresses; `main.rs/lib.rs` is reported, since it has the
  form of a domain and a path.

---

## 📱 4. Multi-Factor Authentication (TOTP MFA)

```rust
use rullst_security::{
    build_otpauth_uri, generate_mfa_secret, generate_totp_code, verify_totp_code,
};

let secret = generate_mfa_secret();
let otp_uri = build_otpauth_uri("Rullst SaaS", "alice@example.com", &secret);
let current_code = generate_totp_code(&secret);

// Validate 6-digit code submitted by user
let is_valid = verify_totp_code(&secret, "123456");
```

The secret must be encrypted at rest. Recovery helpers return plaintext codes
only at enrollment and salted HMAC verifiers for storage; consume/delete must be
one durable transaction. The application still owns replay/attempt limiting,
enrollment confirmation, recovery UX, audit and clock-monitoring policy.
