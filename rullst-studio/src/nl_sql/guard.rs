//! Strict read-only SQL validation and model-output extraction for Studio's
//! natural-language-to-SQL assistant.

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
    /// Only a single SQL statement is allowed.
    MultipleStatements,
    /// A quoted string or identifier was not terminated.
    UnclosedLiteral,
    /// The statement did not begin with `SELECT` or a `WITH ... SELECT` CTE,
    /// or used unsupported syntax such as dollar-quoting.
    NotReadOnly,
    /// The statement contained a forbidden write, DDL, locking, or session keyword.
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
            Self::MultipleStatements => {
                f.write_str("Only a single read-only SELECT statement is permitted.")
            }
            Self::UnclosedLiteral => f.write_str("SQL query contains an unclosed quoted literal."),
            Self::NotReadOnly => {
                f.write_str("Only single read-only SELECT or WITH ... SELECT queries are allowed.")
            }
            Self::ForbiddenKeyword(word) => write!(
                f,
                "Keyword `{word}` is not permitted in a Studio read-only query."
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

/// Validates that `raw` is a single, comment-free, strictly read-only `SELECT`
/// (or `WITH ... SELECT`) query within [`MAX_NL_SQL_BYTES`], returning the
/// normalized statement: trimmed, with LF line endings and without a trailing
/// semicolon.
///
/// CRLF and lone CR become LF before anything else, so the statement a page
/// shows and the one a browser posts back (browsers submit every line break
/// of a form value as CRLF) normalize to the same bytes.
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
    if first != "select" && !(first == "with" && words.iter().any(|word| word == "select")) {
        return Err(SqlGuardError::NotReadOnly);
    }

    for word in &words {
        if FORBIDDEN_KEYWORDS.contains(&word.as_str()) {
            return Err(SqlGuardError::ForbiddenKeyword(word.clone()));
        }
    }

    for pair in words.windows(2) {
        if pair[0] == "for" && matches!(pair[1].as_str(), "share" | "key") {
            return Err(SqlGuardError::ForbiddenKeyword(format!(
                "{} {}",
                pair[0], pair[1]
            )));
        }
    }

    Ok(normalized.to_string())
}

/// Rewrites CRLF and lone CR as LF.
fn canonical_line_endings(raw: &str) -> String {
    raw.replace("\r\n", "\n").replace('\r', "\n")
}

fn scan_sql_words(bytes: &[u8]) -> Result<Vec<String>, SqlGuardError> {
    let mut words = Vec::new();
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
            b'$' if bytes.get(i + 1) == Some(&b'$') => {
                return Err(SqlGuardError::NotReadOnly);
            }
            b';' => return Err(SqlGuardError::MultipleStatements),
            b if b.is_ascii_alphabetic() || b == b'_' => {
                let start = i;
                i += 1;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = std::str::from_utf8(&bytes[start..i])
                    .map_err(|_| SqlGuardError::NotReadOnly)?
                    .to_ascii_lowercase();
                words.push(word);
            }
            _ => i += 1,
        }
    }
    Ok(words)
}
