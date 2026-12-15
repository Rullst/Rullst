//! The masking pass leaves ordinary words and parameters alone and still masks
//! credentials (13.1).

use super::redact_email_secrets;
use crate::Message;

#[test]
fn ordinary_words_and_parameters_are_left_alone() {
    for text in [
        "Voucher for the bearer of this card",
        "The Bearer Of Good News",
        "flagbearer abcdefghijklmnopqrstuvwxyz",
        "Bearer INTERNATIONALIZATION",
        "bearer Internationalization",
        "bearer abcdefghij0123",
        "sortkey=price",
        "https://shop.example/list?sortkey=price&page=2",
        "https://shop.example/list?lookup_key=size",
        "?monkey=banana",
        "Press hotkey=F5 to reload",
        "csrftoken=abc",
        "reset_password=1",
        "session_token=abc",
        "client_secret=short",
        "x-api-key=k1",
        "apikey=k1",
    ] {
        assert_eq!(redact_email_secrets(text), text, "{text}");
    }
    let message = Message::new()
        .subject("Voucher for the bearer of this card")
        .html(r#"<a href="https://shop.example/list?sortkey=price">x</a>"#)
        .text("Sorted: https://shop.example/list?sortkey=price&reset_password=1")
        .sanitize_secrets();
    assert_eq!(message.subject, "Voucher for the bearer of this card");
    assert_eq!(
        message.body_html.as_deref(),
        Some(r#"<a href="https://shop.example/list?sortkey=price">x</a>"#)
    );
    assert_eq!(
        message.body_text.as_deref(),
        Some("Sorted: https://shop.example/list?sortkey=price&reset_password=1")
    );
}

#[test]
fn credentials_after_a_boundary_are_masked_whatever_their_value() {
    for (text, masked) in [
        ("password=hunter2", "password=[REDACTED]"),
        ("db password=hunter2", "db password=[REDACTED]"),
        ("?key=abc", "?key=[REDACTED]"),
        ("?api_key=abc&x=1", "?api_key=[REDACTED]&x=1"),
        ("&token=a1", "&token=[REDACTED]"),
        ("<p>secret=x</p>", "<p>secret=[REDACTED]</p>"),
        (
            "https://a.example/token=x",
            "https://a.example/token=[REDACTED]",
        ),
        ("#token=x", "#token=[REDACTED]"),
        ("(password=x)", "(password=[REDACTED]"),
        ("'key=x'", "'key=[REDACTED]'"),
        ("\"key=x\"", "\"key=[REDACTED]\""),
        (";key=x", ";key=[REDACTED]"),
        (".password=x", ".password=[REDACTED]"),
        ("é key=x", "é key=[REDACTED]"),
        ("ékey=x", "ékey=[REDACTED]"),
        (
            "Authorization: Bearer abc",
            "Authorization: Bearer [REDACTED]",
        ),
        (
            "authorization:bearer abc",
            "authorization:bearer [REDACTED]",
        ),
        (
            "AUTHORIZATION:  \tBEARER abc",
            "AUTHORIZATION:  \tBEARER [REDACTED]",
        ),
    ] {
        assert_eq!(redact_email_secrets(text), masked, "{text}");
    }
}

#[test]
fn token_shaped_values_are_masked_after_any_marker() {
    let jwt = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2lnbmF0dXJl";
    for (text, masked) in [
        (format!("Bearer {jwt}"), "Bearer [REDACTED]".to_string()),
        (
            format!("Authorization: Bearer {jwt}"),
            "Authorization: Bearer [REDACTED]".to_string(),
        ),
        (
            "Bearer jwt_secret_token_12345".to_string(),
            "Bearer [REDACTED]".to_string(),
        ),
        (
            "client_secret=Zx81AbCdEf0123456789".to_string(),
            "client_secret=[REDACTED]".to_string(),
        ),
        (
            "?access_token=ya29.A0ARrdaM-abcdefghijk&x=1".to_string(),
            "?access_token=[REDACTED]&x=1".to_string(),
        ),
        (
            "apikey=sk_live_51HxAbCdEf0123".to_string(),
            "apikey=[REDACTED]".to_string(),
        ),
        (
            "session_token=abc123defghijklmnopqr".to_string(),
            "session_token=[REDACTED]".to_string(),
        ),
        (
            "x-api-key=0123456789abcdef0123".to_string(),
            "x-api-key=[REDACTED]".to_string(),
        ),
    ] {
        assert_eq!(redact_email_secrets(&text), masked, "{text}");
    }
}

#[test]
fn token_shape_starts_at_sixteen_bytes_and_excludes_plain_words() {
    // Sixteen bytes of a token alphabet with a digit are a token; fifteen are not.
    assert_eq!(
        redact_email_secrets("bearer abcdefghijklmno1"),
        "bearer [REDACTED]"
    );
    assert_eq!(
        redact_email_secrets("bearer abcdefghijklmno1 x"),
        "bearer [REDACTED] x"
    );
    assert_eq!(
        redact_email_secrets("bearer abcdefghijklmn1"),
        "bearer abcdefghijklmn1"
    );
    // Every token character counts, not only letters and digits.
    for value in [
        "abcdefghijklmno.",
        "abcdefghijklmno_",
        "abcdefghijklmno-",
        "abcdefghijklmno~",
        "abcdefghijklmno+",
        "abcdefghijklmno/",
    ] {
        assert_eq!(
            redact_email_secrets(&format!("bearer {value}")),
            "bearer [REDACTED]",
            "{value}"
        );
    }
    // A character outside the alphabet within the first sixteen bytes.
    for kept in ["bearer abcdefghijklmn:1234", "bearer abcdefghijklmno="] {
        assert_eq!(redact_email_secrets(kept), kept);
    }
    // Letters only are a word when all but the first share one case.
    for (value, kept) in [
        ("abcdefghijklmnop", true),
        ("Abcdefghijklmnop", true),
        ("ABCDEFGHIJKLMNOP", true),
        ("aBCDEFGHIJKLMNOP", true),
        ("abcdefghijklmnoP", false),
        ("AbcdefghijklmnOp", false),
        ("ABCDEFGHIJKLMNOp", false),
    ] {
        let text = format!("bearer {value}");
        let expected = if kept {
            text.clone()
        } else {
            "bearer [REDACTED]".to_string()
        };
        assert_eq!(redact_email_secrets(&text), expected, "{value}");
    }
}

#[test]
fn a_secret_inside_an_unmasked_value_is_still_found() {
    assert_eq!(
        redact_email_secrets("sortkey=x?key=secret"),
        "sortkey=x?key=[REDACTED]"
    );
    assert_eq!(
        redact_email_secrets("bearer of password=hunter2"),
        "bearer of password=[REDACTED]"
    );
    assert_eq!(
        redact_email_secrets("monkey=1&token=a1"),
        "monkey=1&token=[REDACTED]"
    );
}

#[test]
fn repeated_markers_are_scanned_in_linear_time() {
    // Without a delimiter, a scan that measured every value to its end would
    // read the rest of the input once per marker.
    let input = "xkey=".repeat(200_000);
    let started = std::time::Instant::now();
    assert!(
        redact_email_secrets(&input) == input,
        "repeated markers changed"
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
}
