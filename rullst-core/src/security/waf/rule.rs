//! The rules a request can break, and the answer staging and production
//! send for each.

use super::{Body, HeaderValue, Response, StatusCode, header};

/// How long a client that got `503` because every screening slot stayed busy
/// should wait before it retries, as Traffic Shield's load shedding says.
const BUSY_RETRY_AFTER_SECONDS: &str = "5";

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
pub(super) enum Rule {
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
    /// The body's screening did not finish.
    BodyInspectionFailed,
    /// Every screening slot stayed busy for as long as a body may wait for
    /// one (the `blocking` module).
    BodyScreeningBusy,
    /// A `multipart/form-data` text field carries a signature.
    MultipartField,
}

impl Rule {
    /// The rule's name in development logs.
    pub(super) fn name(self) -> &'static str {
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
            Self::BodyInspectionFailed => "body-inspection-failed",
            Self::BodyScreeningBusy => "body-screening-busy",
            Self::MultipartField => "multipart-field-signature",
        }
    }

    /// The response staging and production send for this rule.
    pub(super) fn refusal(self) -> Response {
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
            Self::BodyInspectionFailed => (
                StatusCode::SERVICE_UNAVAILABLE,
                "The WAF could not inspect the request body.",
            ),
            Self::BodyScreeningBusy => (
                StatusCode::SERVICE_UNAVAILABLE,
                "The WAF is busy screening other request bodies. Please try again soon.",
            ),
        };
        let mut response = plain_response(status, message);
        if self == Self::BodyScreeningBusy {
            response.headers_mut().insert(
                header::RETRY_AFTER,
                HeaderValue::from_static(BUSY_RETRY_AFTER_SECONDS),
            );
        }
        crate::server::refused(response, crate::server::Refusal::WAF)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_busy_screening_answers_503_with_retry_after() {
        let response = Rule::BodyScreeningBusy.refusal();
        assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(response.headers().get(header::RETRY_AFTER).unwrap(), "5");
        assert_eq!(
            response.headers().get(header::CACHE_CONTROL).unwrap(),
            "no-store"
        );
        assert_eq!(
            response.extensions().get::<crate::server::Refusal>(),
            Some(&crate::server::Refusal::WAF)
        );
        assert_eq!(Rule::BodyScreeningBusy.name(), "body-screening-busy");
        // A screening that did not finish says so, with no retry hint.
        let failed = Rule::BodyInspectionFailed.refusal();
        assert_eq!(failed.status(), StatusCode::SERVICE_UNAVAILABLE);
        assert!(failed.headers().get(header::RETRY_AFTER).is_none());
    }
}
