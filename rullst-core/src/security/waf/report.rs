//! Development counterpart of the WAF: it applies the same rules but only
//! logs the requests that staging and production would refuse.

use super::{
    MAX_INSPECTED_REQUEST_BYTES, MultipartFieldInspection, Rule, Ruleset,
    blocking::screen_body,
    body_is_inspected, exempt_fields,
    in_flight::{Reservation, reservation},
    mark_multipart_fields, screen_body_headers, screen_head, security_config,
    signed_webhook_policy,
};
use axum::{
    body::{Body, Bytes},
    extract::Request,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use http_body::{Body as HttpBody, Frame};
use std::collections::VecDeque;
use std::pin::Pin;

/// Logs, at `warn` level, the rule and path of each request that
/// [`super::waf_middleware`] would refuse, and passes every request on with
/// its body unchanged. `apply_security_baseline` mounts it in development, so
/// a false positive shows up before a deployment refuses it with `403`.
///
/// The log names only the rule and the path, never the query, headers or
/// body. A body over the 1 MiB inspection limit is replayed to the handler
/// in full. A body that fails to arrive gets `400`, as the handler could not
/// read it either. [`crate::uploads::Multipart`] logs multipart text fields
/// the same way.
///
/// Over `[security] waf_max_body_bytes_in_flight`, the request is logged as
/// `body-screening-busy` and passed on with its body not inspected.
///
/// The body of a signed-webhook machine endpoint is not inspected, as in
/// [`super::with_waf`]; here the CSRF layer inside the baseline authenticates
/// the request.
pub(crate) async fn with_waf_report(
    mut req: Request,
    rules: Ruleset,
    next: impl crate::security::Run,
) -> Response {
    let signed_webhook = signed_webhook_policy(&req).is_some();
    if !signed_webhook {
        mark_multipart_fields(&mut req, MultipartFieldInspection::Report(rules));
    }
    if let Some(rule) = screen_head(&req, rules).await {
        would_refuse(rule, req.uri().path());
        return next.run(req).await;
    }
    if signed_webhook || !body_is_inspected(&req) {
        return next.run(req).await;
    }
    if let Some(rule) = screen_body_headers(req.headers()) {
        would_refuse(rule, req.uri().path());
        return next.run(req).await;
    }
    let mut reservation = reservation(security_config(&req).waf_max_body_bytes_in_flight);

    let exempt = exempt_fields(&req).to_vec();
    let (parts, body) = req.into_parts();
    let read = read_up_to(body, MAX_INSPECTED_REQUEST_BYTES, reservation.as_mut()).await;
    let body = match read {
        Read::Complete(bytes) => {
            if let Some(rule) = screen_body(&parts.headers, &bytes, rules, exempt).await {
                would_refuse(rule, parts.uri.path());
            }
            Body::from(bytes)
        }
        Read::TooLarge(body) => {
            would_refuse(Rule::BodyUnreadable, parts.uri.path());
            body
        }
        Read::OverBound(body) => {
            would_refuse(Rule::BodyScreeningBusy, parts.uri.path());
            body
        }
        Read::Failed => {
            return crate::server::refused(
                (StatusCode::BAD_REQUEST, "Failed to read request body").into_response(),
                crate::server::Refusal::WAF,
            );
        }
    };
    // The handler holds the body from here; it no longer counts.
    drop(reservation);
    next.run(Request::from_parts(parts, body)).await
}

pub(super) fn would_refuse(rule: Rule, path: &str) {
    tracing::warn!(
        target: "rullst::security::waf",
        rule = rule.name(),
        path,
        "the WAF would refuse this request in staging and production"
    );
}

/// A request body read for inspection.
enum Read {
    /// The whole body, within the limit.
    Complete(Bytes),
    /// A body over the limit: the frames read so far, then the rest.
    TooLarge(Body),
    /// A body whose next frame `waf_max_body_bytes_in_flight` had no room
    /// for: the frames read so far, then the rest.
    OverBound(Body),
    /// The body failed before its end.
    Failed,
}

/// Reads `body` until it ends or exceeds `limit` bytes, adding each frame
/// to `reservation` when there is one.
async fn read_up_to(
    mut body: Body,
    limit: usize,
    mut reservation: Option<&mut Reservation<'_>>,
) -> Read {
    let mut frames = VecDeque::new();
    let mut length = 0_usize;
    loop {
        match std::future::poll_fn(|cx| Pin::new(&mut body).poll_frame(cx)).await {
            None => break,
            Some(Err(_)) => return Read::Failed,
            Some(Ok(frame)) => {
                let size = frame.data_ref().map_or(0, Bytes::len);
                length = length.saturating_add(size);
                let fits = reservation
                    .as_deref_mut()
                    .is_none_or(|reserved| reserved.grow(size));
                frames.push_back(frame);
                if !fits {
                    return Read::OverBound(crate::security::csrf_multipart::replay(frames, body));
                }
                if length > limit {
                    return Read::TooLarge(crate::security::csrf_multipart::replay(frames, body));
                }
            }
        }
    }
    let mut bytes = Vec::with_capacity(length);
    for data in frames.iter().filter_map(Frame::data_ref) {
        bytes.extend_from_slice(data);
    }
    Read::Complete(Bytes::from(bytes))
}
