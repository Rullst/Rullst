//! Refusing an upgrade that would move a requirement or `Cargo.lock` below
//! the target version.

use super::UpgradeError;
use super::manifest::ManifestUpgradePlan;
use semver::Version;
use std::path::Path;

/// Rejects a plan that would pin a requirement, or move `Cargo.lock`, below
/// `target`, as an older CLI (or `--to`) would otherwise do silently.
pub(super) fn reject_downgrade(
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
    if let Some((package, version)) = super::isolated::locked_above(root, target)? {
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
pub(super) fn requirement_exceeds(requirement: &str, target: &Version) -> bool {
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
