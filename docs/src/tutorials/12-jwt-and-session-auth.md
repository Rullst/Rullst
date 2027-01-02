# Tutorial 12: JWT and Cookie Sessions 🔑

Cookie sessions and bearer JWTs are transport choices with different operational
trade-offs. Neither is automatically “for web” or “for mobile,” and neither
removes the need for TLS, authorization, rotation, expiry, and revocation design.

---

## Step 1: Generate JWT middleware

```bash
cargo rullst make:jwt
```

This creates `src/middlewares/jwt_middleware.rs`, registers its module, and adds
the direct `jsonwebtoken` and `serde` dependencies when missing. The middleware
reads the clock with `std::time::SystemTime`, so it needs no date crate.

Configure a high-entropy secret plus exact issuer and audience values:

```bash
export JWT_SECRET="$(openssl rand -base64 48)"
export JWT_ISSUER="https://identity.example.test"
export JWT_AUDIENCE="rullst-api"
```

The generated HS256 validator requires `sub`, `iss`, `aud`, `iat`, and `exp`,
checks expiry, and rejects secrets shorter than 32 bytes, with fewer than 12
distinct characters, or starting with `mock_`. It reads these variables with
`std::env::var` on each request, so they must be set in the process
environment: a value only in `.env` is not seen, and while one is missing a
request that carries a bearer token receives `500`. Keep the secret out of
source control and logs.

The same file provides `generate_token(user_id)`, which issues a token with
these settings that expires after 24 hours. Call it after your own credential
check, never for an unauthenticated caller.

---

## Step 2: Protect a route group

```rust,ignore
use rullst::{Router, routing::get};
use rullst::web::axum::middleware;
use crate::middlewares::jwt_middleware::jwt_middleware;

pub fn protected_routes() -> Router {
    Router::new()
        .route("/profile", get(user_profile))
        .route("/orders", get(user_orders))
        .layer(middleware::from_fn(jwt_middleware))
}
```

Valid claims are inserted into request extensions. The handler must still map
`sub` to a current account and enforce resource/tenant authorization. For
long-lived systems, design key rotation and immediate revocation rather than
assuming expiry alone is sufficient.

---

## Step 3: Register each write route

The layer above is enough for `GET`. `Server` refuses a `POST`, `PUT`, `PATCH`
or `DELETE` without a CSRF token before the layer runs, also one with a valid
JWT: an API client receives `403`. Register the exact method and path as a
machine endpoint instead of turning CSRF off. Add a verifier to
`src/middlewares/jwt_middleware.rs`, where it can use the generated checks:

```rust,ignore
/// Accepts the write routes of `machine_endpoints()` that send a valid JWT.
pub struct JwtVerifier;

#[rullst::async_trait]
impl rullst::security::MachineRequestVerifier for JwtVerifier {
    async fn verify(
        &self,
        mut request: Request,
    ) -> Result<Request, rullst::security::MachineEndpointError> {
        let unauthorized = || rullst::security::MachineEndpointError::Unauthorized;
        let config = JwtConfig::from_env().map_err(|_| unauthorized())?;
        let key = DecodingKey::from_secret(config.secret.as_bytes()).map_err(|_| unauthorized())?;
        let token = request
            .headers()
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .ok_or_else(unauthorized)?;
        let claims = decode::<Claims>(token, &key, &config.validation())
            .map_err(|_| unauthorized())?
            .claims;
        request.extensions_mut().insert(claims);
        Ok(request)
    }
}
```

Then name each write route in `src/main.rs`. The API starter already has a
`machine_endpoints()` function to add them to:

```rust,ignore
MachineEndpointPolicy::new(vec![MachineEndpoint::verified_bearer(
    Method::POST,
    "/orders",
    middlewares::jwt_middleware::JwtVerifier,
)?])

// Server::new(router()).with_machine_endpoints(machine_endpoints()?)
```

Keep the layer on these routes too: a route left out of the list then still
requires a valid token. A registered route answers `401` to a request with a
`Cookie`, `Origin` or `Sec-Fetch-Site` header. Browsers send the last two on their
own, so JavaScript in a web page cannot use the route, even with a valid token:
it is for servers, command-line tools and native apps.

---

## Choosing deliberately

- An `HttpOnly`, `Secure`, appropriately `SameSite` cookie reduces direct token
  reads by browser JavaScript. It does not neutralize XSS: injected code can
  still act as the user, and cookie requests need CSRF protection.
- A bearer token is convenient for interoperable API clients, but storage in a
  browser or native app is an application security decision. A stolen bearer
  token can be replayed until rejected or expired.
- Cookie and JWT strategies can coexist at different boundaries, but keep one
  authoritative identity/session lifecycle and test logout/revocation behavior.
