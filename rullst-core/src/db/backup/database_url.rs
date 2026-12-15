//! The database file that a SQLite `DATABASE_URL` names, as SQLx opens it.

use super::SqliteBackupError;
use std::path::PathBuf;

const IN_MEMORY: &str = "sqlite-in-memory";

/// Extracts the filesystem path from a SQLite `DATABASE_URL`.
///
/// The path is the one SQLx opens: SQLx removes `sqlite://` or `sqlite:` and
/// percent-decodes the rest up to `?`, so `sqlite:////srv/app.db` names the
/// absolute `//srv/app.db` and `sqlite://data/app.db` the relative
/// `data/app.db`. A name that starts with `file:` is a SQLite URI filename
/// (SQLx opens with `SQLITE_OPEN_URI`): its path is taken as SQLite takes it,
/// after an empty or `localhost` authority and before `?` or `#`.
///
/// Rejects non-SQLite URLs, URLs SQLx refuses, and in-memory or temporary
/// databases (`:memory:`, `mode=memory`, an empty name).
pub fn sqlite_path_from_url(database_url: &str) -> Result<PathBuf, SqliteBackupError> {
    let trimmed = database_url.trim();
    if trimmed.is_empty() {
        return Err(SqliteBackupError::InvalidConfiguration(
            "DATABASE_URL is empty".to_string(),
        ));
    }
    let Some((scheme, rest)) = trimmed.split_once(':') else {
        return Err(SqliteBackupError::UnsupportedDriver(
            "unknown (expected sqlite: URL)".to_string(),
        ));
    };
    if !scheme.eq_ignore_ascii_case("sqlite") {
        return Err(SqliteBackupError::UnsupportedDriver(scheme.to_string()));
    }
    // SQLx's own split (`SqliteConnectOptions::from_str`): the scheme
    // removed, then the name up to the first `?`.
    let url = format!("sqlite:{rest}");
    let unprefixed = url
        .trim_start_matches("sqlite://")
        .trim_start_matches("sqlite:");
    let (name, query) = unprefixed.split_once('?').unwrap_or((unprefixed, ""));
    if name.is_empty() || name == ":memory:" || mode_is_memory(query)? {
        return Err(SqliteBackupError::UnsupportedDriver(IN_MEMORY.to_string()));
    }
    let file = sqlx_filename(&url, name)?;
    if file.contains('\0') {
        return Err(SqliteBackupError::InvalidConfiguration(
            "SQLite URL path contains a NUL byte".to_string(),
        ));
    }
    match file.strip_prefix("file:") {
        Some(uri) => uri_path(uri).map(PathBuf::from),
        None => Ok(PathBuf::from(file)),
    }
}

/// The name SQLx's own parser gives the database; it validates the query too.
#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
fn sqlx_filename(url: &str, _name: &str) -> Result<String, SqliteBackupError> {
    use std::str::FromStr as _;
    let options = sqlx::sqlite::SqliteConnectOptions::from_str(url).map_err(|_| {
        SqliteBackupError::InvalidConfiguration(
            "DATABASE_URL is not a SQLite URL that SQLx accepts".to_string(),
        )
    })?;
    options
        .get_filename()
        .to_str()
        .map(str::to_string)
        .ok_or_else(|| {
            SqliteBackupError::InvalidConfiguration(
                "SQLite URL path is not valid UTF-8".to_string(),
            )
        })
}

#[cfg(not(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
)))]
#[cfg_attr(mutants, mutants::skip)]
fn sqlx_filename(_url: &str, name: &str) -> Result<String, SqliteBackupError> {
    // Without SQLx's SQLite driver: the same percent-decoding of the name.
    percent_decode(name)
}

/// The file SQLite opens for the URI filename `file:<uri>`
/// (<https://www.sqlite.org/uri.html>; the `file:` prefix and the
/// `localhost` authority are case-sensitive there).
fn uri_path(uri: &str) -> Result<String, SqliteBackupError> {
    let uri = uri.split('#').next().unwrap_or_default();
    let (path, query) = uri.split_once('?').unwrap_or((uri, ""));
    let path = match path.strip_prefix("//") {
        Some(authority_and_path) => {
            let slash = authority_and_path
                .find('/')
                .unwrap_or(authority_and_path.len());
            let (authority, path) = authority_and_path.split_at(slash);
            if !authority.is_empty() && authority != "localhost" {
                return Err(SqliteBackupError::InvalidConfiguration(
                    "a SQLite file: URI may only name the local host".to_string(),
                ));
            }
            path
        }
        None => path,
    };
    if path.is_empty() || mode_is_memory(query)? {
        return Err(SqliteBackupError::UnsupportedDriver(IN_MEMORY.to_string()));
    }
    let decoded = percent_decode(path)?;
    #[cfg(windows)]
    let decoded = without_slash_before_drive(decoded);
    Ok(decoded)
}

/// SQLite on Windows drops the `/` before a drive letter (`/C:/data`).
#[cfg(windows)]
#[cfg_attr(mutants, mutants::skip)]
fn without_slash_before_drive(path: String) -> String {
    match path.as_bytes() {
        [b'/', drive, b':', ..] if drive.is_ascii_alphabetic() => {
            path.get(1..).unwrap_or_default().to_string()
        }
        _ => path,
    }
}

/// Whether a `key=value&…` query selects `mode=memory` (keys and values
/// percent-decoded, case ignored).
fn mode_is_memory(query: &str) -> Result<bool, SqliteBackupError> {
    for pair in query.split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        if percent_decode(key)?.eq_ignore_ascii_case("mode")
            && percent_decode(value)?.eq_ignore_ascii_case("memory")
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `%HH` becomes that byte; any other `%` stays, as SQLx and SQLite decode.
/// A decoded NUL byte, which no file name can hold, is refused.
fn percent_decode(raw: &str) -> Result<String, SqliteBackupError> {
    fn hex(digit: &u8) -> Option<u8> {
        char::from(*digit)
            .to_digit(16)
            .and_then(|value| u8::try_from(value).ok())
    }
    let mut out = Vec::with_capacity(raw.len());
    let mut rest = raw.as_bytes();
    while let Some((&byte, tail)) = rest.split_first() {
        let escape = match tail {
            [high, low, after @ ..] if byte == b'%' => hex(high)
                .zip(hex(low))
                .map(|(high, low)| (high * 16 + low, after)),
            _ => None,
        };
        let (decoded, after) = escape.unwrap_or((byte, tail));
        out.push(decoded);
        rest = after;
    }
    if out.contains(&0) {
        return Err(SqliteBackupError::InvalidConfiguration(
            "SQLite URL path contains a NUL byte".to_string(),
        ));
    }
    String::from_utf8(out).map_err(|_| {
        SqliteBackupError::InvalidConfiguration("SQLite URL path is not valid UTF-8".to_string())
    })
}
