#![allow(clippy::unwrap_used)]

use super::*;

#[test]
fn test_extract_urls_zero_copy() {
    let html = r#"<p>Visit <a href="https://example.com/login">here</a> or http://test.org</p>"#;
    let urls = extract_urls(html);
    assert_eq!(urls, vec!["https://example.com/login", "http://test.org"]);
}

#[test]
fn test_crlf_safety() {
    assert!(is_crlf_safe("Welcome to Rullst!"));
    assert!(!is_crlf_safe(
        "Welcome to Rullst!\r\nBcc: evil@attacker.com"
    ));
    assert!(!is_crlf_safe("Subject\nInjected-Header: 123"));
}

/// Deterministic xorshift sequence for reproducible differential inputs.
fn tokens(seed: &mut u64, alphabet: &[&str], count: usize) -> String {
    let mut output = String::new();
    for _ in 0..count {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 7;
        *seed ^= *seed << 17;
        output.push_str(alphabet[(*seed % alphabet.len() as u64) as usize]);
    }
    output
}

/// Whether the 13.1 masking rule masks the value `tail` of `marker`, which
/// follows `before`: an independent, character-based statement of the rule.
fn legacy_masks(marker: &str, before: &str, tail: &str) -> bool {
    let prefix: Vec<char> = tail.chars().take(16).collect();
    let rest = prefix.get(1..).unwrap_or_default();
    let word = prefix.iter().all(char::is_ascii_alphabetic)
        && (rest.iter().all(char::is_ascii_lowercase) || rest.iter().all(char::is_ascii_uppercase));
    let token = prefix.len() == 16
        && prefix
            .iter()
            .all(|c| c.is_ascii_alphanumeric() || "._-~+/".contains(*c))
        && !word;
    let before = before.to_ascii_lowercase();
    if marker == "bearer " {
        token || before.trim_end().ends_with("authorization:")
    } else {
        token
            || before
                .chars()
                .next_back()
                .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_' || c == '-'))
    }
}

/// The previous quadratic redactor, kept only as a behavioural oracle. It
/// replaces in place and decides from the text the pass started with.
fn legacy_redact(input: &str) -> String {
    fn values_after(output: &mut String, marker: &str, stop_at_ampersand: bool) {
        let original = output.clone();
        // `output.len() - original.len()` before the current offset.
        let mut shift = 0isize;
        let mut offset = 0usize;
        loop {
            let lower = output.to_ascii_lowercase();
            let Some(relative) = lower.get(offset..).and_then(|tail| tail.find(marker)) else {
                break;
            };
            let at = offset + relative;
            let start = at + marker.len();
            let Some(tail) = output.get(start..) else {
                break;
            };
            let source_at = (at as isize - shift) as usize;
            if !legacy_masks(marker, &original[..source_at], tail) {
                offset = start;
                continue;
            }
            let end = tail
                .find(|character: char| {
                    character.is_whitespace()
                        || matches!(character, '"' | '\'' | ',' | '<')
                        || (stop_at_ampersand && character == '&')
                })
                .map_or(output.len(), |relative_end| start + relative_end);
            if end <= start {
                offset = start;
                continue;
            }
            if output.get(start..end) != Some("[REDACTED]") {
                output.replace_range(start..end, "[REDACTED]");
                shift += "[REDACTED]".len() as isize - (end - start) as isize;
            }
            offset = start + "[REDACTED]".len();
        }
    }
    fn pem(output: &mut String, label: &str) {
        let begin = format!("-----BEGIN {label}-----");
        let end = format!("-----END {label}-----");
        while let Some(start) = output.find(&begin) {
            let search_start = start + begin.len();
            let Some(relative_end) = output.get(search_start..).and_then(|tail| tail.find(&end))
            else {
                output.replace_range(start.., "[REDACTED PRIVATE KEY]");
                break;
            };
            output.replace_range(
                start..search_start + relative_end + end.len(),
                "[REDACTED PRIVATE KEY]",
            );
        }
    }
    let mut output = input.to_string();
    values_after(&mut output, "bearer ", false);
    for key in ["password=", "secret=", "api_key=", "key=", "token="] {
        values_after(&mut output, key, true);
    }
    redact_aws_access_keys(&mut output);
    pem(&mut output, "PRIVATE KEY");
    pem(&mut output, "RSA PRIVATE KEY");
    output
}

/// The previous extractor with linear-search deduplication. The `href` pass
/// is shared, so this oracle checks only the hash-set deduplication.
fn legacy_extract(content: &str) -> Vec<String> {
    let mut urls: Vec<String> = href_values(content)
        .into_iter()
        .map(str::to_string)
        .collect();
    for word in content.split_whitespace() {
        let trimmed = word.trim_matches(|c| c == '"' || c == '\'' || c == '<' || c == '(');
        let start_pos = if trimmed.starts_with("https://")
            || trimmed.starts_with("http://")
            || trimmed.starts_with("HTTPS://")
            || trimmed.starts_with("HTTP://")
        {
            Some(0)
        } else {
            trimmed
                .find("https://")
                .or_else(|| trimmed.find("http://"))
                .or_else(|| trimmed.find("HTTPS://"))
                .or_else(|| trimmed.find("HTTP://"))
        };
        if let Some(url_start) = start_pos {
            let candidate = &trimmed[url_start..];
            let end_idx = candidate
                .find(['<', '>', '"', '\'', ')', '(', ']', '['])
                .unwrap_or(candidate.len());
            let clean = &candidate[..end_idx];
            if !clean.is_empty() && !urls.contains(&clean.to_string()) {
                urls.push(clean.to_string());
            }
        }
    }
    urls
}

#[test]
fn linear_redaction_matches_the_previous_redactor() {
    let alphabet = [
        "key=",
        "KEY=",
        "Key=",
        "password=",
        "token=",
        "secret=",
        "api_key=",
        "Bearer ",
        "bearer ",
        "Authorization: ",
        "sort",
        "_",
        "-",
        "AbCdEfGh12345678",
        "abcdefghijklmnop",
        "abc",
        " ",
        "&",
        "\"",
        "'",
        ",",
        "<",
        "\n",
        "AKIA",
        "AKIAABCDEFGHIJKLMNOP",
        "-----BEGIN PRIVATE KEY-----",
        "-----END PRIVATE KEY-----",
        "-----BEGIN RSA PRIVATE KEY-----",
        "-----END RSA PRIVATE KEY-----",
        "[REDACTED]",
        "é",
        "x",
        "=",
    ];
    let mut seed = 0x9e37_79b9_7f4a_7c15_u64;
    for round in 0..20_000 {
        let input = tokens(&mut seed, &alphabet, round % 14);
        assert_eq!(
            redact_email_secrets(&input),
            legacy_redact(&input),
            "{input:?}"
        );
    }
}

#[test]
fn hash_set_deduplication_matches_the_previous_extractor() {
    let alphabet = [
        "href=\"",
        "href='",
        "HREF=\"",
        "Href='",
        "\"",
        "'",
        "http://a",
        "https://b",
        "HTTP://C",
        "HTTPS://d",
        " ",
        "(",
        ")",
        "<",
        ">",
        "[",
        "]",
        "x",
        "/",
        "\n",
        "é",
    ];
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    for round in 0..20_000 {
        let input = tokens(&mut seed, &alphabet, round % 16);
        assert_eq!(extract_urls(&input), legacy_extract(&input), "{input:?}");
    }
    let distinct: String = (0..20_000)
        .map(|index| format!("http://h{index} "))
        .collect();
    assert_eq!(extract_urls(&distinct).len(), 20_000);
}

#[test]
fn test_homograph_detection() {
    // Cyrillic 'а' in paypal
    assert!(is_homograph_domain("p\u{0430}ypal.com"));
    assert!(!is_homograph_domain("paypal.com"));
}

#[test]
fn security_errors_omit_the_unredacted_link() {
    for body in [
        "<a href=\"https://p\u{0430}ypal.com/reset?email=alice@example.com&password=hunter2\">x</a>",
        "<a href=\"javascript:fetch('/x?token=hunter2&to=alice@example.com')\">x</a>",
    ] {
        let error = scan_content_security(body).expect_err("unsafe link");
        let display = error.to_string();
        for fragment in ["hunter2", "alice@example.com", "ypal.com", "fetch("] {
            assert!(!display.contains(fragment), "error echoes link content");
        }
    }
}

#[test]
fn dangerous_hrefs_are_found_however_they_are_written() {
    for body in [
        r#"<a href="javascript:alert(1)">x</a>"#,
        r#"<a hReF="javascript:alert(1)">x</a>"#,
        r#"<a href = "javascript:alert(1)">x</a>"#,
        "<a href=\n'javascript:alert(1)'>x</a>",
        r#"<a href=javascript:alert(1)>x</a>"#,
        r#"<a href="javascript&colon;alert(1)">x</a>"#,
        r#"<a href="&#106;avascript:alert(1)">x</a>"#,
        r#"<a href="java&#x09;script:alert(1)">x</a>"#,
        r#"<a href=" &#x0A;JaVaScRiPt:alert(1)">x</a>"#,
        r#"<a href="https://p&#x430;ypal.com/login">x</a>"#,
    ] {
        assert!(scan_content_security(body).is_err(), "{body}");
    }
    for body in [
        r#"<a href="https://example.com/?a=1&amp;b=2">x</a>"#,
        r#"<a href=https://example.com/path>x</a>"#,
        "the href attribute and href= alone are prose",
    ] {
        assert!(scan_content_security(body).is_ok(), "{body}");
    }
    assert_eq!(
        extract_urls(r#"<a HREF = 'https://a.example/x' href=/local>"#),
        vec!["https://a.example/x", "/local"]
    );
}

#[test]
fn private_key_blocks_are_redacted_whatever_their_label() {
    for label in [
        "PRIVATE KEY",
        "RSA PRIVATE KEY",
        "OPENSSH PRIVATE KEY",
        "EC PRIVATE KEY",
        "DSA PRIVATE KEY",
        "ENCRYPTED PRIVATE KEY",
    ] {
        let body = format!(
            "before\n-----BEGIN {label}-----\nb3BlbnNzaC1rZXk\n-----END {label}-----\nafter"
        );
        let redacted = redact_email_secrets(&body);
        assert_eq!(redacted, "before\n[REDACTED PRIVATE KEY]\nafter", "{label}");
    }
    let unterminated = "x -----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXk";
    assert_eq!(
        redact_email_secrets(unterminated),
        "x [REDACTED PRIVATE KEY]"
    );
    for kept in [
        "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----",
        "-----BEGIN PUBLIC KEY-----\nMIIB\n-----END PUBLIC KEY-----",
        "-----BEGIN lowercase private KEY-----",
    ] {
        assert_eq!(redact_email_secrets(kept), kept);
    }
}

#[test]
fn aws_key_ids_are_redacted_only_as_whole_tokens() {
    for (input, expected) in [
        ("key AKIA1234567890ABCDEF.", "key AKIA****************."),
        ("id=ASIA1234567890ABCDEF", "id=ASIA****************"),
        ("AKIA1234567890ABCDEF", "AKIA****************"),
        ("\"ASIAABCDEFGHIJKLMNOP\"", "\"ASIA****************\""),
    ] {
        assert_eq!(redact_email_secrets(input), expected);
    }
    // Base64 runs in data: images and tracking tokens are not key IDs.
    for kept in [
        "data:image/png;base64,iVBORw0KGgoAKIA1234567890ABCDEFxyz",
        "v2.eyJhIjoxfQAKIA1234567890ABCDEF9.c2ln",
        "xASIA1234567890ABCDEF",
        "AKIA1234567890ABCDEFG",
    ] {
        assert_eq!(redact_email_secrets(kept), kept);
    }
}

#[test]
fn private_key_labels_of_up_to_64_bytes_are_redacted() {
    let label = format!("{}PRIVATE KEY", "A".repeat(53));
    assert_eq!(label.len(), 64);
    let block =
        format!("before\n-----BEGIN {label}-----\nMIIBVQIBADANBg\n-----END {label}-----\nafter");
    assert_eq!(
        redact_email_secrets(&block),
        "before\n[REDACTED PRIVATE KEY]\nafter"
    );
}

#[test]
fn leading_controls_and_unicode_whitespace_do_not_hide_a_scheme() {
    for url in [
        "\u{1}javascript:alert(1)",
        "\u{0}\u{1f}vbscript:msgbox(1)",
        "\u{a0}javascript:alert(1)",
        "\u{2003}file:///etc/passwd",
    ] {
        assert!(is_dangerous_scheme(url), "{url:?}");
    }
    assert!(!is_dangerous_scheme("\u{a0}https://example.com/"));
}

#[test]
fn href_scanning_continues_after_every_kind_of_value() {
    // A bare `href` word must not make the scan skip the attribute after it.
    assert_eq!(
        extract_urls("see the href attribute: <a href=/docs>docs</a>"),
        vec!["/docs"]
    );
    // An unquoted value ends at whitespace, `>` or the end of the input.
    assert_eq!(extract_urls("<a href=/a> <a href=/b>"), vec!["/a", "/b"]);
    assert_eq!(extract_urls("<a href=/docs"), vec!["/docs"]);
    // An empty unquoted value is not a link.
    assert!(extract_urls("<a href=>text</a>").is_empty());
    assert_eq!(extract_urls(r#"<a href="/a" href='/b'>"#), vec!["/a", "/b"]);
}
