//! Statements chained behind a `;` in the forms that stand beside those of
//! 13.0.0: with the words a server lets stand between the verb and what
//! follows it (`create or replace view`), or without a word it does not need
//! (`insert users values (1)`). For
//! [`Ruleset::V13_1`](super::Ruleset::V13_1) only.
//!
//! The `forms` module lists them and `parts` reads their words. A form that
//! ordinary text shares ("; insert a value") is read further, until what
//! follows is SQL and no sentence.

use super::detect::is_word_byte;
use super::forms::{ENGLISH, Form, Then, forms_of};
use super::parts::{Sql, bare};
use super::prose::{LITERALS, Reading, Rest, read};
use super::truncate::{empties_tables, ends, name_end};

/// How many tables or columns are read in a row. More of them are no sentence.
const PARTS: usize = 16;

/// How far `set` is looked for behind a joined table.
const JOINED: usize = 256;

/// What may stand between a table and its `set` or `where`.
const CLAUSES: &[&str] = &[
    "indexed by",
    "not indexed",
    "use index",
    "use key",
    "force index",
    "force key",
    "ignore index",
    "ignore key",
    "for portion of",
];

/// The longest value read; one that is undecided there is no prose.
const VALUE: usize = 64;

/// Whether one of the `forms` goes on at `at`, behind the verb. `skip` finds
/// the offset after the separators at an offset.
pub(super) fn completes(
    text: &[u8],
    skip: &impl Fn(usize) -> usize,
    forms: &[Form],
    at: usize,
) -> bool {
    if forms.is_empty() {
        return false;
    }
    let (sql, start) = (Sql { text, skip }, skip(at));
    // Every form goes on with a word, a name or a parenthesis.
    let goes_on = |byte: &u8| is_word_byte(*byte) || b"`\"(.*'@".contains(byte);
    text.get(start).is_some_and(goes_on) && forms.iter().any(|form| sql.form(form, start))
}

impl<S: Fn(usize) -> usize> Sql<'_, S> {
    fn form(&self, form: &Form, start: usize) -> bool {
        let mut at = start;
        let (mut english, mut all) = (true, true);
        // MySQL lets an option be repeated.
        while let Some((option, end)) = self.any(at, form.options) {
            english &= ENGLISH.contains(&option);
            all &= option == "all";
            at = end;
        }
        match form.then {
            Then::Words(phrases) => self.any(at, phrases).is_some(),
            Then::Tables(phrases) => {
                let names = self.any(at, phrases).map(|(_, end)| end);
                (phrases.is_empty() || names.is_some())
                    && empties_tables(self.text, self.skip, names.unwrap_or(at))
            }
            Then::Rows => self.rows(at, at > start).unwrap_or(false),
            Then::Targets => self.targets(at).unwrap_or(false),
            Then::Assignments => self.assignments(at).unwrap_or(false),
            // Without an option the detector's own scan reads the columns.
            Then::Columns if at == start => false,
            // "select all files from Downloads"
            Then::Columns if all => {
                self.byte(at) == b'*'
                    || self.word(self.opened(at), "select").is_some()
                    || self.calls(at)
            }
            Then::Columns => self.columns(at, !english).unwrap_or(false),
            // PostgreSQL lets a query be named `recursive`.
            Then::Query => [at, start]
                .iter()
                .any(|at| self.query(*at).unwrap_or(false)),
        }
    }

    /// A table and its rows; `sure` says that an option stood before it.
    fn rows(&self, at: usize, sure: bool) -> Option<bool> {
        let (_, end) = self.table(at)?;
        if !b"(pvswt".contains(&self.byte(end)) {
            return None;
        }
        let table = self.partition(end);
        let columns = self.names(table);
        let at = columns.unwrap_or(table);
        if let Some((_, end)) = self.any(at, &["values row", "values", "value"]) {
            return Some(self.values(self.sign(end, b'(')?));
        }
        if let Some(end) = self.word(at, "set") {
            return Some(self.assigns(end));
        }
        let inner = self.opened(at);
        if let Some(end) = self.word(inner, "select") {
            return self.columns(self.options(end), true);
        }
        if let Some(end) = self.word(inner, "with") {
            return self.query(end);
        }
        // Without columns it is also "insert data table below".
        if columns.is_none() && !sure {
            return None;
        }
        let source = self.word(inner, "table")?;
        let (_, end) = self.name(source)?;
        Some(ends(self.text, self.skip, end) || self.word(end, "on").is_some())
    }

    /// The options of a `select`.
    fn options(&self, mut at: usize) -> usize {
        for form in forms_of(b"select") {
            while let Some((_, end)) = self.any(at, form.options) {
                at = end;
            }
        }
        at
    }

    /// Whether the values at `at`, behind their parenthesis, are SQL: one of
    /// them is neither a word nor prose, or there is none.
    fn values(&self, mut at: usize) -> bool {
        if self.sign(at, b')').is_some() {
            return true;
        }
        loop {
            let (reading, end) = self.value(at);
            if reading == Reading::Call {
                return true;
            }
            let next = match self.byte(end) {
                b',' => Some((self.skip)(end + 1)),
                // The next row.
                b')' => self
                    .sign((self.skip)(end + 1), b',')
                    .and_then(|end| self.sign(end, b'(')),
                _ => None,
            };
            let Some(next) = next else {
                return false;
            };
            at = next;
        }
    }

    /// How a value reads, and the offset of the `,` or `)` behind it.
    fn value(&self, mut at: usize) -> (Reading, usize) {
        let mut bytes = [0; VALUE];
        let mut length = 0;
        while let Some(byte) = self.text.get(at).copied()
            && !matches!(byte, b',' | b')' | b';')
        {
            let next = (self.skip)(at);
            if let Some(place) = bytes.get_mut(length) {
                *place = byte;
                length += 1;
            }
            at = if next > at { next } else { at + 1 };
        }
        let rest = if length < VALUE {
            Rest::Read
        } else {
            Rest::Cut
        };
        let reading = read(bytes.get(..length).unwrap_or_default(), rest, false);
        (reading, at)
    }

    /// Whether a column and `=` stand at `at`, behind `set`.
    fn assigns(&self, at: usize) -> bool {
        let end = self.names(at).or_else(|| {
            let (_, end) = name_end(self.text, self.skip, at)?;
            Some((self.skip)(end))
        });
        end.is_some_and(|end| {
            matches!(self.byte(end), b'=' | b'[')
                || (self.byte(end) == b':' && self.byte(end + 1) == b'=')
        })
    }

    fn query(&self, at: usize) -> Option<bool> {
        let (_, end) = self.name(at)?;
        let at = self.names(end).unwrap_or(end);
        let at = self.word(at, "as")?;
        let at = self
            .any(at, &["not materialized", "materialized"])
            .map_or(at, |(_, end)| end);
        let inner = self.opened(self.sign(at, b'(')?);
        let verbs = ["select", "insert", "update", "delete", "with", "values ("];
        let table = self.word(inner, "table").and_then(|at| self.name(at));
        if table.is_some_and(|(_, end)| self.byte(end) == b')') {
            return Some(true);
        }
        Some(verbs.iter().any(|verb| {
            match verb.strip_suffix(" (") {
                Some(verb) => self
                    .word(inner, verb)
                    .is_some_and(|end| self.byte(end) == b'('),
                None => self.word(inner, verb).is_some(),
            }
        }))
    }

    /// Columns, and `from` with a table. With `sure`, any value will do.
    fn columns(&self, mut at: usize, sure: bool) -> Option<bool> {
        for _ in 0..PARTS {
            if self.byte(at) == b'*'
                || (sure
                    && matches!(
                        self.byte(at),
                        b'@' | b'(' | b'\'' | b'"' | b'-' | b'0'..=b'9'
                    ))
            {
                return Some(true);
            }
            at = self.opened(at);
            if self.word(at, "select").is_some() {
                return Some(true);
            }
            while b"+-~!".contains(&self.byte(at)) {
                at = (self.skip)(at + 1);
            }
            let start = at;
            let end = self.operand(at)?;
            let name = self.text.get(start..end)?;
            if self.calls(at) {
                return Some(true);
            }
            at = (self.skip)(end);
            if sure && (self.byte(at) == b'(' || LITERALS.contains(&name)) {
                return Some(true);
            }
            loop {
                at = self.closed(at);
                if !b"+-*/%|&^".contains(&self.byte(at)) {
                    break;
                }
                at = (self.skip)(at + 1);
                at = self.operand(at).map_or(at, self.skip);
            }
            if sure {
                at = self.alias(at).map_or(at, |(_, end)| end);
            }
            if let Some(end) = self.word(at, "from") {
                return Some(self.byte(end) == b'(' || self.table(end).is_some());
            }
            at = self.sign(at, b',')?;
        }
        Some(true)
    }

    fn join(&self, at: usize) -> bool {
        let mut at = at;
        for _ in 0..3 {
            match self.any(
                at,
                &[
                    "natural", "inner", "cross", "left", "right", "full", "outer",
                ],
            ) {
                Some((_, end)) => at = end,
                None => break,
            }
        }
        self.any(at, &["join", "straight_join"]).is_some()
    }

    fn targets(&self, mut at: usize) -> Option<bool> {
        let mut targets = [b"".as_slice(); PARTS];
        let mut more = false;
        for target in &mut targets {
            let (last, end) = name_end(self.text, self.skip, at)?;
            *target = bare(self.text.get(last..end)?);
            at = (self.skip)(end);
            // `delete a.* from a`
            if self.byte(at) == b'.' {
                // `a.*/*!x*/`: this `*/` ends no comment.
                let star = Some(at + 1).filter(|at| self.byte(*at) == b'*');
                at = self.sign(star.or_else(|| self.sign(at, b'.'))?, b'*')?;
            }
            let next = self.sign(at, b',');
            more = next.is_some();
            let Some(end) = next else {
                break;
            };
            at = end;
        }
        if more {
            return Some(true);
        }
        at = self.word(at, "from")?;
        for _ in 0..PARTS {
            at = self.opened(at);
            if self.word(at, "select").is_some() {
                return Some(true);
            }
            let (last, end) = name_end(self.text, self.skip, at)?;
            let table = bare(self.text.get(last..end)?);
            let end = self.closed(self.partition((self.skip)(end)));
            // "delete photos from photos of 2019" goes on otherwise.
            let goes_on = |at: usize| {
                ends(self.text, self.skip, at)
                    || self.byte(at) == b','
                    || self.any(at, &["where", "order by", "limit"]).is_some()
                    || self.any(at, CLAUSES).is_some()
            };
            let (alias, behind) = self.alias(end).unwrap_or((table, end));
            let behind = self.closed(behind);
            if self.join(end) || self.join(behind) {
                return Some(true);
            }
            if (targets.contains(&table) && goes_on(end))
                || (targets.contains(&alias) && goes_on(behind))
            {
                return Some(true);
            }
            at = self.sign(end, b',').or_else(|| self.sign(behind, b','))?;
        }
        Some(true)
    }

    fn assignments(&self, mut at: usize) -> Option<bool> {
        for _ in 0..PARTS {
            at = self.opened(self.word(at, "only").unwrap_or(at));
            if self.word(at, "select").is_some() {
                return Some(self.sets_later(at));
            }
            let (_, end) = self.table(at)?;
            if !is_word_byte(self.byte(end)) && !b",)*`\"".contains(&self.byte(end)) {
                return None;
            }
            at = self.partition(end);
            while let Some(end) = self.sign(at, b')').or_else(|| self.sign(at, b'*')) {
                at = end;
            }
            // Behind the table, and behind its alias if it has one.
            for _ in 0..2 {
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

    /// Whether `set` follows in the statement, or the statement is longer than
    /// is read.
    fn sets_later(&self, at: usize) -> bool {
        let mut quote = None;
        for at in at..at + JOINED {
            match self.text.get(at) {
                None => return false,
                Some(b';') if quote.is_none() => return false,
                Some(byte) if quote == Some(*byte) => quote = None,
                Some(byte @ (b'\'' | b'"' | b'`')) if quote.is_none() => quote = Some(*byte),
                Some(b's') if self.word(at, "set").is_some_and(|end| self.assigns(end)) => {
                    return true;
                }
                Some(_) => {}
            }
        }
        true
    }
}

#[cfg(test)]
#[path = "statements_tests.rs"]
mod tests;
