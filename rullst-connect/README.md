# Rullst Connect 🦀

[![Crates.io](https://img.shields.io/crates/v/rullst-connect.svg?style=for-the-badge&logo=rust)](https://crates.io/crates/rullst-connect)
[![Downloads](https://img.shields.io/crates/d/rullst-connect.svg?style=for-the-badge)](https://crates.io/crates/rullst-connect)
[![Documentation](https://img.shields.io/docsrs/rullst-connect?style=for-the-badge&logo=docs.rs)](https://docs.rs/rullst-connect)
[![Build](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/ci.yml?style=for-the-badge&logo=github)](https://github.com/Rullst/Rullst/actions/workflows/ci.yml)
[![License](https://img.shields.io/crates/l/rullst-connect?style=for-the-badge)](https://opensource.org/licenses/MIT)

**Rullst Connect** is the async OAuth 2.0 and OpenID Connect client of the
Rullst framework. Each sign-in provider implements one `Provider` trait and
returns a common `ConnectUser`; it also works in plain Axum or Actix
applications.

**Maturity: Extension** ([tiers](https://rullst.github.io/Rullst/book/maturity.html)).

## 🛡️ Security Engineering

Rullst Connect uses layered tests and repository security checks. CI badges report the
state of those checks for the referenced commit; they are not an absolute security guarantee.

| Security Audit | Status | Description |
| :--- | :---: | :--- |
| **OpenSSF Scorecard** | [![OpenSSF Scorecard](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fapi.scorecard.dev%2Fprojects%2Fgithub.com%2FRullst%2FRullst&query=%24.score&label=OpenSSF%20Scorecard&style=flat-square)](https://scorecard.dev/viewer/?uri=github.com/Rullst/Rullst) | Current public supply-chain practice score; not a security certification |
| **Codecov** | [![Framework library coverage](https://codecov.io/github/Rullst/Rullst/branch/main/graph/badge.svg?component=framework_libraries)](https://codecov.io/gh/Rullst/Rullst) | Blocking 90% target for the measured framework-library scope; repository aggregate remains separately visible |
| **OpenSSF Best Practices** | [![OpenSSF Best Practices](https://www.bestpractices.dev/projects/13360/badge)](https://www.bestpractices.dev/projects/13360) | Current project badge from the official programme |
| **Release Provenance** | [![Release](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/release.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/release.yml) | Provenance attestations for release artifacts; no SLSA level is claimed here |
| **On-demand fuzzing** | [![Fuzzing](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/fuzzing.yml?branch=main&style=flat-square&label=Fuzzing)](https://github.com/Rullst/Rullst/actions/workflows/fuzzing.yml) | Manual time-bounded targets; no continuous OSS-Fuzz claim |
| **Property tests** | [![Proptest](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/proptest.yml?branch=main&style=flat-square&label=Proptest)](https://github.com/Rullst/Rullst/actions/workflows/proptest.yml) | Scheduled/manual bounded invariant evidence |
| **Miri research matrix** | [![Miri](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/miri.yml?branch=main&style=flat-square&label=Miri)](https://github.com/Rullst/Rullst/actions/workflows/miri.yml) | Manual bounded evidence; the selected client scope is strict, while network and provider paths remain outside Miri |
| **Kani research harnesses** | [![Kani](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/kani.yml?branch=main&style=flat-square&label=Kani)](https://github.com/Rullst/Rullst/actions/workflows/kani.yml) | Manual bounded formal evidence, not proof of the complete protocol surface |
| **CodeQL SAST** | [![CodeQL](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/codeql.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/codeql.yml) | Advanced semantic code analysis |
| **Supply Chain** | [![Supply Chain](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/supply-chain.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/supply-chain.yml) | Cargo Deny (vulnerable, unmaintained or banned crates, licenses) and Cargo Audit (RustSec advisories) |
| **Benchmark CI** | [![Benchmark](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/bench.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/bench.yml) | Continuous performance regression testing |
| **Cargo SemVer** | [![Semver Checks](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/semver.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/semver.yml) | Strict SemVer API breakage checks |
| **Cargo Machete** | [![Machete](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/machete.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/machete.yml) | Detecting unused and bloated dependencies |
| **Spellcheck CI** | [![Spellcheck](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/spellcheck.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/spellcheck.yml) | Automated typo detection across docs and code |
| **Mutation Testing** | [![Mutants](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/mutants.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/mutants.yml) | Mutation testing for test suite robustness |
| **Secret Scanning** | [![Trufflehog](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/trufflehog.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/trufflehog.yml) | Automated CI prevention of leaked credentials |
| **Unsafe Policy** | [![Unsafe](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/unsafe-policy.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/unsafe-policy.yml) | Audits unsafe usage within the workflow's declared scope |
| **Panic Policy** | [![Panics](https://img.shields.io/github/actions/workflow/status/Rullst/Rullst/zero-panics.yml?style=flat-square&label=%20)](https://github.com/Rullst/Rullst/actions/workflows/zero-panics.yml) | Graceful error handling across the framework |

## ✨ Features

- 🚀 **Async & Fast**: Built on top of `tokio` and `reqwest`.
- 🧩 **Standardized**: All providers return a unified `ConnectUser` struct.
- 🛡️ **Type-Safe**: Robust error handling using `thiserror` (`ConnectError`).
- 🔌 **Framework-neutral core**: Native callback extractors exist for Axum and
  Actix; `AuthCallback` remains a plain deserializable type for other hosts.
- 🔐 **Login challenge store** (v13): `challenge::begin_login` and
  `finish_login` keep state + PKCE + OIDC nonce in a `ChallengeStore` (bounded
  memory, or the application's own SQLite, PostgreSQL or MySQL pool with the
  `sqlite`, `postgres` or `mysql` feature) behind an opaque 256-bit id in a
  short `HttpOnly`, `SameSite=Lax` cookie, and consume each challenge exactly
  once with an atomic `DELETE … RETURNING` (a locked `SELECT` then `DELETE` on
  MySQL). No `tower-sessions` store is needed.
- 🔐 **Managed callback transaction**: The optional Axum/tower-sessions path
  generates, stores, expires, validates, and consumes state + PKCE + OIDC nonce.
- 🔄 **Bounded automatic refresh**: A user-bound, redacting static coordinator
  detects token expiry, prevents overlapping refresh calls and reuses a valid
  result for waiting callers.
- 🔏 **Encrypted token snapshots**: AES-256-GCM envelopes preserve validated
  refresh generations across restarts, authenticate provider/account ownership,
  support explicit key IDs, and keep durable storage under application control.
- 🗄️ **Opt-in local SQLite lifecycle**: The `sqlite` feature adds encrypted
  shared-local snapshots, a persisted entry ceiling, restart recovery, and
  exact generation compare-and-swap so a stale local process cannot overwrite
  a newer token rotation.
- 🚪 **Typed remote revocation**: Access and refresh tokens are distinct API
  operations. Google, GitHub, Discord, Apple, Auth0 and Cognito have bounded
  protocol adapters; unsupported providers fail explicitly and offline
  credentials remain network-free.
- 🔐 **OIDC Security**: Strict discovery validation plus isolated JWKS caches with TTL, single-flight refresh on unknown `kid` (at most once per 30 seconds), and bounded stale-if-error behavior.
- 🏢 **Explicit Corporate Proxy**: First-class HTTP(S) proxy clients, including bounded Basic proxy authentication without credentials in the endpoint URL.
- 📺 **Device Flow**: RFC 8628 device authorization for headless CLI and Smart
  TV auth through `Provider::request_device_code`/`poll_device_token`; the
  GitHub adapter implements it and other providers return an explicit error.
- 🛠️ **Testing**: Typed network-free provider fallbacks plus an explicitly
  mounted, loopback-only signed OIDC fixture with one-shot codes, PKCE, nonce,
  EdDSA ID tokens and JWKS.

> 📚 **Important Documents:**
> - [CHANGELOG.md](https://github.com/Rullst/Rullst/blob/main/CHANGELOG.md): See what's new.
> - [ISSUES](https://github.com/Rullst/Rullst/issues): Any issue? Please report.
> - [AUDIT.md](https://github.com/Rullst/Rullst/blob/main/AUDIT.md): Repository audit record; current workflow evidence remains authoritative.

## 📦 Supported Providers

Official support for 11 core providers:

1. **Google**
2. **GitHub** (OAuth 2.0, not OpenID Connect: `ConnectUser::id` is the
   numeric account id of `GET /user`, which never changes, never the login
   name. From 13.0.0-alpha.3 `email` is the address `GET /user/emails` marks
   `primary` and `email_verified` is its `verified` flag; the default
   `user:email` scope grants the call. When it fails or lists no primary
   address, `email` is the public profile address and `email_verified` is
   `None`)
3. **Microsoft / Azure AD**, two adapters:
   - `MicrosoftOidcProvider` (v13, from 13.0.0-alpha.3) signs in with OpenID
     Connect for an explicit `MicrosoftTenant`: `Common` (any Entra ID
     organization and personal accounts), `Organizations`, `Consumers` or one
     directory ID (`MicrosoftTenant::parse` reads `common`,
     `organizations`, `consumers` or a GUID). It verifies the RS256 ID token
     against `https://login.microsoftonline.com/<tenant>/discovery/v2.0/keys`,
     requires the issuer `https://login.microsoftonline.com/<tid>/v2.0` of
     the token's own `tid` and refuses a `tid` the tenant choice does not
     admit. `ConnectUser::id` is `<tid>:<oid>`, Microsoft's stable key for a
     user (`sub` is pairwise per application). `email` is the optional
     `email` claim, which Microsoft does not verify; `email_verified` is
     `Some(true)` only when the token also carries the optional claim
     `xms_edov: true` (request `email` and `xms_edov` in the app
     registration's Token configuration), otherwise `None`. Its
     `get_user_from_token` always returns an error: the identity comes only
     from the code exchange.
   - `MicrosoftProvider` reads Microsoft Graph `/me` through the multi-tenant
     `common` authority, so any Entra tenant and personal Microsoft accounts
     can sign in, and returns no tenant ID; `email` is Graph `mail` or,
     failing that, `userPrincipalName`, which tenant administrators control
     and which may not be a mailbox, so `email_verified` is `None`. Never link
     accounts or grant tenant access on it.
4. **Apple** (Sign in with Apple; `AppleProvider::verify_signing_key` checks
   at startup that the `.p8` key can sign the ES256 client secret, and
   `AppleProvider::name_from_user_field` reads the unsigned first-login name
   from the callback's `user` field, from 13.0.0-alpha.3)
5. **Auth0**
6. **AWS Cognito**
7. **Facebook**
8. **X (Twitter)** (Strict PKCE requirement; confidential clients authenticate
   to the token endpoint with HTTP Basic, `client_secret_basic`)
9. **Discord** (no automated test runs against a live account. A manual run on
   22 December 2026, with `begin_login`/`finish_login`, signed in twice with
   the same `ConnectUser::id`, a verified e-mail address and an avatar, renewed
   the access, revoked each kind of token and saw it refused afterwards;
   Discord also refused a wrong client secret, and a cancelled sign-in was
   `LoginError::Denied`. `name` is the username; the display name is
   `raw_data["global_name"]`)
10. **LinkedIn**
11. **OIDC (OpenID Connect Custom Provider)** (sends the client secret in the
    token request body unless discovery lists `client_secret_basic` without
    `client_secret_post`, in which case it uses HTTP Basic)

ID-token verification is implemented by Google, Apple, `MicrosoftOidcProvider`
and `OidcProvider`.
Those paths require signed `iss`, `aud`, `sub`, `exp` and `iat` claims, bind the
configured issuer/client, check a supplied `azp`, and reject an expected nonce
when the ID token is missing. Additional audiences are rejected because these
adapters have no independently configured trust list for other clients. The
other adapters expose OAuth access-token/UserInfo flows and reject requests
that require OIDC nonce validation; use `OidcProvider` with the appropriate
issuer when that guarantee is needed for Auth0, Cognito or another OIDC host.
Apple refresh verifies the returned ID token separately from its opaque access
token. A refresh response without an ID token cannot establish a fresh Apple
identity through this API.

### Tokens supplied by native or mobile clients

`Provider::get_user_from_token` is **not** a way to sign in a user whose app
sends you a provider access token. Except for Apple, it asks the provider's
userinfo or profile endpoint who owns the bearer token. That proves only that
the token is valid for *some* client of the provider, not that it was issued to
your `client_id`. Another app that holds a user's token for its own client ID
could replay it to your backend and be signed in as that user.

Sign users in with your own authorization-code exchange (`get_user` with state,
PKCE and, for OIDC, nonce), or with an ID token whose signature, issuer,
audience (your `client_id`), expiry and nonce are verified for your client.
Keep `get_user_from_token` for tokens your server obtained itself. Apple's
adapter treats its argument as an ID token and checks signature, issuer,
audience and expiry but no nonce, so a captured Apple ID token for your client
can be replayed until it expires.

v13 (since `13.0.0-alpha.1`) adds that audience-bound entry point for
Google and `OidcProvider`: `verify_id_token(id_token, expected_nonce)` verifies
the signature through the provider's rotating JWKS and requires the exact
issuer, `aud` equal to your `client_id` (and, when present, an `azp` equal to
it or, for Google, to a configured native presenter),
valid `exp`/`iat` and the nonce your server issued for that sign-in attempt. It
never calls userinfo. The returned `ConnectUser` carries the verified ID token
in `access_token`; there is no provider access or refresh token in this flow.

```rust,no_run
use rullst_connect::prelude::{ConnectError, ConnectUser, GoogleProvider};

async fn sign_in_native_google_user(
    google: &GoogleProvider,
    id_token: &str,
    nonce_issued_for_this_attempt: &str,
) -> Result<ConnectUser, ConnectError> {
    google
        .verify_id_token(id_token, nonce_issued_for_this_attempt)
        .await
}
```

Generate the nonce on your server, give it to the client for the provider
sign-in request, and consume it once, just like an OAuth `state`.

Android Credential Manager and iOS Google Sign-In request the ID token for your
server (web) client ID, so `aud` is that ID and `azp` is the Android or iOS
client ID. Configure the server client ID on `GoogleProvider` and list the
native client IDs with
`try_with_authorized_presenters(["ANDROID_CLIENT_ID", "IOS_CLIENT_ID"])` (at
most 16). `aud` must still equal the server client ID; any other `azp` is
rejected, and the authorization-code flow keeps requiring `azp` to equal the
server client ID.

Token responses may omit `expires_in`, but a supplied value must be an integer
from one second through 366 days, matching the managed refresh-state bound.
Negative, zero, excessive and malformed lifetimes fail closed instead of
wrapping to an unsigned lifetime or becoming an unknown expiry. The manual
callback state comparator also rejects an empty expected or returned state.

These are local signed-protocol contracts, not OpenID certification or proof
of a provider account's configuration. Applications own callback state,
account/tenant binding, account linking and durable session authorization.

Remote token revocation is deliberately narrower than login support. Use
`Provider::revoke_token` for an access token and
`Provider::revoke_refresh_token` for a refresh token; Auth0/Cognito accept only
the latter through these adapters, while GitHub accepts only the former. A
successful provider response does not clear application cookies, sessions,
cached identity, or durable token records—the host must commit that local
logout lifecycle. Provider revocation endpoints are intentionally idempotent in
several ecosystems, so HTTP success is protocol acceptance, not proof that the
token was valid immediately before the call.

## 🛠️ Installation

Add the package to your `Cargo.toml`. Native callback extractors are implemented
for Axum and Actix. Other hosts can deserialize the framework-neutral
`AuthCallback`; the compatibility `leptos` feature adds no Leptos runtime or
extractor.

Add `rullst-connect` to your project (the v12 line, `rullst-connect@12`, reached end of life on 16 October 2026):
```bash
cargo add rullst-connect
```

With no feature, the crate has the providers and `begin_login`; `AuthCallback`
and `finish_login` need one of the `axum`, `actix`, `leptos` or `rullst`
features (for example `cargo add rullst-connect --features axum`).

For the login challenge store in the application's database (`sqlite`,
`postgres` or `mysql`; `axum` adds `finish_login` and the callback extractor):

```toml
rullst-connect = { version = "=13.1.0-rc.2", features = ["axum", "postgres"] }
```

For the Axum flow with a `tower-sessions` store:

```toml
rullst-connect = { version = "=13.1.0-rc.2", features = ["axum-session"] }
tower-sessions = "0.15"
```

Or manually add it to your `Cargo.toml`:
```toml
[dependencies]
rullst-connect = "=13.1.0-rc.2"
tokio = { version = "1.52", features = ["full"] }
```

In a Rullst application, enable the `oauth` feature of `rullst` instead
(`oauth-sqlite`, `oauth-postgres`, `oauth-mysql` and `oauth-mock` add the
matching features); the crate is then `rullst::connect`.

## 🚀 Quick Start

### 1. Initialize the Provider
Choose your provider and pass your credentials and callback URL:

```rust
use rullst_connect::prelude::*;

let github = GithubProvider::try_new(
    "YOUR_CLIENT_ID",
    SecretString::from("YOUR_CLIENT_SECRET".to_string()),
    "http://localhost:3000/auth/github/callback",
)?;
```

`try_new` validates the callback URL without panicking. HTTPS is required except for
the exact loopback hosts `localhost`, `127.0.0.1`, and `::1`; names such as
`localhost.evil` are rejected. The infallible `new` constructors, deprecated in 12.0.0,
were removed in 13.0.0-alpha.6; providers declared with `define_provider!` get only
`try_new` as well.

### Credential modes and offline tests

Every provider exposes `credential_mode() -> CredentialMode`. An empty credential or a
value beginning with `mock_` selects `CredentialMode::Mock` and installs a transport that
never accesses the network. That mode needs the Cargo feature `mock` (`oauth-mock` on the
`rullst` facade). Without it, `try_new`, `Connect::driver` and `OidcProvider::discover`
return `ConnectError::InvalidConfiguration` for the field `credentials`, so a missing
production secret fails when the provider is built and never becomes a working
authentication bypass. Enable the feature only in development and test builds.

```toml
[dev-dependencies]
rullst-connect = { version = "=13.1.0-rc.2", features = ["mock"] }
```

In mock mode the authorization URL is the configured `redirect_url` with the fixed
`code=mock_authorization_code`, the `state` and any PKCE challenge, as a real provider
redirects after consent, so the browser flow runs locally without a login page (Apple's
mock also uses a query string instead of a form post). Mock profiles use the reserved
`example.invalid` email domain. For a real protocol exchange, use the signed `mock_idp`
fixture below.

### Signed local OIDC fixture

With the `axum` feature, applications can mount a real local protocol fixture:

```rust,no_run
use rullst_connect::mock_idp::{MockIdpConfig, mock_router_with_config};

# async fn run() -> Result<(), Box<dyn std::error::Error>> {
let issuer = "http://127.0.0.1:8080";
let config = MockIdpConfig::try_new(
    issuer,
    "local-test-client",
    "local-test-secret",
    "http://127.0.0.1:3000/auth/callback",
)?;
let listener = tokio::net::TcpListener::bind("127.0.0.1:8080").await?;
axum::serve(listener, mock_router_with_config(config)).await?;
# Ok(())
# }
```

The fixture exercises discovery, exact client/callback binding, expiring
one-shot codes, optional nonce, S256 PKCE, EdDSA ID-token verification, JWKS and
bearer-protected userinfo. The signing seed and credentials are predictable test
material. Keep the listener on loopback; this is not a login UI, consent server,
refresh-token service, federation implementation or conformance suite. See the
[local OIDC testing tutorial](https://rullst.github.io/Rullst/book/tutorials/48-local-oidc-testing.html).

### Explicit corporate proxy

Live providers can receive a first-class proxy-aware transport without relying
on ambient `HTTP_PROXY` state:

```rust
use rullst_connect::client::ReqwestClient;
use std::sync::Arc;

let proxy = ReqwestClient::try_with_proxy_basic_auth(
    "https://proxy.corp.example:8443",
    "proxy-user",
    proxy_password,
)?;
let github = github.with_http_client(Arc::new(proxy));
```

With the `retry` feature, a provider's `with_retry` replaces its transport with
a new direct client, so call it before `with_http_client`, or not at all: the
proxy constructors already apply the bounded retry policy.

`OidcProvider::discover` fetches its metadata before `with_http_client` can
apply, so pass the proxy client to `OidcProvider::discover_with_client` instead
(v13 API); discovery, JWKS and token calls then share it.

Proxy URLs are limited to an HTTP(S) scheme and authority, with no embedded
credentials, path, query, or fragment. Authenticated non-loopback proxies must
use HTTPS. The configured client uses only that explicit proxy; PAC/WPAD,
SOCKS, proxy mTLS identity and deployment certification remain outside this
bounded transport.

### 2. Start a Server-Bound Authorization

Without a session layer, keep each attempt in a `ChallengeStore`:

```rust,ignore
use rullst_connect::challenge::{
    ChallengeCookie, LoginOptions, SqlChallengeStore, begin_login, finish_login,
};

// Once, with the application's pool: creates `rullst_connect_login_challenges`.
let store = SqlChallengeStore::open(pool, 10_000).await?;
let cookie = ChallengeCookie::new("/auth/google", secure)?;

// GET /auth/google: redirect to `login.url()` and set `login.set_cookie(&cookie)`.
let login = begin_login(&store, &google, LoginOptions::oidc("google")).await?;

// GET /auth/google/callback: consumes the challenge exactly once, compares the
// state in constant time and exchanges the code with the stored verifier and
// nonce. Clear the cookie with `cookie.clear()`.
let id = ChallengeCookie::read(cookie_header_values);
let completed = finish_login(&store, &google, "google", id.as_deref(), &callback).await?;
let profile = completed.user(); // trust `email` only when `email_verified == Some(true)`
```

See the
[server-bound OAuth/OIDC tutorial](https://rullst.github.io/Rullst/book/tutorials/42-server-bound-oauth-sessions.html#store-backed-login)
for the store contract. `cargo rullst make:oauth google|github|microsoft|apple`
generates this flow, account linking and sign-in for a Rullst application. A
provider that POSTs the callback from its own site, such as Sign in with
Apple, needs `ChallengeCookie::for_cross_site_post` (`SameSite=None; Secure`).

The Axum path with `tower-sessions` generates state and PKCE, stores their
private counterparts in the session for ten minutes, and returns only the
redirect URL:

```rust
use axum::response::Redirect;
use rullst_connect::extractors::begin_oauth_session;
use tower_sessions::Session;

let authorization = begin_oauth_session(&session, &github).await?;
return Ok(Redirect::temporary(authorization.url()));
```

Use `begin_oidc_session` instead for Google or a custom OIDC provider. It adds
and stores an OIDC nonce as well.

Sign in with Apple is different: `AppleProvider` always requests
`response_mode=form_post`, so Apple returns `code`, `state` and `id_token` in a
cross-site POST body. `AuthSession` reads only the query string, and a
`SameSite=Lax` or `Strict` session cookie is not sent on that POST, so the
managed `begin_oidc_session` + `AuthSession` flow cannot complete an Apple
login. Use one of:

- the challenge store above with `ChallengeCookie::for_cross_site_post`, which
  is what `cargo rullst make:oauth apple` generates;
- `AuthSessionForm` (since 13.0.0-alpha.1), which consumes the
  `begin_oidc_session` challenge from the form POST body (at most 16 KiB). The
  session cookie that holds that challenge must still be
  `SameSite=None; Secure`, so give the Apple routes their own session layer.

The [server-bound OAuth/OIDC tutorial](https://rullst.github.io/Rullst/book/tutorials/42-server-bound-oauth-sessions.html#sign-in-with-apple-form-post-callback)
explains the form POST callback.

### 3. Consume the Callback and Get the User

`AuthSession` consumes the challenge before checking its expiry and state. It
then supplies the exact PKCE verifier and optional OIDC nonce to the provider:

```rust
use rullst_connect::extractors::AuthSession;

let params = auth_session.exchange_params()?;
let user = github.get_user(params).await?;
let public_profile = user.universal_profile();
```

Only one managed challenge is active per browser session. Starting another
login deliberately invalidates the earlier tab. The application must configure
a durable production session store, Secure/HttpOnly/SameSite cookies, TLS,
registered redirect URLs, account-linking policy, and post-login session
rotation. See the
[server-bound OAuth/OIDC tutorial](https://rullst.github.io/Rullst/book/tutorials/42-server-bound-oauth-sessions.html).

**Deprecated `oauth_state` fallback.** When the session holds no challenge
from `begin_oauth_session` or `begin_oidc_session`, `AuthSession` and
`AuthSessionForm` still accept a state that the application stored itself
under the `oauth_state` session key, as applications did before 12.0. It is
consumed once and compared in constant time, but it has no expiry, PKCE
verifier or OIDC nonce. Since 13.0.0-rc.1 each callback that uses it logs a
`tracing` warning (without the state); the fallback is kept through 13.x.
Start the login with `begin_oauth_session` or `begin_oidc_session` instead,
or use `begin_login` and `finish_login` above.

### Safe profile serialization

`ConnectUser` contains live credentials. Its Serde representation deliberately
omits `access_token` and `refresh_token`; do not depend on serializing it as a
token store. Use the normalized, credential-free projection for responses,
sessions that only need identity data, or database mapping:

```rust
let user = github.get_user(params).await?;
let profile: rullst_connect::UniversalProfile = user.universal_profile();
let public_json = serde_json::to_string(&profile)?;
```

`UniversalProfile` contains only `id`, `name`, `email`, `email_verified`, and
`avatar_url`. Persist provider tokens separately in an encrypted secret store
with an application-defined rotation and revocation lifecycle.

### 🛡️ Manual State Handling

Non-Axum hosts may use the framework-neutral primitives directly. The host must
atomically take the expected value from a short-lived server-side store before
comparison; a reusable cookie value is not equivalent.

```rust
use rullst_connect::pkce::generate_oauth_state;

let state = generate_oauth_state();
store_one_time_state(&state).await?; // application-provided durable operation
let url = github.redirect_url_with_state(&state);

let expected = take_one_time_state().await?; // atomically removes it
callback.verify_state(&expected)?;
```

### 🔄 Refreshing Tokens

If the callback result contains a refresh token and `expires_in`, a bounded
process-local coordinator can detect expiration and serialize concurrent
refresh calls:

```rust,no_run
use rullst_connect::{AutoRefreshingSession, ConnectError, ConnectUser};
use secrecy::ExposeSecret as _;

async fn authorized_call(
    github: &rullst_connect::providers::GithubProvider,
    user: &ConnectUser,
    token_received_at: u64,
) -> Result<(), ConnectError> {
    let session = AutoRefreshingSession::from_user_at(
        github,
        user,
        token_received_at,
    )?;
    let lease = session.access_token().await?;
    send_token_to_the_authorized_api(lease.access_token().expose_secret()).await?;
    Ok(())
}
```

The coordinator uses a 60-second early-refresh window, prevents overlapping
provider calls, lets waiters reuse a successful refresh, retains a provider that
does not rotate its refresh token, adopts a validated rotation and binds every
response to the original provider user. When a response for that user is
otherwise rejected (for example it omits `expires_in`), the rotated refresh
token is still kept and the generation advances, so persist the snapshot after
that failure too; the next call refreshes with the rotation. If the grant
succeeds but the follow-up profile or ID-token step fails, adapters return
`ConnectError::RefreshIncomplete` (v13 API) with the issued tokens
(`IssuedTokens`), and the session keeps the rotation the same way.

Do not cancel `access_token()` while it refreshes. The provider call runs
inside the caller's future, so dropping that future (a client disconnect, a
`tower` timeout layer or `tokio::select!`) after the provider accepted the grant
discards its response: a provider that rotates or consumes refresh tokens has
then spent the credential this session still holds, and the next refresh fails
with `invalid_grant` (Auth0 rotation may also revoke the token family). Drive
refreshes from a task that is not cancelled with the request, or treat such an
`invalid_grant` as a reauthentication signal.

Seal `state_snapshot()` with `EncryptedTokenSnapshot` before writing it to
application-owned storage:

```rust
use rullst_connect::{
    EncryptedTokenSnapshot, RefreshableTokenState, TokenSnapshotBinding,
    TokenSnapshotError, TokenSnapshotKey,
};

fn seal_for_storage(
    state: &RefreshableTokenState,
    key_bytes: [u8; 32],
    local_account_id: &str,
) -> Result<EncryptedTokenSnapshot, TokenSnapshotError> {
    let binding = TokenSnapshotBinding::try_new("github", local_account_id)?;
    let key = TokenSnapshotKey::try_new("oauth-primary-2026", key_bytes)?;
    EncryptedTokenSnapshot::seal(state, &key, &binding)
}
```

Persist only `snapshot.as_str()`. On restart, validate it with
`try_from_envelope`, select the secret-manager key named by `key_id()`, and call
`open` with the same trusted binding before constructing a new session. The
32-byte key must come from a secret manager or CSPRNG, not a human password.
The envelope is bounded, versioned, redacting, and authenticated; by itself it
does not provide a database transaction or distributed refresh lock. Enable
`sqlite` for the bounded shared-local store:

```toml
rullst-connect = { version = "=13.1.0-rc.2", features = ["sqlite"] }
```

```rust,no_run
use rullst_connect::{
    RefreshableTokenState, SqliteTokenSnapshotStore, TokenSnapshotBinding,
    TokenSnapshotKey, TokenStoreError,
};

async fn persist_initial_generation(
    state: &RefreshableTokenState,
    key: &TokenSnapshotKey,
    local_account_id: &str,
) -> Result<(), TokenStoreError> {
    let store = SqliteTokenSnapshotStore::connect(
        "sqlite:///var/lib/my-app/oauth-tokens.sqlite",
        50_000,
    )
    .await?;
    let binding = TokenSnapshotBinding::try_new("github", local_account_id)?;
    store.insert_initial(&binding, state, key).await?;
    store.close().await;
    Ok(())
}
```

After a provider refresh, persist the state from `state_snapshot()` through
`compare_and_swap(binding, observed_generation, replacement, key)`. The store
accepts only the exact successor and returns `GenerationConflict` to a stale
writer. It stores a SHA-256 pseudonymous binding—not an anonymous value—plus
generation/key metadata and AES-256-GCM ciphertext. The application still owns
authorization, a lease around the remote provider call, losing-call
reconciliation, retry/backoff, secret-manager key custody/rotation, trusted
directory permissions, backup, revocation and multi-host replication.
Providers without refresh support fail explicitly.

### 🔒 Manual PKCE Support

Provider adapters expose PKCE (Proof Key for Code Exchange) where supported by the provider protocol. Some providers such as **X (Twitter) v2** require it; applications must preserve and validate the verifier/state for the complete authorization transaction.

```rust
use rullst_connect::pkce::generate_pkce;

// 1. Generate challenge and verifier
let (code_verifier, code_challenge) = generate_pkce();

// 2. Save `code_verifier` in the user's session or a secure HttpOnly cookie!

// 3. Get the URL with PKCE natively using the builder pattern
let auth_url = provider.with_pkce(&code_challenge).redirect_url();

// 4. In the callback route, fetch the user using the saved verifier:
let params = rullst_connect::provider::ExchangeParams::new(&code).with_code_verifier(&code_verifier);
let user = provider.get_user(params).await?;
```

### Custom OIDC discovery

```rust
let provider = OidcProvider::discover(
    "https://identity.example.com",
    "client-id",
    "client-secret",
    "https://app.example.com/auth/callback",
).await?;
```

Discovery requires the returned issuer to match the requested issuer after URL
normalization; a trailing slash may differ. ID tokens must carry the discovered `issuer` exactly as the provider
published it, so an Auth0 tenant whose issuer is `https://TENANT/` is validated with
the trailing slash. `OidcProvider::issuer` holds that published value. Discovered token,
authorization, userinfo, and JWKS endpoints must use HTTPS. HTTP is accepted only when
both the issuer and endpoint use the same exact loopback origin. `userinfo_endpoint` is
optional, as OIDC Discovery only recommends it: when it is absent, ID-token sign-in and
`verify_id_token` still work, while `get_user_from_token` and code exchanges that return no
`id_token` fail with `ConnectError::InvalidConfiguration`. Profile claims are optional
(OIDC Core 5.1): without `name`, `ConnectUser::name` falls back to `given_name` and
`family_name`, then `preferred_username`, then `nickname`, and is empty when none is
present; the email address and subject are never used as a display name. JWKS entries are refreshed
after their TTL and when a token presents an unknown `kid`. Because the `kid` is
unverified input, a forced refresh of a fresh set happens at most once per 30 seconds per
JWKS URL; until then an unknown `kid` fails without a network call. Concurrent refreshes
are coalesced, and a `kid` that is empty, longer than 256 bytes or not printable ASCII is
rejected before any I/O. Stale keys are used after a refresh error only within a bounded
age and only when the requested `kid` already exists in the cached set. As OIDC Core 10.1
permits, `OidcProvider` also verifies an ID token without `kid` when the issuer's JWK Set
holds exactly one key and that key fits the token: a signature key (`use` absent or `sig`,
`key_ops` absent or including `verify`) whose declared `alg`, key type and curve match the
asymmetric header `alg`. Any other set, or a symmetric `alg`, fails closed. Without a `kid`,
no unknown key can force a refresh, so a rotated single key is picked up when the cached
set expires.

## 🧑‍💻 Full Example with Axum

The repository's [`rullst-connect/examples/axum_server.rs`](https://github.com/Rullst/Rullst/blob/main/rullst-connect/examples/axum_server.rs)
is a complete Axum server with Google and GitHub sign-in. From a checkout of
the repository, run it with offline `mock_*` credentials:

```bash
cargo run -p rullst-connect --example axum_server --features axum,mock
```

Set `GOOGLE_CLIENT_ID`/`GOOGLE_CLIENT_SECRET` and
`GITHUB_CLIENT_ID`/`GITHUB_CLIENT_SECRET` to use the real providers.

## 📦 Releasing a New Version

`rullst-connect` is released only as part of the synchronized Rullst monorepo
train. Do not run `cargo release` or publish this crate manually. The protected,
tag-only `release.yml` workflow verifies and publishes every crate in
topological order after an exact `vX.Y.Z[-pre]` tag is approved. Follow the
[root release guide](https://github.com/Rullst/Rullst/blob/main/RELEASE_GUIDE.md)
and machine-readable `.github/release-order.json`.

## 🤝 Contributing

Issues and pull requests are welcome. To use a provider this crate does not
ship, implement the `Provider` trait in your application.

## Reporting problems

If this crate does not behave as documented, open an issue at
<https://github.com/Rullst/Rullst/issues/new/choose> with the Rullst version,
enabled features, platform and a minimal reproduction, without secrets or
private data. Report security vulnerabilities privately as described in
[`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md),
never in a public issue.

## 📄 License

This project is licensed under the [MIT License](https://github.com/Rullst/Rullst/blob/main/LICENSE).
