//! WebAssembly-compatible WAF (Web Application Firewall) middleware.
//!
//! A coarse baseline: it refuses common injection *structures* (see the
//! `detect` submodule) in the query, `Referer`, cookies and bounded textual
//! bodies, and traversal in the path. Parameterized SQL, output encoding and
//! typed validation remain the actual defenses. The `report` submodule runs
//! the same rules in development, where it only logs what it would refuse.
//! `[app] behavior` chooses the rules ([`Ruleset`]): those of 13.0.0, or
//! those and the ones 13.1.0 added.

use axum::{
    body::Body,
    extract::Request,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::Response,
};

mod additions;
mod blocking;
mod context;
mod detect;
mod entities;
mod fields;
mod first_byte;
mod in_flight;
mod json;
mod report;
mod rule;
mod ruleset;
mod text;

pub(crate) use fields::MultipartExemptFields;
use json::json_contains_malicious_pattern;
pub(super) use report::with_waf_report;
use rule::Rule;
pub(crate) use ruleset::Ruleset;
use text::{contains_ignore_ascii_case, contains_malicious_pattern, path_contains_traversal};

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod behavior_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod exemption_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod false_positive_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod field_exemption_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod in_flight_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod limits_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod multipart_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod scan_cost_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod signed_webhook_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod v13_0_reference_tests;

const MAX_INSPECTED_REQUEST_BYTES: usize = 1024 * 1024;

/// The application's security configuration, else the process-global one.
pub(super) fn security_config(req: &Request) -> &crate::config::SecurityConfig {
    if let Some(config) = req.extensions().get::<crate::config::SecurityConfig>() {
        return config;
    }
    if let Some(config) = req
        .extensions()
        .get::<std::sync::Arc<crate::config::SecurityConfig>>()
    {
        return config.as_ref();
    }
    &crate::config::RullstConfig::global().security
}

fn should_inspect_body(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(super::media_type::essence)
        .is_some_and(super::media_type::is_inspected_request_body)
}

fn has_identity_encoding(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_ENCODING)
        .is_none_or(|value| value.as_bytes().eq_ignore_ascii_case(b"identity"))
}

fn declared_body_is_too_large(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok())
        .is_some_and(|length| length > MAX_INSPECTED_REQUEST_BYTES)
}

fn body_is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(super::media_type::essence)
        .is_some_and(super::media_type::is_json)
}

fn body_is_form(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(super::media_type::essence)
        .is_some_and(super::media_type::is_form)
}

/// Whether the `User-Agent` `agent` contains a blocklist entry, both
/// lowercased.
fn user_agent_is_blocked(agent: &str, blocklist: &[String]) -> bool {
    if agent.is_ascii() {
        // An ASCII agent lowercases byte by byte, and so does an ASCII entry;
        // another entry can lowercase to ASCII (the Kelvin sign to `k`).
        return blocklist.iter().any(|entry| {
            if entry.is_ascii() {
                contains_ignore_ascii_case(agent, entry)
            } else {
                contains_ignore_ascii_case(agent, &entry.to_lowercase())
            }
        });
    }
    let agent = agent.to_lowercase();
    blocklist
        .iter()
        .any(|entry| agent.contains(&entry.to_lowercase()))
}

/// Whether `waf_body_exempt_paths` lists this request's route.
fn body_path_is_exempt(req: &Request) -> bool {
    security_config(req).waf_exempts_body(req.uri().path())
}

/// The body fields that `waf_body_exempt_fields` exempts for this request.
fn exempt_fields(req: &Request) -> &[String] {
    security_config(req).waf_exempt_fields(req.uri().path())
}

/// Whether the WAF reads this request's body: a declared textual media type
/// on a path that `waf_body_exempt_paths` does not list.
fn body_is_inspected(req: &Request) -> bool {
    should_inspect_body(req.headers()) && !body_path_is_exempt(req)
}

/// The machine-endpoint policy, when it authenticates this request as a
/// signed webhook.
///
/// A provider's event carries text typed by third parties (a payer's name,
/// an address line), so body signatures refuse deliveries the provider then
/// repeats unchanged. The signature authenticates those bytes, which the WAF
/// therefore does not inspect once the policy has verified it; a request the
/// verifier refuses never reaches the handler. Every other body stays
/// inspected: a route in `csrf_signed_webhook_paths`, whose signature only
/// the handler checks, and the bearer, address-token and mutual-TLS
/// endpoints, whose credential does not cover the body.
fn signed_webhook_policy(req: &Request) -> Option<crate::security::MachineEndpointPolicy> {
    req.extensions()
        .get::<crate::security::MachineEndpointPolicy>()
        .filter(|policy| policy.verifies_body_signature(req))
        .cloned()
}

/// How [`crate::uploads::Multipart`] treats an injection signature in a
/// `multipart/form-data` text field.
///
/// The WAF does not read multipart bodies. Instead it inserts this request
/// extension for a multipart body on a path that `waf_body_exempt_paths` does
/// not list, so the extractor inspects each text field (its name and value,
/// like a URL-encoded form body) exactly where and how the WAF runs, with
/// the rules the WAF applied to the rest of the request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MultipartFieldInspection {
    /// Staging and production: a signature refuses the request.
    Enforce(Ruleset),
    /// Development: a signature is logged, as the report-only WAF does.
    Report(Ruleset),
}

impl MultipartFieldInspection {
    /// Whether a text field named `name` holding `value` must be refused.
    /// In report mode a signature is logged with `path`, and never refused.
    pub(crate) fn refuses(self, path: &str, name: &str, value: &str) -> bool {
        let (Self::Enforce(rules) | Self::Report(rules)) = self;
        if !contains_malicious_pattern(name, rules) && !contains_malicious_pattern(value, rules) {
            return false;
        }
        match self {
            Self::Enforce(_) => true,
            Self::Report(_) => {
                report::would_refuse(Rule::MultipartField, path);
                false
            }
        }
    }
}

/// The response for a multipart text field that [`MultipartFieldInspection`]
/// refuses: the same `403` as a refused form body.
pub(crate) fn multipart_field_refusal() -> Response {
    Rule::MultipartField.refusal()
}

/// Marks a `multipart/form-data` request on an inspected path, so the upload
/// extractor inspects its text fields with `mode`, the values of the route's
/// `waf_body_exempt_fields` aside.
fn mark_multipart_fields(req: &mut Request, mode: MultipartFieldInspection) {
    let multipart = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(super::media_type::essence)
        .is_some_and(|media_type| media_type.eq_ignore_ascii_case("multipart/form-data"));
    if multipart && !body_path_is_exempt(req) {
        let exempt = MultipartExemptFields::of(exempt_fields(req));
        req.extensions_mut().insert(mode);
        req.extensions_mut().insert(exempt);
    }
}

/// The rule an inspected body breaks before it is read: an encoding or a
/// declared length the WAF cannot inspect.
fn screen_body_headers(headers: &HeaderMap) -> Option<Rule> {
    if !has_identity_encoding(headers) {
        return Some(Rule::BodyEncoding);
    }
    declared_body_is_too_large(headers).then_some(Rule::BodyTooLarge)
}

/// The rule a complete inspected body breaks. The values of the `exempt`
/// fields of a JSON object or a URL-encoded form are not read (the `fields`
/// module); a body in any other shape is read whole.
fn screen_body_bytes(
    headers: &HeaderMap,
    bytes: &[u8],
    rules: Ruleset,
    exempt: &[String],
) -> Option<Rule> {
    let Ok(payload) = std::str::from_utf8(bytes) else {
        return Some(Rule::BodyNotUtf8);
    };
    let malicious = if body_is_json(headers) {
        json_contains_malicious_pattern(payload, rules, exempt)
    } else if !exempt.is_empty() && body_is_form(headers) {
        contains_malicious_pattern(&fields::form_without_exempt_values(payload, exempt), rules)
    } else {
        contains_malicious_pattern(payload, rules)
    };
    malicious.then_some(Rule::Body)
}

/// The first rule that the request line or headers break: the `User-Agent`
/// blocklist, traversal in the path, then signatures in the query, the
/// `Referer` and each cookie pair.
///
/// Header values are decoded lossily: an obs-text byte (0x80-0xFF) that
/// `to_str` rejects must not hide the rest of the value from inspection.
fn screen_head(req: &Request, rules: Ruleset) -> Option<Rule> {
    if let Some(ua) = req
        .headers()
        .get(header::USER_AGENT)
        .map(|value| String::from_utf8_lossy(value.as_bytes()))
        && user_agent_is_blocked(&ua, &security_config(req).user_agent_blocklist)
    {
        return Some(Rule::UserAgent);
    }

    if path_contains_traversal(req.uri().path(), rules) {
        return Some(Rule::PathTraversal);
    }
    if req
        .uri()
        .query()
        .is_some_and(|query| contains_malicious_pattern(query, rules))
    {
        return Some(Rule::Query);
    }
    if req.headers().get(header::REFERER).is_some_and(|value| {
        contains_malicious_pattern(&String::from_utf8_lossy(value.as_bytes()), rules)
    }) {
        return Some(Rule::Referer);
    }

    // Each cookie pair is inspected on its own: the `; ` pair separator is
    // header syntax, so a later cookie named like a command (`ls`, `id`)
    // must not read as a chained shell command.
    req.headers()
        .get_all(header::COOKIE)
        .iter()
        .any(|cookies| {
            String::from_utf8_lossy(cookies.as_bytes())
                .split(';')
                .any(|pair| contains_malicious_pattern(pair.trim(), rules))
        })
        .then_some(Rule::Cookie)
}

/// Inspects a bounded textual/JSON/form body, then rebuilds the exact
/// request for downstream extractors. Unsupported encodings and over-limit
/// text fail closed.
async fn inspect_and_restore_body(req: Request, rules: Ruleset) -> Result<Request, Rule> {
    if !body_is_inspected(&req) {
        return Ok(req);
    }
    if let Some(rule) = screen_body_headers(req.headers()) {
        return Err(rule);
    }
    // Held until the body is screened, or the request is dropped.
    let _slot = in_flight::admit(security_config(&req).waf_max_bodies_in_flight)?;

    let exempt = exempt_fields(&req).to_vec();
    let (parts, body) = req.into_parts();
    let bytes = axum::body::to_bytes(body, MAX_INSPECTED_REQUEST_BYTES)
        .await
        .map_err(|_| Rule::BodyUnreadable)?;
    match blocking::screen_body(&parts.headers, &bytes, rules, exempt).await {
        Some(rule) => Err(rule),
        None => Ok(Request::from_parts(parts, Body::from(bytes))),
    }
}

/// WebAssembly-compatible WAF middleware for traffic control and malicious bot protection.
///
/// It refuses a request whose `User-Agent` matches `user_agent_blocklist`,
/// whose path carries traversal, or whose query, `Referer`, cookies or
/// bounded textual body (`text/*`, JSON, XML, URL-encoded forms, at most
/// 1 MiB) carry an injection signature. Bodies on the routes listed in
/// `waf_body_exempt_paths` are neither read nor inspected; everything else
/// about those requests is. On the routes of `waf_body_exempt_fields` the
/// body is read, and only the values of the listed fields skip the
/// signatures. `Server` mounts it in staging and production; in
/// development it mounts a report-only variant that logs, at `warn` level,
/// the rule and path of each request this middleware would refuse.
///
/// A `multipart/form-data` body is not read here: on a path that
/// `waf_body_exempt_paths` does not list, [`crate::uploads::Multipart`]
/// applies the same signatures to each text field it reads and refuses the
/// request with the same `403`.
///
/// On a Tokio runtime a body over 64 KiB is screened on the blocking pool,
/// so the worker thread serves other requests meanwhile, at most one such
/// body per available CPU (at least two) at a time. A body that has waited
/// five seconds when a screening slot reaches it is refused with `503` and
/// `Retry-After: 5` (rule `body-screening-busy`), at the latest when the
/// first screening running at its deadline ends; the check needs no Tokio
/// timer. A screening that does not finish refuses the request with `503`
/// (`body-inspection-failed`). The body is read before the wait starts:
/// the limit applies to the wait for a slot, not to a client that sends its
/// body slowly.
///
/// With `[security] waf_max_bodies_in_flight` set (unset by default), a
/// request whose body would be inspected while that many bodies are being
/// read, waiting or screened is refused at once with the same `503`, before
/// its body is read; `[server] request_body_timeout_seconds` bounds how long
/// a body that stops arriving keeps its place.
///
/// The signatures are those of 13.0.0. The ones added in 13.1.0 (see
/// [`BehaviorVersion`](crate::config::BehaviorVersion)) also apply when the
/// request carries `Extension(BehaviorVersion::V13_1)` or, without that
/// extension, when the process-global configuration
/// ([`RullstConfig::global`](crate::config::RullstConfig::global)) has
/// `[app] behavior = "13.1"`; `Server` passes the project's setting itself.
///
/// A request that a [`MachineEndpointPolicy`](crate::security::MachineEndpointPolicy)
/// extension matches as a signed webhook is authenticated here, before its
/// body would be read: a verified one is passed on with its body not
/// inspected (the signature covers those bytes), and a refused one gets the
/// machine endpoint's `401`.
pub async fn waf_middleware(req: Request, next: Next) -> Response {
    let rules = Ruleset::of_request(&req);
    with_waf(req, rules, |req| next.run(req)).await
}

/// [`waf_middleware`] with `rules`, around `next`.
pub(crate) async fn with_waf<F, Fut>(mut req: Request, rules: Ruleset, next: F) -> Response
where
    F: FnOnce(Request) -> Fut,
    Fut: std::future::Future<Output = Response>,
{
    let signed_webhook = signed_webhook_policy(&req);
    if signed_webhook.is_none() {
        mark_multipart_fields(&mut req, MultipartFieldInspection::Enforce(rules));
    }
    if let Some(rule) = screen_head(&req, rules) {
        return rule.refusal();
    }
    if let Some(policy) = signed_webhook {
        return match policy.authenticate(req).await {
            Ok(req) => next(req).await,
            Err(status) => crate::security::machine_rejection(status),
        };
    }
    match inspect_and_restore_body(req, rules).await {
        Ok(req) => next(req).await,
        Err(rule) => rule.refusal(),
    }
}
