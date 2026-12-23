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
//! - in braces, from the first `{` of a line to its last `}`, or up to the
//!   `}` that ends the list after `{:`, `{@`, a `{` right after a code span,
//!   label, target or address in `<…>` and one that starts a paragraph;
//! - in a paragraph that holds an address with a code span right after it,
//!   anywhere after that address;
//! - on the line that opens a code fence or a directive, on a directive's
//!   option (`:name: value`), on the line above a row of dashes (the head of
//!   a table), and in a `#[…]` tag after a `"`.
//!
//! It leaves out the code that `markdown_code.rs` names, and judges each name
//! and value as `markdown_attribute_values.rs` says.
//!
//! A value there can also stay open and take in what the renderer writes
//! next, up to a quote anywhere in the text; what follows that quote is then
//! read as attributes too. So a text with an open value in a construct is
//! refused when it holds an attribute that loads anywhere, in code too.
//!
//! The image directives of some renderers and the embedded frame one of them
//! writes for `&[…](…)` are refused with a source that is not certainly
//! local.
//!
//! Quote marks (`>`) and white space at the start of a line are dropped
//! first, as renderers do. A tag the text itself holds is judged here only
//! where it stands near a construct (see `html_images.rs` for image tags).

use super::html_images::{is_space, local_source, swept_value};
use super::markdown_attribute_values::{Attribute, is_white, loads_style};
use super::markdown_code::without_plain_code;
use super::markdown_decode::{decoded_output, decoded_output_with};

/// How many times the bytes of a text may be read as values, for the values
/// that overlap: one attribute inside the value of another. A text that
/// passes it is refused. That takes eight attributes that load a local
/// source inside the value of each other, over the whole text.
pub(super) const MAX_VALUE_READS: usize = 8;

/// Bytes of values read in any text.
pub(super) const MIN_VALUE_BYTES: usize = 65_536;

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
    /// Inside a list in braces that may go on over lines: which of its `"`,
    /// `'` and `%` (the marks of a comment) stand open.
    list: Option<[bool; 3]>,
    /// A `{` or a target stands before, and whether a quote does after it: a
    /// `=>` there may be more than an arrow.
    quoted: Option<bool>,
    /// Inside a `#[` tag, and whether a `"` stands before in it.
    tag: Option<bool>,
    /// The depth of the open `&[` label, and the commas in it.
    frame: Option<(usize, usize)>,
}

/// Whether a renderer could write an attribute from the lowercased `text`
/// that loads a remote address or runs a script without a click. Each byte
/// is read a bounded number of times. Carriage returns are read as line
/// breaks that end no paragraph, because one renderer reads them as spaces.
///
/// One renderer drops backslashes and decodes decimal references in what it
/// writes, so the text is also read that way. What it decodes is text by
/// then: it opens or ends no line, label, list or code.
pub(super) fn has_remote_attribute(text: &str) -> bool {
    let text = text.replace("\r\n", "\n").replace('\r', "\n>");
    let outside = without_plain_code(&text);
    let as_text = |character| match character {
        '\n' => ' ',
        '[' | ']' | '{' | '}' | '`' => '!',
        _ => character,
    };
    reads_attribute(&outside, || text.clone())
        || decoded_output_with(&outside, as_text).is_some_and(|outside| {
            reads_attribute(&outside.to_lowercase(), || {
                decoded_output(&text).unwrap_or_default().to_lowercase()
            })
        })
}

/// [`has_remote_attribute`] for the text `outside` code. A value that stays
/// open there takes in what follows it, code too, so an attribute anywhere
/// in the `whole` text counts then.
fn reads_attribute(outside: &str, whole: impl Fn() -> String) -> bool {
    match read_lines(&line_contents(outside)) {
        Reading::Loads => true,
        Reading::Open => {
            let whole = line_contents(&whole());
            let mut budget = value_budget(&whole);
            whole.match_indices('=').any(|(at, _)| {
                let attribute = attribute(&whole, at, false, false);
                attribute.loads(attribute.stays_open(), &mut budget) || budget == 0
            })
        }
        Reading::Clear => false,
    }
}

/// What the lines outside code hold.
enum Reading {
    /// No attribute that loads in a construct.
    Clear,
    /// None either, but one in a construct with a value that stays open.
    Open,
    /// One that loads.
    Loads,
}

fn value_budget(text: &str) -> usize {
    MAX_VALUE_READS * text.len() + MIN_VALUE_BYTES
}

/// What stands around the `=` that is at `at` in `text`.
fn attribute(text: &str, at: usize, list: bool, apart: bool) -> Attribute<'_> {
    Attribute {
        before: text[..at].trim_end_matches(is_white),
        after: &text[at + 1..],
        list,
        apart,
    }
}

fn line_contents(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').map(line_content).collect();
    lines.join("\n")
}

/// `line` without the quote marks and white space it starts with. A line of
/// those only becomes one mark: only an empty line ends a paragraph for every
/// renderer.
pub(super) fn line_content(line: &str) -> &str {
    let is_mark = |c| is_white(c) || c == '>';
    let mut content = line.trim_start_matches(is_mark);
    // A renderer reads `>!` as a quote mark of its own.
    if line[..line.len() - content.len()].ends_with('>') {
        content = content.trim_start_matches('!').trim_start_matches(is_mark);
    }
    if content.is_empty() && !line.is_empty() {
        ">"
    } else {
        content
    }
}

/// Reads a text of [`line_content`] lines.
fn read_lines(text: &str) -> Reading {
    let mut paragraph = Paragraph::default();
    let mut word = Word::default();
    let mut open = false;
    let mut budget = value_budget(text);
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
            return Reading::Loads;
        }
        let carries = line.contains('=')
            && (block.is_some()
                || option.is_some()
                || lines.peek().is_some_and(|next| is_divider(next)));
        // A paragraph that is a list may hold it over lines.
        if line.starts_with('{') && matches!(before, "" | "\n" | ">\n") {
            paragraph.list.get_or_insert_default();
        }
        before = line;
        let braces = line.find('{').unwrap_or(line.len())..line.rfind('}').unwrap_or_default();
        for (index, byte) in line.bytes().enumerate() {
            let at = start + index;
            match byte {
                b'{' => {
                    paragraph.quoted.get_or_insert(false);
                }
                b'"' | b'\'' => paragraph.quoted = paragraph.quoted.map(|_| true),
                _ => {}
            }
            if let Some(marks) = &mut paragraph.list
                && let Some(mark) = b"\"'%".iter().position(|mark| *mark == byte)
            {
                marks[mark] ^= true;
            }
            match byte {
                b'[' => {
                    paragraph.depth += 1;
                    paragraph.label = true;
                    if text[..at].ends_with('#') {
                        paragraph.tag.get_or_insert(false);
                    } else if text[..at].ends_with('&') {
                        paragraph.frame = Some((paragraph.depth, 0));
                    }
                }
                b']' => {
                    paragraph.depth = paragraph.depth.saturating_sub(1);
                    paragraph.tag = None;
                    let after = &text[at + 1..];
                    // A link in the label may stand before its end.
                    if paragraph.frame.is_some_and(|(_, commas)| commas > 1) && loads_frame(after) {
                        return Reading::Loads;
                    }
                    paragraph.frame = paragraph
                        .frame
                        .filter(|(depth, _)| *depth <= paragraph.depth);
                    let target = after.trim_start_matches(is_white);
                    if target.starts_with(['(', '[', ':']) {
                        paragraph.linked = true;
                        paragraph.quoted.get_or_insert(false);
                        paragraph.target = text.len() - target.len();
                    }
                }
                // Some renderers read a code span that follows an address
                // directly, or a quote after a backslash, as part of it.
                b'`' | b'"'
                    if word.is_address() && (byte == b'`' || text[..at].ends_with('\\')) =>
                {
                    paragraph.label = true;
                    paragraph.linked = true;
                }
                b',' => {
                    paragraph.frame = paragraph.frame.map(|(depth, commas)| (depth, commas + 1))
                }
                b'"' => paragraph.tag = paragraph.tag.map(|_| true),
                b'{' if opens_list(&text[..at], &text[at + 1..], paragraph.linked, &word) => {
                    paragraph.list.get_or_insert_default();
                }
                b'}' if !text[..at].ends_with('\\') => {
                    paragraph.list = paragraph.list.filter(|marks| marks.contains(&true));
                }
                b'=' => {
                    let list = paragraph.list.is_some() || braces.contains(&index);
                    let written = carries || paragraph.tag == Some(true);
                    let within = written || list;
                    let attribute = attribute(text, at, list, list || carries);
                    // A `=>` in braces is an arrow, unless a quote before it
                    // ends the value a renderer writes a label or target to.
                    let arrow = list && !written && attribute.after.starts_with('>');
                    let quoted = arrow && paragraph.quoted == Some(true);
                    let stays_open = !arrow && attribute.stays_open();
                    let loads = attribute.loads(stays_open, &mut budget);
                    if (loads && within) || budget == 0 {
                        return Reading::Loads;
                    }
                    open |= stays_open && within;
                    paragraph.loads |= loads && paragraph.label;
                    paragraph.open |= (stays_open || quoted) && paragraph.label;
                }
                _ => {}
            }
            word.read(&text.as_bytes()[..at], byte);
        }
        if paragraph.linked {
            if paragraph.loads {
                return Reading::Loads;
            }
            open |= paragraph.open;
        }
        start += line.len();
    }
    if open { Reading::Open } else { Reading::Clear }
}

/// What follows the mark on a `line` that opens a code fence or a directive,
/// after any list marks.
pub(super) fn opened_block(line: &str) -> Option<&str> {
    let content = after_marks(line);
    BLOCKS.iter().find_map(|mark| content.strip_prefix(mark))
}

/// `line` after the white space, quote marks and list marks it starts with.
pub(super) fn after_marks(line: &str) -> &str {
    let is_mark = |c| is_white(c) || matches!(c, '>' | '*' | '+' | '-');
    let mut content = line;
    loop {
        let marked = content.trim_start_matches(is_mark);
        let quoted = content[..content.len() - marked.len()].ends_with('>');
        content = marked;
        // A list number and its mark, unless it is the first of two dots, or
        // the mark of a definition.
        let number = content.trim_start_matches(|c: char| c.is_ascii_digit());
        content = match number.strip_prefix([')', '.', ':']) {
            Some(rest) if rest.starts_with(is_white) => rest,
            _ => match content.strip_prefix('!') {
                Some(rest) if quoted => rest,
                _ => return content,
            },
        };
    }
}

/// Whether `line` is a row of dashes, such as the one below a table's head.
/// One renderer reads any line whose first cell holds only dashes or `=`
/// so.
pub(super) fn is_divider(line: &str) -> bool {
    let is_rule = |c| is_white(c) || matches!(c, '-' | '|' | ':');
    if line.contains('-') && line.chars().all(is_rule) {
        return true;
    }
    let cell = line.strip_prefix('|').unwrap_or(line);
    cell.split_once('|').is_some_and(|(cell, _)| {
        cell.contains(['-', '=']) && cell.chars().all(|c| is_rule(c) || c == '=')
    })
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
pub(super) fn option_value(line: &str) -> Option<&str> {
    let (name, value) = line.strip_prefix(':')?.split_once(':')?;
    let is_name = !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    is_name.then_some(value)
}

/// What stands since the last white space or backtick. It is kept from byte to
/// byte, so that no mark makes the reader go back over the text.
#[derive(Default)]
pub(super) struct Word {
    /// It holds a `<`.
    angle: bool,
    /// It holds a `:` or an `@`.
    mark: bool,
    /// It holds `://` or `www.`.
    address: bool,
}

impl Word {
    pub(super) fn of(text: &str) -> Self {
        let end = text.rsplit(|c| is_white(c) || c == '`').next();
        let end = end.unwrap_or_default();
        let mut word = Self::default();
        for (at, byte) in end.bytes().enumerate() {
            word.read(&end.as_bytes()[..at], byte);
        }
        word
    }

    fn read(&mut self, before: &[u8], byte: u8) {
        match byte {
            b'`' => *self = Self::default(),
            b'<' => self.angle = true,
            b':' | b'@' => self.mark = true,
            b'/' => self.address |= before.ends_with(b":/"),
            b'.' => self.address |= before.ends_with(b"www"),
            _ if is_space(byte) => *self = Self::default(),
            _ => {}
        }
    }

    /// Whether an address could end here.
    pub(super) fn is_address(&self) -> bool {
        self.address || (self.angle && self.mark)
    }
}

/// Whether the `{` between `before` and `after` opens a list that may go on
/// over lines wherever it stands: right after a code span, a label, a target
/// in a `linked` paragraph, or an address in `<…>` that ends the `word`.
fn opens_list(before: &str, after: &str, linked: bool, word: &Word) -> bool {
    after.starts_with([':', '@'])
        || before.ends_with(['`', ']'])
        || (linked && before.ends_with(')'))
        || (before.ends_with('>') && word.is_address())
}

/// Whether the `(…)` at the start of `after` is a frame's source that is
/// not certainly local. One that holds a bracket is not.
fn loads_frame(after: &str) -> bool {
    after.strip_prefix('(').is_some_and(|source| {
        let value = swept_value(source, |byte| {
            matches!(byte, b' ' | b')' | b'\n' | b'[' | b']')
        });
        value.is_none_or(|value| {
            source[value.len()..].starts_with(['[', ']']) || !local_source(value)
        })
    })
}

#[cfg(test)]
#[path = "markdown_attributes_tests.rs"]
mod tests;
