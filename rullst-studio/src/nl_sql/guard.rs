//! Read-only SQL screening and model-output extraction for Studio's
//! natural-language-to-SQL assistant.
//!
//! The guard is a scanner with a word list, not a SQL parser. It refuses the
//! text it has no model for instead of guessing what a database would make of
//! it, and it does not vet functions. It is the first of two layers: the
//! executor runs every approved statement so that the database refuses a write
//! by itself (`super::executor`).

use std::fmt;

/// Maximum accepted SQL statement length in bytes.
pub const MAX_NL_SQL_BYTES: usize = 4096;

/// Maximum rows fetched and rendered from an approved read-only query.
pub const MAX_NL_SQL_ROWS: usize = 200;

/// Maximum accepted natural-language prompt length in bytes.
pub const MAX_NL_PROMPT_BYTES: usize = 1000;

/// Keywords that are never permitted in a Studio read-only SQL query.
const FORBIDDEN_KEYWORDS: &[&str] = &[
    "insert",
    "update",
    "delete",
    "drop",
    "alter",
    "create",
    "replace",
    "truncate",
    "merge",
    "upsert",
    "attach",
    "detach",
    "pragma",
    "vacuum",
    "reindex",
    "analyze",
    "copy",
    "grant",
    "revoke",
    "call",
    "exec",
    "execute",
    "do",
    "begin",
    "commit",
    "rollback",
    "savepoint",
    "release",
    "set",
    "reset",
    "lock",
    "unlock",
    "load",
    "load_file",
    "outfile",
    "dumpfile",
    "into",
    "prepare",
    "deallocate",
    "explain",
];

/// Keywords that are also string or numeric functions (`REPLACE(text, from,
/// to)` everywhere, MySQL's `INSERT(text, pos, len, new)` and
/// `TRUNCATE(number, places)`). Written as a call, the name directly followed
/// by `(`, no statement starts with them, so the call is accepted.
const CALLABLE_KEYWORDS: &[&str] = &["replace", "insert", "truncate"];

/// Keywords that only start a statement of their own, which none of the three
/// engines reads inside one that starts with `SELECT` or `WITH`. After any
/// other text than `(` or `)` they can only be a name, so an unqualified
/// column (`SELECT id, release FROM builds`) is accepted there. The words
/// that act inside a query (`into`, `lock`, a data-modifying CTE's `insert`,
/// `update`, `delete`, `merge` and `replace`) are not listed.
const STATEMENT_KEYWORDS: &[&str] = &[
    "drop",
    "alter",
    "create",
    "truncate",
    "attach",
    "detach",
    "pragma",
    "vacuum",
    "reindex",
    "analyze",
    "copy",
    "grant",
    "revoke",
    "call",
    "exec",
    "execute",
    "do",
    "begin",
    "commit",
    "rollback",
    "savepoint",
    "release",
    "set",
    "reset",
    "unlock",
    "load",
    "prepare",
    "deallocate",
    "explain",
];

/// Why a candidate SQL statement was refused by Studio's read-only guard.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum SqlGuardError {
    /// The SQL input was empty or only whitespace.
    Empty,
    /// The SQL input exceeded [`MAX_NL_SQL_BYTES`].
    TooLong,
    /// SQL comments (`--`, `/* */`, `#`) are disallowed to prevent obfuscation.
    CommentsDisallowed,
    /// Only a single SQL statement is allowed. A semicolon is refused
    /// wherever it stands, inside a quoted literal too; one at the very end
    /// is dropped.
    MultipleStatements,
    /// A quoted string or identifier was not terminated.
    UnclosedLiteral,
    /// The statement did not begin with `SELECT` or a `WITH ... SELECT` CTE,
    /// or used text the scanner does not model: `[`, `]` or a backslash
    /// anywhere (inside a quoted literal too), a `$` that does not start a
    /// numbered parameter, a control character other than tab and line feed,
    /// or, since 13.1.0-rc.2, a letter, `_` or `.` directly after a number with
    /// an exponent or a `0x`, `0o` or `0b` prefix.
    NotReadOnly,
    /// The statement contained a forbidden write, DDL, locking, or session
    /// keyword as a bare word. Since 13.1.0-rc.2 a name qualified by a table
    /// or schema (`builds.release`, `"b".set`), a call of `replace`, `insert`
    /// or `truncate` (`REPLACE(`), a quoted identifier, and an unqualified
    /// column named like a statement (`SELECT id, release`) are accepted. One
    /// named `insert`, `update`, `delete`, `merge`, `replace`, `upsert`,
    /// `into`, `lock`, `outfile`, `dumpfile` or `load_file` is still refused.
    ForbiddenKeyword(String),
}

impl fmt::Display for SqlGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("SQL query must not be empty."),
            Self::TooLong => write!(f, "SQL query exceeds the {MAX_NL_SQL_BYTES}-byte limit."),
            Self::CommentsDisallowed => {
                f.write_str("SQL comments (--, /* */, #) are not permitted in Studio SQL review.")
            }
            Self::MultipleStatements => f.write_str(
                "Only a single read-only SELECT statement is permitted; a semicolon is refused \
                 anywhere in it, inside a quoted literal too.",
            ),
            Self::UnclosedLiteral => f.write_str("SQL query contains an unclosed quoted literal."),
            Self::NotReadOnly => f.write_str(
                "Only single read-only SELECT or WITH ... SELECT queries are allowed, without \
                 `[`, `]`, a backslash, a `$` other than a numbered parameter, or control \
                 characters, inside a quoted literal too, with a space between a number and the \
                 next word, and with quotes around a name that starts like `1e5` or `0x1`.",
            ),
            Self::ForbiddenKeyword(word) => write!(
                f,
                "Keyword `{word}` is not permitted in a Studio read-only query. Studio compares \
                 bare words with a list and does not parse SQL, so a column of that name is \
                 refused too: qualify it with its table (`t.{word}`) or quote it."
            ),
        }
    }
}

impl std::error::Error for SqlGuardError {}

/// Extracts a raw SQL candidate from an AI response, stripping an optional
/// Markdown fenced code block (` ```sql ... ``` ` or ` ``` ... ``` `).
pub fn extract_sql_from_model_response(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(after_open) = trimmed.strip_prefix("```") {
        let body = after_open
            .split_once('\n')
            .map_or(after_open, |(_, rest)| rest);
        let without_close = match body.rfind("```") {
            Some(close) => &body[..close],
            None => body,
        };
        return without_close.trim().to_string();
    }
    trimmed.to_string()
}

/// Screens `raw` as a single, comment-free `SELECT` (or `WITH ... SELECT`)
/// query within [`MAX_NL_SQL_BYTES`], returning the normalized statement:
/// trimmed, with LF line endings and without a trailing semicolon.
///
/// CRLF and lone CR become LF before anything else, so the statement a page
/// shows and the one a browser posts back (browsers submit every line break
/// of a form value as CRLF) normalize to the same bytes.
///
/// This is a word scan, not a parser, and it is not what keeps a statement
/// from writing: Studio also runs the statement read-only in the database.
/// It refuses text it does not model (see [`SqlGuardError::NotReadOnly`] and
/// [`SqlGuardError::MultipleStatements`]) and bare words of its keyword list,
/// so it also refuses some valid read-only queries. It does not vet
/// functions: what a `SELECT` may call is decided by the database role.
pub fn validate_read_only_sql(raw: &str) -> Result<String, SqlGuardError> {
    let canonical = canonical_line_endings(raw);
    let trimmed = canonical.trim();
    if trimmed.is_empty() {
        return Err(SqlGuardError::Empty);
    }
    if trimmed.len() > MAX_NL_SQL_BYTES {
        return Err(SqlGuardError::TooLong);
    }

    let normalized = trimmed.strip_suffix(';').unwrap_or(trimmed).trim();
    if normalized.is_empty() {
        return Err(SqlGuardError::Empty);
    }

    let words = scan_sql_words(normalized.as_bytes())?;
    let Some(first) = words.first() else {
        return Err(SqlGuardError::NotReadOnly);
    };
    if first.text != "select"
        && !(first.text == "with" && words.iter().any(|word| word.text == "select"))
    {
        return Err(SqlGuardError::NotReadOnly);
    }

    for word in &words {
        if FORBIDDEN_KEYWORDS.contains(&word.text.as_str()) && !word.is_identifier() {
            return Err(SqlGuardError::ForbiddenKeyword(word.text.clone()));
        }
    }

    for pair in words.windows(2) {
        if pair[0].text == "for" && matches!(pair[1].text.as_str(), "share" | "key") {
            return Err(SqlGuardError::ForbiddenKeyword(format!(
                "{} {}",
                pair[0].text, pair[1].text
            )));
        }
    }

    Ok(normalized.to_string())
}

/// Rewrites CRLF and lone CR as LF.
fn canonical_line_endings(raw: &str) -> String {
    raw.replace("\r\n", "\n").replace('\r', "\n")
}

/// Refuses bytes whose meaning depends on the database or on a quoting rule
/// the scanner does not model, wherever they stand. SQLite quotes identifiers
/// with `[...]`; MySQL, and PostgreSQL in `E'...'` strings, read a backslash
/// as an escape, so `\'` does not end a string there; a NUL ends the text for
/// SQLite. A semicolon is the only statement separator of the three engines,
/// so text without one cannot be read as two statements by any of them.
fn refuse_unmodelled_bytes(bytes: &[u8]) -> Result<(), SqlGuardError> {
    for &byte in bytes {
        match byte {
            b';' => return Err(SqlGuardError::MultipleStatements),
            b'[' | b']' | b'\\' => return Err(SqlGuardError::NotReadOnly),
            b'\t' | b'\n' => {}
            control if control.is_ascii_control() => return Err(SqlGuardError::NotReadOnly),
            _ => {}
        }
    }
    Ok(())
}

/// One bare word of the statement, lowercased, and how it stands.
struct Word {
    text: String,
    /// Directly after `<name>.`, where `<name>` is itself a name: a bare word
    /// that starts after a separator, a qualified word, or an identifier in
    /// `"..."` or `` `...` ``. All three engines read a word there as a name,
    /// never as a keyword. A word after a number's `.` (`1.into`, `1e1.into`)
    /// is not qualified.
    qualified: bool,
    /// Directly followed by `(`.
    called: bool,
    /// Where no statement can start: not first, not after `)`, and after `(`
    /// only when the word is all the parentheses hold or a list goes on
    /// (`MAX(release)`), and not followed by `(`.
    inside: bool,
}

impl Word {
    /// Whether the word can only name a column, table or function here.
    fn is_identifier(&self) -> bool {
        let text = self.text.as_str();
        self.qualified
            || (self.called && CALLABLE_KEYWORDS.contains(&text))
            || (self.inside && STATEMENT_KEYWORDS.contains(&text))
    }
}

/// See [`Word::inside`].
fn stands_inside(before: &[u8], after: &[u8]) -> bool {
    let next = after.trim_ascii_start().first();
    match before.trim_ascii_end().last() {
        None | Some(b')') => false,
        Some(b'(') => matches!(next, Some(b')' | b',')),
        Some(_) => next != Some(&b'('),
    }
}

/// The end of the number that starts with the digit at `start`: decimal, with
/// or without a fraction and an exponent, or `0x`, `0o` and `0b`, and with `_`
/// between digits. Engines disagree on where a number ends when a letter, `_`
/// or `.` stands directly after its exponent or its prefixed digits, so that is
/// refused. Digits that end before a letter are only passed over: the scanner
/// reads the word there. Some engines read the two as one name (`2fa_codes`),
/// and none reads the word as anything the scanner does not see.
fn number_end(bytes: &[u8], start: usize) -> Result<usize, SqlGuardError> {
    let word_byte = |at: usize| {
        bytes
            .get(at)
            .is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
    };
    let digits_end = |mut at: usize, digit: fn(&u8) -> bool| {
        while bytes.get(at).is_some_and(digit)
            || (bytes.get(at) == Some(&b'_') && bytes.get(at + 1).is_some_and(digit))
        {
            at += 1;
        }
        at
    };
    let whole = |end: usize| match word_byte(end) || bytes.get(end) == Some(&b'.') {
        true => Err(SqlGuardError::NotReadOnly),
        false => Ok(end),
    };

    let prefixed: Option<fn(&u8) -> bool> = match (bytes[start], bytes.get(start + 1)) {
        (b'0', Some(b'x' | b'X')) => Some(u8::is_ascii_hexdigit),
        (b'0', Some(b'o' | b'O')) => Some(|byte| matches!(byte, b'0'..=b'7')),
        (b'0', Some(b'b' | b'B')) => Some(|byte| matches!(byte, b'0' | b'1')),
        _ => None,
    };
    if let Some(digit) = prefixed {
        let end = digits_end(start + 2, digit);
        if end > start + 2 {
            return whole(end);
        }
    }

    let mut end = digits_end(start, u8::is_ascii_digit);
    if bytes.get(end) == Some(&b'.') {
        end = digits_end(end + 1, u8::is_ascii_digit);
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = end + 1 + sign;
        if bytes.get(exponent).is_some_and(u8::is_ascii_digit) {
            return whole(digits_end(exponent, u8::is_ascii_digit));
        }
    }
    Ok(end)
}

fn scan_sql_words(bytes: &[u8]) -> Result<Vec<Word>, SqlGuardError> {
    refuse_unmodelled_bytes(bytes)?;
    let mut words = Vec::new();
    // The end of the last name that a `.` directly after it qualifies.
    let mut name_end = None;
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'\'' | b'"' | b'`' => {
                let quote = bytes[i];
                i += 1;
                let mut closed = false;
                while i < bytes.len() {
                    if bytes[i] == quote {
                        if bytes.get(i + 1) == Some(&quote) {
                            i += 2;
                            continue;
                        }
                        i += 1;
                        closed = true;
                        break;
                    }
                    i += 1;
                }
                if !closed {
                    return Err(SqlGuardError::UnclosedLiteral);
                }
                // A quoted identifier; a `'...'` string qualifies nothing.
                name_end = (quote != b'\'').then_some(i);
            }
            b'-' if bytes.get(i + 1) == Some(&b'-') => {
                return Err(SqlGuardError::CommentsDisallowed);
            }
            b'/' if bytes.get(i + 1) == Some(&b'*') => {
                return Err(SqlGuardError::CommentsDisallowed);
            }
            b'*' if bytes.get(i + 1) == Some(&b'/') => {
                return Err(SqlGuardError::CommentsDisallowed);
            }
            b'#' => return Err(SqlGuardError::CommentsDisallowed),
            // `$1` is a numbered parameter. Any other `$` may open a
            // PostgreSQL dollar-quoted string (`$$...$$`, `$tag$...$tag$`),
            // whose end the scanner would not find.
            b'$' if !bytes.get(i + 1).is_some_and(u8::is_ascii_digit) => {
                return Err(SqlGuardError::NotReadOnly);
            }
            b'0'..=b'9' => i = number_end(bytes, i)?,
            b if b.is_ascii_alphabetic() || b == b'_' => {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let text = std::str::from_utf8(&bytes[start..i])
                    .map_err(|_| SqlGuardError::NotReadOnly)?
                    .to_ascii_lowercase();
                let before = start.checked_sub(1).map(|index| bytes[index]);
                let qualified = before == Some(b'.') && name_end == Some(start - 1);
                // A word glued to a number (`2fa`), a `.` or a non-ASCII byte
                // is not a name that can qualify the next one.
                let starts_name = before
                    .is_none_or(|byte| byte.is_ascii() && !byte.is_ascii_digit() && byte != b'.');
                name_end = (qualified || starts_name).then_some(i);
                words.push(Word {
                    text,
                    qualified,
                    called: bytes.get(i) == Some(&b'('),
                    inside: stands_inside(&bytes[..start], &bytes[i..]),
                });
            }
            _ => i += 1,
        }
    }
    Ok(words)
}
