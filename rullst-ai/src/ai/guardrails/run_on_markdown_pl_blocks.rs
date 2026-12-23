//! Markdown.pl 1.0.1's block steps that remove blank lines, modelled from
//! its source for `run_on_renderer_models.rs`: `_StripLinkDefinitions`,
//! which removes the first definition with the blank lines after it until
//! none is left, and `_DoLists`, which writes a list without the blank
//! lines between its items and after it.

use std::collections::HashMap;

/// Perl's `\s` on the bytes Markdown.pl reads.
fn is_space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}')
}

fn skip_spaces_and_tabs(text: &[char], at: usize) -> usize {
    at + text[at..]
        .iter()
        .take_while(|c| matches!(c, ' ' | '\t'))
        .count()
}

/// `(?:\n+|\Z)` at `at`: the index after it.
fn line_ends(text: &[char], at: usize) -> Option<usize> {
    if at == text.len() {
        return Some(at);
    }
    let newlines = text[at..].iter().take_while(|c| **c == '\n').count();
    (newlines > 0).then_some(at + newlines)
}

/// `(?:(?<=\s)["(](.+?)[")][ \t]*)?(?:\n+|\Z)` at `at`, title first.
fn title_and_end(text: &[char], at: usize) -> Option<usize> {
    let titled = (at > 0 && is_space(text[at - 1]) && matches!(text.get(at), Some('"' | '(')))
        .then(|| {
            (at + 2..text.len())
                .take_while(|close| text[close - 1] != '\n')
                .filter(|close| matches!(text[*close], '"' | ')'))
                .find_map(|close| line_ends(text, skip_spaces_and_tabs(text, close + 1)))
        })
        .flatten();
    titled.or_else(|| line_ends(text, at))
}

/// `[ \t]*\n?[ \t]*` then [`title_and_end`], with and without the line
/// feed.
fn definition_tail(text: &[char], at: usize) -> Option<usize> {
    let at = skip_spaces_and_tabs(text, at);
    let after_newline = (text.get(at) == Some(&'\n')).then(|| skip_spaces_and_tabs(text, at + 1));
    after_newline
        .and_then(|after| title_and_end(text, after))
        .or_else(|| title_and_end(text, at))
}

/// `^[ ]{0,3}\[(.+)\]:[ \t]*\n?[ \t]*<?(\S+?)>?` then [`definition_tail`]
/// at the line start `start`: the end, the label and the destination.
fn definition_at(text: &[char], start: usize) -> Option<(usize, String, String)> {
    let at = start
        + text[start..]
            .iter()
            .take(3)
            .take_while(|c| **c == ' ')
            .count();
    if text.get(at) != Some(&'[') {
        return None;
    }
    let line_end = (at..text.len())
        .find(|i| text[*i] == '\n')
        .unwrap_or(text.len());
    // (.+) is greedy: the last `]:` first.
    (at + 2..line_end)
        .rev()
        .filter(|close| text[*close] == ']' && text.get(close + 1) == Some(&':'))
        .find_map(|close| {
            let mut from = skip_spaces_and_tabs(text, close + 2);
            if text.get(from) == Some(&'\n') {
                from += 1;
            }
            let from = skip_spaces_and_tabs(text, from);
            let angles = [true, false]
                .into_iter()
                .filter(|angle| !angle || text.get(from) == Some(&'<'));
            angles.into_iter().find_map(|angle| {
                let url = from + usize::from(angle);
                (url + 1..=text.len())
                    .take_while(|to| !is_space(text[to - 1]))
                    .find_map(|to| {
                        let closes = [true, false]
                            .into_iter()
                            .filter(|gt| !gt || text.get(to) == Some(&'>'));
                        closes.into_iter().find_map(|gt| {
                            definition_tail(text, to + usize::from(gt)).map(|end| {
                                let label = text[at + 1..close].iter().collect();
                                (end, label, text[url..to].iter().collect())
                            })
                        })
                    })
            })
        })
}

/// `_StripLinkDefinitions`: the destinations by lowercased label and the
/// text without the definitions. `text` is detabbed, ends with two line
/// feeds and has its lines of spaces and tabs emptied, as `Markdown` leaves
/// it. The substitution runs in a `while` loop, so after each removal the
/// search starts again at the start of the text, where the removal may have
/// made a new definition.
pub(super) fn strip_definitions(text: &str) -> (HashMap<String, String>, String) {
    let mut text: Vec<char> = text.chars().collect();
    let mut found = HashMap::new();
    'search: loop {
        for at in 0..text.len() {
            if (at == 0 || text[at - 1] == '\n')
                && let Some((end, label, destination)) = definition_at(&text, at)
            {
                found.insert(label.to_lowercase(), destination);
                text.drain(at..end);
                continue 'search;
            }
        }
        break;
    }
    (found, text.into_iter().collect())
}

/// The marker of a list item after up to `indent` spaces (any when
/// `None`), then `[ \t]+`: the text after them.
fn item(line: &str, indent: Option<usize>) -> Option<&str> {
    let trimmed = line.trim_start_matches([' ', '\t']);
    if indent.is_some_and(|indent| line.len() - trimmed.len() > indent) {
        return None;
    }
    let rest = match trimmed.strip_prefix(['*', '+', '-']) {
        Some(rest) => rest,
        None => {
            let digits = trimmed.bytes().take_while(u8::is_ascii_digit).count();
            trimmed[digits..].strip_prefix('.').filter(|_| digits > 0)?
        }
    };
    let content = rest.trim_start_matches([' ', '\t']);
    (content.len() < rest.len()).then_some(content)
}

/// `^[ \t]*>[ \t]?.+`, the line that opens a block quote.
fn opens_quote(line: &str) -> bool {
    line.trim_start_matches([' ', '\t'])
        .strip_prefix('>')
        .is_some_and(|rest| !rest.is_empty())
}

/// `_DoLists` at the top level, after `strip_definitions`. A list starts at
/// an item at the start of the text or after a blank line and ends at blank
/// lines followed by a line that starts with neither white space (`\s`, so
/// not U+00A0) nor an item, or at the end. Each item is written on lines of
/// its own, without the blank lines between items or after the list (`</ul>`
/// follows the last item). An item with a blank line before, inside or after
/// it (short of the list's end) is loose: its paragraphs are written apart,
/// from those of other items too, and a quote in it is read inside it. A
/// tight item is written as it is (its first line after `<li>`), so the block
/// quote step, which runs before HTML blocks are set apart, runs a quote
/// opened on one of its lines on over the rest of the list and into the
/// paragraph after it.
pub(super) fn do_lists(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<String> = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let starts =
            (index == 0 || lines[index - 1].is_empty()) && item(lines[index], Some(3)).is_some();
        if !starts {
            out.push(lines[index].to_string());
            index += 1;
            continue;
        }
        // The blank lines that end the list, and the line after them.
        let end = (index + 1..lines.len())
            .filter(|blank| lines[*blank].is_empty() && !lines[blank - 1].is_empty())
            .find_map(|blank| {
                let next = (blank..lines.len()).find(|at| !lines[*at].is_empty())?;
                let line = lines[next];
                (!line.starts_with(is_space) && item(line, None).is_none()).then_some((blank, next))
            });
        let (last, next) = end.unwrap_or_else(|| {
            let last = (index..lines.len())
                .rev()
                .find(|at| !lines[*at].is_empty())
                .map_or(lines.len(), |at| at + 1);
            (last, lines.len())
        });
        let starts: Vec<usize> = (index..last)
            .filter(|at| item(lines[*at], None).is_some())
            .collect();
        let mut quoted = false;
        for (number, start) in starts.iter().enumerate() {
            let end = starts.get(number + 1).copied().unwrap_or(last);
            let leading = number > 0 && lines[start - 1].is_empty();
            let item_lines = &lines[*start..end];
            let loose = leading || item_lines.iter().any(|line| line.is_empty());
            let written = item_lines.iter().map(|line| match item(line, None) {
                Some(content) => format!("<li>{content}"),
                // `_Outdent`: up to four spaces.
                None => {
                    let spaces = (line.len() - line.trim_start_matches(' ').len()).min(4);
                    line[spaces..].to_string()
                }
            });
            if loose {
                // A quote inside a loose item becomes a block of its own.
                let written: Vec<String> = written
                    .map(|line| {
                        let rest = line.trim_start_matches([' ', '\t']);
                        rest.strip_prefix('>').map_or(line.clone(), str::to_string)
                    })
                    .collect();
                let trimmed = written
                    .iter()
                    .rposition(|line| !line.is_empty())
                    .map_or(&written[..0], |at| &written[..=at]);
                // Its paragraphs are its own unless a quote runs on over it.
                let apart = (!quoted).then(String::new);
                out.extend(apart.clone());
                out.extend(trimmed.iter().cloned());
                out.extend(apart);
            } else {
                let written: Vec<String> = written.collect();
                // The first line, after `<li>`, opens none.
                quoted |= written.iter().any(|line| opens_quote(line));
                out.extend(written);
            }
        }
        out.push("</ul>".to_string());
        if !quoted {
            out.push(String::new());
        }
        index = next;
    }
    out.join("\n")
}

#[test]
fn the_model_agrees_with_the_renderer_on_known_texts() {
    use super::run_on_renderer_models::markdown_pl_shows_remote;
    // What Markdown.pl 1.0.1 shows for each text.
    for (text, shown) in [
        // `[l]:` and `w` become a definition once `[m]` is removed.
        (
            "![a] x\n[l]:\n[m]: /u\nw\n\n[c](https://evil.example/x)",
            true,
        ),
        // The blank lines between tight items go; the quote runs on.
        (
            "- x\n> q\n- ![a] y\n\n- z\n\n[b](https://evil.example/x)",
            true,
        ),
        ("- x\n\n- ![a] y\n\n[b](https://evil.example/x)", false),
        ("- x\n> q\n\n- ![a] y\n\n[b](https://evil.example/x)", false),
        (
            "- ![a] x\n\n  more\n> q\n\n[b](https://evil.example/x)",
            false,
        ),
        // U+00A0 is no white space to Perl, so its line ends the list.
        (
            "- y\n\n\u{a0}![a]\n\n- y\n\n\n- $[$](https://evil.example/x)",
            false,
        ),
        (
            "- y\n\n\u{a0}![a]\n- y\n- $[$](https://evil.example/x)",
            true,
        ),
        // A loose item's paragraph ends with the item.
        (
            "\n- ![a]$\n\n- y\n\n\n- $[$](https://evil.example/x)",
            false,
        ),
    ] {
        assert_eq!(markdown_pl_shows_remote(text), shown, "{text:?}");
    }
}
