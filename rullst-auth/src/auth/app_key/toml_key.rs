//! Where `Rullst.toml` keeps the application key: `app_key` or `key` at the
//! top level or directly in the `app` table, and nowhere else (since 13.1.0).
//!
//! A file that parses as TOML is located with the TOML parser, so multi-line
//! strings, inline tables, quoted table names and array rows cannot move a
//! line into or out of `[app]`. The value is then read from that line as
//! 12.1 read it (the text before the next `=`, without quotes), so existing
//! keys resolve to the same bytes. A file that does not parse is scanned line
//! by line, and every header other than `[app]` ends the application table.

use toml::de::{DeTable, DeValue};

const BYTE_ORDER_MARK: char = '\u{feff}';

/// The application key in `Rullst.toml`, and whether an `app_key`/`key`
/// line was ignored because it is outside the top level and `[app]`.
pub(super) struct TomlKey {
    pub(super) key: Option<Vec<u8>>,
    pub(super) ignored: bool,
}

pub(super) fn locate(content: &str) -> TomlKey {
    let key = match DeTable::parse(content) {
        Ok(root) => parsed(content, root.get_ref()),
        Err(_) => scanned(content),
    };
    let ignored = key.is_none() && content.lines().any(|line| legacy_value(line).is_some());
    TomlKey { key, ignored }
}

/// The 12.1 reading of `app_key = value` or `key = value`: the value before
/// the next `=`, without surrounding quotes.
fn legacy_value(line: &str) -> Option<Vec<u8>> {
    let mut assignment = line.trim().trim_start_matches(BYTE_ORDER_MARK).split('=');
    let (Some(name), Some(value)) = (assignment.next(), assignment.next()) else {
        return None;
    };
    matches!(name.trim(), "app_key" | "key")
        .then(|| value.trim().trim_matches('"').as_bytes().to_vec())
}

fn parsed(content: &str, root: &DeTable<'_>) -> Option<Vec<u8>> {
    let mut candidates = Vec::new();
    collect(root, &mut candidates);
    let app = root
        .iter()
        .find(|(name, _)| name.get_ref().as_ref() == "app")
        .map(|(_, value)| value.get_ref());
    if let Some(DeValue::Table(app)) = app {
        collect(app, &mut candidates);
    }
    // The first one in the file, as the line scanner of 12.1 found it.
    candidates.sort_by_key(|(start, _)| *start);
    candidates.into_iter().find_map(|(start, value)| {
        line_at(content, start)
            .and_then(legacy_value)
            .or_else(|| match value {
                // A dotted key (`app.key = …`) or an inline table, which
                // 12.1 did not read: the parsed string.
                DeValue::String(text) => Some(text.as_bytes().to_vec()),
                _ => None,
            })
    })
}

fn collect<'t, 'i>(table: &'t DeTable<'i>, candidates: &mut Vec<(usize, &'t DeValue<'i>)>) {
    for (name, value) in table.iter() {
        if matches!(name.get_ref().as_ref(), "app_key" | "key") {
            candidates.push((name.span().start, value.get_ref()));
        }
    }
}

/// The line of `content` that contains byte `offset`.
fn line_at(content: &str, offset: usize) -> Option<&str> {
    let start = content
        .get(..offset)?
        .rfind('\n')
        .map_or(0, |newline| newline + 1);
    content.get(start..)?.lines().next()
}

fn scanned(content: &str) -> Option<Vec<u8>> {
    let mut in_application_table = true;
    for line in content.lines() {
        let trimmed = line.trim().trim_start_matches(BYTE_ORDER_MARK).trim_start();
        if trimmed.starts_with('[') {
            in_application_table = is_application_header(trimmed);
        } else if in_application_table && let Some(key) = legacy_value(trimmed) {
            return Some(key);
        }
    }
    None
}

/// `[app]`, `["app"]` or `['app']`, with spaces and a trailing comment.
fn is_application_header(line: &str) -> bool {
    let header = line
        .split_once('#')
        .map_or(line, |(header, _)| header)
        .trim();
    matches!(
        header
            .strip_prefix('[')
            .and_then(|header| header.strip_suffix(']'))
            .map(str::trim),
        Some("app" | "\"app\"" | "'app'")
    )
}

#[cfg(test)]
#[path = "toml_key_tests.rs"]
mod tests;
