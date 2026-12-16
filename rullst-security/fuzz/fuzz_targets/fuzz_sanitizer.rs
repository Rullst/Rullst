#![no_main]

use libfuzzer_sys::fuzz_target;
use rullst_security::sanitizer::HtmlSanitizer;
use std::collections::BTreeSet;

fn is_valid_emitted_entity(tail: &str) -> bool {
    tail.starts_with("&amp;")
        || tail.starts_with("&lt;")
        || tail.starts_with("&gt;")
        || tail.starts_with("&quot;")
        || tail.starts_with("&#x27;")
}

/// Elements the default allowlist never keeps.
const FORBIDDEN_ELEMENTS: [&str; 5] = ["script", "iframe", "object", "embed", "svg"];

/// Attributes whose value a browser loads or navigates to.
const URL_ATTRIBUTES: [&str; 8] = [
    "href",
    "xlink:href",
    "src",
    "action",
    "data",
    "formaction",
    "ping",
    "poster",
];

/// One start tag of sanitized output: its name, its attributes and the byte
/// offset just after its `>`.
struct StartTag<'a> {
    name: &'a str,
    attributes: Vec<(&'a str, &'a str)>,
    end: usize,
}

/// Reads the start tag whose `<` is the first byte of `html`.
///
/// The serializer behind `ammonia` writes `<name attr="value" …>` and escapes
/// `"`, `<`, `>` and `&` inside values, so a value ends at the next `"`.
/// Anything else is a serialization this oracle does not know and fails it.
fn read_start_tag(html: &str) -> StartTag<'_> {
    let is_name_end = |c: char| c.is_ascii_whitespace() || c == '>';
    let name_end = html[1..].find(is_name_end).map(|index| index + 1);
    let name_end = name_end.unwrap_or_else(|| panic!("unterminated start tag in `{html}`"));
    let name = &html[1..name_end];
    assert!(!name.is_empty(), "start tag without a name in `{html}`");

    let mut attributes = Vec::new();
    let mut cursor = name_end;
    loop {
        let rest = &html[cursor..];
        if let Some(after) = rest.strip_prefix(' ') {
            let equals = after
                .find("=\"")
                .unwrap_or_else(|| panic!("attribute without a quoted value in `{html}`"));
            let value_start = equals + 2;
            let value_len = after[value_start..]
                .find('"')
                .unwrap_or_else(|| panic!("unterminated attribute value in `{html}`"));
            attributes.push((
                &after[..equals],
                &after[value_start..value_start + value_len],
            ));
            cursor += 1 + value_start + value_len + 1;
        } else {
            assert!(rest.starts_with('>'), "unexpected text in tag `{html}`");
            return StartTag {
                name,
                attributes,
                end: cursor + 1,
            };
        }
    }
}

/// Whether a browser would resolve `value` as a `javascript:` or `vbscript:`
/// URL: tabs and line breaks are removed everywhere and leading controls and
/// spaces are ignored before the scheme is read.
fn is_script_url(value: &str) -> bool {
    let compact: String = value
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let lower = compact
        .trim_start_matches(|c: char| c <= ' ')
        .to_ascii_lowercase();
    lower.starts_with("javascript:") || lower.starts_with("vbscript:")
}

/// What one sanitizing pass left: which elements, attributes and URL values,
/// and the text between the tags.
struct Shape {
    elements: BTreeSet<String>,
    attributes: BTreeSet<(String, String)>,
    url_values: BTreeSet<(String, String)>,
    text: String,
}

/// Elements the HTML parser creates by itself when it reads the output
/// again: a `<tr>` left directly inside `<table>` gets a `<tbody>`, a stray
/// `</p>` an empty `<p>`. They carry no attribute.
const IMPLIED_ELEMENTS: [&str; 4] = ["tbody", "tr", "colgroup", "p"];

/// Checks the structure of sanitized output and returns its [`Shape`].
///
/// Structure: no forbidden element, no event-handler attribute and no script
/// URL in a URL attribute. An attribute *value* that merely contains
/// `onclick=` or `javascript:` (a `title`, a relative `href`) is inert and
/// allowed.
///
/// The text is kept in a form two passes can be compared in. The HTML parser
/// drops a byte order mark at the start of its input and one line feed
/// directly after `<pre>`, and reads a carriage return as a line feed, while
/// the serializer writes all of them back as they are in the tree. So
/// `<pre>\n\nx</pre>` loses one line feed per pass and `&#13;` becomes a
/// line feed on the second pass. When the parser closes an `<a>` before
/// `<pre>` and reopens it inside, the line breaks that followed `<pre>` end
/// up after, or split around, the reopened anchors, so which of them the
/// parser drops cannot be read from the output. None of this changes markup:
/// the text drops leading byte order marks and every line break, and the URL
/// values read every carriage return as a line feed.
fn checked_shape(cleaned: &str) -> Shape {
    let mut shape = Shape {
        elements: BTreeSet::new(),
        attributes: BTreeSet::new(),
        url_values: BTreeSet::new(),
        text: String::with_capacity(cleaned.len()),
    };
    let mut rest = cleaned.trim_start_matches('\u{FEFF}');
    while let Some(open) = rest.find('<') {
        shape.text.push_str(&without_line_breaks(&rest[..open]));
        rest = &rest[open..];
        if rest.starts_with("</") {
            let end = rest.find('>').map_or(rest.len(), |index| index + 1);
            rest = &rest[end..];
            continue;
        }
        let tag = read_start_tag(rest);
        let element = tag.name.to_ascii_lowercase();
        assert!(
            !FORBIDDEN_ELEMENTS.contains(&element.as_str()),
            "forbidden element `{element}` survived HtmlSanitizer::sanitize"
        );
        for (name, value) in &tag.attributes {
            let name = name.to_ascii_lowercase();
            assert!(
                !name.starts_with("on"),
                "event-handler attribute `{name}` survived on `{element}`"
            );
            if URL_ATTRIBUTES.contains(&name.as_str()) {
                assert!(
                    !is_script_url(value),
                    "script URL survived in `{name}` of `{element}`: `{value}`"
                );
                shape
                    .url_values
                    .insert((name.clone(), line_feeds_only(value)));
            }
            shape.attributes.insert((element.clone(), name));
        }
        rest = &rest[tag.end..];
        shape.elements.insert(element);
    }
    shape.text.push_str(&without_line_breaks(rest));
    shape
}

/// Text without its line breaks (line feeds and carriage returns).
fn without_line_breaks(text: &str) -> String {
    text.chars().filter(|c| !matches!(c, '\n' | '\r')).collect()
}

/// Reads every carriage return, alone or before a line feed, as the line
/// feed the HTML parser turns it into.
fn line_feeds_only(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Sanitizes `input`, checks the output, and checks what a second pass over
/// that output finds.
///
/// A browser parses the output once more. If that parse turned text or an
/// attribute value into markup (mutation XSS), the second pass would meet an
/// element, an attribute or a URL the first pass did not write, or would
/// remove what appeared and lose text. So the second pass must write no
/// element (other than the ones the parser implies), no attribute and no URL
/// value the first did not, and the same text.
///
/// The two outputs are not required to be equal: `ammonia` writes the tree
/// it sanitized, and some trees do not parse back to themselves. An `<a>`
/// that foster parenting placed inside another `<a>`
/// (`<a><table><a>x`) is closed by the second parse, which moves tags and
/// changes neither the elements nor the text.
fn assert_sanitized(input: &str) {
    let cleaned = HtmlSanitizer::sanitize(input);
    let first = checked_shape(&cleaned);
    let recleaned = HtmlSanitizer::sanitize(&cleaned);
    let second = checked_shape(&recleaned);
    for element in &second.elements {
        assert!(
            first.elements.contains(element) || IMPLIED_ELEMENTS.contains(&element.as_str()),
            "a second pass found the new element `{element}`; first pass: `{cleaned}`"
        );
    }
    for attribute in &second.attributes {
        assert!(
            first.attributes.contains(attribute),
            "a second pass found the new attribute {attribute:?}; first pass: `{cleaned}`"
        );
    }
    for url in &second.url_values {
        assert!(
            first.url_values.contains(url),
            "a second pass found the new URL {url:?}; first pass: `{cleaned}`"
        );
    }
    assert_eq!(
        second.text, first.text,
        "a second HtmlSanitizer::sanitize pass changed text; first pass: `{cleaned}`; second pass: `{recleaned}`"
    );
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

        // 2. `sanitize` HTML allowlist oracles: allowlist structure, and a
        //    second pass that finds no new markup and the same text.
        assert_sanitized(s);

        // 3. Targeted attribute/tag wrapper probe driven by fuzzer payload.
        if s.len() <= 2048 {
            assert_sanitized(&format!("<a href=\"{s}\"><img src=x onerror=\"{s}\"></a>"));
        }
    }
});
