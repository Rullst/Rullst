//! Database URL passwords: apostrophes, their HTML-escaped forms and the
//! case of the scheme.

use super::masking::mask_text;

fn masked(input: &str) -> Option<String> {
    mask_text(input)
}

#[test]
fn a_password_with_an_apostrophe_is_masked() {
    assert_eq!(
        masked("postgres://app:pa'ss@db/prod").as_deref(),
        Some("postgres://app:*****@db/prod")
    );
    // Several apostrophes, first and last in the password.
    assert_eq!(
        masked("leak redis://u:'a'b'@cache:6379 end").as_deref(),
        Some("leak redis://u:*****@cache:6379 end")
    );
    // Double-quoted, as in JSON.
    assert_eq!(
        masked(r#"{"url":"mysql://root:it's@db/app"}"#).as_deref(),
        Some(r#"{"url":"mysql://root:*****@db/app"}"#)
    );
}

#[test]
fn a_password_with_an_html_escaped_apostrophe_is_masked() {
    for escaped in ["&#x27;", "&#X27;", "&#39;"] {
        let input = format!("<pre>postgres://app:pa{escaped}ss{escaped}@db/prod</pre>");
        assert_eq!(
            masked(&input).as_deref(),
            Some("<pre>postgres://app:*****@db/prod</pre>"),
            "{input}"
        );
        // Quoted with `&quot;`, as `html!` writes a JSON document.
        let input = format!("&quot;redis://u:{escaped}x@h:1&quot;");
        assert_eq!(
            masked(&input).as_deref(),
            Some("&quot;redis://u:*****@h:1&quot;"),
            "{input}"
        );
    }
}

#[test]
fn other_character_references_still_end_the_authority() {
    for input in [
        "redis://u:pa&#x26;ss@h",
        "redis://u:pa&#38;ss@h",
        "redis://u:pa&#x2;7ss@h",
        "redis://u:pa&#x27ss@h",
        "redis://u:pa&#3;ss@h",
        "redis://cache#frag:u@h",
        "redis://cache&#frag:u@h",
    ] {
        assert_eq!(masked(input), None, "{input}");
    }
    // A reference without `#` was never a delimiter.
    assert_eq!(
        masked("redis://u:pa&amp;ss@h").as_deref(),
        Some("redis://u:*****@h")
    );
    assert_eq!(
        masked("redis://u:pa&ss@h").as_deref(),
        Some("redis://u:*****@h")
    );
}

#[test]
fn a_url_inside_apostrophes_ends_at_the_closing_one() {
    // The credentials of a single-quoted URL are masked as before.
    assert_eq!(
        masked("DATABASE_URL='postgres://app:secret@db/x'").as_deref(),
        Some("DATABASE_URL='postgres://app:*****@db/x'")
    );
    // Text after the closing apostrophe is not part of the authority.
    for input in [
        "x('redis://cache'),y='ops:x@example.com'",
        "['redis://cache','ops:x@example.com']",
        "&#x27;redis://cache&#x27;,&#x27;ops:x@example.com&#x27;",
        "&#39;redis://cache&#39;,&#39;ops:x@example.com&#39;",
        "&#X27;redis://cache&#x27;,b:c@d",
        "'redis://cache&#x27;,b:c@d",
        "&#39;redis://cache',b:c@d",
    ] {
        assert_eq!(masked(input), None, "{input}");
    }
    // Only an apostrophe directly before the scheme opens a quoted URL.
    assert_eq!(
        masked("' redis://u:p'q@h").as_deref(),
        Some("' redis://u:*****@h")
    );
    assert_eq!(
        masked("x27;redis://u:p'q@h").as_deref(),
        Some("x27;redis://u:*****@h")
    );
    assert_eq!(
        masked("'jdbc:mysql://u:p'q@h").as_deref(),
        Some("'jdbc:mysql://u:*****@h")
    );
}

#[test]
fn an_unquoted_url_reads_through_a_following_apostrophe() {
    // Without an opening apostrophe the next one is taken as password text,
    // so this (unusual) adjacent text is masked since 13.1.0.
    assert_eq!(
        masked("redis://cache','ops:x@example.com'").as_deref(),
        Some("redis://cache','ops:*****@example.com'")
    );
}

#[test]
fn the_scheme_is_matched_in_any_ascii_case() {
    for (input, expected) in [
        ("POSTGRES://app:secret@db/x", "POSTGRES://app:*****@db/x"),
        (
            "PostgreSQL://app:secret@db/x",
            "PostgreSQL://app:*****@db/x",
        ),
        (
            "postgresql://app:secret@db/x",
            "postgresql://app:*****@db/x",
        ),
        ("MySQL://app:secret@db/x", "MySQL://app:*****@db/x"),
        ("Redis://app:secret@db/x", "Redis://app:*****@db/x"),
        ("REDISS://app:secret@db/x", "REDISS://app:*****@db/x"),
        ("rediss://app:secret@db/x", "rediss://app:*****@db/x"),
        // A scheme is matched at the end of a longer word, as in 13.0.
        ("jdbc:postgresql://a:b@h", "jdbc:postgresql://a:*****@h"),
        ("xredis://a:b@h", "xredis://a:*****@h"),
    ] {
        assert_eq!(masked(input).as_deref(), Some(expected), "{input}");
    }
}

#[test]
fn other_schemes_and_bare_separators_are_left_alone() {
    for input in [
        "https://user:secret@example.com/",
        "://user:secret@example.com/",
        "s://user:secret@example.com/",
        "edis://user:secret@example.com/",
        "postgre://user:secret@example.com/",
        "mysqlx://user:secret@example.com/",
        "redis:/user:secret@example.com/",
        "r\u{e9}dis://user:secret@example.com/",
    ] {
        assert_eq!(masked(input), None, "{input}");
    }
}

#[test]
fn every_url_of_a_document_is_masked_in_one_pass() {
    assert_eq!(
        masked("POSTGRES://a:b@h1 x://n redis://c:d'e@h2 https://k:l@m MySQL://e:f@h3").as_deref(),
        Some("POSTGRES://a:*****@h1 x://n redis://c:*****@h2 https://k:l@m MySQL://e:*****@h3")
    );
    // A second URL right after the `@` of the first.
    assert_eq!(
        masked("redis://a:b@postgres://c:d@h").as_deref(),
        Some("redis://a:*****@postgres://c:*****@h")
    );
    // Masked output is stable.
    assert_eq!(masked("Redis://a:*****@h"), None);
}

#[test]
fn the_authority_bound_counts_apostrophes_too() {
    let within = format!("redis://u:{}@h", "&#x27;".repeat(340));
    assert_eq!(masked(&within).as_deref(), Some("redis://u:*****@h"));
    let beyond = format!("redis://u:{}@h", "&#x27;".repeat(342));
    assert_eq!(masked(&beyond), None);
    let beyond = format!("redis://u:{}@h", "'".repeat(2_048));
    assert_eq!(masked(&beyond), None);
}

#[test]
fn the_authority_ends_at_exactly_its_byte_limit() {
    // The `@` is the last byte inside the limit, then the first one past it.
    let last_inside = format!("redis://u:{}@h", "p".repeat(2_045));
    assert_eq!(masked(&last_inside).as_deref(), Some("redis://u:*****@h"));
    let first_outside = format!("redis://u:{}@h", "p".repeat(2_046));
    assert_eq!(masked(&first_outside), None);
}

#[test]
fn an_escaped_apostrophe_hides_only_its_own_bytes() {
    // The space after the host still ends the authority, so the address that
    // follows is not read as part of the URL.
    assert_eq!(
        masked("redis://u:pa&#x27;ss@h ops@example.com wrote this line").as_deref(),
        Some("redis://u:*****@h ops@example.com wrote this line")
    );
    // The reference may be the first thing in the authority.
    assert_eq!(
        masked("redis://&#x27;u:p@h").as_deref(),
        Some("redis://&#x27;u:*****@h")
    );
}

#[test]
fn the_scan_resumes_after_a_separator_that_is_no_database_url() {
    // Text after `://` may start with a character of several bytes, or end.
    assert_eq!(
        masked("https://\u{e9}t\u{e9}.example and mysql://u:p@h").as_deref(),
        Some("https://\u{e9}t\u{e9}.example and mysql://u:*****@h")
    );
    assert_eq!(masked("the scheme is written before ://"), None);
    assert_eq!(masked("https://"), None);
}

#[test]
fn a_url_that_starts_inside_the_authority_of_another_is_masked() {
    for (input, expected) in [
        // No `@` before the second scheme.
        ("redis://redis://u:p@h", "redis://redis://u:*****@h"),
        (
            "nodes=redis://a:6379,redis://u:secret@b:6379",
            "nodes=redis://a:6379,redis://u:*****@b:6379",
        ),
        (
            "postgres://db1;MYSQL://root:secret@db2/app",
            "postgres://db1;MYSQL://root:*****@db2/app",
        ),
        // An `@` without a password before the second scheme.
        (
            "redis://user@a,rediss://u:secret@b",
            "redis://user@a,rediss://u:*****@b",
        ),
        // Both have a password.
        (
            "redis://a:one@h1,redis://b:two@h2",
            "redis://a:*****@h1,redis://b:*****@h2",
        ),
    ] {
        assert_eq!(masked(input).as_deref(), Some(expected), "{input}");
    }
    // The first URL's own text is still not a password.
    assert_eq!(masked("redis://redis://cache:6379/0"), None);
}
