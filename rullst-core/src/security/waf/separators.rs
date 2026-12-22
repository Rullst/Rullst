//! Where the whitespace and comments between two words of SQL end, for the
//! texts [`Ruleset::V13_1`](super::Ruleset::V13_1) reads as a database does.
//!
//! The runs are found once per text, from its end to its start: what a
//! comment ends at lies further on and is known already. So the cost is
//! linear however many comments a text opens, nests or leaves open.

use std::cell::Cell;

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
    /// Whether it holds one that MySQL or MariaDB may execute (`/*! … */`).
    pub(super) executable: bool,
}

fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

impl Run {
    pub(super) fn none(at: usize) -> Self {
        Self {
            end: offset(at),
            comment: false,
            executable: false,
        }
    }

    /// The offset after the run.
    pub(super) fn end(self) -> usize {
        self.end as usize
    }

    fn behind_comment(self, executable: bool) -> Self {
        Self {
            comment: true,
            executable: self.executable || executable,
            ..self
        }
    }
}

/// Whitespace runs up to this length are read where they stand instead of
/// being stored, unless a comment follows them.
const SHORT: usize = 16;

/// The runs of a text, as each [`Dialect`] reads them, from the last to the
/// first: those with a comment and the long ones.
pub(super) struct Separators<'a> {
    text: &'a [u8],
    runs: [Vec<(u32, Run)>; 2],
    /// Whether a comment has been met since [`Separators::same_for_all`].
    met_comment: Cell<bool>,
}

impl<'a> Separators<'a> {
    /// Reads `text` from its end down to `from`.
    pub(super) fn of(text: &'a [u8], from: usize) -> Self {
        let mut readers = DIALECTS.map(Reader::new);
        for at in (from..text.len()).rev() {
            for reader in &mut readers {
                reader.step(text, at);
            }
        }
        Self {
            text,
            runs: readers.map(|reader| reader.runs),
            met_comment: Cell::new(false),
        }
    }

    /// Whether every run asked for since the last call is the same in each
    /// dialect: none started a comment.
    pub(super) fn same_for_all(&self) -> bool {
        !self.met_comment.replace(false)
    }

    /// Drops the runs before `at`, which keeps those that the callers ask
    /// for next at the end of the list.
    pub(super) fn forget_before(&mut self, at: usize) {
        for runs in &mut self.runs {
            while runs.last().is_some_and(|(start, _)| (*start as usize) < at) {
                runs.pop();
            }
        }
    }

    /// The run at `at`, which must not lie behind a whitespace byte.
    pub(super) fn at(&self, dialect: Dialect, at: usize) -> Run {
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
            return short;
        }
        self.met_comment.set(true);
        let runs = match dialect {
            Dialect::MySql => &self.runs[0],
            Dialect::PostgreSql => &self.runs[1],
        };
        find(runs, at).unwrap_or(short)
    }
}

/// The run stored for `at`. The list falls, and most callers ask for a run
/// near its end, so the search widens from there.
fn find(runs: &[(u32, Run)], at: usize) -> Option<Run> {
    let mut width = 1;
    let near = loop {
        let near = runs.get(runs.len().saturating_sub(width)..)?;
        if near.len() == runs.len() || near.first().is_some_and(|(start, _)| *start as usize >= at)
        {
            break near;
        }
        width *= 2;
    };
    near.binary_search_by(|(start, _)| at.cmp(&(*start as usize)))
        .ok()
        .and_then(|index| near.get(index))
        .map(|(_, run)| *run)
}

/// A `*/` that no `/*` behind it has taken: the run after it, and the next
/// such `*/`.
#[derive(Clone, Copy)]
struct Close {
    run: Run,
    outer: Option<u32>,
}

/// What a reader knows about an offset: the run that starts there (`None`
/// where a word or another byte does), and the `*/` that ends a comment whose
/// content starts there.
#[derive(Clone, Copy)]
struct Known {
    run: Option<Run>,
    close: Option<u32>,
}

struct Reader {
    dialect: Dialect,
    runs: Vec<(u32, Run)>,
    closes: Vec<Close>,
    /// What is known about the next offset, and about the one after it.
    next: Known,
    second: Known,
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
            runs: Vec::new(),
            closes: Vec::new(),
            next: known,
            second: known,
            line_end: None,
        }
    }

    fn step(&mut self, text: &[u8], at: usize) {
        let byte = text[at];
        let mut known = Known {
            run: None,
            close: self.next.close,
        };
        if is_space(byte) || matches!(byte, b'/' | b'*' | b'-' | b'#') {
            self.separator(text, at, &mut known);
            // Nothing asks for a run that starts inside one: see
            // `Separators::at`.
            if let Some(run) = known.run
                && (run.comment || run.end() > at + SHORT)
                && !at
                    .checked_sub(1)
                    .is_some_and(|before| is_space(text[before]))
            {
                self.runs.push((offset(at), run));
            }
        }
        self.second = self.next;
        self.next = known;
    }

    /// What is known about `at`, where a run may start or a comment end.
    fn separator(&mut self, text: &[u8], at: usize, known: &mut Known) {
        let nests = self.dialect == Dialect::PostgreSql;
        match (text[at], text.get(at + 1)) {
            (b'*', Some(b'/')) => {
                known.close = u32::try_from(self.closes.len()).ok();
                self.closes.push(Close {
                    run: self.second.run.unwrap_or(Run::none(at + 2)),
                    outer: self.second.close,
                });
            }
            (b'/', Some(b'*')) => {
                let end = self
                    .second
                    .close
                    .and_then(|index| self.closes.get(index as usize));
                known.run = end.map(|end| {
                    let executable =
                        matches!(text.get(at + 2..), Some([b'!', ..] | [b'm', b'!', ..]));
                    end.run.behind_comment(executable)
                });
                if nests {
                    known.close = end.and_then(|end| end.outer);
                }
            }
            (b'-', Some(b'-')) | (b'#', _) if self.opens_line_comment(text, at) => {
                known.run = self.line_end.map(|end| end.behind_comment(false));
            }
            (byte, _) if is_space(byte) => {
                known.run = self.next.run.or(Some(Run::none(at + 1)));
                if byte == b'\n' || (byte == b'\r' && nests) {
                    self.line_end = known.run;
                }
            }
            _ => {}
        }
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
