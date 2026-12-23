//! What the `statements` module reads behind `update` and behind the verbs
//! that name a table once.

use super::parts::Sql;
use super::statements::{CLAUSES, PARTS};

impl<S: Fn(usize) -> usize> Sql<'_, S> {
    /// Tables, `set`, and a column with its value.
    pub(super) fn assignments(&self, mut at: usize) -> Option<bool> {
        for _ in 0..PARTS {
            at = self.opened(self.word(at, "only").unwrap_or(at));
            if self.word(at, "select").is_some() {
                return Some(self.sets_later(at));
            }
            let (_, end) = self.table(at)?;
            at = self.partition(end);
            if self.byte(at) == b'*' {
                at = self.skip(at + 1);
            }
            // Behind the table, and behind its alias if it has one.
            for _ in 0..2 {
                at = self.closed(at);
                if let Some(end) = self.word(at, "set") {
                    return Some(self.assigns(end));
                }
                if self.goes_on_to_set(at) {
                    return Some(self.sets_later(at));
                }
                at = self.alias(at).map_or(at, |(_, end)| end);
            }
            at = self.sign(at, b',')?;
        }
        Some(true)
    }

    /// Whether what follows a table stands between it and `set`.
    fn goes_on_to_set(&self, at: usize) -> bool {
        self.join(at) || self.any(at, CLAUSES).is_some()
    }

    fn sets_later(&self, at: usize) -> bool {
        self.later(at, |at| {
            self.word(at, "set").is_some_and(|end| self.assigns(end))
        })
    }

    /// Whether `test` holds somewhere in the rest of the statement, outside
    /// comments and quotes.
    fn later(&self, mut at: usize, test: impl Fn(usize) -> bool) -> bool {
        loop {
            at = self.skip(at);
            if self.is_end(at) || self.byte(at) == b';' {
                return false;
            }
            if test(at) {
                return true;
            }
            at = match self.byte(at) {
                quote @ (b'\'' | b'"' | b'`') => self.run(at + 1, |byte| byte != quote) + 1,
                _ => at + 1,
            };
        }
    }

    /// `merge into a using b on`: "merge into main using squash" names no
    /// condition.
    pub(super) fn merges(&self, at: usize) -> Option<bool> {
        let at = self.word(at, "into")?;
        let (_, end) = self.name(self.word(at, "only").unwrap_or(at))?;
        let at = self.word(end, "using").or_else(|| {
            let (_, end) = self.alias(end)?;
            self.word(end, "using")
        })?;
        let open = self.opened(at);
        if open > at {
            return Some(true);
        }
        let (_, end) = self.name(self.word(at, "only").unwrap_or(at))?;
        let on = |at: usize| self.word(at, "on").is_some();
        Some(on(end) || self.alias(end).is_some_and(|(_, end)| on(end)))
    }

    /// `copy t from program '…'` of PostgreSQL.
    pub(super) fn runs_program(&self, at: usize) -> bool {
        self.later(at, |at| {
            self.any(at, &["from program", "to program"])
                .is_some_and(|(_, end)| self.byte(end) == b'\'' || self.starts_with(end, b"e'"))
        })
    }

    /// `do $$ … $$`, or a name between the signs, and `do language x`.
    pub(super) fn opens_block(&self, at: usize) -> bool {
        let at = self
            .word(at, "language")
            .and_then(|end| self.name(end))
            .map_or(at, |(_, end)| end);
        self.byte(at) == b'$'
            && self.byte(self.run(at + 1, |byte| byte.is_ascii_alphanumeric() || byte == b'_'))
                == b'$'
    }
}
