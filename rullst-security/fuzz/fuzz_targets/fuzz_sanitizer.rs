#![no_main]

use libfuzzer_sys::fuzz_target;
use rullst_security::sanitizer::HtmlSanitizer;

fn is_valid_emitted_entity(tail: &str) -> bool {
    tail.starts_with("&amp;")
        || tail.starts_with("&lt;")
        || tail.starts_with("&gt;")
        || tail.starts_with("&quot;")
        || tail.starts_with("&#x27;")
}

fn assert_no_dangerous_markup(cleaned: &str) {
    let lower = cleaned.to_ascii_lowercase();
    for forbidden_tag in ["<script", "<iframe", "<object", "<embed", "<svg"] {
        assert!(
            !lower.contains(forbidden_tag),
            "forbidden tag `{forbidden_tag}` survived HtmlSanitizer::sanitize"
        );
    }

    // In ammonia's serialized HTML output every literal `<` in text is escaped as
    // `&lt;`, so every raw `<...>` slice is an HTML element tag.
    let mut rest = lower.as_str();
    while let Some(open) = rest.find('<') {
        let after_open = &rest[open..];
        let end = after_open.find('>').map_or(after_open.len(), |idx| idx + 1);
        let tag = &after_open[..end];
        for forbidden_attr in [
            "onerror=",
            "onload=",
            "onfocus=",
            "onmouseover=",
            "onclick=",
            "javascript:",
            "vbscript:",
        ] {
            assert!(
                !tag.contains(forbidden_attr),
                "forbidden attribute or URI `{forbidden_attr}` survived inside tag `{tag}`"
            );
        }
        rest = &after_open[end..];
    }
}

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        // 1. `sanitize_text` escaping oracle: zero raw HTML delimiters or dangling `&`.
        let escaped = HtmlSanitizer::sanitize_text(s);
        assert!(!escaped.contains('<'), "raw `<` survived sanitize_text");
        assert!(!escaped.contains('>'), "raw `>` survived sanitize_text");
        assert!(!escaped.contains('"'), "raw `\"` survived sanitize_text");
        assert!(!escaped.contains('\''), "raw `'` survived sanitize_text");
        for (idx, _) in escaped.match_indices('&') {
            assert!(
                is_valid_emitted_entity(&escaped[idx..]),
                "unescaped `&` survived sanitize_text"
            );
        }

        // 2. `sanitize` HTML allowlist oracles:
        //    - idempotence (`clean(clean(x)) == clean(x)`) catches mXSS re-parse drift
        //    - no dangerous tags, inline event handlers, or javascript:/vbscript: URLs
        //      survive inside any emitted HTML tag.
        let cleaned = HtmlSanitizer::sanitize(s);
        assert_eq!(
            HtmlSanitizer::sanitize(&cleaned),
            cleaned,
            "HtmlSanitizer::sanitize was not idempotent"
        );
        assert_no_dangerous_markup(&cleaned);

        // 3. Targeted attribute/tag wrapper probe driven by fuzzer payload.
        if s.len() <= 2048 {
            let wrapped = format!("<a href=\"{s}\"><img src=x onerror=\"{s}\"></a>");
            let cleaned_wrapped = HtmlSanitizer::sanitize(&wrapped);
            assert_eq!(HtmlSanitizer::sanitize(&cleaned_wrapped), cleaned_wrapped);
            assert_no_dangerous_markup(&cleaned_wrapped);
        }
    }
});
