//! The attribute reading of the image check.
//!
//! Some Markdown renderers write a destination, label, title, table heading
//! or code language into an HTML attribute without escaping a `"` in it, so
//! text after that `"` becomes attributes of the image, link or code block
//! the renderer writes. Such an attribute can load a remote address, or run
//! a script, as soon as the output is shown. This reader refuses an
//! attribute of that kind where it follows a `"` inside one of those
//! constructs, whatever the element, and an embedded frame one renderer
//! writes for `&[…](…)` with a source that is not certainly local. Some
//! renderers also read a list of attributes in braces, `{name=value}` or
//! `{: name=value}`, after a construct or at the end of a block; one is
//! judged the same way wherever it stands.
//!
//! An attribute written that way whose value stays open takes in what the
//! renderer writes next, up to a quote anywhere in the text; what follows
//! that quote is then read as attributes too. So a text with such an open
//! value is refused when it holds an attribute that loads anywhere.
//!
//! Tags the text itself holds are not judged here (see `html_images.rs`),
//! so code that builds HTML is read only where it looks like a construct:
//! a label with a destination, reference or definition after it, the lines
//! a destination and title may stand on, the head of a table, and the line
//! that opens a code fence.

use super::html_images::{MAX_SWEPT_VALUE_BYTES, is_space, local_source, swept_value};
use super::markdown_decode::decode_html;

/// Line breaks a destination or title may stand behind its label.
const TAIL_LINES: usize = 3;

/// Most white space read between a label and what follows it.
const MAX_TARGET_GAP: usize = 64;

/// Bytes of values judged in one text, beyond twice its length. Values that
/// do not overlap stay under twice the length; a text that repeats
/// attributes inside the value of another could need far more, and is
/// refused.
const MAX_JUDGED_BYTES: usize = 65_536;

/// The attributes whose value is an address, or a list of them, that a
/// browser loads on its own.
const ADDRESS_NAMES: [&str; 5] = ["src", "srcset", "imagesrcset", "background", "poster"];

/// What a `style` value with a function holds when it could load something:
/// the name of a function that takes an address, or an escape or comment
/// that could hide one.
const STYLE_LOADS: [&str; 5] = ["url", "image", "src", "\\", "/*"];

/// Where the reader stands in the text.
#[derive(Default)]
struct Place {
    /// Unclosed `[` before it.
    depth: usize,
    /// One of those is `#[`, a tag that needs no destination.
    tag: bool,
    /// A `[` stands before it in its paragraph: a renderer can end that label
    /// at a later `]` than the first.
    bracket: bool,
    /// A `"` stands before it where a label may be.
    quoted: bool,
    /// An attribute that loads stands before it where a label may be.
    pending: bool,
    /// An attribute whose value stays open stands before it where a label
    /// may be.
    pending_open: bool,
    /// Line breaks left in which the last label's destination or title may
    /// follow.
    tail: usize,
    /// A `"` stands before it in a destination, title or table head.
    ended: bool,
    /// Its line is the head of a table.
    head: bool,
    /// Its line opens or closes a code fence.
    fence: bool,
    /// Its line may end with an attribute list after a space: a heading or
    /// the term or head above the next line's mark.
    titled: bool,
    /// It stands inside a `{…}` that may be an attribute list, on its line.
    braces: bool,
    /// Where the text of its line starts, after list and quote marks.
    content: usize,
    /// Commas in the open `&[` label, or `None` outside one.
    frame: Option<usize>,
}

impl Place {
    fn start_line(&mut self, start: usize, line: &str, next: &str) {
        self.tail = self.tail.saturating_sub(1);
        self.braces = false;
        if line.chars().all(|c| is_white(c) || c == '>') {
            // Only a label with an unclosed `[` goes on after a blank line.
            self.bracket = false;
            if self.depth == 0 {
                self.quoted = false;
                self.pending = false;
                self.pending_open = false;
            }
        }
        self.ended &= self.tail > 0;
        let next = next.trim_matches(|c| is_white(c) || c == '>');
        self.head = next.contains('-')
            && next.contains('|')
            && next
                .chars()
                .all(|c| is_white(c) || matches!(c, '-' | '|' | ':'));
        let content = line.trim_start_matches(|c: char| {
            matches!(c, ' ' | '\t' | '>' | '*' | '+' | '-' | '.') || c.is_ascii_digit()
        });
        self.content = start + line.len() - content.len();
        self.fence = ["```", "~~~", "\"\"\""]
            .iter()
            .any(|fence| content.starts_with(fence));
        self.titled =
            content.starts_with('#') || line.contains('|') || next.starts_with(['=', '-', ':']);
    }

    /// Whether an attribute list may open at the end of `before`: right
    /// after the mark that ends a construct, on a line of its own, or, with
    /// a `:` after the brace or in a heading, term or table, anywhere.
    fn opens_list(&self, before: &str, after: &str) -> bool {
        self.titled
            || after.starts_with(':')
            || before.len() <= self.content
            || before.ends_with([')', ']', '`', '*', '_', '>'])
    }
}

/// Whether a renderer could write an attribute from the lowercased `text`
/// that loads a remote address or runs a script without a click. Takes time
/// in proportion to the text. Carriage returns are read as line breaks.
pub(super) fn has_remote_attribute(text: &str) -> bool {
    if text.contains('\r') {
        reads_attribute(&text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        reads_attribute(text)
    }
}

/// [`has_remote_attribute`] for a text whose lines end at line feeds.
fn reads_attribute(text: &str) -> bool {
    let mut place = Place::default();
    // An attribute that loads, and one whose value stays open, wherever
    // they stand.
    let (mut loading, mut open) = (false, false);
    let mut budget = 2 * text.len() + MAX_JUDGED_BYTES;
    let mut start = 0;
    let mut lines = text.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        place.start_line(start, line, lines.peek().copied().unwrap_or_default());
        for (index, byte) in line.bytes().enumerate() {
            let at = start + index;
            match byte {
                b'[' => {
                    place.depth += 1;
                    place.bracket = true;
                    let before = &text[..at];
                    place.tag |= before.ends_with('#');
                    if before.ends_with('&') {
                        place.frame = Some(0);
                    }
                }
                b']' => {
                    place.depth = place.depth.saturating_sub(1);
                    let after = &text[at + 1..];
                    let frame = place.frame.take().is_some_and(|commas| commas > 1);
                    if place.tag && place.pending {
                        return true;
                    }
                    if place.tag || has_target(after) {
                        open |= place.pending_open;
                    }
                    place.tag &= place.depth > 0;
                    if has_target(after) {
                        if place.pending || (frame && loads_frame(after)) {
                            return true;
                        }
                        place.tail = TAIL_LINES;
                    }
                }
                b',' => place.frame = place.frame.map(|commas| commas + 1),
                b'"' => {
                    place.quoted |= place.depth > 0 || place.bracket;
                    place.ended |= place.tail > 0 || place.head;
                }
                b'{' => place.braces = place.opens_list(&text[..at], &text[at + 1..]),
                b'}' => place.braces = false,
                b'=' => {
                    let (before, after) = (&text[..at], &text[at + 1..]);
                    let within = place.ended || place.fence;
                    if stays_open(after) {
                        open |= within;
                        place.pending_open |= place.quoted;
                    }
                    if loads(attribute_name(before), after, &mut budget) {
                        // A list in braces has no white space around the `=`.
                        if within || (place.braces && !before.ends_with(is_white)) {
                            return true;
                        }
                        place.pending |= place.quoted;
                        loading = true;
                    }
                    if budget == 0 {
                        return true;
                    }
                }
                _ => {}
            }
        }
        start += line.len();
    }
    loading && open
}

/// Whether the value at the start of `after` (after its `=`) could stay open
/// where the construct ends: it opens with a `'`, or nothing stands before
/// the end, so the quote the renderer writes there opens it.
fn stays_open(after: &str) -> bool {
    let value = after.trim_start_matches([' ', '\t', '\u{b}', '\u{c}']);
    value.is_empty() || value.starts_with(['\'', ')', ']', '|', '>', '\n'])
}

/// Whether a destination, reference or definition may follow the `]` before
/// `after`.
fn has_target(after: &str) -> bool {
    let end = after
        .bytes()
        .take(MAX_TARGET_GAP)
        .take_while(|byte| is_space(*byte))
        .count();
    after[end..].starts_with(['(', '[', ':'])
}

/// Whether the `(…)` at the start of `after` is a frame's source that is
/// not certainly local.
fn loads_frame(after: &str) -> bool {
    after.strip_prefix('(').is_some_and(|source| {
        !swept_value(source, |byte| matches!(byte, b' ' | b')' | b'\n')).is_some_and(local_source)
    })
}

fn is_white(character: char) -> bool {
    u8::try_from(character).is_ok_and(is_space)
}

/// The attribute name that ends `before`, white space after it dropped. A
/// mark that opens a construct ends it too: the renderer may write what
/// follows the mark right after a quote.
fn attribute_name(before: &str) -> &str {
    let name = before.trim_end_matches(is_white);
    name.rsplit(|c: char| {
        is_white(c)
            || matches!(c, '"' | '\'' | '`' | '~' | '/' | '<' | '>' | '=')
            || matches!(c, '{' | '[' | '(' | '|' | ':')
    })
    .next()
    .unwrap_or_default()
}

/// Whether the attribute `name` with the value at the start of `rest`
/// (after its `=`) loads a remote address or runs a script. The bytes of the
/// value are taken from `budget`.
fn loads(name: &str, rest: &str, budget: &mut usize) -> bool {
    // Event names are letters; the shortest have five (`oncut`). `oneof` is
    // none, but common in code.
    let event = name != "oneof"
        && name
            .strip_prefix("on")
            .is_some_and(|event| event.len() > 2 && event.bytes().all(|b| b.is_ascii_lowercase()));
    if event || name == "srcdoc" {
        // `on…=>` ends the tag without a value, as a match arm in code does.
        return !rest.trim_start_matches(is_white).starts_with('>');
    }
    let is_style = name == "style";
    if !is_style && !ADDRESS_NAMES.contains(&name) {
        return false;
    }
    let rest = rest.trim_start_matches(is_white);
    let value = match rest.bytes().next() {
        Some(quote @ (b'"' | b'\'')) => swept_value(&rest[1..], |byte| byte == quote),
        _ => swept_value(rest, |byte| is_space(byte) || byte == b'>'),
    };
    *budget = budget.saturating_sub(value.map_or(MAX_SWEPT_VALUE_BYTES, str::len));
    let Some(value) = value else {
        return true;
    };
    // A name that takes one address: a value that opens with a brace, as an
    // expression in a template does, has no scheme and no authority.
    if value.starts_with('{') && !is_style && !name.ends_with("srcset") {
        return false;
    }
    if is_style {
        decode_html(value).is_none_or(|value| {
            value.contains('(') && STYLE_LOADS.iter().any(|part| value.contains(part))
        })
    } else {
        !local_source(value)
    }
}

#[cfg(test)]
#[path = "markdown_attributes_tests.rs"]
mod tests;
