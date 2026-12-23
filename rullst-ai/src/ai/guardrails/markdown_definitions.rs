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
//!   destinations, on the text in its written case (both expressions are
//!   case-sensitive, and tabs expand by the text's own UTF-16 units). A
//!   title found after blank lines is given back without its delimiters and
//!   without the line break after it, so it joins the next line. The source
//!   keeps a definition whose label does not occur twice in the text, which
//!   it counts after setting code and HTML blocks aside; that count is not
//!   followed. Keeping a definition matters only when it holds a `!`, part
//!   of an image (its other text can neither complete an image nor name a
//!   target, as a kept label is not defined), so the others are read as
//!   removed, and every choice of keeping or removing those holding a `!`
//!   is read; a text with more than [`MAX_MARKED`] of them is unclear.
//! - [`repeated`], [`lenient`] and [`in_lists`]
//!   (`markdown_definitions_loop.rs`).
//!
//! The renderer of the first reading sets code and HTML blocks aside
//! before this step. A definition inside them is removed here too, which
//! only joins more; a definition that setting them aside creates is found by
//! a second reading of the same step (see `markdown_set_aside.rs`).

#[path = "markdown_definitions_loop.rs"]
mod definitions_loop;
#[path = "markdown_set_aside.rs"]
mod set_aside;
#[cfg(test)]
#[path = "markdown_definitions_tests.rs"]
mod tests;

use regex::Regex;
use std::sync::LazyLock;

pub(super) use definitions_loop::{in_lists, lenient, repeated};
pub(super) use set_aside::without_code;

/// The text could not be read within its bounds, or an expression did not
/// build: the caller treats it as unclear.
#[derive(Debug, PartialEq, Eq)]
pub(in super::super) struct Unclear;

/// Most definitions, holding a `!` or standing after a block's end, that
/// [`returning_titles`] reads both kept and removed, in every combination, counted over both passes (one the
/// first pass keeps is found again by the second); a text with more is
/// unclear.
const MAX_MARKED: usize = 3;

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

/// Where a definition starts. A JavaScript `^` also matches after U+2028
/// and U+2029, which the group takes and the replacement gives back.
const LINE_START: &str = r"^|[\u{2028}\u{2029}]";

/// The definition expression and the one applied before it, to `data:`
/// destinations.
struct Step {
    data: Regex,
    main: Regex,
}

impl Step {
    /// The step for definitions that start at `start`. Groups: start,
    /// label, destination, blank lines, title. The end of the `data:`
    /// expression may look ahead to a line break and `[`, which the sixth
    /// group takes; the match then ends before them.
    fn new(start: &str) -> Option<Self> {
        let head = format!(r"(?m)({start}) {{0,3}}\[([^\]]+)\]:[ \t]*\n?[ \t]*<?");
        let tail = script_tail();
        let data = format!(
            r"{head}(data:{SCRIPT_DOT}+?/{SCRIPT_DOT}+?;base64,[A-Za-z0-9+/=\n]+?){tail}(?:\n\n|\z|(\n)\[)"
        );
        let main = format!(r"{head}([^>{SCRIPT_SPACE}]+){tail}(?:\n+|\z)");
        Some(Self {
            data: Regex::new(&data).ok()?,
            main: Regex::new(&main).ok()?,
        })
    }
}

/// The step on the text as written.
static WRITTEN: LazyLock<Option<Step>> = LazyLock::new(|| Step::new(LINE_START));

/// The step on the text with code and blocks set aside: a definition also
/// starts where a block ends.
static SET_ASIDE: LazyLock<Option<Step>> =
    LazyLock::new(|| Step::new(&format!("{LINE_START}|{}", set_aside::block_end())));

/// The readings of `text`, in its written case, that remove a definition:
/// one for each choice of keeping or removing the definitions holding a
/// `!`, on the text as written and, where setting code and blocks aside
/// makes another definition, with them set aside. Equal readings are given
/// once.
pub(super) fn returning_titles(text: &str) -> Result<Vec<String>, Unclear> {
    let (Some(written), Some(aside)) = (WRITTEN.as_ref(), SET_ASIDE.as_ref()) else {
        return Err(Unclear);
    };
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text = format!("\n\n{}\n\n", text.replace('\u{A0}', "&nbsp;"));
    let text = emptied(&detab(&text), &['\n', '\u{2028}', '\u{2029}']);
    let mut readings = Vec::new();
    written.read(&text, &mut readings)?;
    let tokens = without_code(&text)?;
    let mut others = Vec::new();
    if aside.read(tokens.as_deref().unwrap_or(&text), &mut others)? {
        for reading in others {
            if !readings.contains(&reading) {
                readings.push(reading);
            }
        }
    }
    Ok(readings)
}

impl Step {
    /// Adds the readings of the prepared `text` to `readings`. Whether a
    /// definition was found that only setting code or a block aside makes.
    fn read(&self, text: &str, readings: &mut Vec<String>) -> Result<bool, Unclear> {
        let first = Pass::new(&self.data, text, 0)?;
        // Without `data:` definitions the second pass reads the same text
        // in every reading.
        let shared = first
            .found
            .is_empty()
            .then(|| Pass::new(&self.main, text, 0))
            .transpose()?;
        let mut made = first.made;
        for kept in 0..first.choices() {
            let (after_data, removed_data) = first.apply(text, kept);
            let own;
            let second = match &shared {
                Some(shared) => shared,
                None => {
                    own = Pass::new(&self.main, &after_data, first.marked)?;
                    &own
                }
            };
            made |= second.made;
            for also_kept in 0..second.choices() {
                let (reading, removed) = second.apply(&after_data, also_kept);
                if (removed_data || removed) && !readings.contains(&reading) {
                    readings.push(reading);
                }
            }
        }
        Ok(made)
    }
}

/// A definition one pass found: the span it replaces, what it gives back,
/// and, when it is read both kept and removed, its place among those.
struct Found {
    span: std::ops::Range<usize>,
    returned: String,
    marked: Option<usize>,
}

/// The definitions one expression finds in one text.
struct Pass {
    found: Vec<Found>,
    /// How many of them are read both kept and removed: those holding a
    /// `!`, and those after a block's end, which may not be one.
    marked: usize,
    /// Whether one holds a token or stands after a block's end.
    made: bool,
}

impl Pass {
    /// The definitions `pattern` finds in `text`, in one pass, after an
    /// earlier pass found `before` to read both kept and removed.
    fn new(pattern: &Regex, text: &str, before: usize) -> Result<Self, Unclear> {
        let mut found = Vec::new();
        let mut marked = 0;
        let mut made = false;
        let mut at = 0;
        while let Some(captures) = pattern.captures_at(text, at) {
            let (Some(whole), Some(start)) = (captures.get(0), captures.get(1)) else {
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
            let definition = &text[start.end()..end];
            let after_block = start.as_str().starts_with(['<', '-', '`', '~']);
            made |= after_block || definition.contains(set_aside::TOKEN);
            let place = (after_block || definition.contains('!')).then_some(marked);
            if place.is_some() {
                marked += 1;
                if before + marked > MAX_MARKED {
                    return Err(Unclear);
                }
            }
            found.push(Found {
                span: start.end()..end,
                returned,
                marked: place,
            });
            at = end;
        }
        Ok(Self {
            found,
            marked,
            made,
        })
    }

    /// The number of choices of keeping or removing the marked definitions.
    fn choices(&self) -> usize {
        1 << self.marked
    }

    /// `text` with the definitions replaced, but for the marked ones whose
    /// bit is set in `kept`. Whether one was removed.
    fn apply(&self, text: &str, kept: usize) -> (String, bool) {
        let mut out = String::with_capacity(text.len());
        let mut copied = 0;
        for found in &self.found {
            let removed = found.marked.is_none_or(|place| kept & (1 << place) == 0);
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

/// The source's tab expansion. It makes a tab before a tab four spaces;
/// of the others, the first on a line becomes four spaces and each later
/// one the spaces that bring the text since the previous one to a multiple
/// of four, counted in UTF-16 units, with `$` and `¨` counted twice (the
/// converter has escaped them by then). Lines end at line terminators.
/// Reading every tab as one of the others gives the same text: a run of
/// tabs still ends at the same multiple of four.
fn detab(text: &str) -> String {
    if !text.contains('\t') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut since: Option<usize> = None;
    for character in text.chars() {
        match character {
            '\t' => {
                let spaces = since.map_or(4, |since| 4 - since % 4);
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
