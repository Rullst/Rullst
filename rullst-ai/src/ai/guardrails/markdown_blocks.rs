//! Readings of a text with the lines some renderers remove before they read
//! paragraphs.
//!
//! Some renderers remove a link reference definition before reading
//! paragraphs, together with the blank lines after it, which joins the
//! paragraphs around it, and one of them gives back a title found after
//! blank lines, without its delimiters, joined to the line after it. Some
//! write a list without the blank lines between its items and after it, so
//! a block quote line inside the list runs on, lazily, into the paragraph
//! after the list. Both can put an image and a later target in one paragraph
//! that the text as written separates, and a returned title can make an
//! image of a `!` and a `[` the text holds apart. [`joined_readings`] gives
//! the text as those renderers leave it (see `markdown_definitions.rs`);
//! the bracket reader judges each reading as well as the text. Reading more
//! text as joined only adds what the bracket reader judges, as the text
//! itself is judged too.

#[path = "markdown_definitions.rs"]
mod definitions;
#[path = "markdown_line_readings.rs"]
mod lines;

use definitions::{
    Unclear, in_lists, is_blank, lenient, prepared, repeated, returning_titles, without_code,
};

/// The lowercased readings of `text`, in its written case, with
/// definitions removed as each renderer family removes them, and with the
/// blank lines that end a list holding a block quote line or a nested list,
/// or separate its items, removed from each and from the text; and the
/// readings of earlier releases (`markdown_line_readings.rs`). Empty when
/// nothing would be removed; an error when the text could not be read
/// within the readings' bounds.
pub(super) fn joined_readings(text: &str) -> Result<Vec<String>, Unclear> {
    let defines = text.contains("]:") || text.contains("] :");
    // A list holding a quote line or a nested list.
    if !defines && !text.contains(['>', '-', '*', '+', '.']) {
        return Ok(Vec::new());
    }
    let mut removed = Vec::new();
    if defines {
        removed.extend(returning_titles(text)?);
        removed.extend(repeated(text)?);
        removed.extend(lenient(text)?);
        removed.extend(in_lists(text)?);
    }
    let base = prepared(text);
    let base = base.trim_matches('\n');
    let lowercase = base.to_lowercase();
    let mut readings: Vec<String> = Vec::new();
    for reading in std::iter::once(base).chain(removed.iter().map(String::as_str)) {
        let reading = without_list_ends(reading.trim_matches('\n')).to_lowercase();
        if reading != lowercase && !readings.contains(&reading) {
            readings.push(reading);
        }
    }
    for reading in lines::line_readings(text) {
        let reading = reading.trim_matches('\n').to_lowercase();
        if reading != lowercase && !readings.contains(&reading) {
            readings.push(reading);
        }
    }
    Ok(readings)
}

/// Whether a title given back on its own line could end with a `!` and so
/// join it to a `[` at the start of the next line: the text holds a
/// definition, and a line that starts with a title delimiter and ends with
/// a `!` and one, as written or with `<code>` elements set aside (or it is
/// unclear how they are).
pub(super) fn may_return_image(text: &str) -> bool {
    let has_title = |text: &str| {
        text.match_indices('!')
            .any(|(at, _)| ends_a_title_line(text, at))
    };
    text.contains("]:")
        && text.contains('!')
        && (has_title(text)
            || without_code(text).map_or(true, |tokens| {
                tokens.is_some_and(|tokens: String| has_title(&tokens))
            }))
}

/// Whether the `!` at `at` is followed by a closing `"`, `'`, `)` or `|`
/// and then only spaces and tabs to the end of its line, and the line
/// starts with an opening one.
fn ends_a_title_line(text: &str, at: usize) -> bool {
    let Some(rest) = text[at + 1..].strip_prefix(['"', '\'', ')', '|']) else {
        return false;
    };
    // At most one `!` a line gets past this, so finding the line's start
    // keeps the scan linear.
    if !rest
        .trim_start_matches([' ', '\t'])
        .chars()
        .next()
        .is_none_or(|next| matches!(next, '\n' | '\r'))
    {
        return false;
    }
    let line_start = text[..at].rfind(['\n', '\r']).map_or(0, |index| index + 1);
    text[line_start..].starts_with(['"', '\'', '(', '|'])
}

/// The index of the first line at or after `index` that is not blank.
fn skip_blank(lines: &[&str], index: usize) -> usize {
    index
        + lines
            .get(index..)
            .unwrap_or_default()
            .iter()
            .take_while(|line| is_blank(line))
            .count()
}

/// A line that opens a list item: a `*`, `+` or `-` bullet or a number with
/// a `.`, then a space or tab.
fn is_list_item(line: &str) -> bool {
    list_item(line).is_some()
}

/// The text after the marker of a list item that `line` opens.
fn list_item(line: &str) -> Option<&str> {
    let line = line.trim_start_matches([' ', '\t']);
    let rest = match line.strip_prefix(['*', '+', '-']) {
        Some(rest) => rest,
        None => {
            let digits = line.bytes().take_while(u8::is_ascii_digit).count();
            line[digits..].strip_prefix('.').filter(|_| digits > 0)?
        }
    };
    rest.starts_with([' ', '\t']).then_some(rest)
}

/// `text` without the blank lines of a list after a line of it that starts
/// with `>` (or whose item text does), apart from those between two
/// paragraphs of one item, as one renderer writes a list whose item holds
/// such a line; and without every blank line of a list after an item that
/// holds a nested list, which ends that renderer's block for the list
/// early. A list runs from a list item over blank lines that an indented
/// line or another item follows; the first other line after blank lines
/// ends it. The renderer reads the line as a block quote inside an item
/// that a blank line separates from the next item, and starts a list only
/// after a blank line; reading every list as written this way joins more
/// than it does, which only adds what the bracket reader judges.
fn without_list_ends(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut kept = Vec::with_capacity(lines.len());
    let mut in_list = false;
    let mut quoted = false;
    // Whether the current item has text, so that blank lines before an
    // indented line separate two of its paragraphs.
    let mut item_text = false;
    // Whether an item of the list holds a nested list.
    let mut nested = false;
    let mut index = 0;
    while let Some(line) = lines.get(index) {
        if is_blank(line) {
            let next = skip_blank(&lines, index);
            let (indented, item) = lines.get(next).map_or((false, false), |next| {
                let item = is_list_item(next);
                (next.starts_with([' ', '\t']) && !item, item)
            });
            let removed = in_list && quoted && !(indented && item_text && !nested);
            in_list &= indented || item;
            if !removed {
                kept.extend_from_slice(&lines[index..next]);
            }
            index = next;
            continue;
        }
        if let Some(rest) = list_item(line) {
            quoted &= in_list;
            quoted |= rest.trim_start_matches([' ', '\t']).starts_with('>');
            // An item that opens an item, an indented item of the list, or
            // an item after one without text, which reads it as its own.
            nested &= in_list;
            nested |=
                is_list_item(rest) || (in_list && (!item_text || line.starts_with([' ', '\t'])));
            quoted |= nested;
            in_list = true;
            item_text = !is_blank(rest);
        } else if in_list {
            quoted |= line.trim_start_matches([' ', '\t']).starts_with('>');
            item_text = true;
        }
        kept.push(*line);
        index += 1;
    }
    kept.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_returned_title_may_end_with_an_exclamation_mark() {
        for line in ["\"!\"", "'a!' \t", "(!)", "|!|", "x\r\"!\"\ry"] {
            assert!(may_return_image(&format!("[l]: /u\n{line}")), "{line:?}");
            assert!(!may_return_image(line), "{line:?}");
        }
        for line in ["\"\"", "\"!", "!\"", "\"a\"", "x \"!\"", "\"!\" x"] {
            assert!(!may_return_image(&format!("[l]: /u\n{line}")), "{line:?}");
        }
    }

    #[test]
    fn list_items_take_a_bullet_or_a_number_and_white_space() {
        assert_eq!(list_item("  - > q"), Some(" > q"));
        assert_eq!(list_item("12.\tq"), Some("\tq"));
        assert_eq!(list_item("-q"), None);
        assert_eq!(list_item(". q"), None);
        assert_eq!(list_item("1)q"), None);
        assert_eq!(skip_blank(&["", " ", "x", ""], 0), 2);
        assert_eq!(skip_blank(&["", ""], 0), 2);
    }

    #[test]
    fn a_quoted_list_loses_the_blank_lines_between_and_after_its_items() {
        for (text, read) in [
            ("- x\n> q\n\n- y\n\nz", "- x\n> q\n- y\nz"),
            ("- > q\n\n- y", "- > q\n- y"),
            ("1. > q\n\nz", "1. > q\nz"),
            // Blank lines before a second paragraph of an item stay, unless
            // the item has no text yet.
            ("- x\n> q\n\n  more\n\nz", "- x\n> q\n\n  more\nz"),
            ("- > q\n- \n\n  more\n\nz", "- > q\n- \n  more\nz"),
            // The item after one without text is a nested list.
            ("- \n- a\n\n  b\n\nz", "- \n- a\n  b\nz"),
            ("- \nx\n- a\n\nz", "- \nx\n- a\n\nz"),
            // The list ends at the first other line after blank lines.
            ("- > q\n\nz\n\nw", "- > q\nz\n\nw"),
            ("- > q\n\nz\n\n- y\n\nw", "- > q\nz\n\n- y\n\nw"),
        ] {
            assert_eq!(without_list_ends(text), read, "{text:?}");
        }
        for text in [
            "- x\n\n- y\n\nz",
            "> q\n\nz",
            "1.> q\n\nz",
            "- x\nq > r\n\nz",
        ] {
            assert_eq!(without_list_ends(text), text);
        }
    }

    #[test]
    fn readings_are_made_only_where_something_is_removed() {
        assert_eq!(joined_readings("![a] x [b](y)"), Ok(Vec::new()));
        assert_eq!(joined_readings("- x\n\n- y"), Ok(Vec::new()));
        assert_eq!(
            joined_readings("- > q\n\nz"),
            Ok(vec!["- > q\nz".to_string()])
        );
        assert_eq!(
            joined_readings("[l] : /u\n*[l] : t\nx"),
            Ok(vec!["[l] : /u\n\nx".to_string()])
        );
        assert_eq!(
            joined_readings("a\n[l]: /u\n\nb\n[l]"),
            Ok(vec![
                "a\nb\n[l]".to_string(),
                "a\n\nb\n[l]".to_string(),
                // The earlier reading: the line kept, the blank lines after
                // it removed.
                "a\n[l]: /u\nb\n[l]".to_string(),
            ])
        );
        // Readings are lowercased; the text's own case is not a reading.
        assert_eq!(
            joined_readings("A\n[L]: /U\nB\n[L]"),
            Ok(vec!["a\nb\n[l]".to_string(), "a\n\nb\n[l]".to_string()])
        );
    }
}
