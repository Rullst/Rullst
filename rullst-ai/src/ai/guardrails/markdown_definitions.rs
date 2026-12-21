//! The text as renderers that remove link reference definitions leave it,
//! for `markdown_blocks.rs`.
//!
//! These renderers remove a definition, with the blank lines after it,
//! before they read paragraphs, so the paragraphs around it join. Which
//! lines go is decided by one expression in each renderer's source, so each
//! reading applies that expression as the source writes it, on the text as
//! the renderer prepares it. The expressions are translated to the `regex`
//! crate, whose leftmost-first matches are those of the backtracking
//! engines the renderers run; where a source expression looks behind or
//! ahead, the translation is explained at the expression.
//!
//! - [`returning_titles`] (this file): one pass, after a pass for `data:`
//!   destinations. A title found after blank lines is given back without its
//!   delimiters and without the line break after it, so it joins the next
//!   line. A definition whose label does not occur twice in the text is
//!   kept. Keeping one matters only when it holds a `!`, part of an image
//!   (its other text can neither complete an image nor name a target, as a
//!   kept label is not defined), so labels are counted for those alone, and
//!   the others are read as removed.
//! - [`repeated`], [`lenient`] and [`in_lists`]
//!   (`markdown_definitions_loop.rs`).
//!
//! The renderers' earlier steps that set code and HTML aside are not
//! followed: a definition inside them is removed here too, which only joins
//! more, and a label is counted where they would hide it, so the readings
//! also remove every definition, and keep every one holding a `!`.

#[path = "markdown_definitions_loop.rs"]
mod definitions_loop;
#[cfg(test)]
#[path = "markdown_definitions_tests.rs"]
mod tests;

use regex::Regex;
use std::sync::LazyLock;

pub(super) use definitions_loop::{in_lists, lenient, repeated};

/// The text could not be read within its bounds, or an expression did not
/// build: the caller treats it as unclear.
#[derive(Debug, PartialEq, Eq)]
pub(in super::super) struct Unclear;

/// Most definitions holding a `!` whose labels one pass counts; a text
/// with more is unclear.
const MAX_COUNTED_LABELS: usize = 32;

/// `\s` of a JavaScript pattern, inside a class.
const SCRIPT_SPACE: &str = r"\t\n\x0B\x0C\r \u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}\u{FEFF}";

/// `.` of a JavaScript pattern: anything but a line terminator.
const SCRIPT_DOT: &str = r"[^\n\r\u{2028}\u{2029}]";

/// The tail shared by both expressions: optional dimensions, then a title
/// with the blank lines before it captured.
fn script_tail() -> String {
    format!(
        r#">?(?: =[*0-9]+[A-Za-z%]{{0,4}}x[*0-9]+[A-Za-z%]{{0,4}})?[ \t]*\n?[ \t]*(?:(\n*)["|'(]({SCRIPT_DOT}+?)["|')][ \t]*)?"#
    )
}

/// The definition expression. A JavaScript `^` also matches after U+2028
/// and U+2029, which the first group takes and the replacement gives back.
/// Groups: line start, label, destination, blank lines, title.
static MAIN: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let pattern = format!(
        r"(?m)(^|[\u{{2028}}\u{{2029}}]) {{0,3}}\[([^\]]+)\]:[ \t]*\n?[ \t]*<?([^>{SCRIPT_SPACE}]+){}(?:\n+|\z)",
        script_tail()
    );
    Regex::new(&pattern).ok()
});

/// The expression applied first, to `data:` destinations. Its end may look
/// ahead to a line break and `[`, which the sixth group takes; the match
/// then ends before them.
static DATA: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let pattern = format!(
        r"(?m)(^|[\u{{2028}}\u{{2029}}]) {{0,3}}\[([^\]]+)\]:[ \t]*\n?[ \t]*<?(data:{SCRIPT_DOT}+?/{SCRIPT_DOT}+?;base64,[A-Za-z0-9+/=\n]+?){}(?:\n\n|\z|(\n)\[)",
        script_tail()
    );
    Regex::new(&pattern).ok()
});

/// Which definitions a reading removes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Removal {
    /// Every definition.
    All,
    /// All but those holding a `!` whose label the source counts as unused.
    Counted,
    /// All but those holding a `!`.
    Unmarked,
}

/// The readings of `text`, which is lowercase (the source lowercases the
/// text and the label before counting), that remove a definition, as
/// [`Removal`] lists them. Equal readings are given once.
pub(super) fn returning_titles(text: &str) -> Result<Vec<String>, Unclear> {
    let (Some(data), Some(main)) = (DATA.as_ref(), MAIN.as_ref()) else {
        return Err(Unclear);
    };
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = format!("\n\n{}\n\n", text.replace('\u{A0}', "&nbsp;"));
    let text = emptied(&detab(&text), &['\n', '\u{2028}', '\u{2029}']);
    let first = Pass::new(data, &text)?;
    // Without `data:` definitions the second pass reads the same text in
    // every reading.
    let shared = first
        .found
        .is_empty()
        .then(|| Pass::new(main, &text))
        .transpose()?;
    let mut readings: Vec<String> = Vec::new();
    for removal in [Removal::All, Removal::Counted, Removal::Unmarked] {
        let (after_data, removed_data) = first.apply(&text, removal);
        let (reading, removed) = match &shared {
            Some(second) => second.apply(&after_data, removal),
            None => Pass::new(main, &after_data)?.apply(&after_data, removal),
        };
        if (removed_data || removed) && !readings.contains(&reading) {
            readings.push(reading);
        }
    }
    Ok(readings)
}

/// A definition one pass found: the span it replaces, what it gives back,
/// and whether it holds a `!`.
struct Found {
    span: std::ops::Range<usize>,
    returned: String,
    marked: bool,
}

/// The definitions one expression finds in one text, with whether the
/// source counts each label as used (counted for those holding a `!`).
struct Pass {
    found: Vec<Found>,
    used: Vec<bool>,
}

impl Pass {
    /// The definitions `pattern` finds in `text`, in one pass.
    fn new(pattern: &Regex, text: &str) -> Result<Self, Unclear> {
        let mut found = Vec::new();
        let mut used = Vec::new();
        let mut counted = 0;
        let mut at = 0;
        while let Some(captures) = pattern.captures_at(text, at) {
            let (Some(whole), Some(start), Some(label)) =
                (captures.get(0), captures.get(1), captures.get(2))
            else {
                break;
            };
            // A look-ahead end leaves its line break and `[` in place.
            let end = captures.get(6).map_or(whole.end(), |ahead| ahead.start());
            // Blank lines before a title: it was not one, and is given
            // back without its delimiters.
            let returned = match (captures.get(4), captures.get(5)) {
                (Some(blank), Some(title)) if !blank.is_empty() => {
                    format!("{}{}", blank.as_str(), title.as_str())
                }
                _ => String::new(),
            };
            let marked = text[start.end()..end].contains('!');
            if marked {
                counted += 1;
                if counted > MAX_COUNTED_LABELS {
                    return Err(Unclear);
                }
            }
            used.push(!marked || occurs_twice(text, label.as_str()));
            found.push(Found {
                span: start.end()..end,
                returned,
                marked,
            });
            at = end;
        }
        Ok(Self { found, used })
    }

    /// `text` with the definitions `removal` removes replaced. Whether one
    /// was removed.
    fn apply(&self, text: &str, removal: Removal) -> (String, bool) {
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        for (found, used) in self.found.iter().zip(&self.used) {
            let removed = match removal {
                Removal::All => true,
                Removal::Counted => *used,
                Removal::Unmarked => !found.marked,
            };
            if removed {
                out.push_str(&text[copied..found.span.start]);
                out.push_str(&found.returned);
                copied = found.span.end;
            }
        }
        out.push_str(&text[copied..]);
        (out, copied > 0)
    }
}

/// Whether `text` holds `label` twice without overlap, as splitting the
/// text at it finds.
fn occurs_twice(text: &str, label: &str) -> bool {
    text.find(label)
        .is_some_and(|first| text[first + label.len()..].contains(label))
}

/// `text` with carriage returns read as line breaks and the lines of spaces
/// and tabs emptied.
pub(super) fn prepared(text: &str) -> String {
    emptied(&text.replace("\r\n", "\n").replace('\r', "\n"), &['\n'])
}

/// `text` with the lines of spaces and tabs emptied, lines ending at `ends`.
fn emptied(text: &str, ends: &[char]) -> String {
    let mut out = String::with_capacity(text.len());
    for piece in text.split_inclusive(ends) {
        let line = piece.trim_end_matches(ends);
        if !is_blank(line) {
            out.push_str(line);
        }
        out.push_str(&piece[line.len()..]);
    }
    out
}

/// A line of spaces and tabs only.
pub(super) fn is_blank(line: &str) -> bool {
    line.chars()
        .all(|character| matches!(character, ' ' | '\t'))
}

/// The source's tab expansion: a tab before a tab becomes four spaces; of
/// the others, the first on a line becomes four spaces and each later one
/// the spaces that bring the text since the previous one to a multiple of
/// four, counted in UTF-16 units, with `$` and `¨` counted twice (the
/// converter has escaped them by then). Lines end at line terminators.
fn detab(text: &str) -> String {
    if !text.contains('\t') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut since: Option<usize> = None;
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\t' if characters.peek() == Some(&'\t') => {
                out.push_str("    ");
                since = since.map(|since| since + 4);
            }
            '\t' => {
                let spaces = match since {
                    Some(since) if since > 0 => 4 - since % 4,
                    _ => 4,
                };
                out.extend(std::iter::repeat_n(' ', spaces));
                since = Some(0);
            }
            '\n' | '\u{2028}' | '\u{2029}' => {
                out.push(character);
                since = None;
            }
            _ => {
                out.push(character);
                let units = match character {
                    '$' | '\u{a8}' => 2,
                    _ => character.len_utf16(),
                };
                since = since.map(|since| since + units);
            }
        }
    }
    out
}
