//! Which digits the card pass leaves alone, and that a card number is masked
//! wherever it is written.

use super::super::{mask_json_strings, mask_pii};
use super::is_luhn_valid;
use proptest::prelude::*;

fn assert_unchanged(texts: &[&str]) {
    for text in texts {
        assert_eq!(mask_pii(text), *text);
    }
}

fn assert_masked(cases: &[(&str, &str)]) {
    for (text, masked) in cases {
        assert_eq!(mask_pii(text), *masked, "{text}");
    }
}

#[test]
fn identifiers_are_left_unchanged() {
    assert_unchanged(&[
        // UUIDs, also after an escape and without letters.
        "550e8400-e29b-4112-8716-446655440000",
        "/orders/12345678-1234-4234-8234-12345678901a/edit",
        "id=12345678-1234-4234-8234-123456789012",
        "next=%2F12345678-1234-4234-8234-12345678901a%2Fedit",
        r"'\n12345678-1234-4234-8234-12345678901a'",
        "00000000-0000-0000-0000-000000000000",
        "A2345678-1234-4234-8234-123456789012 2026-12-24 1234",
        "a2345678-1234-4234-8234-123456789012-b2345678-1234-4234-8234-123456789012",
        // Hashes, keys and the URLs signed with them.
        "0a1234567890123456789b2c3d4e5f60",
        "sha256:9f86d081884c7d659a2feaa0c55ad0151234567890123456ab2b0b822cd15d6c",
        "?token=1234567890123456aa6e3a1f0b9c8d7e&expires=1734000000",
        "?next=%201234567890123456aa6e3a1f0b9c8d7e",
        "1734000000-12345a7b8c9d0e1f",
        "00-0af7651916cd43dd8448eb211c80319c-a1b2c34567890123-01",
        // The names of static files.
        "/static/app.1234567890123456.css",
        "/static/app.a123456789012345.js",
        "/static/logo.123456789012345a.woff2",
        // Shorter keys, whose digits are no valid card number.
        "key a1234567890123b4.",
        "key a1234567890123b4",
    ]);
}

#[test]
fn a_number_next_to_an_identifier_is_masked_on_its_own() {
    assert_masked(&[
        (
            "4111 1111 1111 1111 12345678-1234-4234-8234-12345678901a",
            "**** **** **** 1111 12345678-1234-4234-8234-12345678901a",
        ),
        (
            "a2345678-1234-4234-8234-123456789012 4111-1111-1111-1111",
            "a2345678-1234-4234-8234-123456789012 ****-****-****-1111",
        ),
        (
            "4111111111111111 1234a5b6c7d8e9f0 4222222222222",
            "************1111 1234a5b6c7d8e9f0 *********2222",
        ),
    ]);
}

/// A run may go on past a short key into the number beside it. The key stays
/// whole unless the digits of both together hold a valid card number.
#[test]
fn a_run_that_leaves_a_short_key_decides_with_the_digits_beside_it() {
    assert_unchanged(&[
        "a1b1234567890123",
        "a1b1234567890123 45",
        "46 1234567890123b1a",
    ]);
    assert_masked(&[
        ("a1b1234567890123 42", "a1b***********23 42"),
        ("45 1234567890123b1a", "** *********0123b1a"),
    ]);
}

/// The shapes are recognized exactly: one character more or less, or a letter
/// or digit that touches them, and the digits count as before.
#[test]
fn near_misses_of_identifiers_are_masked() {
    assert_masked(&[
        // UUID groups.
        (
            "1234567-1234-4234-8234-123456789012",
            "*******-****-****-****-********9012",
        ),
        (
            "12345678-1234-4234-8234-1234567890123",
            "********-****-****-****-*********0123",
        ),
        (
            "912345678-1234-4234-8234-123456789012",
            "*********-****-****-****-********9012",
        ),
        (
            "12345678 1234-4234-8234-123456789012",
            "******** ****-****-****-********9012",
        ),
        (
            "12345678-1234-4234-8234-123456789012x",
            "********-****-****-****-********9012x",
        ),
        (
            "x12345678-1234-4234-8234-123456789012",
            "x********-****-****-****-********9012",
        ),
        // A hash inside a longer word.
        (
            "x0a1234567890123456b2c3d4e5f60718",
            "x0a************3456b2c3d4e5f60718",
        ),
        (
            "0a1234567890123456b2c3d4e5f60718x",
            "0a************3456b2c3d4e5f60718x",
        ),
        // 15 characters, and too few changes between letters and digits.
        ("1734000000-12345a7b8c9d0e1", "**********-*2345a7b8c9d0e1"),
        ("1734000000-12345abc67890123", "**********-*2345abc67890123"),
        // The hash of a static file has 16 characters between two dots.
        ("app-1234567890123456.css", "app-************3456.css"),
        ("app.1234567890123456-css", "app.************3456-css"),
        ("app.1234567890123456.pdf", "app.************3456.pdf"),
        ("app.123456789012345.css", "app.***********2345.css"),
        ("app.4111111111111111.css", "app.************1111.css"),
    ]);
}

#[test]
fn numbers_with_letters_beside_them_are_still_masked() {
    assert_masked(&[
        ("DE89370400440532013000", "DE****************3000"),
        ("BE68539007547034", "BE**********7034"),
        ("RO49AAAA1B31007593840000", "RO49AAAA1B**********0000"),
        ("CNPJ12345678000195", "CNPJ**********0195"),
        ("11010519491231002X", "*************1002X"),
        ("+55 11 91234-5678 3b2", "+** ** *****-*678 3b2"),
        ("CC4111111111111111CAD", "CC************1111CAD"),
        ("4111111111111111CAD1500", "************1111CAD1500"),
        // Longer than a hash, but with three letters.
        (
            "4111111111111111CAD1500000000000",
            "************1111CAD*********0000",
        ),
        (
            "57134111111111111111D25121010000012300000F",
            "****************1111D****************0000F",
        ),
    ]);
}

/// In a key that is too short to be a hash, a valid card number is masked
/// wherever it is in the run, and so are the other digits of the key.
#[test]
fn a_valid_card_number_in_a_short_key_is_masked() {
    assert_masked(&[
        ("a4111111111111111b2", "a************1111b2"),
        ("5A084111111111111111", "5A**************1111"),
        ("a1b411111111111111100", "a1b**************1100"),
        ("411111 1111111111b2c3", "****** ******1111b2c3"),
        (
            "a1234567890123b4111111111111111",
            "a*********0123b************1111",
        ),
        (
            "a4111111111111111b1234567890123",
            "a************1111b*********0123",
        ),
    ]);
    // A run too long to search counts as a card number.
    let long = |digits: usize| format!("a{}b2", "7".repeat(digits));
    assert_eq!(mask_pii(&long(64)), long(64));
    assert_ne!(mask_pii(&long(65)), long(65));
}

#[test]
fn svg_shapes_are_left_unchanged() {
    assert_unchanged(&[
        // The information icon of the UI kit.
        r#"<path d="M12 16v-4m0-4h.01M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0z">"#,
        r#"<path d="M 9 12 A 9 9 0 1 1 18 0 9 9 0 0 1 18 0 Z">"#,
        "<path d='m100 126-32-5-13-29'>",
        "&lt;path d=&quot;m100 126-32-5-13-29&quot;&gt;",
        r#"<path d="M24 9.5A0.5 0.47293043 0 0 0 23 9">"#,
        r#"<polyline points="22 12 18 12 15 21 9 3 6 12 2 12">"#,
        "<polyline points=&#x27;22 12 18 12 15 21 9 3 6 12 2 12&#x27;>",
        r#"["polyline", { points: "22 12 18 12 15 21 9 3 6 12 2 12" }]"#,
        r#""<polyline points=\"22 12 18 12 15 21 9 3 6 12 2 12\">""#,
        "points=\"1 1 1 1 1 1 1 1 1 1 1 1 1, 1 1 1 1 1 1 1 1 1 1 1 1 1\"",
        // Path data on its own.
        "M12 2a9 9 0 1 1-18 0 9 9 0 0 1 18 0z",
        "\n  M12 2a9 9 0 1 1-18 0 9 9 0 0 1 18 0z",
        "<td>M12 2a9 9 0 1 1-18 0 9 9 0 0 1 18 0z</td>",
        "`m12 2 9 9 0 1 1-18 0 9 9 0 0 1 18 0z`",
    ]);
    let icon = r#"{"icon":"M12 2a9 9 0 1 1-18 0 9 9 0 0 1 18 0z"}"#;
    assert_eq!(mask_json_strings(icon), icon);
}

#[test]
fn near_misses_of_svg_shapes_are_masked() {
    assert_masked(&[
        // A number of four digits.
        (
            r#"<path d="M4111 1111 1111 1111">"#,
            r#"<path d="M**** **** **** 1111">"#,
        ),
        (
            r#"points="4111 1111 1111 1111""#,
            r#"points="**** **** **** 1111""#,
        ),
        (
            r#"points="1 1 1 1 1 1 1 1 1 1111""#,
            r#"points="* * * * * * * * * 1111""#,
        ),
        // 13 decimals.
        (r#"d="M1.1234567890123 1""#, r#"d="M1.**********123 1""#),
        // Another attribute, or a name that only ends in one of the two.
        (
            r#"value="1 2 3 4 5 6 7 8 9 0 1 2 3""#,
            r#"value="* * * * * * * * * 0 1 2 3""#,
        ),
        (
            r#"data-points="1 2 3 4 5 6 7 8 9 0 1 2 3""#,
            r#"data-points="* * * * * * * * * 0 1 2 3""#,
        ),
        (
            r#"id="M1 2 3 4 5 6 7 8 9 0 1 2 3""#,
            r#"id="M* * * * * * * * * 0 1 2 3""#,
        ),
        (
            r#"points "1 2 3 4 5 6 7 8 9 0 1 2 3""#,
            r#"points "* * * * * * * * * 0 1 2 3""#,
        ),
        // `d` needs path data, which starts with a move to a number.
        (
            r#"d="1 2 3 4 5 6 7 8 9 0 1 2 3""#,
            r#"d="* * * * * * * * * 0 1 2 3""#,
        ),
        (
            r#"d="MC 1 2 3 4 5 6 7 8 9 0 1 2 3""#,
            r#"d="MC * * * * * * * * * 0 1 2 3""#,
        ),
        // On its own, path data also has a command after a digit.
        ("M 351 912 345 678 901 Ana", "M *** *** *** **8 901 Ana"),
        (
            "on M12 2a9 9 0 1 1-18 0 9 9 0 0 1 18 0z",
            "on M12 2a* * * * *-** * * * * * 1 18 0z",
        ),
        // The value has ended.
        (
            r#"points="1 2" 1 2 3 4 5 6 7 8 9 0 1 2 3"#,
            r#"points="1 2" * * * * * * * * * 0 1 2 3"#,
        ),
    ]);
}

/// Valid numbers of 13 to 19 digits, one or more for each issuer.
const CARDS: [&str; 18] = [
    "4222222222222",       // Visa, 13 digits
    "4111111111111111",    // Visa
    "4000000000000000006", // Visa, 19 digits
    "5555555555554444",    // Mastercard
    "2223003122003222",    // Mastercard, 2-series
    "378282246310005",     // American Express
    "30569309025904",      // Diners Club
    "6011111111111117",    // Discover
    "3530111333300000",    // JCB
    "6200000000000005",    // UnionPay
    "6205500000000000004", // UnionPay, 19 digits
    "6759649826438453",    // Maestro
    "6304000000000000",    // Maestro
    "6362970000457013",    // Elo
    "6062826786276634",    // Hipercard
    "5019717010103742",    // Dankort
    "2200000000000053",    // Mir
    "6521111111111110",    // RuPay
];

const PLACES: [(&str, &str); 51] = [
    // Another number beside it.
    ("", " 4111 1111 1111 1111"),
    ("5555 5555 5555 4444 ", ""),
    ("", " 2026-12-24"),
    ("2026-12-24 12 ", ""),
    ("1 ", "-2026-12-24 5555555555554444 2026"),
    ("4111111111111111-", " 4111111111111111"),
    ("12345678901234567890 ", " 12345678901234567890"),
    ("", ""),
    ("card ", "."),
    ("card:", ","),
    ("(", ")"),
    ("[", "]"),
    ("\"", "\""),
    ("'", "'"),
    ("<td>", "</td>"),
    ("<input value=\"", "\">"),
    ("<input value='", "'>"),
    ("<p title=", ">"),
    ("&quot;", "&quot;"),
    ("&#x27;", "&#x27;"),
    ("&nbsp;", "&nbsp;"),
    ("?card=", "&x=1"),
    ("?card=%20", "%20"),
    ("name%3D", "%26x"),
    ("/cards/", "/edit"),
    ("/cards/", ".pdf"),
    ("/scan.", ".png"),
    ("card_", "_1"),
    ("card", ""),
    ("CC", ""),
    ("visa", "x"),
    ("", "CAD"),
    ("", "CAD1500"),
    ("AED", "AED10"),
    ("a1", "b2"),
    ("5A08", ""),
    ("", "D2512101123400001F"),
    ("%B", "^DOE/JANE^2512"),
    (";", "=2512101123400001?"),
    ("\\n", "\\n"),
    ("\n", "\n"),
    ("nº", " é"),
    ("", " 12/28 123"),
    ("1 ", ""),
    ("", " 3b2"),
    ("M", "z"),
    ("d=\"M", "z\""),
    ("points=\"", "\""),
    ("", " 550e8400-e29b-41d4-a716-446655440000"),
    ("12345678-1234-4234-8234-12345678901a ", ""),
    ("0a1234567890123456b2c3d4e5f60718:", ""),
];

/// How many digits of `card` are left in `masked`, which has as many
/// characters as the text it was made from.
fn visible_digits(masked: &str, before: usize, written: &str) -> usize {
    masked
        .chars()
        .skip(before)
        .take(written.len())
        .filter(char::is_ascii_digit)
        .count()
}

#[test]
fn card_numbers_are_masked_in_every_place_and_grouping() {
    for card in CARDS {
        let digits: Vec<char> = card.chars().collect();
        assert!(is_luhn_valid(&digits), "{card}");
        let grouped = |separator: &str| {
            let sizes = if matches!(card.len(), 14 | 15) {
                [4, 6, 5, 4, 4]
            } else {
                [4; 5]
            };
            let mut rest = digits.as_slice();
            let mut groups = Vec::new();
            for size in sizes {
                let (group, after) = rest.split_at(size.min(rest.len()));
                groups.push(group.iter().collect::<String>());
                rest = after;
            }
            groups.retain(|group| !group.is_empty());
            groups.join(separator)
        };
        for written in [
            card.to_owned(),
            grouped(" "),
            grouped("-"),
            grouped("  "),
            grouped(" -"),
            format!("{} {}", &card[..6], &card[6..]),
        ] {
            for (before, after) in PLACES {
                let text = format!("{before}{written}{after}");
                let masked = mask_pii(&text);
                let start = before.chars().count();
                assert!(
                    visible_digits(&masked, start, &written) <= 4,
                    "{text} -> {masked}"
                );
                assert_eq!(masked.chars().count(), text.chars().count());
                let json = serde_json::json!({ "note": text }).to_string();
                assert!(!mask_json_strings(&json).contains(&written), "{json}");
            }
        }
    }
}

#[test]
fn the_check_digit_rule() {
    for (digits, valid) in [
        ("4111111111111111", true),
        ("4111111111111112", false),
        ("1411111111111111", false),
        ("79927398713", true),
        ("79927398710", false),
        ("18", true),
        ("0", true),
    ] {
        let digits: Vec<char> = digits.chars().collect();
        assert_eq!(is_luhn_valid(&digits), valid, "{digits:?}");
    }
}

/// Text that makes each rule read around many runs, 400,000 characters each.
/// Every rule reads a character a bounded number of times.
#[test]
fn identifiers_are_read_in_linear_time() {
    for unit in [
        "1234-",
        "00000000-0000-0000-0000-000000000000-",
        "a12345678901234567890",
        "a1234567890123b4 ",
        "1 1 1 1 1 1 1 1 1 1 1 1 1 M",
        "\"M1 1 1 1 1 1 1 1 1 1 1 1 1 1Z",
        "d=        \"1234567890123",
        ".1234567890123456.css ",
    ] {
        let text = unit.repeat(400_000 / unit.len());
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(mask_pii(&text).len() == text.len());
        });
        // Far above the milliseconds it takes, far below a quadratic scan.
        let done = receiver.recv_timeout(std::time::Duration::from_secs(10));
        assert_eq!(done, Ok(true), "{unit}");
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn random_identifiers_are_left_unchanged(id: u128, tag: [u8; 32], at: u32) {
        let id = format!("{id:032x}");
        let uuid = [&id[..8], &id[8..12], &id[12..16], &id[16..20], &id[20..]].join("-");
        let tag: String = tag.iter().map(|byte| format!("{byte:02x}")).collect();
        // Fewer than four letters among 64 characters is no random value.
        prop_assume!(tag.bytes().filter(u8::is_ascii_alphabetic).count() >= 4);
        for text in [
            uuid.clone(),
            uuid.to_uppercase(),
            format!("<a href=\"/v/{uuid}?token={tag}&expires={at}\">{at} {uuid} {at}</a>"),
            format!("next=%2F{uuid}%2F{tag}"),
            format!("{at}-{tag}"),
        ] {
            prop_assert_eq!(mask_pii(&text), text);
        }
    }

    /// A handler compares the masked text of a stored value with what the
    /// escaped page showed, so escaping must not change what is masked.
    #[test]
    fn escaping_does_not_change_what_is_masked(
        text in "(d=|points=|[\"'>]|M|z|a9 |[0-9]{4}|[0-9]{8}-|[0-9]{12}|[a-f][0-9]|-|[.]|[.]css| |1 2 3 4 5 6 7 8 9 0 1 2 3|<|&){0,12}",
    ) {
        let escaped = crate::html::escape_str(&text);
        let masked = mask_pii(&text);
        prop_assert_eq!(mask_pii(&escaped), crate::html::escape_str(&masked));
    }
}
