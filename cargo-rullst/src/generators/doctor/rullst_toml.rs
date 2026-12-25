//! `Rullst.toml` checks: every `Rullst.toml` of the project (the package's,
//! and in a workspace the root's and each member's, which `cargo run -p`
//! from the root or a member reads) goes through the checks `Server` runs at
//! start-up, without starting the application. A file that cannot be read
//! is named, never skipped.

use super::report::Check;
use crate::generators::rullst_toml::{StartupCheck, startup_check};
use rullst_core::config::DatabaseConfig;
use std::path::{Path, PathBuf};

const FILE: &str = "Rullst.toml";
/// Larger files are not read.
const MAX_BYTES: u64 = 1024 * 1024;
/// How many directories up the workspace root is looked for.
const ANCESTOR_LIMIT: usize = 64;
/// The most workspace members whose `Rullst.toml` is checked.
const MEMBER_LIMIT: usize = 256;
const ID: &str = "config.rullst_toml";
const TITLE: &str = "Rullst.toml";

/// What one directory's `Rullst.toml` holds.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ConfigText {
    Missing,
    Text(String),
    /// Larger than 1 MiB: `Server` reads it, the doctor does not.
    TooLarge,
    /// `Server` cannot read it either.
    Unreadable(&'static str),
    /// Its metadata could not be read (for example a directory on the way
    /// that may not be searched). `Server` then sees no file and starts
    /// without it. Where the path is not a directory, Windows reports the
    /// file as not found, Unix as this.
    Inaccessible,
}

/// Reads `directory/Rullst.toml` as `Server` does, following a symbolic link.
pub(crate) fn read(directory: &Path) -> ConfigText {
    let path = directory.join(FILE);
    let metadata = match std::fs::metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return ConfigText::Missing,
        Err(_) => return ConfigText::Inaccessible,
    };
    if !metadata.is_file() {
        return ConfigText::Unreadable("is not a file");
    }
    if metadata.len() > MAX_BYTES {
        return ConfigText::TooLarge;
    }
    match crate::ui::home::read_small_file(&path, MAX_BYTES) {
        Ok(Some(text)) => ConfigText::Text(text),
        Ok(None) => ConfigText::Missing,
        Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
            ConfigText::Unreadable("is not UTF-8 text")
        }
        Err(_) => ConfigText::Unreadable("could not be read"),
    }
}

/// The nearest directory from `start` up whose `Cargo.toml` has a
/// `[workspace]` table, with that table.
fn workspace_root(start: &Path) -> Option<(PathBuf, toml::Table)> {
    start
        .ancestors()
        .take(ANCESTOR_LIMIT)
        .find_map(|directory| {
            let manifest =
                crate::ui::home::read_small_file(&directory.join("Cargo.toml"), MAX_BYTES)
                    .ok()??;
            let document = manifest.parse::<toml::Table>().ok()?;
            let workspace = document.get("workspace")?.as_table()?.clone();
            Some((directory.to_path_buf(), workspace))
        })
}

/// The member directories `workspace` lists under `root`: literal paths and
/// `dir/*` patterns, without `exclude`d ones; other patterns are skipped.
fn members(root: &Path, workspace: &toml::Table) -> Vec<PathBuf> {
    let list = |key: &str| -> Vec<String> {
        workspace
            .get(key)
            .and_then(toml::Value::as_array)
            .map(|entries| {
                entries
                    .iter()
                    .filter_map(toml::Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default()
    };
    let excluded: Vec<PathBuf> = list("exclude")
        .iter()
        .map(|entry| root.join(entry))
        .collect();
    let mut found = Vec::new();
    for member in list("members") {
        if let Some(prefix) = member.strip_suffix("/*") {
            let Ok(entries) = std::fs::read_dir(root.join(prefix)) else {
                continue;
            };
            let mut directories: Vec<PathBuf> = entries
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| path.join("Cargo.toml").is_file())
                .collect();
            directories.sort();
            found.extend(directories);
        } else if !member.contains(['*', '?', '[']) {
            found.push(root.join(member));
        }
    }
    found.retain(|directory| !excluded.contains(directory));
    found.truncate(MEMBER_LIMIT);
    found
}

/// The directories whose `Rullst.toml` the doctor checks, and the directory
/// their paths are shown from: `project` itself, and in a workspace its root
/// and every member.
pub(crate) fn directories(project: &Path) -> (PathBuf, Vec<PathBuf>) {
    let Some((root, workspace)) = workspace_root(project) else {
        return (project.to_path_buf(), vec![project.to_path_buf()]);
    };
    let mut directories = vec![root.clone(), project.to_path_buf()];
    directories.extend(members(&root, &workspace));
    directories.sort();
    directories.dedup();
    (root, directories)
}

/// The advice for `single_statement_save = true` while the query timeout is
/// on, which keeps every save in its transaction.
pub(crate) fn single_statement_save_advice(database: &DatabaseConfig) -> Option<(String, String)> {
    if database.single_statement_save != Some(true) {
        return None;
    }
    let (timeout, unless) = match database.query_timeout_seconds {
        Some(0) => return None,
        None => (
            "query_timeout_seconds is not set, so 30 seconds".to_string(),
            "unless the application turns the timeout off in code with Orm::set_query_timeout(0)",
        ),
        Some(secs) => (
            format!("query_timeout_seconds = {secs}"),
            "unless the application calls Orm::set_query_timeout(0) after the pool starts",
        ),
    };
    Some((
        format!(
            "single_statement_save = true has no effect while the query timeout is on ({timeout}): every save() keeps its transaction"
        ),
        format!(
            "Set query_timeout_seconds = 0 under [database] for the single-statement save, or remove single_statement_save ({unless}); a statement that outlives the timeout keeps running on the server and only a transaction undoes it"
        ),
    ))
}

/// What the warning about a table's unknown `keys` says, or `None` without
/// any.
fn unknown_keys_detail(keys: &[String]) -> Option<String> {
    let shown: Vec<String> = keys
        .iter()
        .map(|key| format!("`{}`", crate::ui::home::display_safe(key)))
        .collect();
    Some(match shown.as_slice() {
        [] => return None,
        [key] => {
            format!("{key} is not a setting Rullst knows; Server ignores it with a warning")
        }
        keys => format!(
            "{} are not settings Rullst knows; Server ignores them with a warning",
            keys.join(", ")
        ),
    })
}

/// The checks of one `Rullst.toml`, shown as `shown`.
fn file_checks(shown: &str, text: ConfigText) -> Vec<Check> {
    let named = |detail: &str| format!("{shown}: {detail}");
    let text = match text {
        ConfigText::Missing => return Vec::new(),
        ConfigText::TooLarge => {
            return vec![Check::warn(
                ID,
                TITLE,
                named("larger than 1 MiB; not checked"),
                "Start the application to check it, or keep Rullst.toml under 1 MiB",
            )];
        }
        ConfigText::Inaccessible => {
            return vec![Check::warn(
                ID,
                TITLE,
                named("could not be looked up; Server starts as if there were none"),
                "Let the user that runs the application read the directories on the way to it",
            )];
        }
        ConfigText::Unreadable(reason) => {
            return vec![Check::fail(
                ID,
                TITLE,
                named(reason),
                "Server cannot read it at start-up; replace it with a UTF-8 text file",
            )];
        }
        ConfigText::Text(text) => text,
    };
    let (config, unknown_keys) = match startup_check(&text) {
        StartupCheck::Refused(error) => {
            let message = crate::ui::error_report::sanitize(&error);
            let first = message.lines().next().unwrap_or_default();
            return vec![Check::fail(
                ID,
                TITLE,
                named(first),
                "Server refuses to start with this file; fix the setting named (see the configuration reference)",
            )];
        }
        StartupCheck::Accepted {
            config,
            unknown_keys,
        } => (config, unknown_keys),
    };
    let mut checks = vec![Check::pass(ID, TITLE, named("valid"))];
    for (id, title, table, keys) in [
        (
            "config.database_keys",
            "[database] keys",
            "database",
            &unknown_keys.database,
        ),
        (
            "config.security_keys",
            "[security] keys",
            "security",
            &unknown_keys.security,
        ),
        (
            "config.server_keys",
            "[server] keys",
            "server",
            &unknown_keys.server,
        ),
    ] {
        if let Some(detail) = unknown_keys_detail(keys) {
            checks.push(Check::warn(
                id,
                title,
                named(&detail),
                format!(
                    "Check the spelling against the [{table}] keys of the configuration reference"
                ),
            ));
        }
    }
    if config.security.waf_max_body_bytes_in_flight.is_some()
        && config.server.request_body_timeout_seconds.is_none()
    {
        checks.push(Check::warn(
            "config.waf_body_bytes",
            "WAF body bound",
            named("waf_max_body_bytes_in_flight is set without [server] request_body_timeout_seconds: a body that stops arriving keeps its bytes counted until its connection closes"),
            "Set request_body_timeout_seconds under [server], unless the application sets Server::request_body_timeout in code",
        ));
    }
    if let Some((detail, fix)) = single_statement_save_advice(&config.database) {
        checks.push(Check::warn(
            "config.single_statement_save",
            "Single-statement save",
            named(&detail),
            fix,
        ));
    }
    checks
}

/// The checks of every `Rullst.toml` of the project at `project`; none when
/// there is no `Rullst.toml`.
pub(crate) fn checks(project: &Path) -> Vec<Check> {
    let (base, directories) = directories(project);
    directories
        .iter()
        .flat_map(|directory| {
            let shown = directory
                .join(FILE)
                .strip_prefix(&base)
                .map_or_else(|_| directory.join(FILE), Path::to_path_buf)
                .to_string_lossy()
                .replace('\\', "/");
            file_checks(&crate::ui::home::display_safe(&shown), read(directory))
        })
        .collect()
}

#[cfg(test)]
#[path = "rullst_toml_tests.rs"]
mod tests;
