#![no_main]

use libfuzzer_sys::fuzz_target;
use rullst::html::escape_str;

fn is_valid_emitted_entity(tail: &str) -> bool {
    tail.starts_with("&amp;")
        || tail.starts_with("&lt;")
        || tail.starts_with("&gt;")
        || tail.starts_with("&quot;")
        || tail.starts_with("&#x27;")
}

fuzz_target!(|data: &[u8]| {
    if let Ok(s) = std::str::from_utf8(data) {
        let escaped = escape_str(s);

        // Security oracle 1: escaped text must never contain raw HTML delimiters.
        assert!(!escaped.contains('<'), "raw `<` survived escape_str");
        assert!(!escaped.contains('>'), "raw `>` survived escape_str");
        assert!(!escaped.contains('"'), "raw `\"` survived escape_str");
        assert!(!escaped.contains('\''), "raw `'` survived escape_str");

        // Security oracle 2: every `&` in the escaped output must begin one of the
        // five canonical entities emitted by `escape_str`.
        for (idx, _) in escaped.match_indices('&') {
            assert!(
                is_valid_emitted_entity(&escaped[idx..]),
                "unescaped `&` survived escape_str"
            );
        }

        // Security oracle 3: inputs without HTML meta-characters pass through unchanged.
        if !s
            .bytes()
            .any(|b| matches!(b, b'<' | b'>' | b'&' | b'"' | b'\''))
        {
            assert_eq!(escaped.as_ref(), s);
        }
    }
});
