//! A text as one [`Dialect`] reads it, with what reading it costs.

use super::budget::{Budget, START};
use super::separators::{self, Dialect, Run, Separators};

#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    pub(super) text: &'a [u8],
    separators: &'a Separators<'a>,
    pub(super) dialect: Dialect,
    pub(super) budget: &'a Budget,
}

impl<'a> Source<'a> {
    pub(super) fn new(
        text: &'a [u8],
        separators: &'a Separators<'a>,
        dialect: Dialect,
        budget: &'a Budget,
    ) -> Self {
        Self {
            text,
            separators,
            dialect,
            budget,
        }
    }

    /// The separators at `at`, which must not lie behind a whitespace byte;
    /// at the end of the text once the budget is spent.
    pub(super) fn run(self, at: usize) -> Run {
        let (run, steps) = self.separators.at(self.dialect, at);
        if self.budget.charge(steps) {
            run
        } else {
            Run::none(self.text.len())
        }
    }

    pub(super) fn closes_comment(self, at: usize) -> bool {
        self.text
            .get(at..)
            .is_some_and(|rest| rest.starts_with(b"*/"))
    }

    /// The offset behind the next `*/` from `at`.
    pub(super) fn behind_close(self, at: usize) -> Option<usize> {
        let (mark, end) = self.next_mark(at, false)?;
        (mark == b"*/").then_some(end)
    }

    /// The offset behind a comment that a server skips for its version, whose
    /// content starts at `at`: it may hold comments, which hold none. At the
    /// end of the text if it does not end.
    pub(super) fn behind_skipped(self, mut at: usize) -> usize {
        loop {
            at = match self.next_mark(at, true) {
                Some((b"*/", end)) => return end,
                Some((_, inner)) => match self.behind_close(inner) {
                    Some(end) => end,
                    None => return self.text.len(),
                },
                None => return self.text.len(),
            };
        }
    }

    /// The next `*/`, or `/*` if `opens`, and the offset behind it.
    fn next_mark(self, at: usize, opens: bool) -> Option<(&'a [u8], usize)> {
        let rest = self.text.get(at..)?;
        let found = rest
            .windows(2)
            .take(self.budget.left())
            .position(|pair| pair == b"*/" || (opens && pair == b"/*"));
        self.budget.charge(found.unwrap_or(rest.len()) + START);
        let start = at + found?;
        Some((self.text.get(start..start + 2)?, start + 2))
    }

    /// [`separators::dropped_number`], charged by what it reads.
    pub(super) fn dropped_number(self, at: usize) -> Option<usize> {
        self.charge_number(at);
        separators::dropped_number(self.text, at)
    }

    /// [`separators::executable_content`], charged by what it reads.
    pub(super) fn executable_content(self, at: usize) -> Option<usize> {
        self.charge_number(at + "/*!".len());
        separators::executable_content(self.text, at)
    }

    fn charge_number(self, at: usize) {
        let rest = self.text.get(at..).unwrap_or_default();
        self.budget
            .run_length(rest, |byte| byte.is_ascii_digit() || byte == b'.');
    }
}
