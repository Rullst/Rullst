//! The readings of earlier releases, kept beside the renderers' own steps
//! (`markdown_definitions.rs`) for `markdown_blocks.rs`: approximate, but
//! they remove lines in ways those steps do not, such as a definition at
//! any indentation.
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
//! holding a block quote line.

use super::definitions::is_blank;
use super::{is_list_item, skip_blank};

/// The readings of `text` with definitions and the blank lines that end a
/// list holding a block quote line removed, as the module describes.
/// Carriage returns are read as line breaks. Empty when nothing would be
/// removed.
pub(super) fn line_readings(text: &str) -> Vec<String> {
    if !text.contains("]:") && !text.contains('>') {
        return Vec::new();
    }
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').collect();
    let mut readings: Vec<String> = Vec::new();
    // Definitions removed without and with their title lines, then kept.
    for (titles, keep) in [(false, false), (true, false), (true, true)] {
        let (kept, removed) = without_definitions(&lines, titles, keep);
        let (kept, joined) = without_quoted_list_ends(&kept);
        if removed || joined {
            let reading = kept.join("\n");
            if !readings.contains(&reading) {
                readings.push(reading);
            }
        }
    }
    readings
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

/// `lines` without the blank lines after each definition, and without the
/// definition (with the line holding its destination when that is on the
/// next line) unless `keep` is set; a title line after it, directly or
/// after blank lines, counts as part of it when `titles` is set. Whether
/// the text had a definition.
fn without_definitions<'a>(lines: &[&'a str], titles: bool, keep: bool) -> (Vec<&'a str>, bool) {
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
        if titles && lines.get(next).is_some_and(|line| is_title(line)) {
            index = next + 1;
        }
        let end = skip_blank(lines, index);
        if keep {
            kept.extend(lines[start..index].iter().filter(|line| !is_blank(line)));
        }
        removed = true;
        index = end;
    }
    (kept, removed)
}

/// `lines` without the blank lines that end a list holding a line that
/// starts with `>`, and whether any were removed. A list runs from a list
/// item over blank lines that an indented line or another item follows; the
/// first other line after blank lines ends it.
fn without_quoted_list_ends<'a>(lines: &[&'a str]) -> (Vec<&'a str>, bool) {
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

#[cfg(test)]
mod tests {
    use super::line_readings;

    #[test]
    fn a_quote_line_is_enough_for_a_reading_without_a_definition() {
        assert_eq!(line_readings("- a\n> b\n\nc"), ["- a\n> b\nc"]);
        assert!(line_readings("- a\n\nc").is_empty());
    }

    #[test]
    fn a_destination_on_the_next_line_goes_with_its_definition() {
        assert_eq!(
            line_readings("[a]:\nhttps://x.test\n\nb"),
            ["b", "[a]:\nhttps://x.test\nb"]
        );
    }
}
