//! `[app] behavior` opt-in reporting for `cargo rullst upgrade`.
//!
//! The project's `Rullst.toml` is looked for at the workspace root and in
//! every package of the workspace, so a virtual workspace whose application
//! member holds it is reported too. A `Rullst.toml` that cannot be read is
//! named in the plan instead of leaving the section out.

use super::manifest::ManifestUpgradePlan;
use rullst_core::config::{BehaviorVersion, RullstConfig};
use semver::Version;
use std::path::{Path, PathBuf};

const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// As the source rules: a larger file is not read.
const MAX_SOURCE_BYTES: u64 = 2 * 1024 * 1024;
const CONFIG: &str = "Rullst.toml";
/// What `behavior = "13.1"` switches, in the migration guide.
const GUIDE_URL: &str =
    "https://rullst.github.io/Rullst/book/migration-v13.html#what-app-behavior--131-switches";

/// Opt-in default changes available when upgrading a project whose
/// `[app] behavior` is behind the target minor release, or whose
/// `Rullst.toml` could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BehaviorUpgradeSummary {
    /// The earliest behavior a readable `Rullst.toml` selects, 13.0 for an
    /// application without one; `None` when every `Rullst.toml` found was
    /// unreadable.
    pub(super) current: Option<BehaviorVersion>,
    pub(super) latest: BehaviorVersion,
    /// The `Rullst.toml` files behind `latest`, relative to the root; when a
    /// file could not be read, every readable one, since `current` rests on
    /// them alone.
    pub(super) sources: Vec<String>,
    /// Each `Rullst.toml` that could not be read, with the reason.
    pub(super) unreadable: Vec<(String, &'static str)>,
    pub(super) opt_in_changes: Vec<(&'static str, &'static str)>,
}

/// What one directory's `Rullst.toml` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Config {
    Missing,
    Behavior(BehaviorVersion),
    Unreadable(&'static str),
}

fn read_config(directory: &Path) -> Config {
    let path = directory.join(CONFIG);
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Config::Missing,
        Err(_) => return Config::Unreadable("could not be read"),
    };
    if !metadata.is_file() {
        return Config::Unreadable("is not a regular file (a symbolic link is not followed)");
    }
    if metadata.len() > MAX_FILE_BYTES {
        return Config::Unreadable("is larger than 1 MiB");
    }
    let Ok(text) = std::fs::read_to_string(&path) else {
        return Config::Unreadable("could not be read as UTF-8 text");
    };
    match RullstConfig::from_toml(&text) {
        Ok(config) => Config::Behavior(config.app.behavior),
        Err(_) => {
            Config::Unreadable("is not a valid Rullst.toml (`cargo rullst doctor` names the error)")
        }
    }
}

/// Whether the package at `root` builds an executable: `src/main.rs`,
/// `src/bin/` or a `[[bin]]` target.
fn builds_binary(root: &Path) -> bool {
    root.join("src/main.rs").is_file()
        || root.join("src/bin").is_dir()
        || std::fs::read_to_string(root.join("Cargo.toml"))
            .is_ok_and(|manifest| manifest.lines().any(|line| line.trim() == "[[bin]]"))
}

/// Whether a Rust file of the package at `root` names `Server` or
/// `apply_security_baseline`, which read `[app] behavior`. A program that only
/// uses `html!` or a client never reads the setting.
fn names_server(root: &Path) -> bool {
    walkdir::WalkDir::new(root)
        .follow_links(false)
        .into_iter()
        .filter_entry(super::scan::included_entry)
        .filter_map(Result::ok)
        .filter(|entry| {
            entry.file_type().is_file()
                && entry.path().extension().is_some_and(|value| value == "rs")
                && entry
                    .metadata()
                    .is_ok_and(|metadata| metadata.len() <= MAX_SOURCE_BYTES)
        })
        .any(|entry| std::fs::read_to_string(entry.path()).is_ok_and(|text| has_server(&text)))
}

/// Whether `text` holds `Server` as a whole word, or the security layers an
/// application installs without it.
fn has_server(text: &str) -> bool {
    let part = |character: char| character.is_alphanumeric() || character == '_';
    text.contains("apply_security_baseline")
        || text.match_indices("Server").any(|(index, word)| {
            !text[..index].ends_with(part) && !text[index + word.len()..].starts_with(part)
        })
}

/// The workspace root and the directory of every package, sorted.
fn directories(root: &Path, plans: &[ManifestUpgradePlan]) -> Vec<PathBuf> {
    // A manifest that is not a package is the workspace root's own.
    let mut directories: Vec<PathBuf> = plans
        .iter()
        .filter_map(|plan| plan.path.parent().map(Path::to_path_buf))
        .chain([root.to_path_buf()])
        .collect();
    directories.sort();
    directories.dedup();
    directories
}

/// Reports opt-in `[app] behavior` changes for a `13.x` target minor when a
/// `Rullst.toml` of the project selects an earlier behavior, when an
/// application that starts a server has none (it runs with the 13.0 defaults;
/// a library or another program does not read `[app]`), or when one cannot be
/// read. A package without its own
/// `Rullst.toml` counts as 13.0 only when the project has none at all.
pub(super) fn summary(
    root: &Path,
    plans: &[ManifestUpgradePlan],
    target: &Version,
) -> Option<BehaviorUpgradeSummary> {
    if target.major != 13 || target.minor == 0 {
        return None;
    }
    let latest = BehaviorVersion::latest();
    let mut found = Vec::new();
    let mut unreadable = Vec::new();
    let mut application = false;
    let directories = directories(root, plans);
    for directory in &directories {
        let shown = super::relative_report_path(root, &directory.join(CONFIG));
        match read_config(directory) {
            Config::Missing => application |= builds_binary(directory),
            Config::Behavior(behavior) => found.push((shown, behavior)),
            Config::Unreadable(reason) => unreadable.push((shown, reason)),
        }
    }
    let current = found
        .iter()
        .map(|(_, behavior)| *behavior)
        .min()
        .or_else(|| {
            (found.is_empty()
                && unreadable.is_empty()
                && application
                && directories.iter().any(|directory| names_server(directory)))
            .then_some(BehaviorVersion::V13_0)
        });
    if unreadable.is_empty() && current.is_none_or(|current| current >= latest) {
        return None;
    }
    let all_readable = !unreadable.is_empty();
    let sources = found
        .into_iter()
        .filter(|(_, behavior)| all_readable || *behavior < latest)
        .map(|(shown, _)| shown)
        .collect();
    Some(BehaviorUpgradeSummary {
        current,
        latest,
        sources,
        unreadable,
        opt_in_changes: OPT_IN_CHANGES.to_vec(),
    })
}

impl BehaviorUpgradeSummary {
    /// What the project uses: `13.0`, `13.0 (app/Rullst.toml)` for a file
    /// that is not the root's own, or `unknown`; with the files that could
    /// not be read after it (`13.1 (Rullst.toml); could not read
    /// app/Rullst.toml`), so a version read from some files is not taken for
    /// the whole project's.
    fn current_text(&self) -> String {
        let known = match self.current {
            None => "unknown".to_string(),
            Some(current)
                if self.unreadable.is_empty()
                    && self.sources.iter().all(|source| source == CONFIG) =>
            {
                current.to_string()
            }
            Some(current) => format!("{current} ({})", self.sources.join(", ")),
        };
        if self.unreadable.is_empty() {
            return known;
        }
        let paths: Vec<&str> = self
            .unreadable
            .iter()
            .map(|(path, _)| path.as_str())
            .collect();
        format!("{known}; could not read {}", paths.join(", "))
    }

    /// The lines of the plain-text plan.
    pub(super) fn text_lines(&self, target: &Version) -> Vec<String> {
        let mut lines = vec![format!(
            "Behavior defaults ([app] behavior): project uses {}; target {target} offers {} (opt-in)",
            self.current_text(),
            self.latest
        )];
        for (path, reason) in &self.unreadable {
            lines.push(format!(
                "  could not read {path}: it {reason}; check its `[app] behavior` by hand ({GUIDE_URL})"
            ));
        }
        for (version, summary) in &self.opt_in_changes {
            lines.push(format!("  - {version}: {summary}"));
        }
        lines.push(format!(
            "  Opt in by setting `behavior = \"{}\"` under `[app]` in `Rullst.toml` after verifying production sets `RULLST_ENV`.",
            self.latest
        ));
        lines
    }

    /// The Markdown section of the report.
    pub(super) fn markdown(&self, target: &Version) -> String {
        let mut section = format!(
            "\n## Behavior defaults\n\nProject `[app] behavior`: `{}` (target `{target}` offers `{}` as opt-in):\n\n",
            self.current_text(),
            self.latest
        );
        for (path, reason) in &self.unreadable {
            section.push_str(&format!(
                "- Could not read `{path}`: it {reason}; check its `[app] behavior` by hand ([migration guide]({GUIDE_URL})).\n"
            ));
        }
        for (version, summary) in &self.opt_in_changes {
            section.push_str(&format!("- `{version}`: {summary}\n"));
        }
        section.push_str(&format!(
            "\nOpt in by setting `behavior = \"{}\"` under `[app]` in `Rullst.toml` after verifying deployment environments set `RULLST_ENV`.\n",
            self.latest
        ));
        section
    }

    /// The `behavior_version` object of the JSON report: `current` is `null`
    /// when no `Rullst.toml` could be read; `sources` and `unreadable` were
    /// added in 13.1.0-rc.2.
    pub(super) fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "current": self.current.map(BehaviorVersion::as_str),
            "latest": self.latest.as_str(),
            "sources": self.sources,
            "unreadable": self
                .unreadable
                .iter()
                .map(|(path, reason)| serde_json::json!({ "path": path, "reason": reason }))
                .collect::<Vec<_>>(),
            "opt_in_changes": self
                .opt_in_changes
                .iter()
                .map(|(version, summary)| serde_json::json!({
                    "version": version,
                    "summary": summary,
                }))
                .collect::<Vec<_>>(),
        })
    }
}

/// What `behavior = "13.1"` changes, as `cargo rullst upgrade` prints it.
const OPT_IN_CHANGES: [(&str, &str); 6] = [
    (
        "13.1",
        "release builds refuse to start unless RULLST_ENV, APP_ENV, or [app].env is set",
    ),
    (
        "13.1",
        "Server's security baseline installs only Extension<Arc<SecurityConfig>> instead of cloning SecurityConfig on every request: a handler or middleware that extracts Extension<SecurityConfig> must extract Extension<Arc<SecurityConfig>>, or its route answers 500",
    ),
    (
        "13.1",
        "the Core WAF adds rules in staging and production (inline `<svg`, `onload`/`onerror`/`onfocus`/`onmouseover` with spaces before `=`, numeric character references, a second percent-decoding pass, the content of MySQL `/*! */` comments, sleep, pg_sleep, benchmark and load_file with a space, comment or quotes before the parenthesis, pg_sleep_for/pg_sleep_until, `javascript:` split by a tab or line break or with its colon as `&colon;`, comments between the words of a SQL signature, more forms of a SQL statement behind a `;`, a vertical tab or a character reference to whitespace read as a space) that also refuse ordinary content such as an inline SVG icon, `window.onload = init`, an already-encoded URL or the note \"fix the schema; create unique index\"; run in development first, read the `rullst::security::waf` warnings and list the body fields that take such content in [security] waf_body_exempt_fields, or a route whose whole body does in [security] waf_body_exempt_paths",
    ),
    (
        "13.1",
        "Server::rate_limit decides before the WAF and CSRF: a client over its budget gets 429 before its request is screened, and requests that the WAF, CSRF or lifecycle admission refuse now take a token too; a custom RateLimiter::with_key_extractor runs before the WAF step and CSRF, so it no longer sees an extension that a MachineRequestVerifier attached, nor CsrfToken; Server::shield admits just before it, so a request it sheds gets 503 before its head is screened or its body read, and an overloaded server that is also draining answers with Traffic Shield's 503 instead of lifecycle admission's",
    ),
    (
        "13.1",
        "the CSRF middleware no longer sets its rullst_csrf cookie on a response that a shared cache may store, one whose Cache-Control has neither no-store nor private (max-age=300 or no-cache alone, not only public or s-maxage): a page that renders a form for a first-time visitor keeps the default no-store or sets private, or its form is refused with 403",
    ),
    (
        "13.1",
        "strict ORM transactions for the pool that Server or Artisan opens: on PostgreSQL, Orm::transaction returns an error instead of Ok when its closure ignored a failed statement (a duplicate it caught, an optional read), because PostgreSQL stored nothing; run a statement that may fail in a nested Orm::transaction or use INSERT ... ON CONFLICT. Orm::raw refuses COMMIT, ROLLBACK and, on MySQL/MariaDB, BEGIN inside the closure. 13.1 logs a warning for both without the setting",
    ),
];

#[cfg(test)]
#[path = "behavior_tests.rs"]
mod tests;
