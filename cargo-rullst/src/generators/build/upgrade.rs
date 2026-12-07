// src/generators/build/upgrade.rs — Transactional, reviewable project upgrades.

mod backup;
mod behavior;
mod current;
mod isolated;
mod manifest;
mod report;
mod rules;
mod scan;

pub(crate) use isolated::{
    prepare_manifests, validate_prepared_manifests, validate_prepared_resolution,
};

use crate::term::display_path;
use crate::ui::spinner::with_spinner;
use colored::Colorize;
use manifest::ManifestUpgradePlan;
use rules::{FindingKind, SourceScan};
use semver::Version;
use std::path::{Path, PathBuf};
use std::process::Command;

/// v13 upgrades v12 and v13 projects; the `rullst` crate never shipped v11, and
/// v5/v6 (with their v11-era ecosystem crates) upgrade with the v12 CLI first.
const OLDEST_SUPPORTED_SOURCE_MAJOR: u64 = 12;

fn portable_path(path: &Path) -> String {
    path.to_string_lossy()
        .replace(std::path::MAIN_SEPARATOR, "/")
}

fn relative_report_path(root: &Path, path: &Path) -> String {
    portable_path(path.strip_prefix(root).unwrap_or(path))
}

#[derive(Debug, Clone, Default)]
pub struct UpgradeOptions {
    pub target: Option<String>,
    pub dry_run: bool,
    pub json: bool,
    pub keep_on_failure: bool,
    pub restore: Option<PathBuf>,
    /// Applies every source rule. By default a project already on v13 (a 13.0
    /// prerelease) sees only the rules introduced after its version.
    pub all_rules: bool,
    /// Applies the rules introduced after this exact version instead of after
    /// the project's (`--from`), to run again the rules of the releases a
    /// project already moved past.
    pub from: Option<String>,
}

#[derive(Debug, thiserror::Error)]
enum UpgradeError {
    #[error("this command must be executed at the root of a Rullst project")]
    NotRullstProject,
    #[error("invalid target version `{0}`; use an exact SemVer version")]
    InvalidTargetVersion(String),
    #[error("invalid `--from` version `{0}`; use an exact SemVer version, such as 13.0.0-alpha.5")]
    InvalidFromVersion(String),
    #[error(
        "`--from {from}` is newer than {current}, the Rullst version this project uses, so it would skip rules the project has not been checked against; pass an earlier version, or omit `--from`"
    )]
    FromAfterProject { from: Version, current: Version },
    #[error(
        "`--from {0}` would skip rules, but the Rullst version this project uses could not be read from its manifests or Cargo.lock, so every rule already applies; omit `--from`"
    )]
    FromWithoutProjectVersion(Version),
    #[error(
        "target {target} is incompatible with cargo-rullst {cli}; install the CLI from the same major release train"
    )]
    IncompatibleCli { target: Version, cli: Version },
    #[error("no Rullst dependencies were found in the Cargo workspace manifests")]
    NoManagedDependencies,
    #[error("{command} failed; {recovery}")]
    CommandFailed {
        command: &'static str,
        recovery: String,
    },
    #[error(
        "this project depends on Rullst {0}; this CLI upgrades from v12 or later. Upgrade to v12 first with `cargo install cargo-rullst --version '^12' --locked` and `cargo rullst upgrade`, then rerun this CLI"
    )]
    RetiredSourceMajor(String),
    #[error(
        "upgrading to {target} would downgrade `{package}` ({current}); install a cargo-rullst release that is not older than the project, or pass `--to` with such a version"
    )]
    Downgrade {
        package: String,
        current: String,
        target: Version,
    },
    #[error(
        "the plan lists {count} must-change finding(s), so nothing was changed: {details}. Fix them and run `cargo rullst upgrade` again, or run `cargo rullst upgrade --keep-on-failure` to change the versions anyway and fix them in the kept files"
    )]
    MustChange { count: usize, details: String },
}

/// A validated plan: dependency edits and source findings, nothing written.
struct Planned {
    target: Version,
    plans: Vec<ManifestUpgradePlan>,
    scan: SourceScan,
    changed: usize,
}

fn plan_project(
    root: &Path,
    requested: Option<&str>,
    all_rules: bool,
    from: Option<&str>,
) -> Result<Planned, Box<dyn std::error::Error>> {
    if !root.join("Cargo.toml").is_file() {
        return Err(UpgradeError::NotRullstProject.into());
    }
    let target = target_version(requested)?;
    let plans = manifest::plan_workspace(root, &target.to_string())?;
    let matched = plans.iter().map(|plan| plan.matched).sum::<usize>();
    let changed = plans.iter().map(|plan| plan.changes.len()).sum::<usize>();
    let source_majors = plans
        .iter()
        .flat_map(|plan| plan.source_majors.iter().copied())
        .collect::<std::collections::BTreeSet<_>>();
    let mut package_roots = plans
        .iter()
        .filter(|plan| plan.is_package)
        .filter_map(|plan| plan.path.parent().map(Path::to_path_buf))
        .collect::<Vec<_>>();
    package_roots.sort();
    package_roots.dedup();

    if matched == 0 {
        return Err(UpgradeError::NoManagedDependencies.into());
    }
    let retired = source_majors
        .iter()
        .filter(|major| **major < OLDEST_SUPPORTED_SOURCE_MAJOR)
        .map(|major| format!("v{major}"))
        .collect::<Vec<_>>();
    if !retired.is_empty() {
        return Err(UpgradeError::RetiredSourceMajor(retired.join(", ")).into());
    }

    reject_downgrade(root, &target, &plans)?;
    scan::reject_symlinked_sources(&package_roots)?;
    let mut scan = rules::scan_workspace(root, &plans, target.major)?;
    let current = current::application_version(root, &plans)?;
    let from = from_version(from, current.as_ref())?;
    scan.select(current, from, all_rules);
    Ok(Planned {
        target,
        plans,
        scan,
        changed,
    })
}

/// Locations shown per rule when must-change findings stop an upgrade.
const MUST_CHANGE_LOCATIONS: usize = 3;

/// Why an upgrade must not start: the plan's must-change findings do not
/// compile with the target, so changing the versions and running the Cargo
/// gates (minutes on a cold cache) could only fail and restore the project.
/// Each rule is named once, with its first locations and its guidance.
/// `--keep-on-failure` asks for the versions to change anyway, as the
/// migration guide's alpha.3 to alpha.4 checklist does for `FromRow`, whose
/// removal does not compile against alpha.3.
fn must_change_refusal(root: &Path, scan: &SourceScan) -> Option<UpgradeError> {
    let mut by_rule: Vec<(&'static rules::Rule, Vec<String>)> = Vec::new();
    for finding in &scan.findings {
        if finding.rule.kind != FindingKind::MustChange {
            continue;
        }
        let location = format!(
            "{}:{}",
            relative_report_path(root, &finding.path),
            finding.line
        );
        match by_rule
            .iter_mut()
            .find(|(rule, _)| rule.code == finding.rule.code)
        {
            Some((_, locations)) => locations.push(location),
            None => by_rule.push((finding.rule, vec![location])),
        }
    }
    if by_rule.is_empty() {
        return None;
    }
    let details = by_rule
        .iter()
        .map(|(rule, locations)| {
            let mut shown = locations
                .iter()
                .take(MUST_CHANGE_LOCATIONS)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            if locations.len() > MUST_CHANGE_LOCATIONS {
                shown.push_str(&format!(
                    " and {} more",
                    locations.len() - MUST_CHANGE_LOCATIONS
                ));
            }
            format!("{} at {shown}: {}", rule.code, rule.guidance)
        })
        .collect::<Vec<_>>()
        .join("; ");
    Some(UpgradeError::MustChange {
        count: scan.count(FindingKind::MustChange),
        details,
    })
}

/// Recovery advice when a Cargo gate fails while must-change findings (only
/// with `--keep-on-failure`), or review findings for APIs that v13 removed in
/// Rust sources, remain. The plan prints no guidance, so the removed-API
/// rules repeat theirs here.
fn findings_hint(root: &Path, scan: &SourceScan) -> String {
    let mut hint = match scan.count(FindingKind::MustChange) {
        0 => String::new(),
        count => format!(
            "; the plan lists {count} must-change finding(s): fix them in the kept files, then run `cargo check`"
        ),
    };
    let mut named = std::collections::BTreeSet::new();
    for finding in &scan.findings {
        let removed = rules::REMOVED_API_RULES
            .iter()
            .any(|rule| rule.code == finding.rule.code)
            && finding
                .path
                .extension()
                .is_some_and(|extension| extension == "rs");
        if removed && named.insert(finding.rule.code) {
            hint.push_str(&format!(
                "; {} at {}:{} names an API that v13 removed, so the project does not compile until it is replaced: {}",
                finding.rule.code,
                relative_report_path(root, &finding.path),
                finding.line,
                finding.rule.guidance
            ));
        }
    }
    hint
}

pub fn run_upgrade(options: UpgradeOptions) -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::current_dir()?.canonicalize()?;
    if let Some(backup_path) = options.restore.as_deref() {
        let restored = backup::UpgradeBackup::restore_from(&root, backup_path)?;
        println!(
            "{}",
            format!(
                "Restored the Rullst upgrade backup from {}. Review the working tree before continuing.",
                display_path(&restored)
            )
            .green()
            .bold()
        );
        return Ok(());
    }
    let Planned {
        target,
        plans,
        scan,
        changed,
    } = plan_project(
        &root,
        options.target.as_deref(),
        options.all_rules,
        options.from.as_deref(),
    )?;
    let json_report = report::render_json_report(&root, &target, &plans, &scan)?;
    if options.json {
        println!("{json_report}");
    } else {
        report::print_plan(&root, &target, &plans, &scan, options.dry_run);
    }

    if options.dry_run {
        if !options.json {
            println!(
                "{}",
                "\nDry run complete: no files or lockfile were changed."
                    .green()
                    .bold()
            );
        }
        return Ok(());
    }
    if !options.keep_on_failure
        && let Some(refusal) = must_change_refusal(&root, &scan)
    {
        return Err(refusal.into());
    }

    if changed == 0 {
        println!(
            "{}",
            "\nNo version edits are required. Review any path/git warnings while the current graph is validated."
                .cyan()
        );
    }

    let backup = backup::UpgradeBackup::create(&root, &plans)?;
    let report_path = backup.write_reports(
        &report::render_report(&root, &target, &plans, &scan),
        &json_report,
    )?;

    if let Err(error) = manifest::apply_plans(&plans) {
        let recovery = recover_after_failure(&backup, options.keep_on_failure)?;
        return Err(UpgradeError::CommandFailed {
            command: "writing Cargo.toml",
            recovery: format!("{recovery}; original error: {error}"),
        }
        .into());
    }

    let fix_ok = with_spinner("Applying compiler-provided migrations...", || {
        cargo_command(
            &root,
            &[
                "fix",
                "--workspace",
                "--all-targets",
                "--allow-no-vcs",
                "--allow-dirty",
            ],
        )
    });
    if !fix_ok {
        let recovery = recover_after_failure(&backup, options.keep_on_failure)?;
        return Err(UpgradeError::CommandFailed {
            command: "cargo fix --workspace --all-targets",
            recovery: format!("{recovery}{}", findings_hint(&root, &scan)),
        }
        .into());
    }

    let check_ok = with_spinner("Validating the migrated feature selection...", || {
        cargo_command(
            &root,
            &["check", "--workspace", "--all-targets", "--locked"],
        )
    });
    if !check_ok {
        let recovery = recover_after_failure(&backup, options.keep_on_failure)?;
        return Err(UpgradeError::CommandFailed {
            command: "cargo check --workspace --all-targets --locked",
            recovery: format!("{recovery}{}", findings_hint(&root, &scan)),
        }
        .into());
    }

    let remaining = if scan.findings.is_empty() {
        String::new()
    } else {
        format!(
            "\n{} must-change and {} review finding(s) are listed in the report.",
            scan.count(FindingKind::MustChange),
            scan.count(FindingKind::Review),
        )
    };
    println!(
        "{}",
        format!(
            "\nUpgrade transaction completed and cargo check passed.\nBackup and review report: {}{remaining}\nRun the full application tests, database restore/migration rehearsal, and deployment smoke tests before merging.",
            display_path(&report_path)
        )
        .green()
        .bold()
    );
    Ok(())
}

/// The version passed with `--from`, an exact SemVer version no newer than
/// `current`, the project's version: `--from` only runs more rules again,
/// never fewer than the project's version selects. Without a known version
/// every rule applies already, so `--from` is refused.
fn from_version(
    requested: Option<&str>,
    current: Option<&Version>,
) -> Result<Option<Version>, UpgradeError> {
    let Some(text) = requested else {
        return Ok(None);
    };
    let from =
        Version::parse(text).map_err(|_| UpgradeError::InvalidFromVersion(text.to_string()))?;
    let Some(current) = current else {
        return Err(UpgradeError::FromWithoutProjectVersion(from));
    };
    if from.cmp_precedence(current).is_gt() {
        return Err(UpgradeError::FromAfterProject {
            from,
            current: current.clone(),
        });
    }
    Ok(Some(from))
}

fn target_version(requested: Option<&str>) -> Result<Version, UpgradeError> {
    let cli_text = env!("CARGO_PKG_VERSION");
    let cli = Version::parse(cli_text)
        .map_err(|_| UpgradeError::InvalidTargetVersion(cli_text.to_string()))?;
    let target_text = requested.unwrap_or(cli_text);
    let target = Version::parse(target_text)
        .map_err(|_| UpgradeError::InvalidTargetVersion(target_text.to_string()))?;

    if target.major != cli.major {
        return Err(UpgradeError::IncompatibleCli { target, cli });
    }
    Ok(target)
}

/// Rejects a plan that would pin a requirement, or move `Cargo.lock`, below
/// `target`, as an older CLI (or `--to`) would otherwise do silently.
fn reject_downgrade(
    root: &Path,
    target: &Version,
    plans: &[ManifestUpgradePlan],
) -> Result<(), Box<dyn std::error::Error>> {
    for change in plans.iter().flat_map(|plan| &plan.changes) {
        if requirement_exceeds(&change.from, target) {
            return Err(UpgradeError::Downgrade {
                package: change.package.clone(),
                current: format!("requirement `{}`", change.from),
                target: target.clone(),
            }
            .into());
        }
    }
    if let Some((package, version)) = isolated::locked_above(root, target)? {
        return Err(UpgradeError::Downgrade {
            package,
            current: format!("{version} in Cargo.lock"),
            target: target.clone(),
        }
        .into());
    }
    Ok(())
}

/// Whether any lower bound of `requirement` admits only versions above `target`.
fn requirement_exceeds(requirement: &str, target: &Version) -> bool {
    let Ok(requirement) = semver::VersionReq::parse(requirement) else {
        return false;
    };
    requirement.comparators.iter().any(|comparator| {
        let mut minimum = Version::new(
            comparator.major,
            comparator.minor.unwrap_or(0),
            comparator.patch.unwrap_or(0),
        );
        minimum.pre = comparator.pre.clone();
        match comparator.op {
            semver::Op::Greater => minimum >= *target,
            semver::Op::Exact
            | semver::Op::GreaterEq
            | semver::Op::Tilde
            | semver::Op::Caret
            | semver::Op::Wildcard => minimum > *target,
            _ => false,
        }
    })
}

fn cargo_command(root: &Path, args: &[&str]) -> bool {
    Command::new("cargo")
        .args(args)
        .current_dir(root)
        .status()
        .is_ok_and(|status| status.success())
}

fn recover_after_failure(
    backup: &backup::UpgradeBackup,
    keep_on_failure: bool,
) -> Result<String, Box<dyn std::error::Error>> {
    if keep_on_failure {
        Ok(format!(
            "edited files were kept by request; recover with `cargo rullst upgrade --restore {}`",
            display_path(backup.root())
        ))
    } else {
        backup.restore()?;
        Ok(format!(
            "the original manifests, lockfile, and Rust sources were restored; diagnostic report: {}; the persisted snapshot can be restored again with `cargo rullst upgrade --restore {}`",
            display_path(backup.report_path()),
            display_path(backup.root())
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests;
