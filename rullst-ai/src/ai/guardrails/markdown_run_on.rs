//! Images whose label runs on past its closing bracket.
//!
//! Renderers that depart from CommonMark can let an image's label run on
//! past its `]`, over more text, to a later `]` that closes no bracket opened
//! after the image, and take the destination or the reference label that
//! follows that `]`, also after white space or a line break. CommonMark
//! reads the same text as an image without a destination followed by text.
//!
//! [`has_run_on_target`] reads every `]` that closes a bracket opened before
//! a non-inline image (or none) and lies after it as the end of that image's
//! label, in four readings that differ in which brackets count: with
//! backslash escapes read or not, and with code spans, `<…>` spans and
//! `$…$` spans hiding the brackets in them or not (an image inside such a
//! span is then not an image). A bracket that closes one
//! opened after the image is read as closing it, so bracketed text and links
//! after an image do not end its label, except a label right after the
//! image's (`![a][b](…)`), which a renderer can also read into it. Inline
//! images (a `(` right after the label) are complete and never run on.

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
/// (each the byte index of its `!` and of its label's `]`, in order) is
/// followed, after optional white space, by a target that `remote` judges
/// remote.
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
        [&[][..], &spans].into_iter().any(|hidden| {
            let ends: Vec<usize> = images
                .iter()
                .filter(|(bang, _)| !inside(hidden, *bang))
                .map(|(_, end)| *end)
                .collect();
            scan(text, escapes, hidden, &ends, &mut remote)
        })
    })
}

fn inside(spans: &[Range<usize>], index: usize) -> bool {
    let after = spans.partition_point(|span| span.end <= index);
    spans.get(after).is_some_and(|span| span.contains(&index))
}

/// Reads the brackets of `text` once, pairing each `]` with the nearest
/// unpaired `[`. A `]` whose `[` lies before the label end of an image in
/// `ends` that it follows (or that has no `[`) could end that image's label;
/// the next byte that is not white space then decides.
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
        if let Some(range) = hidden.get(span) {
            if range.end <= index {
                span += 1;
                continue;
            }
            if range.start <= index {
                pending = false;
                index = range.end;
                span += 1;
                continue;
            }
        }
        let byte = bytes[index];
        if pending && !byte.is_ascii_whitespace() {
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
            }
            _ => {}
        }
        index += 1;
    }
    false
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
