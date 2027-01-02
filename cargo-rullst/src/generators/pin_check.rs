//! The `rullst` pin check that runs before a `make:*` generator writes
//! anything. The CLI generates code for its own minor release (13.1 code uses
//! `rullst::extract` and `rullst::middleware`, which 13.0 lacks), so a project
//! whose requirement still admits an older minor, and whose `Cargo.lock` does
//! not already resolve a new enough one, is stopped with the upgrade path.
//! `--allow-older-rullst` generates anyway. Path, git and workspace-inherited
//! `rullst` dependencies are not compared: their version is not in the
//! project's `Cargo.toml`.

use crate::ui::home::{find_project, read_small_file, rullst_requirement};
use semver::{Comparator, Op, Version, VersionReq};
use std::fmt;
use std::path::Path;

/// The flag every checked `make:*` command accepts to skip the check.
pub(crate) const ALLOW_FLAG: &str = "allow-older-rullst";

/// Generators that write no Rust code, so any Rullst version builds them.
const NO_RUST_CODE: &[&str] = &["make:k8s"];

/// Largest `Cargo.toml` or `Cargo.lock` read.
const FILE_LIMIT: u64 = 8 * 1024 * 1024;

/// How many directories above the project are searched for `Cargo.lock`.
const LOCK_ANCESTORS: usize = 8;

/// Whether `make:*` command `name` runs the check.
pub(crate) fn checks(name: &str) -> bool {
    name.starts_with("make:") && !NO_RUST_CODE.contains(&name)
}

/// The outcome of comparing a project's pin with the CLI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Every version the requirement admits, or the locked one, is on the
    /// CLI's minor release or newer.
    Current,
    /// No version to compare: a path, git or workspace dependency, or a
    /// requirement or CLI version that does not parse.
    NotCompared,
    /// The project may build against an older minor release.
    Older(OlderRullstPin),
}

/// A project whose `rullst` requirement admits a release older than the one
/// the CLI generates code for. Nothing was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OlderRullstPin {
    /// The `rullst` requirement in `Cargo.toml`.
    pub(crate) requirement: String,
    /// The `rullst` version in `Cargo.lock`, when there is one.
    pub(crate) locked: Option<String>,
    /// This CLI's version.
    pub(crate) cli_version: String,
}

impl OlderRullstPin {
    /// `major.minor` of the release the CLI generates code for.
    pub(crate) fn target(&self) -> String {
        Version::parse(&self.cli_version).map_or_else(
            |_| self.cli_version.clone(),
            |version| format!("{}.{}", version.major, version.minor),
        )
    }

    /// The release the generated code needs: the CLI's minor, or the CLI's
    /// own version when the project is on an earlier prerelease of that minor.
    fn needed(&self) -> String {
        let minor = self.target();
        let on_minor = |version: &str| {
            version
                .trim_start_matches(['=', '^', '~', ' '])
                .starts_with(&format!("{minor}."))
        };
        if on_minor(&self.requirement) || self.locked.as_deref().is_some_and(on_minor) {
            self.cli_version.clone()
        } else {
            minor
        }
    }

    /// The requirement to pin instead (exact for a prerelease CLI).
    pub(crate) fn suggested_requirement(&self) -> String {
        crate::generators::project::cargo_toml::version_requirement(&self.cli_version)
    }

    /// What to do next, for the error report.
    pub(crate) fn fix(&self) -> String {
        format!(
            "Run `cargo rullst upgrade --dry-run`, then `cargo rullst upgrade`, which moves every \
             Rullst pin to {}; or set `rullst = \"{}\"` (and every rullst-* dependency) in \
             Cargo.toml and run `cargo update`. To generate anyway, add `--{ALLOW_FLAG}`.",
            self.cli_version,
            self.suggested_requirement()
        )
    }
}

impl fmt::Display for OlderRullstPin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let locked = self
            .locked
            .as_ref()
            .map_or_else(String::new, |version| format!(" (Cargo.lock: {version})"));
        write!(
            formatter,
            "the project's rullst requirement \"{}\"{locked} admits a release older than {}, \
             and cargo-rullst {} generates code that uses items added in {}; nothing was written",
            self.requirement,
            self.needed(),
            self.cli_version,
            self.needed()
        )
    }
}

impl std::error::Error for OlderRullstPin {}

/// The lowest version a comparator admits; `<` and `<=` have no lower bound.
fn floor(comparator: &Comparator) -> Option<Version> {
    let (major, minor, patch) = (comparator.major, comparator.minor, comparator.patch);
    match comparator.op {
        Op::Less | Op::LessEq => None,
        Op::Greater => Some(match (minor, patch) {
            (None, _) => Version::new(major.saturating_add(1), 0, 0),
            (Some(minor), None) => Version::new(major, minor.saturating_add(1), 0),
            (Some(minor), Some(patch)) => Version::new(major, minor, patch.saturating_add(1)),
        }),
        _ => Some(Version::new(major, minor.unwrap_or(0), patch.unwrap_or(0))),
    }
}

/// `(major, minor)` of the lowest version `requirement` admits: every
/// comparator must hold, so the highest lower bound.
fn lowest_minor(requirement: &VersionReq) -> (u64, u64) {
    requirement
        .comparators
        .iter()
        .filter_map(floor)
        .map(|version| (version.major, version.minor))
        .max()
        .unwrap_or((0, 0))
}

/// The prerelease a requirement pins exactly (`=13.1.0-rc.1`).
fn pinned_prerelease(requirement: &VersionReq) -> Option<Version> {
    let [only] = requirement.comparators.as_slice() else {
        return None;
    };
    (only.op == Op::Exact && !only.pre.is_empty()).then(|| Version {
        pre: only.pre.clone(),
        ..Version::new(only.major, only.minor.unwrap_or(0), only.patch.unwrap_or(0))
    })
}

/// Compares a project's `rullst` `requirement` (as
/// [`rullst_requirement`] reads it) and locked version with `cli_version`.
/// Major and minor count, and an earlier prerelease of the CLI's minor, which
/// may lack items the generated code uses: `=13.1.0-rc.1` is older for a
/// 13.1.0-rc.2 or 13.1.0 CLI, while 13.1.0 is current for a 13.1.1 CLI.
pub(crate) fn verdict(
    requirement: Option<&str>,
    locked: Option<&str>,
    cli_version: &str,
) -> Verdict {
    let Ok(cli) = Version::parse(cli_version) else {
        return Verdict::NotCompared;
    };
    let Some(requirement) =
        requirement.filter(|value| !matches!(*value, "path" | "git" | "workspace"))
    else {
        return Verdict::NotCompared;
    };
    let Ok(parsed) = VersionReq::parse(requirement) else {
        return Verdict::NotCompared;
    };
    let target = (cli.major, cli.minor);
    let locked = locked.and_then(|version| Version::parse(version).ok());
    let earlier_prerelease = pinned_prerelease(&parsed)
        .as_ref()
        .or(locked.as_ref())
        .is_some_and(|version| {
            !version.pre.is_empty() && (version.major, version.minor) == target && *version < cli
        });
    if !earlier_prerelease
        && (lowest_minor(&parsed) >= target
            || locked
                .as_ref()
                .is_some_and(|version| (version.major, version.minor) >= target))
    {
        return Verdict::Current;
    }
    Verdict::Older(OlderRullstPin {
        requirement: requirement.to_string(),
        locked: locked.map(|version| version.to_string()),
        cli_version: cli_version.to_string(),
    })
}

/// The highest `rullst` version in the text of a `Cargo.lock`.
pub(crate) fn locked_rullst(lock: &str) -> Option<String> {
    let lock = toml::from_str::<toml::Value>(lock).ok()?;
    lock.get("package")?
        .as_array()?
        .iter()
        .filter(|package| package.get("name").and_then(toml::Value::as_str) == Some("rullst"))
        .filter_map(|package| package.get("version")?.as_str())
        .filter_map(|version| Version::parse(version).ok())
        .max()
        .map(|version| version.to_string())
}

/// The `rullst` version locked for the project at `root`, from the nearest
/// `Cargo.lock` (a workspace keeps it above the member).
pub(crate) fn locked_for(root: &Path) -> Option<String> {
    root.ancestors().take(LOCK_ANCESTORS).find_map(|directory| {
        let lock = read_small_file(&directory.join("Cargo.lock"), FILE_LIMIT)
            .ok()
            .flatten()?;
        locked_rullst(&lock)
    })
}

/// The `rullst` version in the `Cargo.lock` of the project around `start`, when
/// this CLI is older. A path or git dependency is not compared: no published
/// CLI may match it.
pub(crate) fn newer_project(start: &Path, cli_version: &str) -> Option<String> {
    let (root, _, _) = find_project(start)?;
    let manifest = read_small_file(&root.join("Cargo.toml"), FILE_LIMIT).ok()??;
    newer_lock(
        rullst_requirement(&manifest).as_deref(),
        locked_for(&root),
        cli_version,
    )
}

/// `locked` when it is newer than `cli_version`; see [`newer_project`].
pub(crate) fn newer_lock(
    requirement: Option<&str>,
    locked: Option<String>,
    cli_version: &str,
) -> Option<String> {
    if matches!(requirement, None | Some("path" | "git")) {
        return None;
    }
    let cli = Version::parse(cli_version).ok()?;
    locked.filter(|version| Version::parse(version).is_ok_and(|locked| locked > cli))
}

/// The command that installs the CLI of Rullst `version`.
pub(crate) fn install_command(version: &str) -> String {
    format!("cargo install cargo-rullst --version {version} --locked")
}

/// Stops `make:*` command `name` in a project that may build against a
/// Rullst release older than this CLI's, unless `allow_older`. Outside a
/// project nothing is checked; the generator reports that itself.
///
/// # Errors
/// [`OlderRullstPin`] when the project's pin is older.
pub(crate) fn ensure_current_pin(
    name: &str,
    allow_older: bool,
    start: &Path,
) -> Result<(), OlderRullstPin> {
    if allow_older || !checks(name) {
        return Ok(());
    }
    let Some((root, _, _)) = find_project(start) else {
        return Ok(());
    };
    let Some(manifest) = read_small_file(&root.join("Cargo.toml"), FILE_LIMIT)
        .ok()
        .flatten()
    else {
        return Ok(());
    };
    match verdict(
        rullst_requirement(&manifest).as_deref(),
        locked_for(&root).as_deref(),
        env!("CARGO_PKG_VERSION"),
    ) {
        Verdict::Older(pin) => Err(pin),
        Verdict::Current | Verdict::NotCompared => Ok(()),
    }
}

#[cfg(test)]
#[path = "pin_check_tests.rs"]
mod tests;
