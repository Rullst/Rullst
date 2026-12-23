//! The parts of the statements that the `statements` module reads: words, signs,
//! names and constants, with the separators between them.

use super::detect::word_at;
use super::forms::{is_article, is_reserved};
use super::truncate::name_end;

/// The longest text in quotes that is read.
const TEXT: usize = 64;

/// Reads the parts of a statement. Each takes the offset at which a part
/// starts and, if it is there, returns the one at which the next does.
pub(super) struct Sql<'a, S> {
    pub(super) text: &'a [u8],
    pub(super) skip: &'a S,
}

impl<S: Fn(usize) -> usize> Sql<'_, S> {
    pub(super) fn byte(&self, at: usize) -> u8 {
        self.text.get(at).copied().unwrap_or(0)
    }

    /// One byte, a sign.
    pub(super) fn sign(&self, at: usize, sign: u8) -> Option<usize> {
        (self.byte(at) == sign).then(|| (self.skip)(at + 1))
    }

    pub(super) fn word(&self, at: usize, word: &str) -> Option<usize> {
        word_at(self.text, at, word).map(self.skip)
    }

    /// Words, and `=`, one behind the other.
    pub(super) fn phrase(&self, at: usize, phrase: &str) -> Option<usize> {
        phrase.split(' ').try_fold(at, |at, word| match word {
            "=" => self.sign(at, b'='),
            _ => self.word(at, word),
        })
    }

    pub(super) fn any(&self, at: usize, phrases: &[&'static str]) -> Option<(&'static str, usize)> {
        let first = self.byte(at);
        phrases
            .iter()
            // Rules out nearly all of them.
            .filter(|phrase| phrase.as_bytes().first() == Some(&first))
            .find_map(|phrase| self.phrase(at, phrase).map(|end| (*phrase, end)))
    }

    /// The last part of a name without its quotes, and the offset after it.
    pub(super) fn name(&self, at: usize) -> Option<(&[u8], usize)> {
        let (last, end) = name_end(self.text, self.skip, at)?;
        let name = self.text.get(last..end)?;
        let reserved = last == at && is_reserved(name);
        (!reserved).then(|| (bare(name), (self.skip)(end)))
    }

    /// As [`Self::name`], for a table where a sentence may have an article.
    pub(super) fn table(&self, at: usize) -> Option<(&[u8], usize)> {
        let (name, end) = self.name(at)?;
        let article = is_article(name) && self.text.get(at..)?.starts_with(name);
        (!article).then_some((name, end))
    }

    /// Names in parentheses, or none: the columns of a table.
    pub(super) fn names(&self, at: usize) -> Option<usize> {
        let mut at = self.sign(at, b'(')?;
        if let Some(end) = self.sign(at, b')') {
            return Some(end);
        }
        loop {
            let (_, end) = name_end(self.text, self.skip, at)?;
            let end = (self.skip)(end);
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
        name_end(self.text, self.skip, at)
            .map(|(_, end)| end)
            .or_else(|| self.constant(at))
    }

    /// Whether a function is called at `at`: `user()`, but not "item(s)".
    pub(super) fn calls(&self, at: usize) -> bool {
        let end = name_end(self.text, self.skip, at).map_or(at, |(_, end)| end);
        end > at
            && self.byte(end) == b'('
            && !["(s)", "(es)"].iter().any(|plural| {
                self.text
                    .get(end..)
                    .is_some_and(|rest| rest.starts_with(plural.as_bytes()))
            })
    }

    /// A number, or a text in single quotes.
    pub(super) fn constant(&self, at: usize) -> Option<usize> {
        let rest = self.text.get(at..)?;
        if let Some(text) = rest.strip_prefix(b"'") {
            let length = text.iter().take(TEXT).position(|byte| *byte == b'\'')?;
            return Some(at + length + 2);
        }
        let digits = rest.iter().take_while(|byte| byte.is_ascii_digit()).count();
        (digits > 0).then_some(at + digits)
    }

    /// `[as] alias`.
    pub(super) fn alias(&self, at: usize) -> Option<(&[u8], usize)> {
        self.name(self.word(at, "as").unwrap_or(at))
    }
}

/// A name without its quotes.
pub(super) fn bare(name: &[u8]) -> &[u8] {
    match name {
        [b'`' | b'"', inner @ .., _] => inner,
        _ => name,
    }
}
