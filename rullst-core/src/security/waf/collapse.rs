//! The copies of a text that the detector scans: whitespace runs as one
//! space, and SQL comments kept, erased or unwrapped.

use super::Ruleset;
use super::separators::executable_content;

/// Whether collapsing whitespace in `bytes` would change anything (either a
/// non-space whitespace byte or two consecutive spaces).
#[cfg_attr(mutants, mutants::skip)]
pub(super) fn needs_whitespace_collapse(bytes: &[u8], rules: Ruleset) -> bool {
    match rules {
        Ruleset::V13_0 => needs_collapse::<false>(bytes),
        Ruleset::V13_1 => needs_collapse::<true>(bytes),
    }
}

/// Whether `byte` is whitespace: databases separate words with a vertical tab
/// too, which 13.0.0 did not read as one, so only the rules `ADDED` in 13.1.0
/// do.
const fn is_space<const ADDED: bool>(byte: u8) -> bool {
    byte.is_ascii_whitespace() || (ADDED && byte == b'\x0b')
}

#[cfg_attr(mutants, mutants::skip)]
fn needs_collapse<const ADDED: bool>(bytes: &[u8]) -> bool {
    let mut prev_space = false;
    for &byte in bytes {
        if byte == b' ' {
            if prev_space {
                return true;
            }
            prev_space = true;
        } else if is_space::<ADDED>(byte) {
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
    /// (`/*!50000 … */`, MariaDB's `/*m! … */`) becomes its content without
    /// the version digits, between spaces, so a payload inside it stays
    /// visible.
    Unwrap,
}

/// Collapses whitespace runs, as `rules` read whitespace, to one space and
/// treats each closed `/* … */` comment as `comments` says. Also returns
/// whether a closed comment was an executable one, when comments are not
/// kept. Each step consumes input, so the output never exceeds the input.
pub(super) fn collapse(text: &[u8], comments: Comments, rules: Ruleset) -> (Vec<u8>, bool) {
    match rules {
        Ruleset::V13_0 => collapse_with::<false>(text, comments),
        Ruleset::V13_1 => collapse_with::<true>(text, comments),
    }
}

fn collapse_with<const ADDED: bool>(text: &[u8], comments: Comments) -> (Vec<u8>, bool) {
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
                    if let Some(content) = executable_content(rest, 0) {
                        executable_comment = true;
                        if comments == Comments::Unwrap {
                            for &inner in rest.get(content..end + 2).unwrap_or_default() {
                                if is_space::<ADDED>(inner) {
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
        if is_space::<ADDED>(*byte) {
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
