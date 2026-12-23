//! Which parts of a text renderers show as code, for the attribute reading
//! of the image check.
//!
//! An attribute in code is text. Two forms are left out of that reading, and
//! only of it:
//!
//! - a plain fence: a line of three or more backticks and an ordinary
//!   language name at the left margin, outside every construct below and
//!   every HTML block, up to the next backticks as many, which stand on a
//!   line of their own;
//! - a code span on one line with no bracket in it, outside an open label,
//!   target, definition, list in braces or tag.
//!
//! Where renderers may differ in what a backtick is (in a target, a tag or
//! an address, over a line end, a `|` or a `](`), the rest of its paragraph
//! is judged as text, as is everything else that may be code. A renderer that
//! knows no code fences reads what stands in one as Markdown.

use super::html_images::is_space;
use super::markdown_attribute_values::is_white;
use super::markdown_attributes::{
    Word, after_marks, is_divider, line_content, opened_block, option_value,
};

/// The mark of the one kind of fence every renderer reads as code or leaves
/// in backticks.
const FENCE: &str = "```";

/// The mark that opens and ends a formula, in which a fence mark or a backtick
/// is text.
const MATH: &str = "$$";

/// Starts of the lines that open an HTML block an empty line does not end.
const RAW_BLOCKS: [&str; 6] = ["<!", "<?", "<pre", "<script", "<style", "<textarea"];

/// What the scan has open where it stands. An empty line ends all of it but
/// the labels and the HTML block.
#[derive(Default)]
struct Open {
    /// Unclosed `[`.
    labels: usize,
    /// A line started with a tag. One renderer reads an HTML block from it to
    /// its end tag, over empty lines, and text after that on the same line.
    html: bool,
    /// The last mark was a `]`, white space aside.
    label_ended: bool,
    /// Unclosed `(` of a label's target.
    targets: usize,
    /// Unclosed `{`.
    braces: usize,
    /// A `<` with no `>` after it.
    tag: bool,
    /// The quote open in a target or a tag.
    quote: Option<u8>,
    /// The paragraph holds a definition, whose title may go on.
    definition: bool,
    /// Renderers may differ in which backticks of the paragraph are a pair.
    unclear: bool,
    /// A line of the paragraph starts with a tag or a `:`, which may open an
    /// HTML block or a definition that takes in the lines after it.
    holds_lines: bool,
    /// The line holds a `[`, in code too, with no `](` after it, or a line
    /// before it one with no `]`. Some renderers read a label from it to the
    /// next `](`.
    bracket: bool,
}

impl Open {
    /// Whether code here is outside every construct.
    fn is_clear(&self) -> bool {
        self.labels + self.targets + self.braces == 0
            && !(self.tag || self.definition || self.unclear)
    }

    /// Takes in the byte at the start of `rest`, `escaped` by a backslash or
    /// not.
    fn read(&mut self, rest: &[u8], escaped: bool) {
        let Some(byte) = rest.first() else { return };
        let label_ended = self.label_ended;
        self.label_ended = *byte == b']' || (label_ended && is_space(*byte));
        self.bracket = *byte == b'[' || (self.bracket && !rest.starts_with(b"]("));
        let ends = !escaped && self.quote.is_none();
        match byte {
            b'[' => self.labels += 1,
            b']' => {
                self.labels = self.labels.saturating_sub(1);
                self.definition |= rest.starts_with(b"]:");
            }
            b'(' if self.targets > 0 || label_ended => self.targets += 1,
            b')' if ends => self.targets = self.targets.saturating_sub(1),
            b'{' => self.braces += 1,
            b'}' if !escaped => self.braces = self.braces.saturating_sub(1),
            b'<' => {
                self.tag = true;
                self.unclear |= rest.starts_with(b"<!") || rest.starts_with(b"<?");
            }
            b'>' if ends => self.tag = false,
            b'$' => self.unclear |= rest.starts_with(MATH.as_bytes()),
            b'"' | b'\'' if self.quote == Some(*byte) => self.quote = None,
            b'"' | b'\'' if ends && (self.tag || self.targets > 0) => self.quote = Some(*byte),
            _ => {}
        }
    }
}

/// `text` without the content of plain fences and of simple code spans;
/// their backticks stay.
pub(super) fn without_plain_code(text: &str) -> String {
    let mut outside = String::with_capacity(text.len());
    let mut open = Open::default();
    let mut fence = Fence::Closed;
    let mut start = 0;
    // Where the last line of a plain fence starts.
    let mut closing = None;
    // Where the paragraph ends, and its last `](` starts.
    let (mut end, mut last_target) = (0, 0);
    for line in text.split_inclusive('\n') {
        let at = start;
        start += line.len();
        if closing.is_some_and(|closing| at < closing) {
            continue;
        }
        if closing.take().is_some() {
            outside.push_str(line);
            continue;
        }
        let certain = open.is_clear() && !open.holds_lines;
        if certain
            && fence == Fence::Closed
            && let Some(code) = plain_fence(&text[at..])
        {
            outside.push_str(line);
            closing = Some(start + code.len());
            continue;
        }
        if line == "\n" {
            open = Open {
                labels: open.labels,
                html: open.html,
                label_ended: open.label_ended,
                ..Open::default()
            };
            outside.push_str(line);
            continue;
        }
        if at >= end {
            let paragraph = text[at..].split("\n\n").next().unwrap_or_default();
            end = at + paragraph.len();
            last_target = at + paragraph.rfind("](").unwrap_or_default();
        }
        fence = fence.after(line, certain);
        open.holds_lines |= after_marks(line).starts_with('<')
            || line.trim_start_matches(is_white).starts_with(':');
        open.html |= opens_html(after_marks(line));
        let judged = line.contains('`') && writes_attributes(line, &text[start..]);
        let last_target = last_target.saturating_sub(at);
        push_line(&mut outside, line, &mut open, judged, last_target);
    }
    outside
}

/// Whether a renderer writes what `line`, before `next`, holds into an
/// attribute.
fn writes_attributes(line: &str, next: &str) -> bool {
    let content = line_content(line);
    opened_block(content).is_some()
        || option_value(content).is_some()
        || is_divider(line_content(next.split('\n').next().unwrap_or_default()))
}

/// Which fence that is not plain stands open.
#[derive(Clone, Copy, PartialEq)]
enum Fence<'t> {
    Closed,
    /// The part of its opening line before its mark, the mark, and whether a
    /// line that is not empty stands after it. Some renderers read on where the
    /// next mark comes before one.
    Open(&'t str, &'t str, bool),
    /// Renderers may differ in where the last one started or ended, so a mark
    /// further on may open or end one.
    Unclear,
}

impl<'t> Fence<'t> {
    /// The fence open after `line`, which every renderer reads as a line of
    /// its own if `certain`.
    fn after(self, line: &'t str, certain: bool) -> Self {
        let content = after_marks(line);
        if opens_raw_block(content) {
            return Self::Unclear;
        }
        let is_math = content.trim_end_matches(is_white) == MATH;
        if !is_math && self.meets_formula(content) {
            return Self::Unclear;
        }
        let info = if is_math {
            &content[MATH.len()..]
        } else {
            content.trim_start_matches(['`', '~'])
        };
        let before = &line[..line.len() - content.len()];
        let mark = &content[..content.len() - info.len()];
        if mark.len() < FENCE.len() && !is_math {
            return match self {
                Self::Open(before, mark, _) => Self::Open(before, mark, true),
                _ => self,
            };
        }
        match self {
            Self::Closed if certain && (is_math || is_name(info)) => {
                Self::Open(before, mark, false)
            }
            Self::Open(_, _, true) if self == Self::Open(before, mark, true) && is_end(info) => {
                Self::Closed
            }
            _ => Self::Unclear,
        }
    }

    /// Whether the `content` of a line, which holds more than the mark of a
    /// formula, may open or end one that takes in other lines.
    fn meets_formula(self, content: &str) -> bool {
        let is_open = matches!(self, Self::Open(_, MATH, _));
        let is_whole = content.trim_end().ends_with(MATH) && content.matches(MATH).count() == 2;
        content.contains(MATH) && (is_open || (content.starts_with(MATH) && !is_whole))
    }
}

/// Whether the `content` of a line opens an HTML block that may go on over
/// empty lines. A comment that ends with its line does not.
fn opens_raw_block(content: &str) -> bool {
    opens_html(content) && RAW_BLOCKS.iter().any(|start| content.starts_with(start))
}

/// Whether the `content` of a line starts with a tag, or with a comment that
/// goes on after the line.
fn opens_html(content: &str) -> bool {
    let is_whole = content
        .strip_prefix("<!--")
        .is_some_and(|comment| comment.trim_end().ends_with("-->"));
    !is_whole && content.starts_with('<')
}

/// Whether every renderer that knows fences reads the `info` after a mark as
/// the name of a language, or it is empty.
fn is_name(info: &str) -> bool {
    let is_part = |c: char| c.is_ascii_alphanumeric() || "+#-_.".contains(c);
    info.strip_suffix('\n').unwrap_or(info).chars().all(is_part)
}

/// Whether `rest`, behind a mark, lets it close a fence for every renderer. A
/// form feed does not.
fn is_end(rest: &str) -> bool {
    rest.chars().all(|c| matches!(c, ' ' | '\t' | '\n'))
}

/// The code of the plain fence `text` starts with.
fn plain_fence(text: &str) -> Option<&str> {
    let info = text.strip_prefix(FENCE)?.trim_start_matches('`');
    let mark = &text[..text.len() - info.len()];
    let (name, body) = info.split_once('\n')?;
    let code = &body[..body.find(FENCE)?];
    let end = body[code.len()..].strip_prefix(mark)?.split('\n').next()?;
    let closes = code.ends_with('\n') && is_end(end);
    (is_name(name) && closes && !quotes_target(code)).then_some(code)
}

/// Whether `code` holds a label with a target that has a quote and a `=` in
/// it. Renderers that know no code fences, or read quote marks first, write
/// a link or an image from it.
fn quotes_target(code: &str) -> bool {
    code.split("](").skip(1).any(|after| {
        let target = after.split([')', '\n']).next().unwrap_or_default();
        target.contains(['"', '\'']) && target.contains('=')
    })
}

/// Adds `line` to `outside`, without the content of its simple code spans
/// unless it is `judged` whole. The last `](` of its paragraph stands at
/// `last_target`, counted from its start.
fn push_line(outside: &mut String, line: &str, open: &mut Open, judged: bool, last_target: usize) {
    let bytes = line.as_bytes();
    let mut copied = 0;
    let mut at = 0;
    while let Some(byte) = bytes.get(at) {
        let escaped = bytes[..at].ends_with(b"\\");
        if *byte != b'`' || open.unclear {
            open.read(&bytes[at..], escaped);
            at += 1;
            continue;
        }
        let run = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
        let start = at + run;
        let code = line[start..].split('`').next().unwrap_or_default();
        let end = start + code.len();
        let marks = bytes[end..]
            .iter()
            .take_while(|byte| **byte == b'`')
            .count();
        // A tag the code starts and does not end may take in what follows.
        let mut inside = Open::default();
        for at in start..end {
            inside.read(&bytes[at..end], bytes[..at].ends_with(b"\\"));
        }
        open.label_ended = false;
        open.unclear = escaped
            || marks != run
            || open.tag
            || inside.tag
            || open.targets > 0
            || code.contains('|')
            || (open.html && code.contains('>'))
            || code.contains("](")
            || Word::of(&line[..at]).is_address();
        if open.unclear {
            at = start;
            continue;
        }
        let simple = !judged && !code.contains(['[', ']']);
        if simple && open.is_clear() && (!open.bracket || last_target <= at) {
            outside.push_str(&line[copied..start]);
            copied = end;
        }
        open.bracket |= code.contains('[');
        at = end + marks;
    }
    outside.push_str(&line[copied..]);
    let closed = line
        .rfind(']')
        .is_some_and(|end| !line[end..].contains('['));
    open.bracket &= !closed;
}

#[cfg(test)]
#[path = "markdown_code_tests.rs"]
mod tests;
