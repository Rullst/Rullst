//! The attribute reading of the image check.
//!
//! Some Markdown renderers write a destination, label, title, table heading
//! or code language into an HTML attribute without escaping it, or leave the
//! tag they write open, so text of the construct, or after it, becomes
//! attributes of the image, link or code block. Others read a list of
//! attributes in braces. Such an attribute can load a remote address, or run
//! a script, as soon as the output is shown.
//!
//! This reader does not follow any renderer's steps. It refuses an attribute
//! of that kind wherever it stands near a construct that could carry it:
//!
//! - in a paragraph that holds a label with a destination, reference or
//!   definition, anywhere after the paragraph's first `[`;
//! - in braces, from the first `{` of a line to its last `}`, or, after `{:`
//!   and in a paragraph that starts with a `{`, up to the next `}`;
//! - in a paragraph that holds an address with a code span right after it,
//!   anywhere after that address;
//! - on the line that opens a code fence or a directive, on a directive's
//!   option (`:name: value`), on the line above a row of dashes (the head of
//!   a table), and in a `#[…]` tag after a `"`.
//!
//! A value there can also stay open and take in what the renderer writes
//! next, up to a quote anywhere in the text; what follows that quote is then
//! read as attributes too. So a text with an open value in a construct is
//! refused when it holds an attribute that loads anywhere.
//!
//! The image directives of some renderers and the embedded frame one of them
//! writes for `&[…](…)` are refused with a source that is not certainly
//! local.
//!
//! Quote marks (`>`) and white space at the start of a line are dropped
//! first, as renderers do. A tag the text itself holds is judged here only
//! where it stands near a construct (see `html_images.rs` for image tags).

use super::html_images::{MAX_SWEPT_VALUE_BYTES, is_space, local_source, swept_value};
use super::markdown_decode::decode_html;

/// Bytes of values judged in one text, beyond twice its length. Values that
/// do not overlap stay under twice the length; a text that repeats
/// attributes inside the value of another could need far more, and is
/// refused.
const MAX_JUDGED_BYTES: usize = 65_536;

/// What a `style` value with a function holds when it could load something:
/// the name of a function that takes an address, or an escape or comment
/// that could hide one.
const STYLE_LOADS: [&str; 5] = ["url", "image", "src", "\\", "/*"];

/// Longest name read as an attribute's where a list may join it from parts;
/// the longest event name browsers know has 34.
const MAX_NAME_BYTES: usize = 48;

/// Starts of the names that a script library on the page reads as code or
/// as a request.
const LIBRARY_PREFIXES: [&str; 9] = [
    "@", ":", "x-", "hx-", "data-hx-", "v-", "ng-", "sse-", "ws-",
];

/// Marks that open a code fence or a directive.
const BLOCKS: [&str; 5] = ["```", "~~~", "\"\"\"", ":::", ".."];

/// What the reader has seen of the paragraph it stands in. A label that no
/// `]` closes carries it over a blank line.
#[derive(Default)]
struct Paragraph {
    /// Unclosed `[`.
    depth: usize,
    /// A `[`, or an address with a code span right after it, stands before.
    label: bool,
    /// A label with a target, or such an address, stands before.
    linked: bool,
    /// Where the last target starts.
    target: usize,
    /// An attribute that loads stands after a `[`.
    loads: bool,
    /// An attribute whose value stays open stands after a `[`.
    open: bool,
    /// Inside a list in braces that may go on over lines.
    list: bool,
    /// Inside a `#[` tag, and whether a `"` stands before in it.
    tag: Option<bool>,
    /// Commas in the open `&[` label.
    frame: Option<usize>,
}

/// Whether a renderer could write an attribute from the lowercased `text`
/// that loads a remote address or runs a script without a click. Takes time
/// in proportion to the text. Carriage returns are read as line breaks.
pub(super) fn has_remote_attribute(text: &str) -> bool {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let lines: Vec<&str> = text.split('\n').map(line_content).collect();
    reads_attribute(&lines.join("\n"))
}

/// `line` without the quote marks and white space it starts with. A line of
/// those only becomes one mark: only an empty line ends a paragraph for every
/// renderer.
fn line_content(line: &str) -> &str {
    let content = line.trim_start_matches(|c| is_white(c) || c == '>');
    if content.is_empty() && !line.is_empty() {
        ">"
    } else {
        content
    }
}

/// [`has_remote_attribute`] for a text of [`line_content`] lines.
fn reads_attribute(text: &str) -> bool {
    let mut paragraph = Paragraph::default();
    // An attribute that loads anywhere, and one in a construct whose value
    // stays open.
    let (mut loading, mut open) = (false, false);
    let mut budget = 2 * text.len() + MAX_JUDGED_BYTES;
    let (mut start, mut before) = (0, "");
    let mut lines = text.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        if paragraph.depth == 0 && line == "\n" {
            // A target may stand after blank lines.
            let linked = (start..).contains(&paragraph.target);
            paragraph = Paragraph {
                label: linked,
                linked,
                target: paragraph.target,
                ..Paragraph::default()
            };
        }
        let (block, option) = (opened_block(line), option_value(line));
        if block.is_some_and(loads_directive) || option.is_some_and(loads_style) {
            return true;
        }
        let carries = block.is_some()
            || option.is_some()
            || lines.peek().is_some_and(|next| is_divider(next));
        // A paragraph that is a list may hold it over lines.
        paragraph.list |= line.starts_with('{') && matches!(before, "" | "\n" | ">\n");
        before = line;
        let braces = line.find('{').unwrap_or(line.len())..line.rfind('}').unwrap_or_default();
        for (index, byte) in line.bytes().enumerate() {
            let at = start + index;
            match byte {
                b'[' => {
                    paragraph.depth += 1;
                    paragraph.label = true;
                    if text[..at].ends_with('#') {
                        paragraph.tag.get_or_insert(false);
                    } else if text[..at].ends_with('&') {
                        paragraph.frame = Some(0);
                    }
                }
                b']' => {
                    paragraph.depth = paragraph.depth.saturating_sub(1);
                    paragraph.tag = None;
                    let after = &text[at + 1..];
                    if paragraph.frame.take().is_some_and(|commas| commas > 1) && loads_frame(after)
                    {
                        return true;
                    }
                    let target = after.trim_start_matches(is_white);
                    if target.starts_with(['(', '[', ':']) {
                        paragraph.linked = true;
                        paragraph.target = text.len() - target.len();
                    }
                }
                b'`' if in_address(&text[..at]) => {
                    paragraph.label = true;
                    paragraph.linked = true;
                }
                b',' => paragraph.frame = paragraph.frame.map(|commas| commas + 1),
                b'"' => paragraph.tag = paragraph.tag.map(|_| true),
                b'{' if text[at + 1..].starts_with(':') => paragraph.list = true,
                b'}' => paragraph.list = false,
                b'=' => {
                    let list = paragraph.list || braces.contains(&index);
                    let within = carries || list || paragraph.tag == Some(true);
                    let attribute = Attribute {
                        before: text[..at].trim_end_matches(is_white),
                        after: &text[at + 1..],
                        list,
                        apart: list || carries,
                    };
                    let stays_open = attribute.stays_open();
                    let loads = attribute.loads(stays_open, &mut budget);
                    if (loads && within) || budget == 0 {
                        return true;
                    }
                    loading |= loads;
                    open |= stays_open && within;
                    paragraph.loads |= loads && paragraph.label;
                    paragraph.open |= stays_open && paragraph.label;
                }
                _ => {}
            }
        }
        if paragraph.linked {
            if paragraph.loads {
                return true;
            }
            open |= paragraph.open;
        }
        start += line.len();
    }
    loading && open
}

/// What follows the mark on a `line` that opens a code fence or a directive,
/// after any list marks.
fn opened_block(line: &str) -> Option<&str> {
    let content = line.trim_start_matches(|c: char| {
        is_white(c) || matches!(c, '>' | '*' | '+' | '-') || c.is_ascii_digit()
    });
    let content = content.strip_prefix([')', '.']).map_or(content, |rest| {
        // A list number's mark, unless it is the first of the two dots.
        if rest.starts_with(is_white) {
            rest.trim_start_matches(is_white)
        } else {
            content
        }
    });
    BLOCKS.iter().find_map(|mark| content.strip_prefix(mark))
}

/// Whether `line` is a row of dashes, such as the one below a table's head.
fn is_divider(line: &str) -> bool {
    line.contains('-')
        && line
            .chars()
            .all(|c| is_white(c) || matches!(c, '-' | '|' | ':'))
}

/// Whether the `block` that [`opened_block`] gives is an image or figure
/// directive (`.. image:: source`, or `{image} source` after a fence) with a
/// source that is not certainly local.
fn loads_directive(block: &str) -> bool {
    let name = block.trim_start_matches(|c| is_white(c) || matches!(c, '`' | '~' | ':' | '{'));
    ["image", "figure"].iter().any(|directive| {
        name.strip_prefix(directive)
            .and_then(|rest| rest.strip_prefix("::").or_else(|| rest.strip_prefix('}')))
            .is_some_and(|source| !local_source(source.trim()))
    })
}

/// The value of a directive's option on a `line` such as `:name: value`. A
/// renderer can write it into a class or a `style`.
fn option_value(line: &str) -> Option<&str> {
    let (name, value) = line.strip_prefix(':')?.split_once(':')?;
    let is_name = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    is_name.then_some(value)
}

/// Whether an address could end `before`: some renderers read a code span
/// that follows one directly as part of its link.
fn in_address(before: &str) -> bool {
    let end = before.rsplit(|c| is_white(c) || c == '`').next();
    end.is_some_and(|end| {
        end.contains("://") || end.contains("www.") || (end.contains('<') && end.contains(':'))
    })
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

/// What stands around an `=`.
struct Attribute<'t> {
    /// The text before it, without white space at the end.
    before: &'t str,
    /// The text after it.
    after: &'t str,
    /// It stands in a list in braces.
    list: bool,
    /// A name can start after any mark there, not only after white space or
    /// a mark that ends a value.
    apart: bool,
}

impl<'t> Attribute<'t> {
    /// The end of the text before the `=` for which `part` holds.
    fn name(&self, part: impl Fn(char) -> bool) -> &'t str {
        let before = self.before;
        before.rsplit(|c| !part(c)).next().unwrap_or_default()
    }

    /// Whether the value could stay open where the construct ends: it opens
    /// with a `'`, or nothing stands before the end, so the quote the
    /// renderer writes there opens it.
    fn stays_open(&self) -> bool {
        let value = self.after.trim_start_matches([' ', '\t', '\u{b}', '\u{c}']);
        value.is_empty() || value.starts_with(['\'', ')', ']', '|', '>', '\n'])
    }

    /// Whether the attribute loads a remote address or runs a script, or,
    /// when its value `stays_open`, could with what follows it. The bytes of
    /// the value are taken from `budget`.
    fn loads(&self, stays_open: bool, budget: &mut usize) -> bool {
        let written =
            self.name(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '@'));
        let name = self
            .name(|c| c.is_ascii_alphanumeric() || (!self.apart && matches!(c, '-' | '_' | '.')))
            .trim_start_matches(|c: char| !c.is_ascii_alphabetic());
        let first = self
            .before
            .strip_suffix(written)
            .is_some_and(|before| before.ends_with('{'));
        self.is_library_name(written, first)
            || self.loads_as(Loads::by_name(name), stays_open, false, budget)
            || (self.list && self.loads_joined(stays_open, budget))
    }

    /// [`Self::loads`] for a list whose reader drops marks inside a name.
    fn loads_joined(&self, stays_open: bool, budget: &mut usize) -> bool {
        let marks = |c| is_white(c) || matches!(c, '"' | '\'' | '/' | '>');
        // What stands after the brace or the last `=`.
        let start = self.before.rfind(['=', '{']).map_or(0, |mark| mark + 1);
        let key = &self.before[start..];
        if !key.contains(marks) {
            return false;
        }
        // Where a name can start, after each white space or at the brace, and
        // the `"` before it.
        let mut joined = String::with_capacity(key.len());
        let mut starts = Vec::new();
        if self.before[..start].ends_with('{') {
            starts.push((0, 0));
        }
        let mut quotes = 0;
        for character in key.chars() {
            quotes += usize::from(character == '"');
            if is_white(character) {
                // A space ends a name unless it stands in quotes.
                if character == ' ' && quotes == 0 {
                    starts.clear();
                }
                starts.push((joined.len(), quotes));
            } else if !marks(character) {
                joined.push(character);
            }
        }
        starts.dedup();
        starts.into_iter().any(|(start, before)| {
            let name = joined.get(start..).unwrap_or_default();
            // The `:` a list may start with is not part of the name.
            let plain = name.trim_start_matches(':');
            let loads = if plain.len() > MAX_NAME_BYTES {
                None
            } else {
                Loads::by_name(plain)
            };
            self.is_library_name(name, start == 0)
                || self.loads_as(loads, stays_open, quotes > before, budget)
        })
    }

    /// Whether an attribute that `loads` does. A `"` in its name makes it
    /// `unclear` which braces of its value are quoted.
    fn loads_as(
        &self,
        loads: Option<Loads>,
        stays_open: bool,
        unclear: bool,
        budget: &mut usize,
    ) -> bool {
        let loads = match loads {
            None => return false,
            Some(Loads::ListAddress) if !self.list => return false,
            Some(Loads::Script) => return true,
            // A quote may still end the value before anything loads, but
            // what it takes in is not known here.
            Some(_) if stays_open => return true,
            Some(loads) => loads,
        };
        let judge = |value: &str| match loads {
            Loads::Style => loads_style(value),
            Loads::Addresses => !local_source(value),
            _ => !local_source(value) && !is_code(value),
        };
        let rest = self.after.trim_start_matches(is_white);
        let value = match rest.bytes().next() {
            Some(quote @ (b'"' | b'\'')) => swept_value(&rest[1..], |byte| byte == quote),
            _ => swept_value(rest, |byte| is_space(byte) || byte == b'>'),
        };
        *budget = budget.saturating_sub(value.map_or(MAX_SWEPT_VALUE_BYTES, str::len));
        if value.is_none_or(judge) {
            return true;
        }
        if !self.list {
            return false;
        }
        // A reader of lists may drop the quotes, and read a value that takes
        // several words and lines, and a brace in them.
        let Some(value) = list_value(rest, unclear) else {
            return true;
        };
        *budget = budget.saturating_sub(value.len());
        let value = value.replace(['"', '\''], "");
        match loads {
            Loads::Style | Loads::Addresses => judge(&value),
            _ => value.split_whitespace().next().is_some_and(judge),
        }
    }

    /// Whether a script library on the page reads the attribute `name`, which
    /// may be the `first` of a list.
    fn is_library_name(&self, name: &str, first: bool) -> bool {
        if name == "_" {
            return self.after.starts_with(['"', '\'']);
        }
        // A list may start with a `:` that is not part of the name. A library
        // that takes it for one reads the value as code, which words are not.
        if first && name.starts_with(':') {
            let (value, end) = match self.after.strip_prefix('"') {
                Some(value) => (swept_value(value, |byte| byte == b'"'), 2),
                None => (
                    swept_value(self.after, |byte| matches!(byte, b' ' | b'}')),
                    0,
                ),
            };
            let is_word = |c: char| c.is_ascii_alphanumeric() || " '-_%".contains(c);
            if value.is_some_and(|value| {
                let rest = self.after.get(value.len() + end..).unwrap_or_default();
                value.chars().all(is_word) && rest.starts_with([' ', '}'])
            }) {
                return false;
            }
        }
        !name.starts_with("::")
            && LIBRARY_PREFIXES
                .iter()
                .any(|prefix| name.len() > prefix.len() && name.starts_with(prefix))
    }
}

/// What an attribute does by its name.
#[derive(Clone, Copy)]
enum Loads {
    /// It runs its value.
    Script,
    /// It reads its value as CSS.
    Style,
    /// It loads the addresses of its value.
    Addresses,
    /// It loads its value.
    Address,
    /// It loads its value where a renderer writes an image from a list.
    ListAddress,
}

impl Loads {
    fn by_name(name: &str) -> Option<Self> {
        match name {
            "srcdoc" => Some(Self::Script),
            "style" => Some(Self::Style),
            "srcset" | "imagesrcset" => Some(Self::Addresses),
            "src" | "background" | "poster" => Some(Self::Address),
            "href" => Some(Self::ListAddress),
            // Event names are letters; the shortest have five (`oncut`).
            // `oneof` is none, but common in code.
            "oneof" => None,
            _ => name
                .strip_prefix("on")
                .filter(|event| event.len() > 2 && event.bytes().all(|b| b.is_ascii_lowercase()))
                .map(|_| Self::Script),
        }
    }
}

/// `rest` up to a `}` that no `"` before it quotes, or to the end of the
/// paragraph; `None` when that is more than [`MAX_SWEPT_VALUE_BYTES`] away.
/// Where it is `unclear` which braces are quoted, none ends it.
fn list_value(rest: &str, unclear: bool) -> Option<&str> {
    let mut quoted = false;
    let mut before = b' ';
    swept_value(rest, |byte| {
        quoted ^= byte == b'"' && before != b'\\';
        let ends = (byte == b'}' && !quoted && !unclear) || (byte == b'\n' && before == b'\n');
        before = byte;
        ends
    })
}

fn loads_style(value: &str) -> bool {
    decode_html(value).is_none_or(|value| {
        value.contains('(') && STYLE_LOADS.iter().any(|part| value.contains(part))
    })
}

/// Whether one address could only be code: an expression in braces, or a
/// path such as `file::open`. A browser reads neither as an address with an
/// authority.
fn is_code(value: &str) -> bool {
    value.starts_with('{')
        || value
            .split_once("::")
            .is_some_and(|(head, _)| head.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
}

#[cfg(test)]
#[path = "markdown_attributes_tests.rs"]
mod tests;
