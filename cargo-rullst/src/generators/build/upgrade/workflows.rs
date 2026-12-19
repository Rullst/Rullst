//! `RULLST_CLI_VERSION` pins in the project's GitHub workflows. An upgrade
//! rewrites a pin that names exactly the Rullst version the project used
//! before (`RULLST_CLI_VERSION: "13.0.0"`) to the target, so CI installs the
//! CLI of the release the project moves to; `V13-WORKFLOW-CLI-PIN` keeps
//! reporting every other pin for review.

use super::rules::{SourceFinding, WORKFLOW_CLI_PIN};
use semver::Version;
use std::path::{Path, PathBuf};

/// Workflows larger than this are left alone.
const MAX_WORKFLOW_BYTES: u64 = 1024 * 1024;
/// At most this many workflow files are read.
const MAX_WORKFLOWS: usize = 500;
const KEY: &str = "RULLST_CLI_VERSION";

/// One pin the upgrade rewrites.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct WorkflowPinEdit {
    pub path: PathBuf,
    /// 1-based line of the pin.
    pub line: usize,
    pub from: String,
    pub to: String,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum WorkflowError {
    #[error("{0} changed after the upgrade was planned; review it and run the upgrade again")]
    Changed(String),
    #[error("could not update {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
}

/// `line` with its `RULLST_CLI_VERSION` value rewritten from exactly `from`
/// (bare or quoted) to `to`, or `None` when the line is a comment or holds
/// another value, such as `13.0.0-rc.1` for `13.0.0` or an expression.
fn rewrite(line: &str, from: &str, to: &str) -> Option<String> {
    if line.trim_start().starts_with('#') {
        return None;
    }
    let index = line
        .match_indices(KEY)
        .map(|(index, _)| index)
        .find(|index| {
            line[..*index]
                .chars()
                .next_back()
                .is_none_or(|c| !(c.is_ascii_alphanumeric() || c == '_'))
        })?;
    let after_key = &line[index + KEY.len()..];
    let separator = after_key.trim_start();
    let value = separator
        .strip_prefix(':')
        .or_else(|| separator.strip_prefix('='))?
        .trim_start();
    let quote = value
        .chars()
        .next()
        .filter(|first| matches!(first, '"' | '\''));
    let unquoted = quote.map_or(value, |quote| &value[quote.len_utf8()..]);
    let rest = unquoted.strip_prefix(from)?;
    let rest = match quote {
        Some(quote) => rest.strip_prefix(quote)?,
        None => rest,
    };
    if !rest.chars().next().is_none_or(char::is_whitespace) {
        return None;
    }
    let start = line.len() - value.len();
    let quote = quote.map(String::from).unwrap_or_default();
    Some(format!("{}{quote}{to}{quote}{rest}", &line[..start]))
}

/// The regular `.yml`/`.yaml` files directly in `.github/workflows`, sorted.
fn workflow_files(root: &Path) -> Vec<PathBuf> {
    let directory = root.join(".github/workflows");
    let Ok(entries) = std::fs::read_dir(&directory) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .take(MAX_WORKFLOWS)
        .map(|entry| entry.path())
        .filter(|path| {
            matches!(
                path.extension().and_then(|extension| extension.to_str()),
                Some("yml" | "yaml")
            ) && std::fs::symlink_metadata(path)
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() <= MAX_WORKFLOW_BYTES)
        })
        .collect();
    files.sort();
    files
}

/// The pins of `previous` that an upgrade to `target` rewrites; none when
/// the project's version is unknown or already the target.
pub(super) fn plan(
    root: &Path,
    previous: Option<&Version>,
    target: &Version,
) -> Vec<WorkflowPinEdit> {
    let Some(previous) = previous.filter(|previous| *previous != target) else {
        return Vec::new();
    };
    let (from, to) = (previous.to_string(), target.to_string());
    let mut edits = Vec::new();
    for path in workflow_files(root) {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for (index, line) in text.lines().enumerate() {
            if rewrite(line, &from, &to).is_some() {
                edits.push(WorkflowPinEdit {
                    path: path.clone(),
                    line: index + 1,
                    from: from.clone(),
                    to: to.clone(),
                });
            }
        }
    }
    edits
}

/// Drops the `V13-WORKFLOW-CLI-PIN` findings at the pins the upgrade
/// rewrites, which need no review; every other finding stays.
pub(super) fn drop_rewritten(findings: &mut Vec<SourceFinding>, pins: &[WorkflowPinEdit]) {
    findings.retain(|finding| {
        finding.rule.code != WORKFLOW_CLI_PIN.code
            || !pins
                .iter()
                .any(|pin| pin.path == finding.path && pin.line == finding.line)
    });
}

/// Rewrites the planned pins, file by file, keeping line endings. A file
/// whose pin no longer holds the planned version is refused.
pub(super) fn apply(root: &Path, edits: &[WorkflowPinEdit]) -> Result<(), WorkflowError> {
    let mut paths: Vec<&Path> = edits.iter().map(|edit| edit.path.as_path()).collect();
    paths.dedup();
    for path in paths {
        let shown = super::relative_report_path(root, path);
        let io = |source| WorkflowError::Io {
            path: shown.clone(),
            source,
        };
        let text = std::fs::read_to_string(path).map_err(io)?;
        let mut updated = String::with_capacity(text.len());
        let mut rewritten = 0;
        for (index, line) in text.split_inclusive('\n').enumerate() {
            let edit = edits
                .iter()
                .find(|edit| edit.path == path && edit.line == index + 1);
            match edit {
                Some(edit) => {
                    let line = rewrite(line, &edit.from, &edit.to)
                        .ok_or_else(|| WorkflowError::Changed(shown.clone()))?;
                    updated.push_str(&line);
                    rewritten += 1;
                }
                None => updated.push_str(line),
            }
        }
        if rewritten != edits.iter().filter(|edit| edit.path == path).count() {
            return Err(WorkflowError::Changed(shown.clone()));
        }
        std::fs::write(path, updated).map_err(io)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "workflows_tests.rs"]
mod tests;
