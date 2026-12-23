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
    after_marks, in_address, is_divider, line_content, opened_block, option_value,
};

/// The mark of the one kind of fence every renderer reads as code or leaves
/// in backticks.
const FENCE: &str = "```";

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
    let mut rest = text;
    while !rest.is_empty() {
        if empty
            && open.labels == 0
            && fence == Fence::Closed
            && let Some((opening, closing)) = plain_fence(rest)
        {
            outside.push_str(opening);
            let (line, next) = first_line(closing);
            outside.push_str(line);
            rest = next;
            empty = false;
            continue;
        }
        let (line, next) = first_line(rest);
        rest = next;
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
        fence = fence.after(line);
        let judged = line.contains('`') && writes_attributes(line, next);
        push_line(&mut outside, line, &mut open, judged);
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

fn first_line(text: &str) -> (&str, &str) {
    text.split_at(text.find('\n').map_or(text.len(), |end| end + 1))
}

/// Which fence that is not plain stands open.
#[derive(Clone, Copy, PartialEq)]
enum Fence<'t> {
    Closed,
    /// The part of its opening line before its mark, and the mark.
    Open(&'t str, &'t str),
    /// Renderers may differ in where the last one ended, so a mark further on
    /// may open or end one.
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
            Self::Closed => Self::Open(before, mark),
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

/// The opening line of the plain fence `text` starts with, and the text from
/// its closing line on.
fn plain_fence(text: &str) -> Option<(&str, &str)> {
    let info = text.strip_prefix(FENCE)?.trim_start_matches('`');
    let mark = &text[..text.len() - info.len()];
    let body = &info[info.find('\n')? + 1..];
    let (opening, _) = text.split_at(text.len() - body.len());
    let is_name = |c: char| c.is_ascii_alphanumeric() || "+#-_.\n".contains(c);
    if !opening[mark.len()..].chars().all(is_name) {
        return None;
    }
    let (code, _) = body.split_at(body.find(FENCE)?);
    let closing = &body[code.len()..];
    let after = closing.strip_prefix(mark)?;
    let ends = after.split('\n').next().unwrap_or_default();
    let closes = (code.is_empty() || code.ends_with('\n')) && ends.chars().all(is_white);
    (closes && !quotes_target(code)).then_some((opening, closing))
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
/// unless it is `judged` whole.
fn push_line(outside: &mut String, line: &str, open: &mut Open, judged: bool) {
    // One renderer reads a label from any `[` of a line, in code too, to the
    // next `](`.
    let mut label = false;
    let last_target = line.rfind("](").unwrap_or_default();
    let mut copied = 0;
    let mut at = 0;
    while let Some(byte) = line.as_bytes().get(at) {
        if *byte != b'`' {
            label = *byte == b'[' || (label && !line.as_bytes()[at..].starts_with(b"]("));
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
            open.backticks = Some(usize::MAX);
        } else if marks != run {
            open.backticks = Some(run);
        }
        if open.backticks.is_some() {
            at = start;
            continue;
        }
        let code = &line[start..end];
        let simple = !judged && !code.contains(['[', ']']) && !in_address(before);
        if simple && open.is_clear() && !(label && start < last_target) {
            outside.push_str(&line[copied..start]);
            copied = end;
        }
        label |= code.contains('[');
        at = end + marks;
    }
    outside.push_str(&line[copied..]);
}

#[cfg(test)]
#[path = "markdown_code_tests.rs"]
mod tests;
