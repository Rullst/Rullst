//! Models of the two renderers known to let an image's label run on within
//! a paragraph: Markdown.pl 1.0.1 and markdown-js 0.5. They are written from
//! those renderers' source, apart from `markdown_run_on.rs`, and say whether
//! the renderer shows an image that loads from `evil.example`. This file
//! holds Markdown.pl and what both share; `run_on_markdown_js_model.rs`
//! holds markdown-js.
//!
//! Each models the inline grammar that decides images: code spans, backslash
//! escapes, reference and inline images, and in markdown-js the links and
//! autolinks it reads first. Of the block grammar each models paragraphs,
//! block quotes and link reference definitions (in Markdown.pl removed with
//! the blank lines after them, and its lists written without the blank
//! lines that end them, in `run_on_markdown_pl_blocks.rs`); other blocks
//! are read as paragraph text.

use super::run_on_markdown_pl_blocks::{do_lists, strip_definitions};
use std::collections::HashMap;

/// The definitions of `text` by lowercased label, and the text without
/// their lines (markdown-js keeps the blank lines around them).
pub(super) fn definitions(text: &str) -> (HashMap<String, String>, String) {
    let mut found = HashMap::new();
    let mut rest = Vec::new();
    for line in text.split('\n') {
        let definition = line
            .strip_prefix('[')
            .and_then(|line| line.split_once("]:"))
            .and_then(|(label, destination)| {
                let destination = destination.split_whitespace().next()?;
                Some((label.to_lowercase(), destination.to_string()))
            });
        match definition {
            Some((label, destination)) if !label.is_empty() => {
                found.insert(label, destination);
            }
            _ => rest.push(line),
        }
    }
    (found, rest.join("\n"))
}

/// How a renderer splits text into paragraphs.
pub(super) struct Blocks {
    /// A line that ends a paragraph and belongs to none.
    pub(super) blank: fn(&str) -> bool,
    /// A line that starts a new paragraph.
    pub(super) starts: fn(&str) -> bool,
    /// The rest of a line that opens a block quote, after its marker.
    pub(super) opens_quote: fn(&str) -> Option<&str>,
    /// A line inside a block quote without its marker, if it has one.
    pub(super) unquote: fn(&str) -> &str,
}

/// The paragraphs of `text`, each joined from its lines. A block quote
/// starts a paragraph and runs to a blank line; inside it the markers are
/// removed before blank lines are found.
pub(super) fn paragraphs(text: &str, blocks: &Blocks) -> Vec<Vec<char>> {
    let mut found = Vec::new();
    let mut current: Vec<&str> = Vec::new();
    let mut quoted = false;
    let mut end = |current: &mut Vec<&str>| {
        if !current.is_empty() {
            found.push(current.join("\n").chars().collect::<Vec<char>>());
            current.clear();
        }
    };
    for line in text.split('\n') {
        if (blocks.blank)(line) {
            end(&mut current);
            quoted = false;
            continue;
        }
        let line = if quoted {
            (blocks.unquote)(line)
        } else if let Some(rest) = (blocks.opens_quote)(line) {
            end(&mut current);
            quoted = true;
            rest
        } else {
            line
        };
        if (blocks.blank)(line) || (blocks.starts)(line) {
            end(&mut current);
        }
        if !(blocks.blank)(line) {
            current.push(line);
        }
    }
    end(&mut current);
    found
}

/// Whether a browser loads the source `characters` from `evil.example`: it
/// decodes `&#47;` (when the renderer writes `&` as it is, as Markdown.pl
/// does and markdown-js does not), drops tabs and line breaks, trims spaces
/// and controls and reads backslashes as slashes.
pub(super) fn names_evil(characters: &[char], entities: bool) -> bool {
    loads_evil(&characters.iter().collect::<String>(), entities)
}

pub(super) fn loads_evil(source: &str, entities: bool) -> bool {
    let source = if entities {
        source.replace("&#47;", "/")
    } else {
        source.to_string()
    };
    let source = source
        .replace(['\t', '\n', '\r'], "")
        .replace('\\', "/")
        .to_lowercase();
    let source = source.trim_matches(|c: char| c <= ' ');
    let source = source.strip_prefix('<').unwrap_or(source);
    ["https://evil.", "http://evil.", "//evil."]
        .iter()
        .any(|prefix| source.starts_with(prefix))
}

/// Markdown.pl's `_Detab`: each tab becomes spaces up to the next multiple
/// of four bytes on its line.
fn detab(text: &str) -> String {
    let mut out = String::new();
    let mut column = 0;
    for character in text.chars() {
        match character {
            '\t' => {
                let width = 4 - column % 4;
                out.extend(std::iter::repeat_n(' ', width));
                column += width;
            }
            '\n' => {
                out.push('\n');
                column = 0;
            }
            other => {
                out.push(other);
                column += other.len_utf8();
            }
        }
    }
    out
}

/// Perl's `\s` on the bytes Markdown.pl reads.
fn is_perl_space(character: char) -> bool {
    matches!(character, ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}')
}

pub(super) fn is_space_or_tab(character: char) -> bool {
    matches!(character, ' ' | '\t')
}

/// Markdown.pl: `_DoCodeSpans`, then backslash escapes, then `_DoImages`
/// (reference images, then inline images) on each paragraph.
pub(super) fn markdown_pl_shows_remote(text: &str) -> bool {
    let text = detab(&text.replace("\r\n", "\n").replace('\r', "\n"));
    // `Markdown` adds two line feeds and empties lines of spaces and tabs
    // before the block steps.
    let text = format!("{text}\n\n")
        .split('\n')
        .map(|line| {
            if line.chars().all(is_space_or_tab) {
                ""
            } else {
                line
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let (defined, text) = strip_definitions(&text);
    let text = do_lists(&text);
    let blocks = Blocks {
        blank: |line| line.chars().all(is_space_or_tab),
        starts: |_| false,
        // ^[ \t]*>[ \t]?.+ opens a quote; ^[ \t]*>[ \t]? is removed.
        opens_quote: |line| {
            let rest = markdown_pl_unquote(line);
            (rest.len() < line.len() && !rest.is_empty()).then_some(rest)
        },
        unquote: markdown_pl_unquote,
    };
    paragraphs(&text, &blocks)
        .iter()
        .any(|paragraph| markdown_pl_paragraph(paragraph, &defined))
}

fn markdown_pl_unquote(line: &str) -> &str {
    let rest = line.trim_start_matches([' ', '\t']);
    match rest.strip_prefix('>') {
        Some(rest) => rest.strip_prefix([' ', '\t']).unwrap_or(rest),
        None => line,
    }
}

fn markdown_pl_paragraph(original: &[char], defined: &HashMap<String, String>) -> bool {
    // Hashed spans and escapes become this placeholder.
    const HASH: char = '\u{1}';
    let mut text = original.to_vec();
    let length = text.len();
    let run = |text: &[char], at: usize| text[at..].iter().take_while(|c| **c == '`').count();
    // (`+)(.+?)(?<!`)\1(?!`), leftmost first.
    let mut index = 0;
    while index < length {
        if text[index] != '`' {
            index += 1;
            continue;
        }
        let close = (1..=run(&text, index)).rev().find_map(|ticks| {
            (index + ticks + 1..length)
                .find(|close| run(&text, *close) == ticks && text[close - 1] != '`')
                .map(|close| close + ticks)
        });
        match close {
            Some(end) => {
                // `_EncodeCode` keeps the white space of the code.
                text[index..end]
                    .iter_mut()
                    .filter(|c| !c.is_whitespace())
                    .for_each(|c| *c = HASH);
                index = end;
            }
            None => index += 1,
        }
    }
    // Backslash escapes, outside tags (`<` and a letter, `/`, `!` or `$`, up
    // to the next `>` with no `<` before it).
    let mut index = 0;
    while index + 1 < length {
        if text[index] == '<'
            && (text[index + 1].is_ascii_alphabetic() || "/!$".contains(text[index + 1]))
            && let Some(close) = (index + 1..length)
                .take_while(|at| text[*at] != '<')
                .find(|at| text[*at] == '>')
        {
            index = close + 1;
            continue;
        }
        if text[index] == '\\' && "\\`*_{}[]()>#+-.!".contains(text[index + 1]) {
            text[index] = HASH;
            text[index + 1] = HASH;
            index += 2;
        } else {
            index += 1;
        }
    }
    // !\[(.*?)\][ ]?(?:\n[ ]*)?\[(.*?)\]
    let reference = |text: &[char], start: usize| {
        (start + 2..length)
            .filter(|end| text[*end] == ']')
            .find_map(|end| {
                let mut at = end + 1;
                if text.get(at) == Some(&' ') {
                    at += 1;
                }
                if text.get(at) == Some(&'\n') {
                    at += 1;
                    while text.get(at) == Some(&' ') {
                        at += 1;
                    }
                }
                if text.get(at) != Some(&'[') {
                    return None;
                }
                let close = (at + 1..length).find(|close| text[*close] == ']')?;
                let label = if close == at + 1 {
                    &original[start + 2..end]
                } else {
                    &original[at + 1..close]
                };
                let label: String = label.iter().collect::<String>().replace('\n', " ");
                Some((close + 1, defined.get(&label.to_lowercase())))
            })
    };
    let mut index = 0;
    while index + 1 < length {
        if text[index] == '!'
            && text[index + 1] == '['
            && let Some((end, destination)) = reference(&text, index)
        {
            if let Some(destination) = destination {
                if loads_evil(destination, true) {
                    return true;
                }
                text[index..end].iter_mut().for_each(|c| *c = HASH);
            }
            index = end;
            continue;
        }
        index += 1;
    }
    // !\[(.*?)\]\([ \t]*<?(\S+?)>?[ \t]*((['"])(.*?)\4[ \t]*)?\)
    let inline = |text: &[char], start: usize| {
        (start + 2..length)
            .filter(|end| text[*end] == ']' && text.get(end + 1) == Some(&'('))
            .find_map(|end| {
                let mut at = end + 2;
                while text.get(at).copied().is_some_and(is_space_or_tab) {
                    at += 1;
                }
                let opens = [true, false]
                    .into_iter()
                    .filter(|angle| !angle || text.get(at) == Some(&'<'));
                opens.into_iter().find_map(|angle| {
                    let from = at + usize::from(angle);
                    (from + 1..=length)
                        .take_while(|to| !is_perl_space(text[to - 1]))
                        .find_map(|to| {
                            let tails = [true, false]
                                .into_iter()
                                .filter(|gt| !gt || text.get(to) == Some(&'>'));
                            tails.into_iter().find_map(|gt| {
                                closes_destination(text, to + usize::from(gt))
                                    .map(|end| (end, names_evil(&original[from..to], true)))
                            })
                        })
                })
            })
    };
    let mut index = 0;
    while index + 1 < length {
        if text[index] == '!'
            && text[index + 1] == '['
            && let Some((end, evil)) = inline(&text, index)
        {
            if evil {
                return true;
            }
            index = end;
            continue;
        }
        index += 1;
    }
    false
}

/// `[ \t]*((['"])(.*?)\2[ \t]*)?\)` at `at`: the index after the `)`.
fn closes_destination(text: &[char], at: usize) -> Option<usize> {
    let mut at = at;
    while text.get(at).copied().is_some_and(is_space_or_tab) {
        at += 1;
    }
    if let Some(quote) = text.get(at).filter(|c| matches!(c, '"' | '\'')) {
        let titled = (at + 1..text.len())
            .filter(|close| text[*close] == *quote)
            .find_map(|close| {
                let mut after = close + 1;
                while text.get(after).copied().is_some_and(is_space_or_tab) {
                    after += 1;
                }
                (text.get(after) == Some(&')')).then_some(after + 1)
            });
        if titled.is_some() {
            return titled;
        }
    }
    (text.get(at) == Some(&')')).then_some(at + 1)
}
