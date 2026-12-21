//! [`MachineCaller`]: a handler argument that requires the request to have
//! been authenticated by a registered machine endpoint.

use super::MachineAuthentication;
use super::machine::MachineAuthenticated;
use axum::extract::{FromRequestParts, OriginalUri};
use axum::http::{HeaderValue, StatusCode, header, request::Parts};
use axum::response::{IntoResponse, Response};

/// Proof that a machine endpoint registered with
/// [`crate::Server::with_machine_endpoints`] (or
/// [`super::apply_security_baseline_with_machine_endpoints`]) authenticated
/// this request: its bearer token, webhook signature, address token or
/// transport identity was verified before the request reached the handler.
///
/// Take it as a handler argument to make the route refuse every other
/// request:
///
/// ```
/// # extern crate rullst_core as rullst;
/// use rullst::extract::Json;
/// use rullst::http::Method;
/// use rullst::security::{MachineCaller, MachineEndpoint, MachineEndpointPolicy};
///
/// async fn create_message(
///     _caller: MachineCaller,
///     Json(message): Json<serde_json::Value>,
/// ) -> Json<serde_json::Value> {
///     Json(message)
/// }
///
/// # fn main() -> Result<(), Box<dyn std::error::Error>> {
/// let api_token = "a1b2c3d4e5f6a7b8c9d0e1f2a3b4c5d6"; // from the environment
/// let server = rullst::Server::new(
///     rullst::Router::new().route("/api/messages", rullst::routing::post(create_message)),
/// )
/// .with_machine_endpoints(MachineEndpointPolicy::new(vec![MachineEndpoint::bearer(
///     Method::POST,
///     "/api/messages",
///     api_token,
/// )?])?);
/// # drop(server);
/// # Ok(())
/// # }
/// ```
///
/// A write route left out of the machine-endpoint policy is guarded only by
/// the browser CSRF check, which is not authentication: any client that
/// sends a `rullst_csrf` cookie and the same value in `X-CSRF-Token` passes
/// it. With this argument such a route answers `401` instead of running, so
/// forgetting to register it, or renaming its path in one place only, fails
/// closed. Without a policy no request has the proof, so the route always
/// answers `401`, in every environment.
///
/// The extractor checks that the proof belongs to this request's method and
/// the path it arrived with ([`OriginalUri`], before any `nest` prefix was
/// removed), so the machine-endpoint policy must be applied to the outermost
/// router, as `Server` does: applied to a router that is then nested, it
/// marks the inner path and every request is refused. It compares no
/// credential itself and never sees one, so nothing secret can reach a log
/// or an error. Added in 13.1.0-rc.2.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct MachineCaller {
    route: String,
    authentication: MachineAuthentication,
}

impl MachineCaller {
    /// The registered route pattern that matched, such as `/api/{tenant}/posts`.
    pub fn route(&self) -> &str {
        &self.route
    }

    /// How the endpoint authenticated the caller.
    pub fn authentication(&self) -> MachineAuthentication {
        self.authentication
    }
}

impl<S: Send + Sync> FromRequestParts<S> for MachineCaller {
    type Rejection = MachineCallerRejection;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> Result<Self, Self::Rejection> {
        let path = parts
            .extensions
            .get::<OriginalUri>()
            .map_or_else(|| parts.uri.path(), |original| original.path());
        parts
            .extensions
            .get::<MachineAuthenticated>()
            .filter(|proof| proof.method == parts.method && proof.path == path)
            .map(|proof| Self {
                route: proof.route.clone(),
                authentication: proof.authentication,
            })
            .ok_or(MachineCallerRejection)
    }
}

/// The refusal of a request without [`MachineCaller`]'s proof: `401
/// Unauthorized` with `WWW-Authenticate: Bearer`, `Cache-Control: no-store`
/// and a fixed body that says nothing about the request. The access log
/// writes `refused by machine-caller`. Added in 13.1.0-rc.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("machine request rejected")]
#[non_exhaustive]
pub struct MachineCallerRejection;

impl IntoResponse for MachineCallerRejection {
    fn into_response(self) -> Response {
        let mut response = (StatusCode::UNAUTHORIZED, "Machine request rejected").into_response();
        let headers = response.headers_mut();
        headers.insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
        headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        crate::server::refused(response, crate::server::Refusal::MACHINE_CALLER)
    }
}

#[cfg(test)]
#[path = "machine_caller_tests.rs"]
mod tests;
