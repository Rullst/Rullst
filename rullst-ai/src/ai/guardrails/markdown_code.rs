//! Which parts of a text renderers show as code, for the attribute reading
//! of the image check.
//!
//! An attribute in code is text. Two forms are left out of that reading, and
//! only of it:
//!
//! - a plain fence: a line of three or more backticks and an ordinary
//!   language name at the left margin, first in the text or after an empty
//!   line, up to the next backticks as many, which stand on a line of their
//!   own;
//! - a code span on one line with no bracket in it, outside an open label,
//!   target, definition, list in braces or tag, where all backticks before
//!   it in the paragraph have their pair.
//!
//! Everything else that may be code is judged as text. A renderer that knows
//! no code fences reads what stands in one as Markdown.

use super::html_images::is_space;
use super::markdown_attribute_values::is_white;
use super::markdown_attributes::{
    Word, after_marks, is_divider, line_content, opened_block, option_value,
};

/// The mark of the one kind of fence every renderer reads as code or leaves
/// in backticks.
const FENCE: &str = "```";

/// Marks no run of backticks pairs with.
const UNPAIRED: usize = usize::MAX;

/// What the scan has open where it stands.
#[derive(Default)]
struct Open {
    /// Unclosed `[`; one carries over an empty line.
    labels: usize,
    /// The last mark was a `]`, white space aside.
    label_ended: bool,
    /// Unclosed `(` of a label's target.
    targets: usize,
    /// Unclosed `{`.
    braces: usize,
    /// A `<` with no `>` after it.
    tag: bool,
    /// The paragraph holds a definition, whose title may go on.
    definition: bool,
    /// How many backticks await their pair, which did not stand next on
    /// their line.
    backticks: Option<usize>,
    /// The line holds a `[`, in code too, with no `](` after it, or a line
    /// before it one with no `]`. Some renderers read a label from it to the
    /// next `](`.
    bracket: bool,
}

impl Open {
    /// Whether a code span here is outside every construct.
    fn is_clear(&self) -> bool {
        self.labels + self.targets + self.braces == 0
            && !(self.tag || self.definition || self.backticks.is_some())
    }

    /// Takes in `byte`, which a `:` follows if `definition`.
    fn read(&mut self, byte: u8, definition: bool) {
        let label_ended = self.label_ended;
        self.label_ended = byte == b']' || (label_ended && is_space(byte));
        match byte {
            b'[' => self.labels += 1,
            b']' => {
                self.labels = self.labels.saturating_sub(1);
                self.definition |= definition;
            }
            b'(' if self.targets > 0 || label_ended => self.targets += 1,
            b')' => self.targets = self.targets.saturating_sub(1),
            b'{' => self.braces += 1,
            b'}' => self.braces = self.braces.saturating_sub(1),
            b'<' => self.tag = true,
            b'>' => self.tag = false,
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
    let mut empty = true;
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
            empty = false;
            continue;
        }
        if empty
            && open.labels == 0
            && fence == Fence::Closed
            && let Some(code) = plain_fence(&text[at..])
        {
            outside.push_str(line);
            closing = Some(start + code.len());
            continue;
        }
        empty = line == "\n";
        if empty {
            open = Open {
                labels: open.labels,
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
        fence = fence.after(line);
        if open.backticks.is_some() && may_open_block(line) {
            open.backticks = Some(UNPAIRED);
        }
        let judged = line.contains('`') && writes_attributes(line, &text[start..]);
        let last_target = last_target.saturating_sub(at);
        push_line(&mut outside, line, &mut open, judged, last_target);
    }
    outside
}

/// Whether `line` could start a block, so that no code goes on over it.
fn may_open_block(line: &str) -> bool {
    let content = line.trim_start_matches(is_white);
    after_marks(content) != content
        || content.starts_with(FENCE)
        || content.starts_with(['#', '=', '_', '|', '<', '~'])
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
    /// The part of its opening line before its mark, and the mark.
    Open(&'t str, &'t str),
    /// Renderers may differ in where the last one started or ended, so a mark
    /// further on may open or end one.
    Unclear,
}

impl<'t> Fence<'t> {
    /// The fence open after `line`.
    fn after(self, line: &'t str) -> Self {
        let content = after_marks(line);
        let info = content.trim_start_matches(['`', '~']);
        let before = &line[..line.len() - content.len()];
        let mark = &content[..content.len() - info.len()];
        if mark.len() < FENCE.len() {
            return self;
        }
        match self {
            Self::Closed if is_name(info) => Self::Open(before, mark),
            Self::Open(opening, opened)
                if opened == mark
                    && info.chars().all(is_white)
                    && opening.replace(|c| !is_white(c) && c != '>', " ") == before =>
            {
                Self::Closed
            }
            _ => Self::Unclear,
        }
    }
}

/// Whether every renderer that knows fences reads the `info` after a mark as
/// the name of a language, or it is empty.
fn is_name(info: &str) -> bool {
    let is_part = |c: char| c.is_ascii_alphanumeric() || "+#-_.".contains(c);
    info.strip_suffix('\n').unwrap_or(info).chars().all(is_part)
}

/// The code of the plain fence `text` starts with.
fn plain_fence(text: &str) -> Option<&str> {
    let info = text.strip_prefix(FENCE)?.trim_start_matches('`');
    let mark = &text[..text.len() - info.len()];
    let (name, body) = info.split_once('\n')?;
    let code = &body[..body.find(FENCE)?];
    let end = body[code.len()..].strip_prefix(mark)?.split('\n').next()?;
    let closes = (code.is_empty() || code.ends_with('\n')) && end.chars().all(is_white);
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
    let mut copied = 0;
    let mut at = 0;
    while let Some(byte) = line.as_bytes().get(at) {
        if *byte != b'`' {
            open.bracket =
                *byte == b'[' || (open.bracket && !line.as_bytes()[at..].starts_with(b"]("));
            open.read(*byte, line.as_bytes().get(at + 1) == Some(&b':'));
            at += 1;
            continue;
        }
        let run = line[at..].bytes().take_while(|byte| *byte == b'`').count();
        let (start, before) = (at + run, &line[..at]);
        open.label_ended = false;
        if open.backticks.is_some() {
            open.backticks = open.backticks.filter(|marks| *marks != run);
            at = start;
            continue;
        }
        let end = line[start..]
            .find('`')
            .map_or(line.len(), |end| start + end);
        let marks = line[end..].bytes().take_while(|byte| *byte == b'`').count();
        if before.ends_with('\\') {
            // Renderers may differ in the pairs after it.
            open.backticks = Some(UNPAIRED);
        } else if marks != run {
            open.backticks = Some(run);
        }
        if open.backticks.is_some() {
            at = start;
            continue;
        }
        let code = &line[start..end];
        let simple = !judged && !code.contains(['[', ']']) && !Word::of(before).is_address();
        if simple && open.is_clear() && !(open.bracket && start < last_target) {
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
