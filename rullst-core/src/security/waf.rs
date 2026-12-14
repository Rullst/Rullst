//! WebAssembly-compatible WAF (Web Application Firewall) middleware.
//!
//! A coarse baseline: it refuses common injection *structures* (see the
//! `detect` submodule) in the query, `Referer`, cookies and bounded textual
//! bodies, and traversal in the path. Parameterized SQL, output encoding and
//! typed validation remain the actual defenses. The `report` submodule runs
//! the same rules in development, where it only logs what it would refuse.

use axum::{
    body::Body,
    extract::Request,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::Response,
};

mod detect;
mod report;

pub(super) use report::with_waf_report;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod exemption_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod limits_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod multipart_tests;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;

const MAX_INSPECTED_REQUEST_BYTES: usize = 1024 * 1024;

/// Path-traversal signatures, checked in the query, headers, bodies and the
/// percent-decoded request path.
static PATH_TRAVERSAL_PATTERNS: &[&str] = &["../", "..\\", "/etc/passwd", "win.ini"];

fn plain_response(status: StatusCode, message: &'static str) -> Response {
    let mut response = Response::new(Body::from(message));
    *response.status_mut() = status;
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// A WAF rule a request breaks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Rule {
    /// The `User-Agent` contains a `user_agent_blocklist` entry.
    UserAgent,
    /// The percent-decoded path contains a traversal signature.
    PathTraversal,
    /// The query string carries a signature.
    Query,
    /// The `Referer` carries a signature.
    Referer,
    /// A cookie pair carries a signature.
    Cookie,
    /// The textual body carries a signature.
    Body,
    /// The body is compressed or otherwise encoded.
    BodyEncoding,
    /// The declared `Content-Length` exceeds the inspection limit.
    BodyTooLarge,
    /// The body exceeds the inspection limit or could not be read.
    BodyUnreadable,
    /// The textual body is not UTF-8.
    BodyNotUtf8,
    /// A `multipart/form-data` text field carries a signature.
    MultipartField,
}

impl Rule {
    /// The rule's name in development logs.
    fn name(self) -> &'static str {
        match self {
            Self::UserAgent => "user-agent-blocklist",
            Self::PathTraversal => "path-traversal",
            Self::Query => "query-signature",
            Self::Referer => "referer-signature",
            Self::Cookie => "cookie-signature",
            Self::Body => "body-signature",
            Self::BodyEncoding => "body-encoding",
            Self::BodyTooLarge | Self::BodyUnreadable => "body-too-large",
            Self::BodyNotUtf8 => "body-not-utf8",
            Self::MultipartField => "multipart-field-signature",
        }
    }

    /// The response staging and production send for this rule.
    fn refusal(self) -> Response {
        let (status, message) = match self {
            Self::UserAgent => (
                StatusCode::FORBIDDEN,
                "Access Denied: Suspicious User-Agent blocked by Rullst Shield WAF.",
            ),
            Self::PathTraversal
            | Self::Query
            | Self::Referer
            | Self::Cookie
            | Self::Body
            | Self::MultipartField => (
                StatusCode::FORBIDDEN,
                "Access Denied: Malicious pattern detected by Rullst Shield WAF.",
            ),
            Self::BodyEncoding => (
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
                "Encoded request bodies cannot be inspected by the WAF.",
            ),
            Self::BodyTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "Request body exceeds the WAF inspection limit.",
            ),
            Self::BodyUnreadable => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "Request body could not be inspected within the WAF limit.",
            ),
            Self::BodyNotUtf8 => (
                StatusCode::BAD_REQUEST,
                "Declared textual request body is not valid UTF-8.",
            ),
        };
        crate::server::refused(plain_response(status, message), crate::server::Refusal::WAF)
    }
}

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

/// Helper to decode a hex char pair to a single byte.
#[cfg_attr(mutants, mutants::skip)]
fn hex_decode_char(c1: u8, c2: u8) -> Option<u8> {
    let b1 = (c1 as char).to_digit(16)?;
    let b2 = (c2 as char).to_digit(16)?;
    Some(((b1 << 4) | b2) as u8)
}

/// WebAssembly-compatible URL decoding helper.
#[cfg_attr(mutants, mutants::skip)]
fn url_decode(s: &str) -> String {
    let mut decoded_bytes = Vec::with_capacity(s.len());
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'+' {
            decoded_bytes.push(b' ');
            i += 1;
            continue;
        }
        if b == b'%' && i + 2 < bytes.len() {
            let h1 = bytes[i + 1];
            let h2 = bytes[i + 2];
            if let Some(d) = hex_decode_char(h1, h2) {
                decoded_bytes.push(d);
                i += 3;
                continue;
            }
        }
        decoded_bytes.push(b);
        i += 1;
    }
    String::from_utf8_lossy(&decoded_bytes).into_owned()
}

/// Stack-buffer size for lowercasing short plain-ASCII WAF inputs without a
/// heap allocation.
const STACK_LOWERCASE_LIMIT: usize = 256;

fn check_lowered_payload(payload_lower: &str) -> bool {
    PATH_TRAVERSAL_PATTERNS
        .iter()
        .any(|pattern| payload_lower.contains(pattern))
        || detect::is_injection(payload_lower)
}

/// Fast path for plain-ASCII values without `%` or `+`: avoids allocating a
/// URL-decoded buffer and stack-lowercases inputs up to
/// [`STACK_LOWERCASE_LIMIT`] bytes. Only chooses an equivalent path to
/// [`contains_malicious_pattern`].
#[cfg_attr(mutants, mutants::skip)]
fn contains_malicious_pattern_ascii_fast(payload: &str) -> Option<bool> {
    if !is_plain_ascii(payload) {
        return None;
    }
    if !payload.bytes().any(|byte| byte.is_ascii_uppercase()) {
        return Some(check_lowered_payload(payload));
    }
    if payload.len() <= STACK_LOWERCASE_LIMIT {
        let mut buf = [0_u8; STACK_LOWERCASE_LIMIT];
        let slice = &mut buf[..payload.len()];
        slice.copy_from_slice(payload.as_bytes());
        slice.make_ascii_lowercase();
        if let Ok(lower) = std::str::from_utf8(slice) {
            return Some(check_lowered_payload(lower));
        }
    }
    let lower = payload.to_ascii_lowercase();
    Some(check_lowered_payload(&lower))
}

fn contains_malicious_pattern(payload: &str) -> bool {
    if let Some(matched) = contains_malicious_pattern_ascii_fast(payload) {
        return matched;
    }
    let first_decoded = url_decode(payload);
    if check_lowered_payload(&first_decoded.to_lowercase()) {
        return true;
    }
    // One bounded second percent-decoding pass catches double-encoded probes
    // such as `%253cscript` without looping indefinitely.
    if first_decoded.contains('%') {
        let second_decoded = url_decode(&first_decoded);
        if check_lowered_payload(&second_decoded.to_lowercase()) {
            return true;
        }
    }
    false
}

/// Inspects every key and string of a JSON document on its own, so JSON
/// syntax (`"`, `:`) never joins a signature. Text that is not valid JSON is
/// inspected as a whole.
fn json_contains_malicious_pattern(payload: &str) -> bool {
    let Ok(document) = serde_json::from_str::<serde_json::Value>(payload) else {
        return contains_malicious_pattern(payload);
    };
    let mut pending = vec![&document];
    while let Some(value) = pending.pop() {
        match value {
            serde_json::Value::String(text) if contains_malicious_pattern(text) => return true,
            serde_json::Value::Array(items) => pending.extend(items),
            serde_json::Value::Object(fields) => {
                for (key, field) in fields {
                    if contains_malicious_pattern(key) {
                        return true;
                    }
                    pending.push(field);
                }
            }
            _ => {}
        }
    }
    false
}

fn body_is_json(headers: &HeaderMap) -> bool {
    headers
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(super::media_type::essence)
        .is_some_and(super::media_type::is_json)
}

/// Whether the percent-decoded request path carries a traversal signature.
///
/// Routers decode path parameters, so `/files/..%2f..%2fetc%2fpasswd` reaches
/// a `{name}` handler as `../../etc/passwd`. Only the traversal group applies
/// to the path: SQL and command words are ordinary in slugs and file names.
fn path_contains_traversal(path: &str) -> bool {
    if is_plain_ascii(path) {
        // Nothing to decode, and ASCII lowercases byte by byte.
        return PATH_TRAVERSAL_PATTERNS
            .iter()
            .any(|pattern| contains_ignore_ascii_case(path, pattern));
    }
    let first_decoded = url_decode(path);
    let first_lower = first_decoded.to_lowercase();
    if PATH_TRAVERSAL_PATTERNS
        .iter()
        .any(|pattern| first_lower.contains(pattern))
    {
        return true;
    }
    if first_decoded.contains('%') {
        let second_lower = url_decode(&first_decoded).to_lowercase();
        return PATH_TRAVERSAL_PATTERNS
            .iter()
            .any(|pattern| second_lower.contains(pattern));
    }
    false
}

/// Whether `text` is ASCII without `%` or `+`, so [`url_decode`] returns it
/// unchanged and lowercasing changes only ASCII letters. It only chooses
/// between two ways of computing the same answer.
#[cfg_attr(mutants, mutants::skip)]
fn is_plain_ascii(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii() && byte != b'%' && byte != b'+')
}

/// Whether `haystack` contains `needle` when ASCII letters are compared
/// without case. An empty `needle` is contained, as in [`str::contains`].
fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    needle.is_empty()
        || haystack
            .as_bytes()
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle.as_bytes()))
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

/// Whether `waf_body_exempt_paths` lists this request's exact path.
fn body_path_is_exempt(req: &Request) -> bool {
    security_config(req)
        .waf_body_exempt_paths
        .iter()
        .any(|path| path == req.uri().path())
}

/// Whether the WAF reads this request's body: a declared textual media type
/// on a path that `waf_body_exempt_paths` does not list.
fn body_is_inspected(req: &Request) -> bool {
    should_inspect_body(req.headers()) && !body_path_is_exempt(req)
}

/// How [`crate::uploads::Multipart`] treats an injection signature in a
/// `multipart/form-data` text field.
///
/// The WAF does not read multipart bodies. Instead it inserts this request
/// extension for a multipart body on a path that `waf_body_exempt_paths` does
/// not list, so the extractor inspects each text field (its name and value,
/// like a URL-encoded form body) exactly where and how the WAF runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MultipartFieldInspection {
    /// Staging and production: a signature refuses the request.
    Enforce,
    /// Development: a signature is logged, as the report-only WAF does.
    Report,
}

impl MultipartFieldInspection {
    /// Whether a text field named `name` holding `value` must be refused.
    /// In report mode a signature is logged with `path`, and never refused.
    pub(crate) fn refuses(self, path: &str, name: &str, value: &str) -> bool {
        if !contains_malicious_pattern(name) && !contains_malicious_pattern(value) {
            return false;
        }
        match self {
            Self::Enforce => true,
            Self::Report => {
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
/// extractor inspects its text fields with `mode`.
fn mark_multipart_fields(req: &mut Request, mode: MultipartFieldInspection) {
    let multipart = req
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(super::media_type::essence)
        .is_some_and(|media_type| media_type.eq_ignore_ascii_case("multipart/form-data"));
    if multipart && !body_path_is_exempt(req) {
        req.extensions_mut().insert(mode);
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

/// The rule a complete inspected body breaks.
fn screen_body_bytes(headers: &HeaderMap, bytes: &[u8]) -> Option<Rule> {
    let Ok(payload) = std::str::from_utf8(bytes) else {
        return Some(Rule::BodyNotUtf8);
    };
    let malicious = if body_is_json(headers) {
        json_contains_malicious_pattern(payload)
    } else {
        contains_malicious_pattern(payload)
    };
    malicious.then_some(Rule::Body)
}

/// The first rule that the request line or headers break: the `User-Agent`
/// blocklist, traversal in the path, then signatures in the query, the
/// `Referer` and each cookie pair.
///
/// Header values are decoded lossily: an obs-text byte (0x80-0xFF) that
/// `to_str` rejects must not hide the rest of the value from inspection.
fn screen_head(req: &Request) -> Option<Rule> {
    if let Some(ua) = req
        .headers()
        .get(header::USER_AGENT)
        .map(|value| String::from_utf8_lossy(value.as_bytes()))
        && user_agent_is_blocked(&ua, &security_config(req).user_agent_blocklist)
    {
        return Some(Rule::UserAgent);
    }

    if path_contains_traversal(req.uri().path()) {
        return Some(Rule::PathTraversal);
    }
    if req.uri().query().is_some_and(contains_malicious_pattern) {
        return Some(Rule::Query);
    }
    if req
        .headers()
        .get(header::REFERER)
        .is_some_and(|value| contains_malicious_pattern(&String::from_utf8_lossy(value.as_bytes())))
    {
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
                .any(|pair| contains_malicious_pattern(pair.trim()))
        })
        .then_some(Rule::Cookie)
}

/// Inspects a bounded textual/JSON/form body, then rebuilds the exact
/// request for downstream extractors. Unsupported encodings and over-limit
/// text fail closed.
async fn inspect_and_restore_body(req: Request) -> Result<Request, Rule> {
    if !body_is_inspected(&req) {
        return Ok(req);
    }
    if let Some(rule) = screen_body_headers(req.headers()) {
        return Err(rule);
    }

    let (parts, body) = req.into_parts();
    let bytes = axum::body::to_bytes(body, MAX_INSPECTED_REQUEST_BYTES)
        .await
        .map_err(|_| Rule::BodyUnreadable)?;
    match screen_body_bytes(&parts.headers, &bytes) {
        Some(rule) => Err(rule),
        None => Ok(Request::from_parts(parts, Body::from(bytes))),
    }
}

/// WebAssembly-compatible WAF middleware for traffic control and malicious bot protection.
///
/// It refuses a request whose `User-Agent` matches `user_agent_blocklist`,
/// whose path carries traversal, or whose query, `Referer`, cookies or
/// bounded textual body (`text/*`, JSON, XML, URL-encoded forms, at most
/// 1 MiB) carry an injection signature. Bodies on the exact paths listed in
/// `waf_body_exempt_paths` are neither read nor inspected; everything else
/// about those requests is. `Server` mounts it in staging and production; in
/// development it mounts a report-only variant that logs, at `warn` level,
/// the rule and path of each request this middleware would refuse.
///
/// A `multipart/form-data` body is not read here: on a path that
/// `waf_body_exempt_paths` does not list, [`crate::uploads::Multipart`]
/// applies the same signatures to each text field it reads and refuses the
/// request with the same `403`.
pub async fn waf_middleware(req: Request, next: Next) -> Response {
    with_waf(req, |req| next.run(req)).await
}

/// [`waf_middleware`] around `next`.
pub(crate) async fn with_waf<F, Fut>(mut req: Request, next: F) -> Response
where
    F: FnOnce(Request) -> Fut,
    Fut: std::future::Future<Output = Response>,
{
    mark_multipart_fields(&mut req, MultipartFieldInspection::Enforce);
    if let Some(rule) = screen_head(&req) {
        return rule.refusal();
    }
    match inspect_and_restore_body(req).await {
        Ok(req) => next(req).await,
        Err(rule) => rule.refusal(),
    }
}
