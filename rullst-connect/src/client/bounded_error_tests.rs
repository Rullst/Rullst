//! Provider error text is bounded on UTF-8 character boundaries.

use super::request_builder::ResponseWrapper;
use super::traits::HttpResponse;
use crate::error::ConnectError;
use serde_json::{Value, json};

const MARKER: &str = "... (truncated)";

fn provider_api_error(status: u16, body: Value) -> (String, String) {
    let wrapper = ResponseWrapper {
        res: HttpResponse { status, body },
    };
    match wrapper.error_for_status() {
        Err(ConnectError::ProviderApiError { code, message }) => (code, message),
        other => panic!("expected ProviderApiError, got {other:?}"),
    }
}

/// 511 ASCII bytes followed by a two-byte character that spans bytes 511..513.
fn straddling_text() -> String {
    format!("{}ção inválida", "a".repeat(511))
}

#[test]
fn multibyte_character_across_the_message_limit_does_not_panic() {
    let text = straddling_text();
    assert!(
        !text.is_char_boundary(512),
        "fixture must straddle byte 512"
    );

    let bodies = [
        json!({ "error": "invalid_grant", "error_description": text }),
        json!({ "message": text }),
        json!({ "error": { "message": text, "code": 190 } }),
    ];
    for body in bodies {
        let (_, message) = provider_api_error(400, body);
        assert!(message.ends_with(MARKER), "{message}");
        let kept = message.strip_suffix(MARKER).expect("truncation marker");
        assert_eq!(kept, "a".repeat(511), "cut at the last boundary <= 512");
    }
}

/// A body in no error format can hold credentials (a gateway that answers 502
/// with the token response, a form-encoded token body): none of its values
/// reaches the error.
#[test]
fn an_unrecognized_body_is_described_without_its_values() {
    let bodies = [
        (
            json!({
                "access_token": "secret-access", "refresh_token": "secret-refresh",
                "detail": { "code": "secret-code" }, "secret0token1as2name": 1,
                "nome-é": true
            }),
            "unrecognized response body: JSON object with access_token, detail, refresh_token and 2 other field(s)",
        ),
        (
            json!("access_token=secret-access&token_type=bearer"),
            "unrecognized response body: 44 bytes of text",
        ),
        (
            json!(["secret-access"]),
            "unrecognized response body: a JSON array",
        ),
        (json!(123_456), "unrecognized response body: a JSON value"),
        (json!({}), "unrecognized response body: JSON object"),
        (
            json!({ "error": { "status": "secret-access" } }),
            "unrecognized response body: JSON object with error",
        ),
    ];
    for (body, expected) in bodies {
        let (code, message) = provider_api_error(502, body);
        assert_eq!(code, "HTTP_502");
        assert_eq!(message, expected);
    }
    // An OAuth error without a description is not an unknown format.
    for (body, expected) in [
        (
            json!({ "error": "invalid_grant" }),
            "no error description; the response is a JSON object with error",
        ),
        (
            json!({ "error": "invalid_grant", "hint": "secret-code" }),
            "no error description; the response is a JSON object with error, hint",
        ),
    ] {
        let (code, message) = provider_api_error(400, body);
        assert_eq!(code, "invalid_grant");
        assert_eq!(message, expected);
    }
    // Only the first eight names, none longer than 40 bytes.
    let mut body = serde_json::Map::new();
    for letter in 'a'..='j' {
        body.insert(letter.to_string(), json!("secret-access"));
    }
    body.insert("k".repeat(41), json!("secret-access"));
    let (_, message) = provider_api_error(502, Value::Object(body));
    assert_eq!(
        message,
        "unrecognized response body: JSON object with a, b, c, d, e, f, g, h and 3 other field(s)"
    );
    let (_, message) = provider_api_error(502, json!({ "k".repeat(40): 1 }));
    assert!(message.ends_with(&"k".repeat(40)), "{message}");
}

#[tokio::test]
async fn a_body_of_the_wrong_shape_is_named_without_its_values() {
    #[derive(Debug, serde::Deserialize)]
    #[allow(dead_code)]
    struct Tokens {
        access_token: String,
        expires_in: u64,
    }
    for (body, expected) in [
        (
            json!("access_token=secret-access"),
            "unexpected value, expected struct Tokens",
        ),
        (
            json!({ "access_token": "a", "expires_in": "secret-access, expected x" }),
            "unexpected value, expected u64",
        ),
        (json!({ "expires_in": 1 }), "missing field `access_token`"),
    ] {
        let wrapper = ResponseWrapper {
            res: HttpResponse { status: 200, body },
        };
        match wrapper.json::<Tokens>().await {
            Err(ConnectError::Json(message)) => assert_eq!(message, expected),
            other => panic!("expected ConnectError::Json, got {other:?}"),
        }
    }
    #[derive(Debug, serde::Deserialize)]
    enum Kind {}
    let wrapper = ResponseWrapper {
        res: HttpResponse {
            status: 200,
            body: json!("secret-access"),
        },
    };
    match wrapper.json::<Kind>().await {
        Err(ConnectError::Json(message)) => assert_eq!(message, "unexpected response body"),
        other => panic!("expected ConnectError::Json, got {other:?}"),
    }
}

#[test]
fn provider_error_code_is_bounded_on_a_character_boundary() {
    let code = format!("{}ã{}", "e".repeat(127), "x".repeat(4096));
    let (bounded_code, message) =
        provider_api_error(401, json!({ "error": code, "error_description": "denied" }));
    assert_eq!(message, "denied");
    let kept = bounded_code
        .strip_suffix(MARKER)
        .expect("truncation marker");
    assert_eq!(kept, "e".repeat(127));
}

#[test]
fn short_localized_errors_are_preserved_exactly() {
    let (code, message) = provider_api_error(
        400,
        json!({ "error": "requisição_inválida", "error_description": "Código expirado" }),
    );
    assert_eq!(code, "requisição_inválida");
    assert_eq!(message, "Código expirado");

    let exact = format!("{}é", "a".repeat(510));
    assert_eq!(exact.len(), 512);
    let (_, message) = provider_api_error(400, json!({ "error_description": exact }));
    assert_eq!(message, exact, "exactly 512 bytes is not truncated");
}

#[test]
fn successful_json_error_responses_are_bounded() {
    let description = format!("{}ç", "d".repeat(2048));
    let error = crate::error::provider_returned_error("invalid_grant", &description);
    let ConnectError::ProviderApiError { code, message } = error else {
        panic!("expected a structured provider error");
    };
    assert_eq!(code, "invalid_grant");
    assert!(message.starts_with("ddd"));
    assert!(message.len() < 600, "{} bytes", message.len());

    let code = format!("{}ç", "c".repeat(127));
    let ConnectError::ProviderApiError { code, message } =
        crate::error::provider_returned_error(&code, "")
    else {
        panic!("expected a structured provider error");
    };
    assert_eq!(code, format!("{}{MARKER}", "c".repeat(127)));
    assert_eq!(message, "Unknown error");
}
