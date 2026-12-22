//! The copies of a text that the detector scans: whitespace runs as one
//! space, and SQL comments kept, erased or unwrapped.

use super::Ruleset;

/// Whether collapsing whitespace in `bytes` would change anything (either a
/// non-space whitespace byte or two consecutive spaces).
#[cfg_attr(mutants, mutants::skip)]
pub(super) fn needs_whitespace_collapse(bytes: &[u8], rules: Ruleset) -> bool {
    let mut prev_space = false;
    for &byte in bytes {
        if byte == b' ' {
            if prev_space {
                return true;
            }
            prev_space = true;
        } else if rules.is_space(byte) {
            return true;
        } else {
            prev_space = false;
        }
    }
    false
}

/// What [`collapse`] does with a closed SQL comment (`/* … */`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Comments {
    /// Comments stay as written.
    Keep,
    /// Each comment becomes one space, as in 13.0.0.
    Erase,
    /// As [`Comments::Erase`], except that a MySQL executable comment
    /// (`/*!50000 … */`) becomes its content without the version digits,
    /// between spaces, so a payload inside it stays visible.
    Unwrap,
}

/// Collapses whitespace runs, as `rules` read whitespace, to one space and treats each closed
/// `/* … */` comment as `comments` says. Also returns whether a closed
/// comment was an executable one (`/*!`), when comments are not kept. Each
/// step consumes input, so the output never exceeds the input.
pub(super) fn collapse(text: &[u8], comments: Comments, rules: Ruleset) -> (Vec<u8>, bool) {
    let mut out = Vec::with_capacity(text.len());
    let mut unclosed_comment = false;
    let mut executable_comment = false;
    let mut rest = text;
    while let [byte, tail @ ..] = rest {
        if comments != Comments::Keep
            && !unclosed_comment
            && let Some(comment) = rest.strip_prefix(b"/*")
        {
            match find(comment, b"*/") {
                Some(end) => {
                    push_space(&mut out);
                    if let Some(after_bang) = comment[..end].strip_prefix(b"!") {
                        executable_comment = true;
                        if comments == Comments::Unwrap {
                            let version_digits = after_bang
                                .iter()
                                .take_while(|byte| byte.is_ascii_digit())
                                .count();
                            for &inner in &after_bang[version_digits..] {
                                if rules.is_space(inner) {
                                    push_space(&mut out);
                                } else {
                                    out.push(inner);
                                }
                            }
                            push_space(&mut out);
                        }
                    }
                    rest = comment.get(end + 2..).unwrap_or_default();
                    continue;
                }
                // No later comment can close either: stop searching.
                None => unclosed_comment = true,
            }
        }
        if rules.is_space(*byte) {
            push_space(&mut out);
        } else {
            out.push(*byte);
        }
        rest = tail;
    }
    (out, executable_comment)
}

fn push_space(out: &mut Vec<u8>) {
    if out.last() != Some(&b' ') {
        out.push(b' ');
    }
}

/// The offset of the first `needle` in `haystack`. The needle's length is a
/// constant, so each window is compared in place rather than by a call.
pub(super) fn find<const N: usize>(haystack: &[u8], needle: &[u8; N]) -> Option<usize> {
    haystack
        .windows(N)
        .position(|window| window == needle.as_slice())
}

pub(super) fn contains<const N: usize>(haystack: &[u8], needle: &[u8; N]) -> bool {
    find(haystack, needle).is_some()
}
