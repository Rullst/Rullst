//! A model of markdown-js 0.5, written from its source apart from
//! `markdown_run_on.rs`, with the helpers of `run_on_renderer_models.rs`.

use super::run_on_renderer_models::{
    Blocks, definitions, is_space_or_tab, loads_evil, names_evil, paragraphs,
};
use std::collections::HashMap;

/// markdown-js: blocks split at blank lines and before `#`; each paragraph
/// read by its inline scanner, which takes the first special token and
/// gives the rest back when a construct does not match.
pub(super) fn markdown_js_shows_remote(text: &str) -> bool {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let (defined, text) = definitions(&text);
    let blocks = Blocks {
        blank: |line| line.chars().all(char::is_whitespace),
        starts: |line| line.starts_with('#'),
        // ^> opens a quote, and ^> ? is removed.
        opens_quote: |line| line.starts_with('>').then(|| markdown_js_unquote(line)),
        unquote: markdown_js_unquote,
    };
    paragraphs(&text, &blocks).iter().any(|paragraph| {
        let mut reader = MarkdownJs {
            text: paragraph,
            defined: &defined,
            evil: false,
        };
        let mut index = 0;
        while index < paragraph.len() {
            index = reader.element(index);
        }
        reader.evil
    })
}

struct MarkdownJs<'a> {
    text: &'a [char],
    defined: &'a HashMap<String, String>,
    evil: bool,
}

/// What JavaScript's `.` matches.
fn on_line(character: char) -> bool {
    !matches!(character, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

impl MarkdownJs<'_> {
    fn at(&self, index: usize) -> Option<char> {
        self.text.get(index).copied()
    }

    /// Reads the element at `index`, returning where the next starts.
    fn element(&mut self, index: usize) -> usize {
        let text = self.text;
        match text[index] {
            '\\' if self
                .at(index + 1)
                .is_some_and(|c| "\\`*_{}[]()#+.!-".contains(c)) =>
            {
                index + 2
            }
            '!' if self.at(index + 1) == Some('[') => self.image(index).unwrap_or(index + 2),
            '[' => self.link(index).unwrap_or(index + 1),
            '<' => self.autolink(index).unwrap_or(index + 1),
            ' ' if text[index..].starts_with(&[' ', ' ', '\n']) => index + 3,
            '`' => {
                let run = text[index..].iter().take_while(|c| **c == '`').count();
                // (`+)(([\s\S]*?)\1): any later run of that many backticks.
                (1..=run)
                    .rev()
                    .find_map(|ticks| {
                        (index + ticks..text.len())
                            .find(|close| {
                                text[*close..]
                                    .iter()
                                    .take(ticks)
                                    .filter(|c| **c == '`')
                                    .count()
                                    == ticks
                            })
                            .map(|close| close + ticks)
                    })
                    .unwrap_or(index + 1)
            }
            _ => index + 1,
        }
    }

    /// The label ends a `.*?` reaches from `start`, in order.
    fn label_ends(&self, start: usize) -> impl Iterator<Item = usize> + '_ {
        (start..self.text.len())
            .take_while(|index| on_line(self.text[*index]))
            .filter(|index| self.text[*index] == ']')
    }

    fn skip_space_or_tab(&self, mut at: usize) -> usize {
        while self.at(at).is_some_and(is_space_or_tab) {
            at += 1;
        }
        at
    }

    fn image(&mut self, start: usize) -> Option<usize> {
        let text = self.text;
        // ^!\[(.*?)\][ \t]*\([ \t]*([^")]*?)(?:[ \t]+(["'])(.*?)\3)?[ \t]*\)
        let inline = self.label_ends(start + 2).find_map(|end| {
            let open = self.skip_space_or_tab(end + 1);
            if self.at(open) != Some('(') {
                return None;
            }
            let from = self.skip_space_or_tab(open + 1);
            (from..=text.len())
                .take_while(|to| *to == from || !matches!(text[to - 1], '"' | ')'))
                .find_map(|to| {
                    let titled = (self.at(to).is_some_and(is_space_or_tab))
                        .then(|| self.skip_space_or_tab(to))
                        .filter(|quote| self.at(*quote).is_some_and(|c| matches!(c, '"' | '\'')))
                        .and_then(|quote| {
                            (quote + 1..text.len())
                                .take_while(|close| on_line(text[close - 1]) || *close == quote + 1)
                                .filter(|close| text[*close] == text[quote])
                                .find_map(|close| {
                                    let after = self.skip_space_or_tab(close + 1);
                                    (self.at(after) == Some(')')).then_some(after + 1)
                                })
                        });
                    let plain = || {
                        let after = self.skip_space_or_tab(to);
                        (self.at(after) == Some(')')).then_some(after + 1)
                    };
                    titled
                        .or_else(plain)
                        .map(|end| (end, names_evil(&text[from..to], false)))
                })
        });
        if let Some((end, evil)) = inline {
            self.evil |= evil;
            return Some(end);
        }
        // ^!\[(.*?)\][ \t]*\[(.*?)\]
        let reference = self.label_ends(start + 2).find_map(|end| {
            let open = self.skip_space_or_tab(end + 1);
            if self.at(open) != Some('[') {
                return None;
            }
            let close = self.label_ends(open + 1).next()?;
            let label: String = text[open + 1..close].iter().collect();
            Some((close + 1, label.to_lowercase()))
        });
        let (end, label) = reference?;
        self.evil |= self
            .defined
            .get(&label)
            .is_some_and(|d| loads_evil(d, false));
        Some(end)
    }

    /// `[`, the elements up to a `]`, then a destination, a label or
    /// nothing; `None` gives back all but the `[`.
    fn link(&mut self, start: usize) -> Option<usize> {
        let text = self.text;
        let mut index = start + 1;
        let mut plain = true;
        let mut elements = 0;
        while self.at(index)? != ']' {
            let next = self.element(index);
            plain &= next == index + 1
                && !"\\[<`*_}".contains(text[index])
                && !(text[index] == '!' && self.at(index + 1) == Some('['));
            elements += 1;
            index = next;
        }
        let after = index + 1;
        let open = (after..text.len()).find(|at| !text[*at].is_whitespace());
        if let Some(open) = open.filter(|open| text[*open] == '(') {
            // \([ \t]*([^"']*)(?:[ \t]+(["'])(.*?)\2)?[ \t]*\), then the
            // destination cut at the parenthesis that balances the first.
            let from = self.skip_space_or_tab(open + 1);
            let longest = (from..text.len())
                .take_while(|at| !matches!(text[*at], '"' | '\''))
                .count();
            let found = (from..=from + longest).rev().find_map(|to| {
                let titled = (self.at(to).is_some_and(is_space_or_tab))
                    .then(|| self.skip_space_or_tab(to))
                    .filter(|quote| self.at(*quote).is_some_and(|c| matches!(c, '"' | '\'')))
                    .and_then(|quote| {
                        (quote + 1..text.len())
                            .take_while(|close| *close == quote + 1 || on_line(text[close - 1]))
                            .filter(|close| text[*close] == text[quote])
                            .find_map(|close| {
                                let after = self.skip_space_or_tab(close + 1);
                                (self.at(after) == Some(')')).then_some(after + 1)
                            })
                    });
                let untitled = || {
                    let after = self.skip_space_or_tab(to);
                    (self.at(after) == Some(')')).then_some(after + 1)
                };
                titled
                    .map(|end| (end, to, true))
                    .or_else(|| untitled().map(|end| (end, to, false)))
            });
            if let Some((end, to, titled)) = found {
                if titled {
                    return Some(end);
                }
                // The text after the destination: white space and `)`.
                let tail = end - to;
                let mut depth = 1;
                for (at, character) in text.iter().enumerate().take(to).skip(from) {
                    match character {
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                return Some(at + tail);
                            }
                        }
                        _ => {}
                    }
                }
                return Some(end);
            }
        }
        if let Some(open) = open.filter(|open| text[*open] == '[')
            && let Some(close) = self.label_ends(open + 1).next()
        {
            return Some(close + 1);
        }
        (plain && elements > 0).then_some(after)
    }

    /// ^<(?:((https?|ftp|mailto):[^>]+)|(.*?@.*?\.[a-zA-Z]+))>
    fn autolink(&self, start: usize) -> Option<usize> {
        let text = self.text;
        let rest: String = text[start + 1..].iter().collect();
        let scheme = ["http:", "https:", "ftp:", "mailto:"]
            .iter()
            .find(|scheme| rest.starts_with(**scheme))?;
        let close = rest[scheme.len()..].find('>').filter(|close| *close > 0)?;
        Some(start + 1 + rest[..scheme.len() + close].chars().count() + 1)
    }
}

fn markdown_js_unquote(line: &str) -> &str {
    match line.strip_prefix('>') {
        Some(rest) => rest.strip_prefix(' ').unwrap_or(rest),
        None => line,
    }
}
