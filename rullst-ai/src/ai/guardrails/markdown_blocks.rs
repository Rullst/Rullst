//! Readings of a text with the blank lines some renderers remove.
//!
//! Some renderers remove a link reference definition before reading
//! paragraphs, together with the blank lines after it, which joins the
//! paragraphs around it. Some write a list without the blank lines that end
//! it, so a block quote line inside the list runs on, lazily, into the
//! paragraph after the list. Both can put an image and a later target in one
//! paragraph that the text as written separates. [`joined_readings`] gives
//! the text with those lines removed; the bracket reader judges each reading
//! as well as the text.
//!
//! Renderers differ in which lines they take for a definition (a title in
//! single quotes, a destination on the next line, the indentation) and in
//! whether a whole line in quotes or parentheses after it is its title. A
//! reading that removes a line a renderer keeps could lose an image or a
//! target, and one that keeps a line a renderer removes could miss a join,
//! so three readings are made. Two remove each line that starts like a
//! definition (`[`, a label and `]:`, whatever follows), with the line
//! holding its destination when that is on the next line; one of them also
//! removes a title line after it, directly or after blank lines. The third
//! keeps every line and removes only the blank lines after a definition and
//! its title line. Each also removes the blank lines that end a list
//! holding a block quote line. Reading more text as joined only adds what
//! the bracket reader judges, as the text itself is judged too.

/// What a reading does with the lines that start like definitions.
#[derive(Clone, Copy, PartialEq)]
enum Definitions {
    /// Removed, with the blank lines after them.
    Removed,
    /// Removed with a title line after them, and the blank lines after
    /// those.
    RemovedWithTitles,
    /// Kept, with their title lines; only the blank lines after them are
    /// removed.
    Kept,
}

/// The readings of `text` with definitions and the blank lines that end a
/// list holding a block quote line removed, as [`Definitions`] describes.
/// Carriage returns are read as line breaks. Empty when nothing would be
/// removed.
pub(super) fn joined_readings(text: &str) -> Vec<String> {
    if !text.contains("]:") && !text.contains('>') {
        return Vec::new();
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let mut readings: Vec<String> = Vec::new();
    for definitions in [
        Definitions::Removed,
        Definitions::RemovedWithTitles,
        Definitions::Kept,
    ] {
        let (kept, removed) = without_definitions(&lines, definitions);
        let (kept, joined) = without_list_ends(&kept);
        if removed || joined {
            let reading = kept.join("\n");
            if !readings.contains(&reading) {
                readings.push(reading);
            }
        }
    }
    readings
}

/// A line of spaces and tabs only.
fn is_blank(line: &str) -> bool {
    line.chars()
        .all(|character| matches!(character, ' ' | '\t'))
}

/// Whether the line starts like a definition (a `[`, a label and `]:`
/// after optional spaces and tabs), and if so whether its destination is
/// on it.
fn definition(line: &str) -> Option<bool> {
    let rest = line.trim_start_matches([' ', '\t']).strip_prefix('[')?;
    let colon = rest.find("]:")?;
    Some(!rest[colon + 2..].trim().is_empty())
}

/// A whole line in double or single quotes or in parentheses, which can be
/// a definition's title.
fn is_title(line: &str) -> bool {
    let line = line.trim();
    line.starts_with(['"', '\'', '(']) && line.ends_with(['"', '\'', ')'])
}

/// `lines` with each definition handled as `definitions` says, and whether
/// any line was removed.
fn without_definitions<'a>(lines: &[&'a str], definitions: Definitions) -> (Vec<&'a str>, bool) {
    let mut kept = Vec::with_capacity(lines.len());
    let mut removed = false;
    let mut index = 0;
    while let Some(line) = lines.get(index) {
        let start = index;
        index += 1;
        let Some(destination) = definition(line) else {
            kept.push(*line);
            continue;
        };
        if !destination && lines.get(index).is_some_and(|next| !is_blank(next)) {
            index += 1;
        }
        let next = skip_blank(lines, index);
        if definitions != Definitions::Removed && lines.get(next).is_some_and(|line| is_title(line))
        {
            index = next + 1;
        }
        let end = skip_blank(lines, index);
        if definitions == Definitions::Kept {
            kept.extend(lines[start..index].iter().filter(|line| !is_blank(line)));
        }
        removed |= definitions != Definitions::Kept || end > index;
        index = end;
    }
    (kept, removed)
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
    let line = line.trim_start_matches([' ', '\t']);
    let rest = match line.strip_prefix(['*', '+', '-']) {
        Some(rest) => rest,
        None => {
            let digits = line.bytes().take_while(u8::is_ascii_digit).count();
            match line[digits..].strip_prefix('.') {
                Some(rest) if digits > 0 => rest,
                _ => return false,
            }
        }
    };
    rest.starts_with([' ', '\t'])
}

/// `lines` without the blank lines that end a list holding a line that
/// starts with `>`, and whether any were removed. A list runs from a list
/// item over blank lines that an indented line or another item follows; the
/// first other line after blank lines ends it.
fn without_list_ends<'a>(lines: &[&'a str]) -> (Vec<&'a str>, bool) {
    let mut kept = Vec::with_capacity(lines.len());
    let mut joined = false;
    let mut in_list = false;
    let mut quoted = false;
    let mut index = 0;
    while let Some(line) = lines.get(index) {
        if is_blank(line) {
            let next = skip_blank(lines, index);
            let ends_list = in_list
                && lines
                    .get(next)
                    .is_some_and(|next| !next.starts_with([' ', '\t']) && !is_list_item(next));
            if ends_list {
                in_list = false;
                if quoted {
                    joined = true;
                    index = next;
                    continue;
                }
            }
            kept.extend_from_slice(&lines[index..next]);
            index = next;
            continue;
        }
        if is_list_item(line) {
            quoted &= in_list;
            in_list = true;
        } else if in_list && line.trim_start_matches([' ', '\t']).starts_with('>') {
            quoted = true;
        }
        kept.push(*line);
        index += 1;
    }
    (kept, joined)
}
