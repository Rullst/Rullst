//! The table of the `statements` module: which words the servers let stand in
//! which statement, and what must follow them.
//!
//! The words are those of the grammars of MySQL 8.0, MariaDB 11.3, PostgreSQL
//! 16 and SQLite.

use super::detect::SCHEMA_OBJECTS;

/// One way in which a statement goes on behind its verb: the phrases that may
/// follow in any order, and what must come behind them.
pub(super) struct Form {
    pub(super) options: &'static [&'static str],
    pub(super) then: Then,
}

/// What makes the words before it a statement.
#[derive(Clone, Copy)]
pub(super) enum Then {
    /// One of these phrases.
    Words(&'static [&'static str]),
    /// One of these phrases, if any is named, then table names and the end of
    /// the statement.
    Tables(&'static [&'static str]),
    /// A table and the rows to write into it.
    Rows,
    /// Tables to delete from, `from`, and the same tables.
    Targets,
    /// Tables, `set`, and a column with its value.
    Assignments,
    /// Columns and `from`, behind an option.
    Columns,
    /// A name, `as`, and a query in parentheses.
    Query,
    /// One of the first phrases, a name, and one of the second.
    Named(&'static [&'static str], &'static [&'static str]),
    /// `into`, a table, `using`, another one and `on`.
    Merge,
    /// A program that the server runs.
    Program,
    /// A block of code between `$` signs.
    Block,
}

const fn form(options: &'static [&'static str], then: Then) -> Form {
    Form { options, then }
}

const WRITES: &[&str] = &[
    "low_priority",
    "high_priority",
    "delayed",
    "ignore",
    "or ignore",
    "or replace",
    "or rollback",
    "or abort",
    "or fail",
];

const DELETES: &[&str] = &["low_priority", "quick", "ignore"];

/// The options that English shares: "select all files from Downloads".
pub(super) const ENGLISH: &[&str] = &["all", "distinct", "unique"];

const INSERT: &[Form] = &[
    form(WRITES, Then::Words(&["into"])),
    form(WRITES, Then::Rows),
];

const REPLACE: &[Form] = &[
    form(WRITES, Then::Words(&["into"])),
    form(WRITES, Then::Rows),
];

const UPDATE: &[Form] = &[form(WRITES, Then::Assignments)];

const DELETE: &[Form] = &[
    form(DELETES, Then::Words(&["from"])),
    form(DELETES, Then::Targets),
];

const SELECT: &[Form] = &[form(
    &[
        "all",
        "distinct",
        "unique",
        "distinctrow",
        "high_priority",
        "straight_join",
        "sql_small_result",
        "sql_big_result",
        "sql_buffer_result",
        "sql_calc_found_rows",
        "sql_cache",
        "sql_no_cache",
    ],
    Then::Columns,
)];

const WITH: &[Form] = &[form(&["recursive"], Then::Query)];

const TRUNCATE: &[Form] = &[
    form(&[], Then::Words(&["table"])),
    form(&[], Then::Tables(&[])),
];

const VALUES: &[Form] = &[form(&[], Then::Words(&["row ("]))];

const MERGE: &[Form] = &[form(&[], Then::Merge)];

const COPY: &[Form] = &[form(&[], Then::Program)];

const DO: &[Form] = &[form(&[], Then::Block)];

const DROP: &[Form] = &[
    form(&[], Then::Words(SCHEMA_OBJECTS)),
    form(
        &["temporary", "foreign"],
        Then::Words(&["table", "materialized view", "event trigger"]),
    ),
    form(
        &["temporary"],
        Then::Tables(&["tables if exists", "tables"]),
    ),
];

const ALTER: &[Form] = &[
    form(&[], Then::Words(SCHEMA_OBJECTS)),
    form(
        &["online", "offline", "ignore", "foreign"],
        Then::Words(&[
            "system set",
            "system reset",
            "table",
            "materialized view",
            "event trigger",
            "sql security definer view",
            "sql security invoker view",
            "definer =",
            "algorithm =",
        ]),
    ),
];

const CREATE: &[Form] = &[
    form(&["or replace"], Then::Words(SCHEMA_OBJECTS)),
    form(
        &[
            "or replace",
            "temporary",
            "temp",
            "local temporary",
            "local temp",
            "global temporary",
            "global temp",
            "unlogged",
            "recursive",
            "materialized",
            "constraint",
            "sql security definer",
            "sql security invoker",
        ],
        Then::Words(&[
            "table",
            "view",
            "trigger",
            "foreign table",
            "virtual table",
            "event trigger",
            "aggregate function",
            "definer =",
            "algorithm =",
        ]),
    ),
    form(
        &[
            "or replace",
            "online",
            "offline",
            "unique",
            "fulltext",
            "spatial",
            "vector",
        ],
        Then::Words(&["index"]),
    ),
    form(&["or replace"], Then::Named(&["event"], &["on schedule"])),
    form(
        &["or replace"],
        Then::Named(&["server"], &["foreign data wrapper"]),
    ),
];

/// The forms of the statement that starts with `verb`; none for another word.
pub(super) fn forms_of(verb: &[u8]) -> &'static [Form] {
    match verb {
        b"insert" => INSERT,
        b"replace" => REPLACE,
        b"update" => UPDATE,
        b"delete" => DELETE,
        b"select" => SELECT,
        b"with" => WITH,
        b"truncate" => TRUNCATE,
        b"drop" => DROP,
        b"alter" => ALTER,
        b"create" => CREATE,
        b"values" => VALUES,
        b"merge" => MERGE,
        b"copy" => COPY,
        b"do" => DO,
        _ => &[],
    }
}

/// Whether a server reserves a word, so that it names nothing without quotes.
pub(super) fn is_reserved(word: &[u8]) -> bool {
    matches!(
        word,
        b"all"
            | b"and"
            | b"as"
            | b"both"
            | b"by"
            | b"default"
            | b"each"
            | b"for"
            | b"from"
            | b"if"
            | b"in"
            | b"into"
            | b"is"
            | b"key"
            | b"keys"
            | b"not"
            | b"on"
            | b"or"
            | b"set"
            | b"to"
            | b"values"
            | b"where"
            | b"with"
    )
}

/// Whether a sentence has the word where a table is named: "insert the values
/// (1, 2)".
pub(super) fn is_article(word: &[u8]) -> bool {
    matches!(
        word,
        b"a" | b"an"
            | b"another"
            | b"any"
            | b"at"
            | b"every"
            | b"her"
            | b"his"
            | b"it"
            | b"its"
            | b"my"
            | b"no"
            | b"of"
            | b"our"
            | b"some"
            | b"that"
            | b"the"
            | b"their"
            | b"them"
            | b"these"
            | b"this"
            | b"those"
            | b"your"
            | b"o"
            | b"os"
            | b"um"
            | b"uma"
            | b"seu"
            | b"sua"
            | b"seus"
            | b"suas"
    )
}
