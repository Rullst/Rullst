//! Where the whitespace and comments between two words of SQL end, for the
//! texts [`Ruleset::V13_1`](super::Ruleset::V13_1) reads as a database does.
//!
//! The runs are found once per text, from its end to its start: what a
//! comment ends at lies further on and is known already. So the cost is
//! linear however many comments a text opens, nests or leaves open.

use std::cell::Cell;
use std::num::NonZeroU32;

/// How a database reads comments.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Dialect {
    /// `/* … */` ends at the first `*/`; `#` starts a line comment, and `--`
    /// does before whitespace only (`5--5` is an expression).
    MySql,
    /// `/* … */` nests, as in SQL Server too; `--` always starts a line
    /// comment, which a carriage return ends as well.
    PostgreSql,
}

pub(super) const DIALECTS: [Dialect; 2] = [Dialect::MySql, Dialect::PostgreSql];

/// ASCII whitespace and the vertical tab, which `u8::is_ascii_whitespace`
/// leaves out and databases do not.
pub(super) fn is_space(byte: u8) -> bool {
    byte.is_ascii_whitespace() || byte == b'\x0b'
}

/// A run of whitespace and comments. Offsets take 32 bits: a text as large as
/// that is never inspected, and a table of small entries is most of the cost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Run {
    end: u32,
    /// Whether the run holds a comment.
    pub(super) comment: bool,
    /// Where the first one starts that MySQL or MariaDB may execute, by its
    /// version (`/*! … */`, `/*m! … */`).
    executable: Option<NonZeroU32>,
}

fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

impl Run {
    pub(super) fn none(at: usize) -> Self {
        Self {
            end: offset(at),
            comment: false,
            executable: None,
        }
    }

    /// The offset after the run.
    pub(super) fn end(self) -> usize {
        self.end as usize
    }

    /// Where the first comment starts that a server may execute.
    pub(super) fn executable(self) -> Option<usize> {
        self.executable.map(|after| after.get() as usize - 1)
    }

    /// This run with a comment before it, an executable one if `opener` is
    /// where it starts.
    fn behind_comment(self, opener: Option<usize>) -> Self {
        Self {
            comment: true,
            executable: opener
                .and_then(|at| NonZeroU32::new(offset(at + 1)))
                .or(self.executable),
            ..self
        }
    }
}

/// Where the content starts of the comment at `at` that MySQL (`/*!`) or
/// MariaDB (`/*m!`) may execute: behind the version, if it names one.
pub(super) fn executable_content(text: &[u8], at: usize) -> Option<usize> {
    let content = text.get(at..)?.strip_prefix(b"/*")?;
    let content = content.strip_prefix(b"m").unwrap_or(content);
    let content = content.strip_prefix(b"!")?;
    let version = content
        .iter()
        .take_while(|byte| byte.is_ascii_digit())
        .count();
    Some(text.len() - content.len() + version)
}

/// The offset after a number at `at` with a point and an exponent without
/// digits (`1.e`, `.5e+`), when a byte of no name follows. MySQL drops such a
/// number: `sleep 1.e(5)` is `sleep(5)`.
pub(super) fn dropped_number(text: &[u8], at: usize) -> Option<usize> {
    let rest = text.get(at..)?;
    if !matches!(rest.first(), Some(b'0'..=b'9' | b'.')) {
        return None;
    }
    let number = rest
        .iter()
        .take_while(|byte| byte.is_ascii_digit() || **byte == b'.')
        .count();
    let (number, exponent) = rest.split_at(number);
    let tail = exponent.strip_prefix(b"e")?;
    let tail = tail
        .strip_prefix(b"+")
        .or(tail.strip_prefix(b"-"))
        .unwrap_or(tail);
    let named = |byte: &u8| byte.is_ascii_alphanumeric() || *byte == b'_' || !byte.is_ascii();
    (number.contains(&b'.') && number != b"." && !tail.first().is_some_and(named))
        .then_some(text.len() - tail.len())
}

/// Whitespace runs up to this length are read where they stand instead of
/// being stored, unless a comment follows them.
const SHORT: usize = 16;

/// The steps of reading a run where it stands, and of each time that a search
/// among the stored ones halves them.
pub(super) const READ: usize = 24;
const SEARCH: usize = 6;

/// The runs of a text, as each [`Dialect`] reads them, from the last to the
/// first: those with a comment and the long ones.
pub(super) struct Separators<'a> {
    text: &'a [u8],
    /// As [`Dialect::MySql`] reads them.
    runs: Vec<(u32, Run)>,
    /// What [`Dialect::PostgreSql`] reads otherwise; `None` for no such run.
    others: Vec<(u32, Option<Run>)>,
    /// Whether a run that differs was asked for since
    /// [`Separators::same_for_all`].
    met_other: Cell<bool>,
}

impl<'a> Separators<'a> {
    /// Reads `text` from its end down to `from`.
    pub(super) fn of(text: &'a [u8], from: usize) -> Self {
        let [mut mysql, mut postgresql] = DIALECTS.map(Reader::new);
        let (mut runs, mut others) = (Vec::new(), Vec::new());
        for at in (from..text.len()).rev() {
            if !is_space(text[at]) && !matches!(text[at], b'/' | b'*' | b'-' | b'#') {
                mysql.pass(at);
                postgresql.pass(at);
                continue;
            }
            let run = mysql.step(text, at);
            let other = postgresql.step(text, at);
            if let Some(run) = run {
                runs.push((offset(at), run));
            }
            if other != run {
                others.push((offset(at), other));
            }
        }
        Self {
            text,
            runs,
            others,
            met_other: Cell::new(false),
        }
    }

    /// Whether every run asked for since the last call is the same in each
    /// dialect.
    pub(super) fn same_for_all(&self) -> bool {
        !self.met_other.replace(false)
    }

    /// Drops the runs before `at`, which keeps those that the callers ask
    /// for next at the end of the list.
    pub(super) fn forget_before(&mut self, at: usize) {
        let behind = |start: u32| (start as usize) < at;
        while self.runs.last().is_some_and(|(start, _)| behind(*start)) {
            self.runs.pop();
        }
        while self.others.last().is_some_and(|(start, _)| behind(*start)) {
            self.others.pop();
        }
    }

    /// The run at `at`, which must not lie behind a whitespace byte, and the
    /// steps of finding it.
    pub(super) fn at(&self, dialect: Dialect, at: usize) -> (Run, usize) {
        let spaces = self
            .text
            .iter()
            .skip(at)
            .take(SHORT + 1)
            .take_while(|byte| is_space(**byte))
            .count();
        let short = Run::none(at + spaces);
        let opens_comment = matches!(
            self.text.get(at + spaces..),
            Some([b'/', b'*', ..] | [b'-', b'-', ..] | [b'#', ..])
        );
        if spaces <= SHORT && !opens_comment {
            return (short, READ);
        }
        let other = find(&self.others, at);
        self.met_other.set(self.met_other.get() || other.is_some());
        let run = match (dialect, other) {
            (Dialect::PostgreSql, Some(other)) => other,
            _ => find(&self.runs, at),
        };
        let stored = self.runs.len().max(self.others.len());
        let halves = stored.checked_ilog2().unwrap_or(0) as usize;
        (run.unwrap_or(short), READ + SEARCH * halves)
    }
}

/// What is stored for `at`. The list falls, and most callers ask for a run
/// near its end, so the search widens from there.
fn find<T: Copy>(runs: &[(u32, T)], at: usize) -> Option<T> {
    let near = (0..u32::BITS).find_map(|power| {
        let near = runs.get(runs.len().saturating_sub(1 << power)..)?;
        let (start, _) = near.first()?;
        (*start as usize >= at).then_some(near)
    })?;
    near.binary_search_by(|(start, _)| at.cmp(&(*start as usize)))
        .ok()
        .and_then(|index| near.get(index))
        .map(|(_, run)| *run)
}

/// A `*/`: the run after it and, where comments nest, the index of the next
/// one that no `/*` behind it has taken.
#[derive(Clone, Copy)]
struct Close {
    run: Run,
    outer: Option<NonZeroU32>,
}

/// What a reader knows about an offset: the run that starts there (`None`
/// where a word or another byte does), and which `*/` ends a comment whose
/// content starts there, as its place in [`Reader::closes`] counted from one.
#[derive(Clone, Copy)]
struct Known {
    run: Option<Run>,
    close: Option<NonZeroU32>,
}

struct Reader {
    dialect: Dialect,
    /// The `*/` that something known may still refer to.
    closes: Vec<Close>,
    /// What is known about the next two offsets. An offset has the place of
    /// its last bit, so what is known is written once and not moved.
    known: [Known; 2],
    /// The run that starts at the next line end.
    line_end: Option<Run>,
}

impl Reader {
    fn new(dialect: Dialect) -> Self {
        let known = Known {
            run: None,
            close: None,
        };
        Self {
            dialect,
            closes: Vec::new(),
            known: [known; 2],
            line_end: None,
        }
    }

    /// Reads a byte, at `at`, that neither starts a run nor ends a comment.
    fn pass(&mut self, at: usize) {
        let close = self.known[(at + 1) % 2].close;
        self.known[at % 2] = Known { run: None, close };
    }

    fn close(&self, index: Option<NonZeroU32>) -> Option<Close> {
        self.closes.get(index?.get() as usize - 1).copied()
    }

    /// Reads any other byte, at `at`: the run to store for it.
    fn step(&mut self, text: &[u8], at: usize) -> Option<Run> {
        let known = self.separator(text, at);
        self.known[at % 2] = known;
        // Nothing asks for a run that starts inside one: see
        // `Separators::at`.
        known.run.filter(|run| {
            (run.comment || run.end() > at + SHORT)
                && !at
                    .checked_sub(1)
                    .is_some_and(|before| is_space(text[before]))
        })
    }

    /// What is known about `at`, where a run may start or a comment end.
    fn separator(&mut self, text: &[u8], at: usize) -> Known {
        let nests = self.dialect == Dialect::PostgreSql;
        let (next, second) = (&self.known[(at + 1) % 2], &self.known[at % 2]);
        let mut known = Known {
            run: None,
            close: next.close,
        };
        match (text[at], text.get(at + 1)) {
            (b'*', Some(b'/')) => {
                let close = Close {
                    run: second.run.unwrap_or(Run::none(at + 2)),
                    outer: second.close.filter(|_| nests),
                };
                // The place behind all that are still referred to, so that
                // the list grows with the nesting only: an outer `*/` has a
                // lower place than its inner ones.
                let place = |close: Option<NonZeroU32>| close.map_or(0, |at| at.get() as usize);
                let used = if nests {
                    place(next.close).max(place(second.close))
                } else {
                    usize::from(place(next.close) == 1)
                };
                match self.closes.get_mut(used) {
                    Some(free) => *free = close,
                    None => self.closes.push(close),
                }
                known.close = NonZeroU32::new(offset(used + 1));
            }
            (b'/', Some(b'*')) => {
                let end = self.close(second.close);
                known.run = end.map(|end| {
                    let executable = executable_content(text, at).map(|_| at);
                    end.run.behind_comment(executable)
                });
                if nests {
                    known.close = end.and_then(|end| end.outer);
                }
            }
            (b'-', Some(b'-')) | (b'#', _) if self.opens_line_comment(text, at) => {
                known.run = self.line_end.map(|end| end.behind_comment(None));
            }
            (byte, _) if is_space(byte) => {
                known.run = next.run.or(Some(Run::none(at + 1)));
                if byte == b'\n' || (byte == b'\r' && nests) {
                    self.line_end = known.run;
                }
            }
            _ => {}
        }
        known
    }

    fn opens_line_comment(&self, text: &[u8], at: usize) -> bool {
        match self.dialect {
            Dialect::PostgreSql => text[at] == b'-',
            Dialect::MySql => {
                text[at] == b'#'
                    || text
                        .get(at + 2)
                        .is_none_or(|byte| byte.is_ascii_control() || *byte == b' ')
            }
        }
    }
}

#[cfg(test)]
#[path = "separators_tests.rs"]
mod tests;
