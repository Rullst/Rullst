//! Statements chained behind a `;` in the forms that stand beside those of
//! 13.0.0: with the words a server lets stand between the verb and what
//! follows it (`create or replace view`), or without a word it does not need
//! (`insert users values (1)`). For
//! [`Ruleset::V13_1`](super::Ruleset::V13_1) only.
//!
//! The `forms` module lists them and `parts` reads their words. A form that
//! ordinary text shares ("; insert a value") is read further, until what
//! follows is SQL and no sentence.

use super::budget::LOOKUP;
use super::detect::is_word_byte;
use super::forms::{ENGLISH, Form, Then, forms_of};
use super::parts::{Sql, bare};
use super::prose::{LITERALS, Reading, Rest, read};

/// How many tables or columns are read in a row. More of them are no sentence.
pub(super) const PARTS: usize = 16;

/// What may stand between a table and its `set` or `where`.
pub(super) const CLAUSES: &[&str] = &[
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

impl<S: Fn(usize) -> usize> Sql<'_, S> {
    /// Whether a statement with one of the forms starts at `at`, behind the
    /// `;` and in parentheses or not.
    pub(super) fn starts_statement(&self, at: usize) -> bool {
        let start = self.skip(at);
        let at = self.opened(start);
        let (verb, end) = self.verb(at);
        // Only these stand in parentheses.
        if at > start && !matches!(verb, b"select" | b"with" | b"values") {
            return false;
        }
        let forms = forms_of(verb);
        if forms.is_empty() {
            return false;
        }
        let start = self.skip(end);
        forms.iter().any(|form| self.form(form, start))
    }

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
                (phrases.is_empty() || names.is_some()) && self.empties_tables(names.unwrap_or(at))
            }
            Then::Named(objects, words) => self.any(at, objects).is_some_and(|(_, end)| {
                let name = self.phrase(end, "if not exists").unwrap_or(end);
                self.name(name)
                    .is_some_and(|(_, end)| self.any(end, words).is_some())
            }),
            Then::Rows => self.rows(at, at > start || self.no_prose).unwrap_or(false),
            Then::Targets => self.targets(at).unwrap_or(false),
            Then::Assignments => self.assignments(at).unwrap_or(false),
            Then::Columns if at == start && !self.no_prose => self.plain_columns(at),
            // "select all files from Downloads"
            Then::Columns if all && !self.no_prose => {
                self.byte(at) == b'*'
                    || self.word(self.opened(at), "select").is_some()
                    || self.calls(at)
            }
            Then::Columns => self.columns(at, !english || self.no_prose).unwrap_or(false),
            Then::Query => {
                // PostgreSQL lets a query be named `recursive`.
                let named = self.byte(at) == b'(' || self.word(at, "as").is_some();
                self.query(if named { start } else { at }).unwrap_or(false)
            }
            Then::Merge => self.merges(at).unwrap_or(false),
            Then::Program => self.runs_program(at),
            Then::Block => self.opens_block(at),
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
        Some(self.ends(self.closed(end)) || self.word(end, "on").is_some())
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
    pub(super) fn values(&self, mut at: usize) -> bool {
        if self.sign(at, b')').is_some() {
            return true;
        }
        loop {
            let (reading, end) = self.value(at);
            if reading == Reading::Call {
                return true;
            }
            let next = self.sign(end, b',').or_else(|| {
                // The next row.
                let next = self.sign(self.sign(end, b')')?, b',')?;
                self.sign(next, b'(')
            });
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
        while !self.is_end(at) && !matches!(self.byte(at), b',' | b')' | b';') {
            if let Some(place) = bytes.get_mut(length) {
                *place = self.byte(at);
                length += 1;
            }
            let next = self.skip(at);
            at = if next > at { next } else { at + 1 };
        }
        let rest = if length < VALUE {
            Rest::Read
        } else {
            Rest::Cut
        };
        self.budget.charge(LOOKUP);
        let reading = read(bytes.get(..length).unwrap_or_default(), rest, false);
        (reading, at)
    }

    /// Whether a column and `=` stand at `at`, behind `set`.
    pub(super) fn assigns(&self, at: usize) -> bool {
        let end = self
            .names(at)
            .or_else(|| self.name_end(at).map(|(_, end)| self.skip(end)));
        end.is_some_and(|end| matches!(self.byte(end), b'=' | b'[') || self.starts_with(end, b":="))
    }

    fn query(&self, at: usize) -> Option<bool> {
        let (_, end) = self.name(at)?;
        let at = self.names(end).unwrap_or(end);
        let at = self.word(at, "as")?;
        let at = self
            .any(at, &["not materialized", "materialized"])
            .map_or(at, |(_, end)| end);
        let inner = self.opened(self.sign(at, b'(')?);
        let table = self.word(inner, "table").and_then(|at| self.name(at));
        if table.is_some_and(|(_, end)| self.byte(end) == b')') {
            return Some(true);
        }
        let verbs = ["select", "insert", "update", "delete", "with", "values ("];
        Some(self.any(inner, &verbs).is_some())
    }

    /// The columns that 13.0.0 reads, here with comments between them, and a
    /// function that is called.
    fn plain_columns(&self, mut at: usize) -> bool {
        if matches!(
            self.byte(at),
            b'*' | b'@' | b'(' | b'\'' | b'"' | b'0'..=b'9'
        ) || self.calls_plainly(at)
        {
            return true;
        }
        loop {
            let end = self.run(at, |byte| is_word_byte(byte) || byte == b'.');
            if end == at {
                return false;
            }
            at = self.skip(end);
            match self.sign(at, b',') {
                Some(end) => at = end,
                None => return self.word(at, "from").is_some(),
            }
        }
    }

    /// Columns, and `from` with a table. With `sure`, any value will do.
    fn columns(&self, mut at: usize, sure: bool) -> Option<bool> {
        // `distinct on (id)` of PostgreSQL.
        if self.phrase(at, "on (").is_some() {
            return Some(true);
        }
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
                at = self.skip(at + 1);
            }
            let start = at;
            let end = self.operand(at)?;
            if self.calls(at) {
                return Some(true);
            }
            let name = self.between(start, end);
            at = self.skip(end);
            // `u.*`
            if sure && (self.byte(at) == b'(' || LITERALS.contains(&name))
                || self.starts_with(at, b".*")
            {
                return Some(true);
            }
            loop {
                at = self.closed(at);
                at = if self.starts_with(at, b"::") {
                    self.skip(at + 2)
                } else if b"+-*/%|&^=<>!~".contains(&self.byte(at)) {
                    self.skip(at + 1)
                } else {
                    break;
                };
                if sure && self.byte(at) == b'(' {
                    return Some(true);
                }
                at = self.operand(at).map_or(at, |end| self.skip(end));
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

    pub(super) fn join(&self, at: usize) -> bool {
        let mut at = at;
        let kinds = [
            "natural", "inner", "cross", "left", "right", "full", "outer",
        ];
        for _ in 0..3 {
            match self.any(at, &kinds) {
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
            let (last, end) = self.name_end(at)?;
            *target = bare(self.between(last, end));
            at = self.skip(end);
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
            let (last, end) = self.name_end(at)?;
            let table = bare(self.between(last, end));
            let end = self.closed(self.partition(self.skip(end)));
            // "delete photos from photos of 2019" goes on otherwise.
            let goes_on = |at: usize| {
                self.ends(at)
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
}

#[cfg(test)]
#[path = "statements_tests.rs"]
mod tests;
