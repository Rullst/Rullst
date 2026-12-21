//! Machine routes authenticated before their cookie-CSRF exemption. A route is
//! an exact path whose segments after the first may be `{name}` placeholders.

use axum::{
    extract::Request,
    http::{Method, StatusCode, header},
};
use std::sync::Arc;
use subtle::ConstantTimeEq;

/// Authentication category used by an explicitly mounted machine endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum MachineAuthentication {
    /// Explicit authorization header checked by a credential or current-state verifier.
    Bearer,
    /// Provider-specific cryptographic signature and freshness verification.
    SignedWebhook,
    /// Identity established by the trusted TLS transport.
    MutualTls,
    /// v13: a notification whose address carries a per-resource secret token,
    /// such as an HMAC of a payment reference under an application key placed
    /// in the callback URL given to one provider, and whose claim the handler
    /// confirms with the source system before acting.
    ///
    /// The verifier proves only that the caller knows that resource's address:
    /// the body is not signed, the token gives no freshness or replay
    /// protection, and anyone who sees the URL (provider dashboards, proxy or
    /// server logs) can repeat or alter the request. Treat the body as a hint,
    /// read the authoritative state from the source (for example the provider
    /// API, by reference) and apply it idempotently. Use a high-entropy token
    /// per resource, compared in constant time, and keep it out of logs.
    AddressTokenWithSourceConfirmation,
}

/// Redacted configuration/authentication failure.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum MachineEndpointError {
    /// Unsupported method, wildcard or noncanonical route.
    #[error(
        "machine endpoint requires a canonical path (literal first segment, optional {{name}} segments) and a write method"
    )]
    InvalidRoute,
    /// Missing, weak or structurally unsafe credential.
    #[error(
        "machine bearer credential must contain 32–200 non-whitespace ASCII bytes with at least 8 distinct values"
    )]
    InvalidCredential,
    /// Ambiguous or oversized endpoint registry.
    #[error("machine endpoint policy exceeds 32 routes or contains overlapping routes")]
    InvalidPolicy,
    /// Request proof was not accepted by the verifier.
    #[error("machine request authentication failed")]
    Unauthorized,
}

/// Host-owned verifier for authoritative bearer credentials, signed webhooks,
/// per-resource address tokens or transport-authenticated mTLS identities.
/// Implementations must fail closed, bind the exact request,
/// and enforce provider freshness/replay policy where applicable. Never accept
/// a browser-supplied header as proof of a client certificate.
///
/// The policy supplies a buffered body of at most 1 MiB. Return the authenticated
/// request with that body preserved for the handler.
#[async_trait::async_trait]
pub trait MachineRequestVerifier: Send + Sync {
    /// Authenticates and returns the same method, URI and readable body.
    async fn verify(&self, request: Request) -> Result<Request, MachineEndpointError>;
}

/// Fewest distinct byte values accepted in a static bearer token.
const MIN_DISTINCT_BEARER_BYTES: usize = 8;

fn distinct_bytes(bytes: &[u8]) -> usize {
    let mut seen = [false; 256];
    for byte in bytes {
        seen[usize::from(*byte)] = true;
    }
    seen.into_iter().filter(|present| *present).count()
}

enum Credential {
    Bearer([u8; 32]),
    Verified(Arc<dyn MachineRequestVerifier>),
}

/// One method/path pair and its mandatory authentication mechanism. Each path
/// segment after the first may be a `{name}` placeholder, as in Rullst
/// routes: `/api/posts/{id}` covers `PUT /api/posts/7`.
///
/// A placeholder matches the segments the router binds to it, so every
/// request that reaches the route's handler is authenticated: any text up to
/// the next `/`, compared as sent (`.`, `..` and percent-encoded text
/// included), and an empty segment when another one follows (`/api//posts/7`
/// for `/api/{tenant}/posts/{id}`), but not as the last one (`/api/posts/`).
/// In 13.0.0 a placeholder did not match `.`, `..` or an empty segment,
/// although the router dispatched those requests to the handler.
pub struct MachineEndpoint {
    method: Method,
    path: String,
    kind: MachineAuthentication,
    credential: Credential,
}

impl MachineEndpoint {
    /// Returns the configured authentication category, without credentials.
    pub fn authentication(&self) -> MachineAuthentication {
        self.kind
    }

    /// Registers a strong bearer credential. Only its SHA-256 digest is retained.
    ///
    /// The token must be 32–200 printable, non-whitespace ASCII bytes with at
    /// least 8 distinct byte values, so a repeated or low-diversity string
    /// such as `"a".repeat(32)` fails. The floor rejects only obviously weak
    /// tokens; generate the token from a CSPRNG (a random 32-character hex
    /// token passes with overwhelming probability).
    pub fn bearer(
        method: Method,
        path: impl Into<String>,
        token: impl Into<String>,
    ) -> Result<Self, MachineEndpointError> {
        let token = token.into();
        if !(32..=200).contains(&token.len())
            || !token.bytes().all(|b| b.is_ascii_graphic())
            || distinct_bytes(token.as_bytes()) < MIN_DISTINCT_BEARER_BYTES
        {
            return Err(MachineEndpointError::InvalidCredential);
        }
        Self::new(
            method,
            path.into(),
            MachineAuthentication::Bearer,
            Credential::Bearer(digest(token.as_bytes())),
        )
    }

    /// Registers an exact machine route with an authoritative bearer verifier.
    /// The verifier must require one Authorization header and validate current
    /// revocation/scope state. Ambient browser credentials remain rejected.
    pub fn verified_bearer(
        method: Method,
        path: impl Into<String>,
        verifier: impl MachineRequestVerifier + 'static,
    ) -> Result<Self, MachineEndpointError> {
        Self::new(
            method,
            path.into(),
            MachineAuthentication::Bearer,
            Credential::Verified(Arc::new(verifier)),
        )
    }

    /// Registers an exact signed-webhook route with a mandatory verifier.
    pub fn signed_webhook(
        method: Method,
        path: impl Into<String>,
        verifier: impl MachineRequestVerifier + 'static,
    ) -> Result<Self, MachineEndpointError> {
        Self::new(
            method,
            path.into(),
            MachineAuthentication::SignedWebhook,
            Credential::Verified(Arc::new(verifier)),
        )
    }

    /// Registers an exact route whose verifier checks a per-resource token in
    /// the request address, for a provider that cannot sign its notifications
    /// (v13). The handler must confirm the notified state with the source
    /// before acting; see
    /// [`MachineAuthentication::AddressTokenWithSourceConfirmation`]. Place
    /// the token in a `{name}` path segment or the query string.
    pub fn address_token(
        method: Method,
        path: impl Into<String>,
        verifier: impl MachineRequestVerifier + 'static,
    ) -> Result<Self, MachineEndpointError> {
        Self::new(
            method,
            path.into(),
            MachineAuthentication::AddressTokenWithSourceConfirmation,
            Credential::Verified(Arc::new(verifier)),
        )
    }

    /// Registers an exact route with a trusted transport-identity verifier.
    pub fn mutual_tls(
        method: Method,
        path: impl Into<String>,
        verifier: impl MachineRequestVerifier + 'static,
    ) -> Result<Self, MachineEndpointError> {
        Self::new(
            method,
            path.into(),
            MachineAuthentication::MutualTls,
            Credential::Verified(Arc::new(verifier)),
        )
    }

    fn new(
        method: Method,
        path: String,
        kind: MachineAuthentication,
        credential: Credential,
    ) -> Result<Self, MachineEndpointError> {
        if !matches!(
            method,
            Method::POST | Method::PUT | Method::PATCH | Method::DELETE
        ) || !path.starts_with('/')
            || path.len() > 512
            || path.contains("//")
            || !canonical_segments(&path)
        {
            return Err(MachineEndpointError::InvalidRoute);
        }
        Ok(Self {
            method,
            path,
            kind,
            credential,
        })
    }
}

/// A literal segment, or a `{name}` placeholder anywhere but the first.
fn canonical_segments(path: &str) -> bool {
    path.split('/').skip(1).enumerate().all(|(index, part)| {
        if index > 0 && placeholder(part) {
            return true;
        }
        !matches!(part, "." | "..")
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    })
}

fn placeholder(part: &str) -> bool {
    part.strip_prefix('{')
        .and_then(|rest| rest.strip_suffix('}'))
        .is_some_and(|name| {
            !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        })
}

/// Whether the router dispatches the request path `actual` to the route
/// `pattern`. Both are compared as raw text, as axum does (matchit 0.8.4,
/// the exact version axum 0.8.9 requires): a placeholder binds any text up
/// to the next `/`, dot segments included, and an empty segment only when a
/// `/` follows it. A request this function leaves out is an ordinary one,
/// checked for a CSRF token that any client other than a browser can supply,
/// so it must never leave out a path that reaches the handler; the
/// `machine_endpoints` integration tests compare it with an axum router.
fn path_matches(pattern: &str, actual: &str) -> bool {
    let mut actual = actual.split('/').peekable();
    pattern.split('/').all(|expected| {
        actual.next().is_some_and(|segment| {
            if placeholder(expected) {
                !segment.is_empty() || actual.peek().is_some()
            } else {
                expected == segment
            }
        })
    }) && actual.next().is_none()
}

/// Whether some request path matches both routes.
fn overlaps(first: &str, second: &str) -> bool {
    first.split('/').count() == second.split('/').count()
        && first
            .split('/')
            .zip(second.split('/'))
            .all(|(a, b)| a == b || placeholder(a) || placeholder(b))
}

fn digest(value: &[u8]) -> [u8; 32] {
    <sha2::Sha256 as sha2::Digest>::digest(value).into()
}

/// Immutable bounded policy installed through `Server::with_machine_endpoints`
/// or `apply_security_baseline_with_machine_endpoints`.
#[derive(Clone)]
pub struct MachineEndpointPolicy(Arc<[MachineEndpoint]>);

impl std::fmt::Debug for MachineEndpointPolicy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MachineEndpointPolicy")
            .field("routes", &self.0.len())
            .finish()
    }
}

/// The proof, in a request's extensions, that a registered machine endpoint
/// authenticated it; [`super::MachineCaller`] reads it. Only
/// [`MachineEndpointPolicy::authenticate`] creates one.
#[derive(Clone)]
pub(crate) struct MachineAuthenticated {
    pub(crate) method: Method,
    pub(crate) path: String,
    policy: MachineEndpointPolicy,
    /// The registered route and its authentication.
    pub(crate) route: String,
    pub(crate) authentication: MachineAuthentication,
}

#[cfg(test)]
impl MachineAuthenticated {
    /// A proof for `method` and `path`, as if `route` had authenticated it.
    pub(crate) fn for_tests(method: Method, path: &str, route: &str) -> Self {
        Self {
            method,
            path: path.to_owned(),
            policy: MachineEndpointPolicy(Vec::new().into()),
            route: route.to_owned(),
            authentication: MachineAuthentication::Bearer,
        }
    }
}

impl MachineEndpointPolicy {
    /// Rejects registries exceeding 32 entries and two routes with the same
    /// method that one request path could match, such as `/a/{id}` and `/a/b`.
    pub fn new(endpoints: Vec<MachineEndpoint>) -> Result<Self, MachineEndpointError> {
        if endpoints.len() > 32
            || endpoints.iter().enumerate().any(|(i, endpoint)| {
                endpoints[..i].iter().any(|prior| {
                    prior.method == endpoint.method && overlaps(&prior.path, &endpoint.path)
                })
            })
        {
            return Err(MachineEndpointError::InvalidPolicy);
        }
        Ok(Self(endpoints.into()))
    }

    pub(crate) fn matches(&self, request: &Request) -> bool {
        self.0
            .iter()
            .any(|e| e.method == request.method() && path_matches(&e.path, request.uri().path()))
    }

    /// Whether `request` belongs to a signed-webhook endpoint, whose verifier
    /// authenticates the body itself.
    pub(crate) fn verifies_body_signature(&self, request: &Request) -> bool {
        self.0.iter().any(|e| {
            e.kind == MachineAuthentication::SignedWebhook
                && e.method == request.method()
                && path_matches(&e.path, request.uri().path())
        })
    }

    pub(crate) async fn authenticate(&self, mut request: Request) -> Result<Request, StatusCode> {
        if request
            .extensions()
            .get::<MachineAuthenticated>()
            .is_some_and(|proof| {
                proof.method == request.method()
                    && proof.path == request.uri().path()
                    && Arc::ptr_eq(&proof.policy.0, &self.0)
            })
        {
            return Ok(request);
        }
        let endpoint = self
            .0
            .iter()
            .find(|e| e.method == request.method() && path_matches(&e.path, request.uri().path()))
            .ok_or(StatusCode::UNAUTHORIZED)?;
        // A machine exception must never become an ambient-cookie browser path.
        if request.headers().contains_key(header::COOKIE)
            || request.headers().contains_key(header::ORIGIN)
            || request.headers().contains_key("sec-fetch-site")
        {
            return Err(StatusCode::UNAUTHORIZED);
        }
        if let Credential::Bearer(expected) = &endpoint.credential {
            let mut values = request.headers().get_all(header::AUTHORIZATION).iter();
            let token = values
                .next()
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.strip_prefix("Bearer "))
                .ok_or(StatusCode::UNAUTHORIZED)?;
            if values.next().is_some()
                || !(32..=200).contains(&token.len())
                || !bool::from(digest(token.as_bytes()).ct_eq(expected))
            {
                return Err(StatusCode::UNAUTHORIZED);
            }
        }
        let method = request.method().clone();
        let uri = request.uri().clone();
        let (parts, body) = request.into_parts();
        let bytes = axum::body::to_bytes(body, 1024 * 1024)
            .await
            .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?;
        request = Request::from_parts(parts, axum::body::Body::from(bytes));
        if let Credential::Verified(verifier) = &endpoint.credential {
            request = verifier
                .verify(request)
                .await
                .map_err(|_| StatusCode::UNAUTHORIZED)?;
            if request.method() != method || request.uri() != &uri {
                return Err(StatusCode::UNAUTHORIZED);
            }
        }
        request.extensions_mut().insert(MachineAuthenticated {
            method,
            path: uri.path().to_owned(),
            policy: self.clone(),
            route: endpoint.path.clone(),
            authentication: endpoint.kind,
        });
        Ok(request)
    }
}

/// The response to a request that a machine endpoint does not authenticate,
/// which the access log names ([`crate::server::Refusal::MACHINE_ENDPOINT`]).
/// A `401` carries the same `WWW-Authenticate: Bearer` challenge as
/// [`super::MachineCallerRejection`].
pub(crate) fn rejection(status: StatusCode) -> axum::response::Response {
    let mut response =
        axum::response::IntoResponse::into_response((status, "Machine request rejected"));
    if status == StatusCode::UNAUTHORIZED {
        response.headers_mut().insert(
            header::WWW_AUTHENTICATE,
            axum::http::HeaderValue::from_static("Bearer"),
        );
    }
    crate::server::refused(response, crate::server::Refusal::MACHINE_ENDPOINT)
}

#[cfg(test)]
#[path = "machine_tests.rs"]
mod tests;
