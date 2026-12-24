//! A statement as each server reads the comments in it.
//!
//! PostgreSQL and SQLite skip every comment. MySQL executes the content of
//! `/*!80000 … */` from that version on, and of `/*! … */` always; MariaDB does
//! so except for the versions that only MySQL has had, and also executes
//! `/*m! … */`. A sixth digit belongs to the version for MariaDB, and for MySQL
//! from 8.1 on (8.4 and 9 included) if whitespace follows it; else it is
//! content. So one text is as many statements as it names versions, and one
//! server never mixes them.

use std::cell::Cell;

use super::parts::Sql;
use super::separators::{Dialect, is_space};
use super::source::Source;

/// The versions up to here are executed by every server in use.
const OLDEST: u32 = 50_000;

/// From this version to 99 999 a comment is for MySQL only.
const ONLY_MYSQL: u32 = 50_700;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Server {
    /// Up to 8.0.
    MySql,
    /// From 8.1 on.
    MySql81,
    MariaDb,
}

/// A comment that a server may execute.
struct Versioned {
    /// Whether it is written for MariaDB only.
    mariadb: bool,
    version: u32,
    /// Whether it has a sixth digit, and whether whitespace follows that: the
    /// servers read these otherwise.
    sixth: bool,
    spaced: bool,
    /// Where its content starts.
    content: usize,
}

impl Versioned {
    /// The one that starts at `opener`, as `server` reads its version: five
    /// digits, or six where they count. Fewer are no version but content.
    fn at(text: &[u8], opener: usize, server: Server) -> Option<Self> {
        let rest = text.get(opener..)?.strip_prefix(b"/*")?;
        let (mariadb, rest) = match rest.strip_prefix(b"m") {
            Some(rest) => (true, rest),
            None => (false, rest),
        };
        let rest = rest.strip_prefix(b"!")?;
        let found = rest
            .iter()
            .take(6)
            .take_while(|byte| byte.is_ascii_digit())
            .count();
        let sixth = found == 6;
        let spaced = sixth && rest.get(6).is_some_and(|byte| is_space(*byte));
        let digits = match (found, server) {
            (0..=4, _) => 0,
            (6, Server::MariaDb) => 6,
            (6, Server::MySql81) if spaced => 6,
            _ => 5,
        };
        let version = rest
            .iter()
            .take(digits)
            .fold(0, |version, digit| version * 10 + u32::from(digit - b'0'));
        Some(Self {
            mariadb,
            version,
            sixth,
            spaced,
            content: text.len() - rest.len() + digits,
        })
    }
}

impl Server {
    /// The first version that no server is expected to have: such a comment
    /// is written to be skipped by all.
    const fn beyond(self) -> u32 {
        match self {
            Self::MySql | Self::MySql81 => 99_000,
            Self::MariaDb => 200_000,
        }
    }

    /// Whether some version of this server executes the comment.
    fn may_execute(self, comment: &Versioned) -> bool {
        comment.version < self.beyond()
            && match self {
                Self::MySql | Self::MySql81 => !comment.mariadb,
                Self::MariaDb => {
                    comment.mariadb || !(ONLY_MYSQL..=99_999).contains(&comment.version)
                }
            }
    }
}

/// What the comments that were read hold for the servers read next.
#[derive(Default)]
struct Met {
    /// A version that MySQL reads otherwise from 8.1 on.
    spaced: Cell<bool>,
    /// One that MariaDB reads otherwise than MySQL.
    mariadb: Cell<bool>,
}

impl Met {
    fn note(&self, comment: &Versioned) {
        // MariaDB does not execute those from 5.7 on.
        let mariadb = comment.mariadb || comment.sixth || comment.version >= ONLY_MYSQL;
        self.spaced.set(self.spaced.get() || comment.spaced);
        self.mariadb.set(self.mariadb.get() || mariadb);
    }
}

/// Reads a text as one version of a server does.
struct Reader<'a> {
    source: Source<'a>,
    server: Server,
    version: u32,
    /// The next version that reads a comment otherwise.
    next: Cell<Option<u32>>,
    met: &'a Met,
}

impl Reader<'_> {
    /// The offset after the separators at `at`, with what the server executes
    /// read as text.
    fn skip(&self, mut at: usize) -> usize {
        loop {
            let read = self.source.run(at);
            at = if let Some(opener) = read.executable()
                && let Some(comment) = Versioned::at(self.source.text, opener, self.server)
            {
                self.met.note(&comment);
                if !self.server.may_execute(&comment) {
                    self.source.behind_skipped(comment.content)
                } else if comment.version <= self.version {
                    comment.content
                } else {
                    let next = self.next.get();
                    self.next.set(Some(
                        next.map_or(comment.version, |next| next.min(comment.version)),
                    ));
                    self.source.behind_skipped(comment.content)
                }
            } else if self.source.closes_comment(read.end()) {
                // Of a comment whose content was read.
                read.end() + 2
            } else {
                return read.end();
            };
        }
    }
}

/// Whether a statement with one of the forms of the `forms` module starts at
/// `at`, behind a `;`, as one of the servers reads it.
pub(super) fn starts_statement(source: Source<'_>, at: usize) -> bool {
    let versioned = Cell::new(false);
    let skip = |at: usize| {
        let read = source.run(at);
        if read.executable().is_some() || source.closes_comment(read.end()) {
            versioned.set(true);
        }
        read.end()
    };
    if Sql::new(source.text, &skip, source.budget).starts_statement(at) {
        return true;
    }
    let met = Met::default();
    source.dialect == Dialect::MySql
        && versioned.get()
        && (reads_as(source, Server::MySql, &met, at)
            || (met.spaced.get() && reads_as(source, Server::MySql81, &met, at))
            || (met.mariadb.get() && reads_as(source, Server::MariaDb, &met, at)))
}

/// [`starts_statement`] for each version of `server` that reads the text
/// otherwise than the one before.
fn reads_as(source: Source<'_>, server: Server, met: &Met, at: usize) -> bool {
    let mut next = Some(OLDEST);
    while let Some(version) = next
        && !source.budget.is_spent()
    {
        let reader = Reader {
            source,
            server,
            version,
            next: Cell::new(None),
            met,
        };
        let skip = |at: usize| reader.skip(at);
        let sql = Sql::new(source.text, &skip, source.budget).with_executed_comment();
        if sql.starts_statement(at) {
            return true;
        }
        next = reader.next.get();
    }
    false
}

#[cfg(test)]
#[path = "versions_tests.rs"]
mod tests;
