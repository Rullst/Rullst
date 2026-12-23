#![allow(clippy::expect_used)]

use super::*;
use MaskedInput::{KeepStored, Refuse, Store};
use proptest::prelude::*;

fn review(stored: &str, submitted: &str) -> MaskedInput {
    PiiMasking.review(stored, submitted)
}

#[test]
fn a_value_sent_back_as_shown_keeps_the_stored_one() {
    for stored in [
        "ana@example.com",
        "4111 1111 1111 1111",
        "4111--1111--1111--1111",
        "1234567890123",
        "12345678901234567890123",
        "To: joão.silva@exemplo.com.br, card 5500000000000004.",
        "1234567890123@example.com",
    ] {
        let shown = mask_pii(stored);
        assert_ne!(shown, stored);
        assert_eq!(review(stored, &shown), KeepStored, "{stored}");
        // The same text means nothing for a field that holds something else.
        assert_eq!(review("", &shown), Refuse, "{stored}");
    }
}

#[test]
fn line_breaks_compare_equal() {
    let stored = "ana@example.com\nsecond line";
    assert_eq!(review(stored, "a**@example.com\r\nsecond line"), KeepStored);
    let stored = "ana@example.com\r\nsecond\rthird";
    assert_eq!(review(stored, "a**@example.com\nsecond\nthird"), KeepStored);
    assert_eq!(review(stored, "a**@example.com second\nthird"), Refuse);
}

#[test]
fn values_without_masked_text_are_stored() {
    for submitted in [
        "",
        "bia@example.com",
        "4222222222222222",
        "5 * 3 = 15",
        "**bold** text",
        "**@example",
        "**@2x.png",
        "*a@example.com",
        "@example.com",
        // Eight asterisks, three digits, or a gap the masker never leaves.
        "********1234",
        "x********1234",
        "* bia@example.org",
        "*********123",
        "*********123x4",
        "*********   1234",
        "******   ***1234",
        "*********12*34",
        "****x*****1234",
        "****1*****1234",
    ] {
        assert_eq!(review("ana@example.com", submitted), Store, "{submitted}");
    }
}

#[test]
fn edited_values_that_still_hold_masked_text_are_refused() {
    let stored = "ana@example.com, 4111-1111-1111-1111";
    for submitted in [
        "a**@example.com",
        "a*@example.com",
        "**@example.org",
        "a**@example.com.",
        "x a**@example.com, 4222222222222222",
        "bia@example.com, ****-****-****-1111",
        "*********1234",
        "*********  1  2--3- 4",
        "* *********1234",
        "*********12*********1234",
        "1************12345",
    ] {
        assert_eq!(review(stored, submitted), Refuse, "{submitted}");
    }
}

/// Text that already looked masked in the database can be kept and edited.
#[test]
fn stored_asterisks_are_not_masked_text() {
    let stored = "allow a**@example.com and *********1234";
    assert_eq!(review(stored, stored), Store);
    assert_eq!(review(stored, "deny a**@example.com."), Store);
    assert_eq!(review(stored, "deny *********1234!"), Store);
    assert_eq!(review(stored, "*********1234"), Store);
    assert_eq!(review(stored, "deny a***@example.com"), Refuse);
    assert_eq!(review(stored, "deny *********1235"), Refuse);
    // A stored value the masker leaves unchanged is stored like any other.
    assert_eq!(review("a**@b.com\r\n", "a**@b.com\n"), Store);
}

/// Asterisks in the stored text do not vouch for a value that masking turns
/// into the same text: only the masked page's copies can be counted.
#[test]
fn stored_asterisks_do_not_stand_in_for_a_masked_value() {
    for (stored, last_word_changed, literal_deleted) in [
        (
            "was a**@example.com, now ana@example.com. ok",
            "was a**@example.com, now a**@example.com. done",
            "now a**@example.com. ok",
        ),
        (
            "was *********1234, now 5678901231234. ok",
            "was *********1234, now *********1234. done",
            "now *********1234. ok",
        ),
    ] {
        assert_eq!(review(stored, last_word_changed), Refuse, "{stored}");
        assert_eq!(review(stored, literal_deleted), Refuse, "{stored}");
    }
    // Two copies are stored and none is masked: up to two come back.
    for text in ["a**@example.com", "*********1234"] {
        let stored = format!("{text}, {text}, bia@example.org");
        assert_eq!(review(&stored, &format!("{text}, {text}")), Store);
        assert_eq!(review(&stored, text), Store);
        let three = format!("{text}, {text}, {text}");
        assert_eq!(review(&stored, &three), Refuse);
    }
}

proptest! {
    /// The page is masked after escaping and the browser unescapes it again,
    /// so what comes back is the masked text of the stored value.
    #[test]
    fn whatever_the_masked_page_shows_is_recognized(
        stored in "(ana|bia[.]|@|example|[.]com|[0-9]{5}|[ '\"<&>\n-]|\\*){0,14}",
    ) {
        let shown = mask_pii(&stored);
        let page = mask_pii(&crate::html::escape_str(&stored));
        prop_assert_eq!(&page, &crate::html::escape_str(&shown));
        let expected = if shown == stored { Store } else { KeepStored };
        prop_assert_eq!(review(&stored, &shown), expected);
        prop_assert_eq!(review(&stored, &shown.replace('\n', "\r\n")), expected);
        prop_assert_eq!(review(&stored, &stored), Store);
    }
}

#[tokio::test]
async fn the_middleware_marks_the_request() {
    use tower::ServiceExt;
    let route = axum::routing::get(|masking: Option<axum::Extension<PiiMasking>>| async move {
        masking.is_some().to_string()
    });
    let plain = axum::Router::new().route("/", route);
    let masked = plain.clone().layer(axum::middleware::from_fn(
        super::super::pii_masking_middleware,
    ));
    for (app, expected) in [(plain, "false"), (masked, "true")] {
        let request = axum::http::Request::new(axum::body::Body::empty());
        let response = app.oneshot(request).await.expect("response");
        let body = axum::body::to_bytes(response.into_body(), 64).await;
        assert_eq!(body.expect("body"), expected);
    }
}
