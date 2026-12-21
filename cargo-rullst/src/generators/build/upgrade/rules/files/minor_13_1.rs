//! Project files that 13.1 changes ask about: an audit exception for
//! `RUSTSEC-2026-0459` that 13.1 no longer needs
//! (`V13-AUDIT-IGNORE-SQLITE-ADVISORY`), a `libsqlite3-sys` below 0.39 in
//! `Cargo.lock` or a manifest (`V13-LIBSQLITE3-SYS-UPDATE`), and a Mail
//! driver setting whose offline mock now checks messages as live delivery
//! does (`V13-MAIL-MOCK-CHECKS`).

use super::super::minor_13_1::mock_checked_driver;
use super::{
    AUDIT_IGNORE_SQLITE_ADVISORY, LIBSQLITE3_SYS_UPDATE, MAIL_MOCK_CHECKS, ManifestUpgradePlan,
    SourceFinding, dependencies, dependency_line, finding, lines_of, read_small, root_names,
};
use semver::{Comparator, Op, Version, VersionReq};
use std::path::Path;

/// The advisory 13.1 no longer needs an exception for.
const ADVISORY: &str = "RUSTSEC-2026-0459";
/// Lock files larger than this are not read.
const MAX_LOCK_BYTES: u64 = 8 * 1024 * 1024;
/// Audit configurations whose ignore lists name advisories.
const AUDIT_CONFIGS: [&str; 2] = ["deny.toml", ".cargo/audit.toml"];

/// The first fixed `libsqlite3-sys` release.
fn fixed() -> Version {
    Version::new(0, 39, 0)
}

fn is_comment(line: &str) -> bool {
    line.trim_start().starts_with('#')
}

/// Lines of a workflow, Makefile, justfile or shell script that ignore the
/// advisory: `cargo audit --ignore RUSTSEC-2026-0459`, or an `ignore:` input
/// of an audit action. Comments that only name it do not count.
pub(in super::super) fn advisory_ignore_lines(text: &str) -> Vec<usize> {
    lines_of(text, |line| {
        !is_comment(line) && line.contains(ADVISORY) && line.to_lowercase().contains("ignore")
    })
}

/// The lines of an audit configuration that name the advisory: every such
/// line outside a comment is an entry of an ignore list.
fn advisory_config_lines(text: &str) -> Vec<usize> {
    lines_of(text, |line| !is_comment(line) && line.contains(ADVISORY))
}

/// The `name = "libsqlite3-sys"` lines of `Cargo.lock` whose package version
/// is below 0.39.
pub(in super::super) fn old_libsqlite3_lock_lines(text: &str) -> Vec<usize> {
    let first_fixed = fixed();
    let mut found = Vec::new();
    let mut name_line = None;
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line == "name = \"libsqlite3-sys\"" {
            name_line = Some(index + 1);
        } else if let Some(at) = name_line
            && let Some(version) = line
                .strip_prefix("version = \"")
                .and_then(|rest| rest.strip_suffix('"'))
        {
            if Version::parse(version).is_ok_and(|version| version < first_fixed) {
                found.push(at);
            }
            name_line = None;
        }
    }
    found
}

/// Whether a `libsqlite3-sys` requirement admits no version from 0.39 on,
/// so Cargo cannot move to the fixed release: one of its comparators admits
/// only versions below 0.39 (`0.38`, `<0.39`, `<=0.38.9`, `~0.30.1`).
pub(in super::super) fn requirement_below_fix(requirement: &str) -> bool {
    let Ok(parsed) = VersionReq::parse(requirement) else {
        return false;
    };
    let first_fixed = fixed();
    parsed
        .comparators
        .iter()
        .any(|comparator| only_below(comparator, &first_fixed))
}

/// Whether `comparator` admits only versions below `fix`. Every comparator
/// but `>` and `>=` admits one range of versions; that range lies below `fix`
/// when it starts below `fix` and does not reach it.
fn only_below(comparator: &Comparator, fix: &Version) -> bool {
    let start = match comparator.op {
        Op::Greater | Op::GreaterEq => return false,
        Op::Less | Op::LessEq => Version::new(0, 0, 0),
        _ => Version {
            pre: comparator.pre.clone(),
            ..Version::new(
                comparator.major,
                comparator.minor.unwrap_or(0),
                comparator.patch.unwrap_or(0),
            )
        },
    };
    start.cmp(fix).is_lt() && !comparator.matches(fix)
}

/// The manifests' `libsqlite3-sys` requirements below the fix.
fn manifest_requirements(plans: &[ManifestUpgradePlan], findings: &mut Vec<SourceFinding>) {
    for plan in plans {
        let Ok(document) = toml::from_str::<toml::Value>(&plan.original) else {
            continue;
        };
        for (key, package, declaration) in dependencies(&document) {
            let requirement = declaration
                .as_str()
                .or_else(|| declaration.get("version").and_then(toml::Value::as_str));
            if package == "libsqlite3-sys" && requirement.is_some_and(requirement_below_fix) {
                let line = dependency_line(&plan.original, &key);
                findings.push(finding(&LIBSQLITE3_SYS_UPDATE, plan.path.clone(), line));
            }
        }
    }
}

/// The lines of a `.env` file that select the SMTP or SES driver
/// (`MAIL_DRIVER=smtp`, `export MAIL_DRIVER="ses"`).
pub(in super::super) fn env_mail_driver_lines(text: &str) -> Vec<usize> {
    lines_of(text, |line| {
        let line = line.strip_prefix("export ").unwrap_or(line);
        line.split_once('=').is_some_and(|(key, value)| {
            key.trim() == "MAIL_DRIVER"
                && mock_checked_driver(value.split(" #").next().unwrap_or(value))
        })
    })
}

/// The line of a `[mail]` or `[mailer]` `driver` of `Rullst.toml` that
/// selects the SMTP or SES driver.
pub(in super::super) fn toml_mail_driver_line(text: &str) -> Option<usize> {
    let mut in_mail = false;
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.starts_with('[') {
            in_mail = line == "[mail]" || line == "[mailer]";
        } else if in_mail
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "driver"
            && mock_checked_driver(value.split('#').next().unwrap_or(value))
        {
            return Some(index + 1);
        }
    }
    None
}

/// The findings of these rules outside workflows and scripts, which
/// [`super::project_findings`] reads with [`advisory_ignore_lines`].
pub(super) fn project_findings(
    root: &Path,
    plans: &[ManifestUpgradePlan],
    findings: &mut Vec<SourceFinding>,
) {
    for relative in AUDIT_CONFIGS {
        if let Some(text) = read_small(&root.join(relative)) {
            for line in advisory_config_lines(&text) {
                findings.push(finding(
                    &AUDIT_IGNORE_SQLITE_ADVISORY,
                    root.join(relative),
                    line,
                ));
            }
        }
    }
    let lock = root.join("Cargo.lock");
    let lock_text = std::fs::symlink_metadata(&lock)
        .ok()
        .filter(|metadata| metadata.is_file() && metadata.len() <= MAX_LOCK_BYTES)
        .and_then(|_| std::fs::read_to_string(&lock).ok());
    if let Some(text) = lock_text {
        for line in old_libsqlite3_lock_lines(&text) {
            findings.push(finding(&LIBSQLITE3_SYS_UPDATE, lock.clone(), line));
        }
    }
    manifest_requirements(plans, findings);
    for name in root_names(root) {
        if name != ".env" && !name.starts_with(".env.") {
            continue;
        }
        if let Some(text) = read_small(&root.join(&name)) {
            for line in env_mail_driver_lines(&text) {
                findings.push(finding(&MAIL_MOCK_CHECKS, root.join(&name), line));
            }
        }
    }
    if let Some(line) =
        read_small(&root.join("Rullst.toml")).and_then(|text| toml_mail_driver_line(&text))
    {
        findings.push(finding(&MAIL_MOCK_CHECKS, root.join("Rullst.toml"), line));
    }
}
