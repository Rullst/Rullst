//! Images whose label runs on past its closing bracket.
//!
//! Renderers that depart from CommonMark can let an image's label run on
//! past its `]`, over more text, to a later `]`, and take the destination or
//! the reference label that follows that `]`, also after white space, line
//! breaks and block quote markers. CommonMark reads the same text as an
//! image followed by text.
//!
//! [`has_run_on_target`] reads the text in five ways. Four of them pair
//! brackets, and differ in which brackets count: with backslash escapes read
//! or not, and with code spans, `<…>` spans and `$…$` spans hiding the
//! brackets in them or not (an image inside such a span is then not an
//! image). A `]` that closes a bracket opened before the image, or none, can
//! end its label, and so can the `]` of a label right after the image's
//! (`![a][b](…)`). A bracket opened after the image and closed again does
//! not end it.
//!
//! The fifth reading pairs nothing: every `]` after an image in the same
//! paragraph (up to a blank line) can end its label, whatever lies between,
//! spans included. Only an image inside a code span that renderers pair
//! alike is not an image there (see [`in_plain_code_span`]).

use std::collections::HashMap;
use std::ops::Range;

/// What follows a `]` that could end an image's label.
pub(super) enum Target<'a> {
    /// The text after a `(`.
    Destination(&'a str),
    /// The text from a `[`.
    Label(&'a str),
}

/// Whether some `]` in `text` that could end the label of one of `images`
/// (each the byte index of its `!` and of its label's `]`, ordered by the
/// latter) is followed, after optional white space and block quote markers,
/// by a target that `remote` judges remote. Each reading judges a `]` at most
/// once, so `remote` is called at most five times per `]`.
pub(super) fn has_run_on_target(
    text: &str,
    images: &[(usize, usize)],
    mut remote: impl FnMut(Target<'_>) -> bool,
) -> bool {
    if images.is_empty() {
        return false;
    }
    let paired = [false, true].into_iter().any(|escapes| {
        let spans = hidden_spans(text, escapes);
        [&[][..], &spans[..]].into_iter().any(|hidden| {
            let ends: Vec<usize> = images
                .iter()
                .filter(|(bang, _)| !inside(hidden, *bang))
                .map(|(_, end)| *end)
                .collect();
            scan(text, escapes, hidden, &ends, &mut remote)
        })
    });
    paired || {
        let mut bangs: Vec<usize> = images
            .iter()
            .map(|(bang, _)| *bang)
            .filter(|bang| !in_plain_code_span(text, *bang))
            .collect();
        bangs.sort_unstable();
        paragraph_targets(text, &bangs, &mut remote)
    }
}

/// White space or a block quote marker, which can stand between a `]` and
/// what follows it.
pub(super) fn is_gap(character: char) -> bool {
    is_space(character) || character == '>'
}

/// White space, also the information separators U+001C to U+001F, which
/// some renderers' patterns read as white space, U+0002 and U+0003, which
/// some renderers delete before parsing, and U+2424, which one reads as a
/// line break.
fn is_space(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            '\u{2}' | '\u{3}' | '\u{1c}'..='\u{1f}' | '\u{2424}'
        )
}

fn inside(spans: &[Range<usize>], index: usize) -> bool {
    let after = spans.partition_point(|span| span.end <= index);
    spans.get(after).is_some_and(|span| span.contains(&index))
}

/// Reads the brackets of `text` once, pairing each `]` with the nearest
/// unpaired `[`. A `]` whose `[` lies before the label end of an image that
/// it follows (one of `ends`, in order), or that has no `[`, could end that
/// image's label, and so can the `]` of a label right after an image's; the
/// next character that is not a gap ([`is_gap`]) then decides.
fn scan(
    text: &str,
    escapes: bool,
    hidden: &[Range<usize>],
    ends: &[usize],
    remote: &mut impl FnMut(Target<'_>) -> bool,
) -> bool {
    let bytes = text.as_bytes();
    let mut open: Vec<usize> = Vec::new();
    let mut pending = false;
    let mut span = 0;
    let mut index = 0;
    while index < bytes.len() {
        // Spans are sorted and apart, and no escape skips a span's start.
        if let Some(range) = hidden.get(span)
            && range.start <= index
        {
            pending = false;
            index = index.max(range.end);
            span += 1;
            continue;
        }
        let byte = bytes[index];
        if pending {
            // A `]` and every gap character are whole characters.
            if let Some(gap) = text
                .get(index..)
                .and_then(|rest| rest.chars().next())
                .filter(|character| is_gap(*character))
            {
                index += gap.len_utf8();
                continue;
            }
            pending = false;
            let target = match byte {
                b'(' => Some(Target::Destination(&text[index + 1..])),
                b'[' => Some(Target::Label(&text[index..])),
                _ => None,
            };
            if target.is_some_and(&mut *remote) {
                return true;
            }
        }
        match byte {
            // An escape hides what it escapes; one before another character
            // than punctuation skips one that means nothing here.
            b'\\' if escapes => {
                index += 2;
                continue;
            }
            b'[' => open.push(index),
            b']' => {
                let paired = open.pop();
                // The first label end after the pairing `[`.
                let first = ends.partition_point(|end| paired.is_some_and(|start| *end <= start));
                // A label right after an image's label (`![a][b](…)`) can be
                // read into it too.
                let adjacent = paired
                    .and_then(|start| start.checked_sub(1))
                    .is_some_and(|before| ends.binary_search(&before).is_ok());
                pending = adjacent || ends.get(first).is_some_and(|end| *end <= index);
            }
            _ => {}
        }
        index += 1;
    }
    false
}

/// Reads `text` without pairing: after an image of `bangs` (in order), each
/// `]` up to the end of the paragraph is followed by the target that
/// `remote` then judges, if any ([`target_in_paragraph`]).
fn paragraph_targets(
    text: &str,
    bangs: &[usize],
    remote: &mut impl FnMut(Target<'_>) -> bool,
) -> bool {
    let bytes = text.as_bytes();
    let mut after_image = false;
    let mut bang = 0;
    for (index, byte) in bytes.iter().enumerate() {
        if bangs.get(bang) == Some(&index) {
            after_image = true;
            bang += 1;
        }
        match byte {
            b'\n' if blank_line_follows(&bytes[index + 1..]) => after_image = false,
            b']' if after_image => {
                let target = target_in_paragraph(&text[index + 1..]);
                if target.is_some_and(&mut *remote) {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

/// The target at the start of `rest`, after white space that does not cross
/// a blank line and block quote markers that open a line.
fn target_in_paragraph(rest: &str) -> Option<Target<'_>> {
    let mut line_start = false;
    let mut characters = rest.char_indices();
    let start = loop {
        match characters.next()? {
            (index, '\n') if blank_line_follows(&rest.as_bytes()[index + 1..]) => return None,
            (_, '\n' | '\r') => line_start = true,
            (_, '>') if line_start => {}
            (_, character) if is_space(character) => {}
            (index, _) => break index,
        }
    };
    let rest = &rest[start..];
    match rest.as_bytes().first() {
        Some(b'(') => Some(Target::Destination(&rest[1..])),
        Some(b'[') => Some(Target::Label(rest)),
        _ => None,
    }
}

/// Whether the `!` at `bang` lies inside a code span that renderers which
/// differ in how they pair backticks, read escapes, links and raw HTML, and
/// split blocks all read alike. From the start of the text (a renderer can
/// remove the blank line that ends a paragraph) every backtick run before it
/// has the same length and pairs with the next one on the same line, no `[`,
/// `<` or `\` stands outside those spans, the last run before the `!` opens
/// a span, and a run of the same length follows the `!` on its line. A line
/// ends at a line feed, a carriage return, U+2028 or U+2029.
fn in_plain_code_span(text: &str, bang: usize) -> bool {
    let bytes = text.as_bytes();
    let run_at = |index: usize| {
        bytes[index..]
            .iter()
            .take_while(|byte| **byte == b'`')
            .count()
    };
    let mut length = None;
    let mut open = false;
    let mut index = 0;
    let before = &bytes[..bang];
    while let Some(byte) = before.get(index) {
        match byte {
            b'`' => {
                let run = run_at(index);
                if *length.get_or_insert(run) != run {
                    return false;
                }
                open = !open;
                index += run;
                continue;
            }
            _ if open && line_break_at(bytes, index) => return false,
            b'[' | b'<' | b'\\' if !open => return false,
            _ => {}
        }
        index += 1;
    }
    if !open {
        return false;
    }
    // A run of that length closes the span on the same line.
    let line = (bang..bytes.len())
        .find(|index| line_break_at(bytes, *index))
        .unwrap_or(bytes.len());
    backtick_chunks(&bytes[bang..line])
        .any(|chunk| chunk.starts_with(b"`") && Some(chunk.len()) == length)
}

/// `bytes` split into maximal backtick runs and the bytes between them.
fn backtick_chunks(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    bytes.chunk_by(|a, b| (*a == b'`') == (*b == b'`'))
}

/// Whether a line feed, a carriage return, U+2028 or U+2029 starts at
/// `index`.
fn line_break_at(bytes: &[u8], index: usize) -> bool {
    matches!(
        bytes.get(index..),
        Some([b'\n' | b'\r', ..] | [0xe2, 0x80, 0xa8 | 0xa9, ..])
    )
}

/// Whether `rest`, after a line break, holds only spaces, tabs and carriage
/// returns up to the next line break: a blank line, which ends a paragraph.
fn blank_line_follows(rest: &[u8]) -> bool {
    rest.iter()
        .find(|byte| !matches!(byte, b' ' | b'\t' | b'\r'))
        .is_some_and(|byte| *byte == b'\n')
}

/// The code spans, `<…>` spans and `$…$` spans of `text`, read from the
/// start, with backslash escapes when `escapes` is set, in order. A backtick run closes at the next
/// run of the same length; `<` opens a span before a letter, `/`, `!` or
/// `?` and closes at the next `>`; `$` closes at the next `$`. An opener
/// that never closes is text.
fn hidden_spans(text: &str, escapes: bool) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    // Every maximal backtick run, by length: the runs that can close a span.
    let mut runs: HashMap<usize, Vec<usize>> = HashMap::new();
    let mut start = 0;
    for chunk in backtick_chunks(bytes) {
        if chunk.starts_with(b"`") {
            runs.entry(chunk.len()).or_default().push(start);
        }
        start += chunk.len();
    }
    let mut next_run: HashMap<usize, usize> = HashMap::new();
    let mut spans = Vec::new();
    // Once a `<` finds no `>`, none after it can.
    let mut closing_angle = true;
    let mut index = 0;
    while index < bytes.len() {
        let close = match bytes[index] {
            b'\\' if escapes => {
                index += 2;
                continue;
            }
            b'`' => {
                // After an escaped backtick the rest of its run opens.
                let length = bytes[index..]
                    .iter()
                    .take_while(|byte| **byte == b'`')
                    .count();
                let positions = runs.get(&length).map_or(&[][..], Vec::as_slice);
                let cursor = next_run.entry(length).or_default();
                while positions.get(*cursor).is_some_and(|start| *start <= index) {
                    *cursor += 1;
                }
                match positions.get(*cursor) {
                    Some(start) => Some(start + length),
                    None => {
                        index += length;
                        continue;
                    }
                }
            }
            b'<' if closing_angle
                && bytes.get(index + 1).is_some_and(|byte| {
                    byte.is_ascii_alphabetic() || matches!(byte, b'/' | b'!' | b'?')
                }) =>
            {
                let close = text[index + 1..].find('>').map(|close| index + close + 2);
                closing_angle = close.is_some();
                close
            }
            b'$' => text[index + 1..].find('$').map(|close| index + close + 2),
            _ => None,
        };
        match close {
            Some(end) => {
                spans.push(index..end);
                index = end;
            }
            None => index += 1,
        }
    }
    spans
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spans(text: &str, escapes: bool) -> Vec<(usize, usize)> {
        let spans = hidden_spans(text, escapes).into_iter();
        spans.map(|span| (span.start, span.end)).collect()
    }

    #[test]
    fn a_backslash_hides_an_opener_only_when_escapes_are_read() {
        assert_eq!(spans("\\`a`", false), [(1, 4)]);
        assert!(spans("\\`a`", true).is_empty());
        assert_eq!(spans("\\<a>$b$", false), [(1, 4), (4, 7)]);
        assert_eq!(spans("\\<a>$b$", true), [(4, 7)]);
        // An escape of a letter hides nothing.
        assert_eq!(spans("\\a`b`", true), [(2, 5)]);
        // A `<` opens before a letter, `/`, `!` or `?` only.
        assert!(spans("< a> <1> <", false).is_empty());
        assert_eq!(spans("</a><!b><?c>", false), [(0, 4), (4, 8), (8, 12)]);
        // A run closes at the next one of its length.
        assert_eq!(spans("``a`b``c`", false), [(0, 7)]);
    }

    #[test]
    fn a_code_span_is_plain_when_every_run_pairs_on_its_line() {
        let plain = |text: &str| in_plain_code_span(text, text.find('!').unwrap());
        for text in ["`!`", "`a` `b!c`", "``!a``", "``!`a``"] {
            assert!(plain(text), "{text:?}");
        }
        for text in [
            "!`", "`!", "`!``", "``!`", "`!a", "`a`!`", "``a`!`", "[`!`", "`a\n!`", "`!\n`",
        ] {
            assert!(!plain(text), "{text:?}");
        }
    }

    #[test]
    fn a_blank_line_holds_only_spaces_and_tabs() {
        assert!(blank_line_follows(b" \t\r\nx"));
        assert!(!blank_line_follows(b" x\n"));
        assert!(!blank_line_follows(b"  "));
    }

    /// Whether the image at the start of `text` runs on to a destination;
    /// the blank line keeps the paragraph reading out of it.
    fn runs_on(text: &str) -> bool {
        let end = text.find(']').unwrap();
        has_run_on_target(text, &[(0, end)], |target| {
            matches!(target, Target::Destination(_))
        })
    }

    #[test]
    fn brackets_pair_with_and_without_escapes_and_spans() {
        assert!(runs_on("![a] b\n\n](c)"));
        assert!(!runs_on("![a] [b\n\n](c)"));
        // The bracket is escaped, or inside a code span.
        assert!(runs_on("![a] \\[b\n\n](c)"));
        assert!(runs_on("![a] `[` b\n\n](c)"));
        // A `]` after a backslash ends the label where escapes are not read.
        assert!(runs_on("![a] b\n\n\\](c)"));
        // One before a span counts in every reading.
        assert!(!runs_on("![a] [b `x`\n\n](c)"));
    }
}
