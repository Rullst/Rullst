//! Images whose label runs on past its closing bracket.
//!
//! Renderers that depart from CommonMark can let an image's label run on
//! past its `]`, over more text, to a later `]`, and take the destination or
//! the reference label that follows that `]`, also after white space, line
//! breaks and block quote markers. CommonMark reads the same text as an
//! image followed by text.
//!
//! [`has_run_on_target`] reads, for every image whose own destination (if
//! any) is local, each later `]` that could end its label, in four readings
//! that differ in which brackets count: with backslash escapes read or not,
//! and with code spans, `<…>` spans and `$…$` spans hiding the brackets in
//! them or not (an image inside such a span is then not an image).
//!
//! * In every reading, a `]` that closes a bracket opened before the image,
//!   or none, can end its label, and so can the `]` of a label right after
//!   the image's (`![a][b](…)`). A bracket opened after the image and
//!   closed again does not end it.
//! * Where spans hide brackets, the first `](` after an image in the same
//!   paragraph (up to a blank line), and the first `]` there followed by a
//!   `[`, can end its label, however the brackets between pair.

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
/// by a target that `remote` judges remote. Each `]` is judged at most once
/// per reading.
pub(super) fn has_run_on_target(
    text: &str,
    images: &[(usize, usize)],
    mut remote: impl FnMut(Target<'_>) -> bool,
) -> bool {
    if images.is_empty() {
        return false;
    }
    [false, true].into_iter().any(|escapes| {
        let spans = hidden_spans(text, escapes);
        [(&[][..], false), (&spans[..], true)]
            .into_iter()
            .any(|(hidden, first)| {
                let visible = || images.iter().filter(|(bang, _)| !inside(hidden, *bang));
                let ends: Vec<usize> = visible().map(|(_, end)| *end).collect();
                let mut bangs: Vec<usize> = if first {
                    visible().map(|(bang, _)| *bang).collect()
                } else {
                    Vec::new()
                };
                bangs.sort_unstable();
                let images = Images {
                    ends: &ends,
                    bangs: &bangs,
                };
                scan(text, escapes, hidden, &images, &mut remote)
            })
    })
}

/// White space or a block quote marker, which can stand between a `]` and
/// what follows it.
pub(super) fn is_gap(character: char) -> bool {
    character.is_whitespace() || character == '>'
}

/// The images of one reading: their label ends in order, and the indices of
/// their `!` in order when any `]` after an image counts (otherwise none).
struct Images<'a> {
    ends: &'a [usize],
    bangs: &'a [usize],
}

fn inside(spans: &[Range<usize>], index: usize) -> bool {
    let after = spans.partition_point(|span| span.end <= index);
    spans.get(after).is_some_and(|span| span.contains(&index))
}

/// Reads the brackets of `text` once, pairing each `]` with the nearest
/// unpaired `[`. A `]` whose `[` lies before the label end of an image that
/// it follows (or that has no `[`) could end that image's label, and so can
/// the next character that is not a gap ([`is_gap`]) then decides. After an
/// image of `images.bangs`, the first `](` and the first `]` followed by a
/// gap and `[` in the same paragraph are judged too.
fn scan(
    text: &str,
    escapes: bool,
    hidden: &[Range<usize>],
    images: &Images<'_>,
    remote: &mut impl FnMut(Target<'_>) -> bool,
) -> bool {
    let bytes = text.as_bytes();
    let ends = images.ends;
    let mut open: Vec<usize> = Vec::new();
    let mut pending = false;
    // Whether an image of `images.bangs` in this paragraph has not yet met
    // its first `](`, and its first `]` before a `[`.
    let (mut first_destination, mut first_label) = (false, false);
    let mut bang = 0;
    let mut span = 0;
    let mut index = 0;
    while index < bytes.len() {
        if images.bangs.get(bang).is_some_and(|start| *start <= index) {
            (first_destination, first_label) = (true, true);
            bang += 1;
        }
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
        if byte == b'\n' && blank_line_follows(&bytes[index + 1..]) {
            (first_destination, first_label) = (false, false);
        }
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
            b'\\' if escapes && bytes.get(index + 1).is_some_and(u8::is_ascii_punctuation) => {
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
                if first_destination && bytes.get(index + 1) == Some(&b'(') {
                    first_destination = false;
                    if remote(Target::Destination(&text[index + 2..])) {
                        return true;
                    }
                }
                if first_label {
                    let label = text[index + 1..].trim_start_matches(is_gap);
                    if label.starts_with('[') {
                        first_label = false;
                        if remote(Target::Label(label)) {
                            return true;
                        }
                    }
                }
            }
            _ => {}
        }
        index += 1;
    }
    false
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
    let mut index = 0;
    while index < bytes.len() {
        let length = bytes[index..]
            .iter()
            .take_while(|byte| **byte == b'`')
            .count();
        if length > 0 {
            runs.entry(length).or_default().push(index);
        }
        index += length.max(1);
    }
    let mut next_run: HashMap<usize, usize> = HashMap::new();
    let mut spans = Vec::new();
    // Once a `<` finds no `>`, none after it can.
    let mut closing_angle = true;
    let mut index = 0;
    while index < bytes.len() {
        let close = match bytes[index] {
            b'\\' if escapes && bytes.get(index + 1).is_some_and(u8::is_ascii_punctuation) => {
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
