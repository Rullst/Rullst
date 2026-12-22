//! The RASP signatures and the scan that finds them.

use super::user_agent;
use aho_corasick::{AhoCorasick, AhoCorasickKind};
use std::sync::LazyLock;

/// Heuristic RASP (Runtime Application Self-Protection) signatures, matched
/// as substrings without regard to ASCII case.
///
/// They are a defense-in-depth signal for bounded HTTP metadata and textual bodies. They do
/// not replace typed input validation, parameterized SQL, URL allowlists, or shell-free APIs.
pub(super) static ATTACK_PATTERNS: &[&str] = &[
    // SQL Injection
    "union select",
    "union%20select",
    "union+select",
    "' or '1'='1",
    "%27%20or%20%271%27=%271",
    "; drop table",
    ";%20drop%20table",
    "sleep(",
    "benchmark(",
    "extractvalue(",
    "information_schema",
    // Path Traversal
    "../",
    "..\\",
    "%2e%2e/",
    "%2e%2e%2f",
    "/etc/passwd",
    "c:\\windows\\system32",
    // SSRF
    "169.254.169.254",
    "metadata.google.internal",
    "127.0.0.1:2375",
    // RCE & Shell Injection (`| sh` and `; cat` are in `has_shell_command`)
    "; rm -rf",
    user_agent::POWERSHELL,
    "cmd.exe",
    "/bin/bash",
    "/bin/sh",
    // Log4j / JNDI
    "${jndi:",
    "${ldap:",
    "${rmi:",
    "${dns:",
];

/// [`ATTACK_PATTERNS`] as one automaton, so a text is read once and not once
/// per signature. `None` if it could not be built, which the scan answers by
/// comparing each signature.
static ATTACK_SCAN: LazyLock<Option<AhoCorasick>> = LazyLock::new(|| {
    AhoCorasick::builder()
        .ascii_case_insensitive(true)
        .kind(Some(AhoCorasickKind::DFA))
        .build(ATTACK_PATTERNS)
        .ok()
});

/// Whether `payload` contains a signature. In a `User-Agent` value, a
/// PowerShell product token does not count as the `powershell` keyword.
pub(super) fn has_attack_pattern(payload: &str, is_user_agent: bool) -> bool {
    let found = match &*ATTACK_SCAN {
        Some(scan) if !is_user_agent => scan.is_match(payload),
        // Only a value that matches something is read for the exception.
        Some(scan) => scan.is_match(payload) && matches_one_by_one(payload, is_user_agent),
        None => matches_one_by_one(payload, is_user_agent),
    };
    found || has_shell_command(payload)
}

/// Compares every signature on its own.
pub(super) fn matches_one_by_one(payload: &str, is_user_agent: bool) -> bool {
    ATTACK_PATTERNS.iter().any(|pattern| {
        if is_user_agent && *pattern == user_agent::POWERSHELL {
            user_agent::has_powershell_outside_product_tokens(payload)
        } else {
            contains_ignore_ascii_case(payload, pattern)
        }
    })
}

fn contains_ignore_ascii_case(haystack: &str, needle: &str) -> bool {
    match_offsets(haystack.as_bytes(), needle.as_bytes())
        .next()
        .is_some()
}

pub(super) const fn fold_ascii_byte(byte: u8) -> u8 {
    if byte >= b'A' && byte <= b'Z' {
        byte + (b'a' - b'A')
    } else {
        byte
    }
}

/// Start offsets of every ASCII-case-insensitive occurrence of `needle`.
fn match_offsets<'a>(haystack: &'a [u8], needle: &'a [u8]) -> impl Iterator<Item = usize> + 'a {
    haystack
        .windows(needle.len().max(1))
        .enumerate()
        .filter(move |(_, window)| {
            window
                .iter()
                .zip(needle)
                .all(|(&h, &n)| fold_ascii_byte(h) == fold_ascii_byte(n))
        })
        .map(|(offset, _)| offset)
}

/// Piping into `sh` or chaining `cat` onto a file. The command name must end
/// at a word boundary (`| shopping` passes), and `cat` must name a path-like
/// argument (`dogs; cat food` passes, `; cat /etc/passwd` does not).
pub(super) fn has_shell_command(payload: &str) -> bool {
    let bytes = payload.as_bytes();
    let pipes_to_sh = match_offsets(bytes, b"| sh").any(|offset| {
        bytes
            .get(offset + 4)
            .is_none_or(|byte| !byte.is_ascii_alphanumeric() && *byte != b'_')
    });
    pipes_to_sh || match_offsets(bytes, b"; cat ").any(|offset| reads_a_path(&bytes[offset + 6..]))
}

/// Whether the first word of `rest` names a file the way an injected command
/// does: a path, a dotfile, a home or variable expansion, an option or a glob.
fn reads_a_path(rest: &[u8]) -> bool {
    let start = rest
        .iter()
        .position(|byte| *byte != b' ')
        .unwrap_or(rest.len());
    let argument = &rest[start..];
    let end = argument
        .iter()
        .position(u8::is_ascii_whitespace)
        .unwrap_or(argument.len());
    let argument = &argument[..end];
    argument
        .first()
        .is_some_and(|first| b"/.~-$*'\"`<\\".contains(first))
        || argument.contains(&b'/')
}
