#![no_main]

use libfuzzer_sys::fuzz_target;
use rullst_security::rasp::RaspInspector;

fn mutate_ascii_case(text: &str, mask: &[u8]) -> String {
    text.bytes()
        .enumerate()
        .map(|(idx, byte)| {
            let flip = mask.get(idx % mask.len().max(1)).copied().unwrap_or(0) & 1 == 1;
            if flip && byte.is_ascii_alphabetic() {
                byte.to_ascii_uppercase() as char
            } else {
                byte as char
            }
        })
        .collect()
}

fn percent_encode_all(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 3);
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() {
            out.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn json_escape_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 10);
    out.push_str("{\"q\":\"");
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push_str("\"}");
    out
}

const GUARANTEED_SIGNATURES: &[&str] = &[
    "union select",
    "' or '1'='1",
    "; drop table",
    "sleep(",
    "169.254.169.254",
    "/bin/sh",
    "${jndi:ldap://x}",
    "../../etc/passwd",
];

fuzz_target!(|data: &[u8]| {
    // 1. Panic-freedom and JSON body differential oracle on arbitrary UTF-8 input.
    if let Ok(s) = std::str::from_utf8(data) {
        let matched = RaspInspector::inspect_uri(s);
        let _ = RaspInspector::inspect_body(s, "text/plain");
        let _ = RaspInspector::inspect_body(s, "application/json");

        // Any text flagged by `inspect_text` must also be flagged when wrapped as a
        // valid JSON string value (testing JSON-decode consistency).
        if matched && s.len() <= 4096 {
            let json = json_escape_string(s);
            assert!(
                RaspInspector::inspect_body(&json, "application/json"),
                "RASP JSON string wrapper bypassed inspect_body"
            );
        }
    }

    // 2. Bypass oracle: guaranteed RASP signatures under arbitrary case flips and
    // single percent-encoding must never evade `inspect_uri`.
    if !data.is_empty() {
        let sig = GUARANTEED_SIGNATURES[(data[0] as usize) % GUARANTEED_SIGNATURES.len()];
        let mask = data.get(1..).unwrap_or(data);
        let mutated = mutate_ascii_case(sig, mask);
        assert!(
            RaspInspector::inspect_uri(&mutated),
            "RASP missed case-mutated signature `{mutated}`"
        );
        let encoded = percent_encode_all(&mutated);
        assert!(
            RaspInspector::inspect_uri(&encoded),
            "RASP missed percent-encoded signature `{encoded}`"
        );
    }
});
