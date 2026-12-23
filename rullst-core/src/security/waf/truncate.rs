//! `truncate` with the tables it empties and without the word `table`, which
//! MySQL, MariaDB and PostgreSQL leave out, for
//! [`Ruleset::V13_1`](super::Ruleset::V13_1) only.
//!
//! "; truncate the list" is ordinary English, so the names must be all that
//! the statement holds: behind them only an option or the statement's end.

use super::parts::Sql;

/// How many options one statement is read with.
const OPTIONS: usize = 3;

impl<S: Fn(usize) -> usize> Sql<'_, S> {
    /// Whether the text at `at`, behind `truncate`, names tables and ends
    /// there.
    pub(super) fn empties_tables(&self, mut at: usize) -> bool {
        loop {
            if let Some(end) = self.word(at, "only") {
                at = end;
                // `only (a)`
                if let Some(open) = self.sign(at, b'(') {
                    return self
                        .name_end(open)
                        .is_some_and(|(_, end)| self.byte(self.skip(end)) == b')');
                }
            }
            // SQLite and SQL Server read `[a]`, but not `truncate a`.
            let Some((_, end)) = self.name_end(at).filter(|_| self.byte(at) != b'[') else {
                return false;
            };
            // PostgreSQL writes `name *` for a table with its descendants.
            at = self.skip(end);
            if self.byte(at) == b'*' && self.byte(at + 1) != b'/' {
                at = self.skip(at + 1);
            }
            match self.sign(at, b',') {
                Some(end) => at = end,
                None => return self.ends(at),
            }
        }
    }

    /// Whether the statement ends at `at`, behind at most a few options.
    pub(super) fn ends(&self, mut at: usize) -> bool {
        for _ in 0..OPTIONS {
            let words = [
                "cascade",
                "restrict",
                "nowait",
                "restart identity",
                "continue identity",
            ];
            let option = self.any(at, &words).map(|(_, end)| end).or_else(|| {
                let start = self.word(at, "wait")?;
                let end = self.run(start, |byte| byte.is_ascii_digit());
                (end > start).then(|| self.skip(end))
            });
            let Some(end) = option else {
                break;
            };
            at = end;
        }
        // A comment may hide what is left of the query.
        self.is_end(at)
            || matches!(self.byte(at), b';' | b'#')
            || [b"--", b"/*", b"*/"]
                .iter()
                .any(|comment| self.starts_with(at, *comment))
    }
}

#[cfg(test)]
#[path = "truncate_tests.rs"]
mod tests;
