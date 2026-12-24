//! The parts of the statements that the `statements` module reads: words, signs,
//! names and constants, with the separators between them.
//!
//! The text is read through [`Sql`] only, whose methods take what they cost
//! from the [`Budget`]: each reads a fixed number of bytes, or charges for
//! them. A budget that is spent puts every part at the end of the text.

use super::budget::{Budget, PART};
use super::detect::{is_word_byte, verb_at, word_at};
use super::forms::{is_article, is_reserved};
use super::separators::is_space;

/// Reads the parts of a statement. Each takes the offset at which a part
/// starts and, if it is there, returns the one at which the next does.
pub(super) struct Sql<'a, S> {
    text: &'a [u8],
    /// Finds the offset after the separators at an offset.
    separators: &'a S,
    pub(super) budget: &'a Budget,
    /// Whether the text cannot be prose, so that no form is read as such.
    pub(super) no_prose: bool,
}

impl<'a, S: Fn(usize) -> usize> Sql<'a, S> {
    pub(super) fn new(text: &'a [u8], separators: &'a S, budget: &'a Budget) -> Self {
        Self {
            text,
            separators,
            budget,
            no_prose: false,
        }
    }

    /// Reads a text that holds a comment which a server executes.
    pub(super) fn with_executed_comment(mut self) -> Self {
        self.no_prose = true;
        self
    }

    /// The offset after the separators at `at`, or after the end of a comment.
    pub(super) fn skip(&self, at: usize) -> usize {
        // At most offsets no separator starts. What finds a longer run of them
        // charges for it.
        if !self.budget.charge(1) {
            self.text.len()
        } else if is_space(self.byte(at)) || b"#-/*".contains(&self.byte(at)) {
            (self.separators)(at)
        } else {
            at
        }
    }

    pub(super) fn byte(&self, at: usize) -> u8 {
        self.text.get(at).copied().unwrap_or(0)
    }

    /// The bytes from `start` to `end`.
    pub(super) fn between(&self, start: usize, end: usize) -> &'a [u8] {
        self.text.get(start..end).unwrap_or_default()
    }

    pub(super) fn is_end(&self, at: usize) -> bool {
        at >= self.text.len()
    }

    pub(super) fn starts_with(&self, at: usize, bytes: &[u8]) -> bool {
        self.text
            .get(at..)
            .is_some_and(|rest| rest.starts_with(bytes))
    }

    /// The offset after the run of bytes from `at` that `include` accepts.
    pub(super) fn run(&self, at: usize, include: impl Fn(u8) -> bool) -> usize {
        let rest = self.text.get(at..).unwrap_or_default();
        at + self.budget.run_length(rest, include)
    }

    /// The verb at `at` and the offset after it.
    pub(super) fn verb(&self, at: usize) -> (&'a [u8], usize) {
        verb_at(self.text, at)
    }

    /// One byte, a sign.
    pub(super) fn sign(&self, at: usize, sign: u8) -> Option<usize> {
        (self.byte(at) == sign).then(|| self.skip(at + 1))
    }

    pub(super) fn word(&self, at: usize, word: &str) -> Option<usize> {
        word_at(self.text, at, word).map(|end| self.skip(end))
    }

    /// Words and the signs `=` and `(`, one behind the other.
    pub(super) fn phrase(&self, at: usize, phrase: &str) -> Option<usize> {
        phrase.split(' ').try_fold(at, |at, word| match word {
            "=" => self.sign(at, b'='),
            "(" => self.sign(at, b'('),
            _ => self.word(at, word),
        })
    }

    pub(super) fn any(&self, at: usize, phrases: &[&'static str]) -> Option<(&'static str, usize)> {
        self.budget.charge(phrases.len());
        let first = self.byte(at);
        phrases
            .iter()
            // Rules out nearly all of them.
            .filter(|phrase| phrase.as_bytes().first() == Some(&first))
            .find_map(|phrase| self.phrase(at, phrase).map(|end| (*phrase, end)))
    }

    /// Where the last part of a name with its qualifiers starts, and the
    /// offset after it.
    pub(super) fn name_end(&self, at: usize) -> Option<(usize, usize)> {
        // MariaDB reads `.a` as a table of the current database.
        let mut last = self.sign(at, b'.').unwrap_or(at);
        let mut end = self.part_end(last)?;
        // A server, a database, a schema and a table at most.
        for _ in 0..3 {
            let Some(part) = self.sign(self.skip(end), b'.') else {
                break;
            };
            // `a.*` ends before the point.
            let Some(part_end) = self.part_end(part) else {
                break;
            };
            (last, end) = (part, part_end);
        }
        Some((last, end))
    }

    /// The offset after one name, in quotes or not. Digits alone are none.
    fn part_end(&self, at: usize) -> Option<usize> {
        self.budget.charge(PART);
        let start = if self.starts_with(at, b"u&\"") {
            at + 2
        } else {
            at
        };
        let closing = match self.byte(start) {
            quote @ (b'`' | b'"' | b'\'') => quote,
            b'[' => b']',
            _ => {
                let digits = self.run(start, |byte| byte.is_ascii_digit());
                let end = self.run(digits, |byte| is_word_byte(byte) || byte == b'$');
                return (end > digits).then_some(end);
            }
        };
        let mut end = self.run(start + 1, |byte| byte != closing);
        // A quote is doubled inside quotes.
        while self.byte(end) == closing && self.byte(end + 1) == closing {
            end = self.run(end + 2, |byte| byte != closing);
        }
        (end > start + 1 && self.byte(end) == closing).then_some(end + 1)
    }

    /// The last part of a name without its quotes, and the offset behind it.
    pub(super) fn name(&self, at: usize) -> Option<(&'a [u8], usize)> {
        let (last, end) = self.name_end(at)?;
        let name = self.between(last, end);
        let reserved = last == at && is_reserved(name);
        (!reserved).then(|| (bare(name), self.skip(end)))
    }

    /// As [`Self::name`], for a table where a sentence may have an article.
    pub(super) fn table(&self, at: usize) -> Option<(&'a [u8], usize)> {
        let (name, end) = self.name(at)?;
        let article = is_article(name) && self.starts_with(at, name);
        (!article).then_some((name, end))
    }

    /// Names in parentheses, or none: the columns of a table.
    pub(super) fn names(&self, at: usize) -> Option<usize> {
        let mut at = self.sign(at, b'(')?;
        if let Some(end) = self.sign(at, b')') {
            return Some(end);
        }
        loop {
            let (_, end) = self.name_end(at)?;
            let end = self.skip(end);
            match self.sign(end, b',') {
                Some(next) => at = next,
                None => return self.sign(end, b')'),
            }
        }
    }

    /// `[partition (p)]`.
    pub(super) fn partition(&self, at: usize) -> usize {
        self.word(at, "partition")
            .and_then(|end| self.names(end))
            .unwrap_or(at)
    }

    pub(super) fn opened(&self, mut at: usize) -> usize {
        while let Some(end) = self.sign(at, b'(') {
            at = end;
        }
        at
    }

    pub(super) fn closed(&self, mut at: usize) -> usize {
        while let Some(end) = self.sign(at, b')') {
            at = end;
        }
        at
    }

    /// The offset after a name or a constant.
    pub(super) fn operand(&self, at: usize) -> Option<usize> {
        if self.starts_with(at, b"''") {
            return Some(at + 2);
        }
        self.name_end(at).map(|(_, end)| end).or_else(|| {
            let end = self.run(at, |byte| byte.is_ascii_digit());
            (end > at).then_some(end)
        })
    }

    /// Whether a function is called at `at`: `user()`, but not "item(s)".
    pub(super) fn calls(&self, at: usize) -> bool {
        self.arguments(at)
            .is_some_and(|at| !self.starts_with(at, b"(s)") && !self.starts_with(at, b"(es)"))
    }

    /// As [`Self::calls`] behind a plain `select`, where a sentence may have
    /// "option(b)": with a value, or with none and nothing but SQL behind it.
    pub(super) fn calls_plainly(&self, at: usize) -> bool {
        self.arguments(at).is_some_and(|at| {
            let open = self.skip(at + 1);
            match self.sign(open, b')') {
                Some(end) => self.ends(end) || self.any(end, &["from", "as"]).is_some(),
                None => self.values(open),
            }
        })
    }

    /// The offset of a parenthesis right behind a name.
    fn arguments(&self, at: usize) -> Option<usize> {
        let end = self.run(at, |byte| is_word_byte(byte) || byte == b'.');
        (end > at && self.byte(at) != b'.' && self.byte(end) == b'(').then_some(end)
    }

    /// `[as] alias`, or `= alias` of MySQL.
    pub(super) fn alias(&self, at: usize) -> Option<(&'a [u8], usize)> {
        let start = self.word(at, "as").or_else(|| self.sign(at, b'='));
        self.name(start.unwrap_or(at))
    }
}

/// A name without its quotes.
pub(super) fn bare(name: &[u8]) -> &[u8] {
    match name {
        [b'`' | b'"' | b'\'' | b'[', inner @ .., _] => inner,
        _ => name,
    }
}
