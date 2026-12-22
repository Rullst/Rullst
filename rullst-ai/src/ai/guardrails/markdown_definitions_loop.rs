//! Three more readings for `markdown_definitions.rs`.
//!
//! - [`repeated`]: removes the first definition, then searches again from
//!   the start, until none is left. A removal deletes whole lines, so only
//!   the lines just before it can start a new definition; the work is
//!   bounded by the text's length, beyond which the text is unclear.
//! - [`lenient`]: one pass, removing every definition found; the
//!   destination may hold spaces, and the title may follow one.
//! - [`in_lists`]: a renderer that splits a paragraph at a definition, or
//!   at an abbreviation definition (`*[…]: …`), and inside a list item
//!   writes the parts on as one text. The label may be empty. Removing them
//!   from the whole text, lists or not, only joins more.

use super::{Unclear, prepared};
use regex::Regex;
use std::sync::LazyLock;

/// Bytes [`repeated`] may read per byte of text.
const MAX_REPEATED_WORK: usize = 16;

/// Bytes [`repeated`] may read whatever the text's length.
const MIN_REPEATED_WORK: usize = 1 << 20;

/// The definition expression of [`repeated`], anchored at a line start, on
/// bytes where `\s` is ASCII white space. Its title must follow white
/// space: the destination holds none, so that is white space after it, and
/// the title is tried, as in the source, before the same white space
/// without a title (a title can only start where that white space ends).
static REPEATED: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(
        r#"\A {0,3}\[(.+)\]:[ \t]*\n?[ \t]*<?[^\t\n\x0B\x0C\r ]+?>?(?:(?:[ \t]+\n?[ \t]*|\n[ \t]*)["(].+?[")][ \t]*|[ \t]*\n?[ \t]*)(?:\n+|\z)"#,
    )
    .ok()
});

/// White space as the [`lenient`] source reads it, apart from the line feed.
const WIDE_SPACE: &str = r"\t\x0B\x0C\r\x1C-\x1F \x{85}\u{A0}\u{1680}\u{2000}-\u{200A}\u{2028}\u{2029}\u{202F}\u{205F}\u{3000}";

/// The definition expression of [`lenient`]. Its title must follow white
/// space, and the destination may end with some. A title that ends its
/// line after white space is taken at the first place it can start, the
/// first alternative; only when there is none can the destination run to
/// the line's end, and then a title can stand alone on the next line.
static LENIENT: LazyLock<Option<Regex>> = LazyLock::new(|| {
    const TITLE: &str = r#"['"(][^\n]*['")][ \t]*"#;
    let pattern = format!(
        r"(?m)^ {{0,3}}\[.+\]:[ \t]*\n?[ \t]*<?(?:.*?[{WIDE_SPACE}]{TITLE}|.+?>?(?:[ \t]+(?:\n?[ \t]*{TITLE})?|(?:\n[ \t]*{TITLE})?))(?:\n+|\z)"
    );
    Regex::new(&pattern).ok()
});

/// The reference definition expression of [`in_lists`], its title's
/// quotes spelled out for the back reference, on text whose tabs are
/// spaces. A nested list item loses its indentation before the expression
/// runs, so the line may start with any.
static LIST_REFERENCE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    let pattern = format!(
        r#"(?m)^[ \t]*\[[^\[\]]*\]:[ \t]*\n?[ \t]*[^\n{WIDE_SPACE}]+[ \t]*(?:\n[ \t]*)?(?:"[^\n]*"[ \t]*|'[^\n]*'[ \t]*|\([^\n]*\)[ \t]*)?$"#
    );
    Regex::new(&pattern).ok()
});

/// The abbreviation definition expression of [`in_lists`]: the
/// abbreviation (group 1) and its title (group 2), which must not be
/// blank. The line may start with any indentation, as above.
static LIST_ABBREVIATION: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?m)^[ \t]*\*\[([^\\]*?)\] ?:[ \t]*\n?[ \t]*(.*)$").ok());

/// The [`in_lists`] reading of `text`, if it removes a definition.
pub(in super::super) fn in_lists(text: &str) -> Result<Option<String>, Unclear> {
    let (Some(reference), Some(abbreviation)) =
        (LIST_REFERENCE.as_ref(), LIST_ABBREVIATION.as_ref())
    else {
        return Err(Unclear);
    };
    let text = prepared(text);
    let mut removed = false;
    let text = reference.replace_all(&text, |_: &regex::Captures<'_>| {
        removed = true;
        ""
    });
    let text = abbreviation.replace_all(&text, |found: &regex::Captures<'_>| {
        let filled = |group| {
            found.get(group).is_some_and(|part: regex::Match<'_>| {
                !part.as_str().trim_matches(is_space).is_empty()
            })
        };
        if filled(1) && filled(2) {
            removed = true;
            String::new()
        } else {
            found
                .get(0)
                .map_or_else(String::new, |whole| whole.as_str().to_string())
        }
    });
    Ok(removed.then(|| text.into_owned()))
}

/// White space as `str.strip` reads it.
fn is_space(character: char) -> bool {
    character.is_whitespace() || matches!(character, '\u{1c}'..='\u{1f}')
}

/// The [`lenient`] reading of `text`, if it removes a definition.
pub(in super::super) fn lenient(text: &str) -> Result<Option<String>, Unclear> {
    let pattern = LENIENT.as_ref().ok_or(Unclear)?;
    let mut text = text.replace("\r\n", "\n").replace('\r', "\n");
    // Its tab expansion splits lines at every line boundary of the
    // language's string type and joins them with line feeds.
    if text.contains('\t') {
        text = text.replace(
            [
                '\u{B}', '\u{C}', '\u{1C}', '\u{1D}', '\u{1E}', '\u{85}', '\u{2028}', '\u{2029}',
            ],
            "\n",
        );
    }
    let text = prepared(&text) + "\n\n";
    Ok(pattern
        .is_match(&text)
        .then(|| pattern.replace_all(&text, "").into_owned()))
}

/// The [`repeated`] reading of `text`, if it removes a definition.
pub(in super::super) fn repeated(text: &str) -> Result<Option<String>, Unclear> {
    let pattern = REPEATED.as_ref().ok_or(Unclear)?;
    let prepared = prepared(text) + "\n\n";
    let lines: Vec<&str> = prepared.split('\n').collect();
    let count = lines.len();
    // The lines still in the text, linked both ways; `count` ends the list.
    let mut next: Vec<usize> = (1..=count).collect();
    let mut previous: Vec<Option<usize>> = (0..count).map(|at| at.checked_sub(1)).collect();
    let mut first = 0;
    let mut budget = prepared
        .len()
        .saturating_mul(MAX_REPEATED_WORK)
        .max(MIN_REPEATED_WORK);
    let mut window = String::new();
    let mut taken: Vec<usize> = Vec::with_capacity(3);
    let mut removed = false;
    let mut line = 0;
    while line < count {
        if !may_start(lines[line]) {
            line = next[line];
            continue;
        }
        // The expression reads the label's line and two more, then line
        // feeds; a line after them stands behind a sentinel.
        window.clear();
        taken.clear();
        let mut at = line;
        for _ in 0..3 {
            let Some(text) = lines.get(at) else {
                break;
            };
            if !taken.is_empty() {
                window.push('\n');
            }
            window.push_str(text);
            taken.push(at);
            at = next[at];
        }
        if at < count {
            window.push_str("\nx");
        }
        budget = budget.checked_sub(window.len()).ok_or(Unclear)?;
        let Some(found) = pattern.find(&window) else {
            line = next[line];
            continue;
        };
        // The lines whose line feed the match took go; past the window its
        // line feeds run on over the empty lines that follow.
        let feeds = window[..found.end()].matches('\n').count();
        let Some(mut last) = feeds
            .checked_sub(1)
            .and_then(|index| taken.get(index).copied())
        else {
            line = next[line];
            continue;
        };
        if feeds == taken.len() {
            while next[last] + 1 < count && lines[next[last]].is_empty() {
                last = next[last];
            }
        }
        removed = true;
        let (before, after) = (previous[line], next[last]);
        match before {
            Some(before) => next[before] = after,
            None => first = after,
        }
        if let Some(slot) = previous.get_mut(after) {
            *slot = before;
        }
        // The two lines before the removal may now start a definition.
        line = before.map_or(first, |before| previous[before].unwrap_or(before));
    }
    if !removed {
        return Ok(None);
    }
    let mut out = String::with_capacity(prepared.len());
    let mut at = first;
    while at < count {
        if at != first {
            out.push('\n');
        }
        out.push_str(lines[at]);
        at = next[at];
    }
    Ok(Some(out))
}

/// A line that can start a [`repeated`] definition: at most three spaces,
/// `[`, and a later `]:`.
pub(super) fn may_start(line: &str) -> bool {
    let rest = line.trim_start_matches(' ');
    line.len() - rest.len() <= 3
        && rest
            .strip_prefix('[')
            .is_some_and(|label| label.contains("]:"))
}
