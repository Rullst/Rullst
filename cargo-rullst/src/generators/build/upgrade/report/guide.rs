//! The sections of the v13 migration guide a plan links: the checklist for
//! the project's version, then the 13.0 to 13.1 one when the target is 13.1
//! or later, or the table of changes from 12.1.0.

use super::super::rules::{self, RuleSelection};
use semver::Version;

/// The published v13 migration guide.
pub(in super::super) const GUIDE: &str = "https://rullst.github.io/Rullst/book/migration-v13.html";
/// Its checklist for 13.0.0-alpha.2 applications.
pub(in super::super) const ALPHA2_CHECKLIST: &str = "upgrading-an-alpha2-application-to-alpha3";
/// Its checklist for 13.0.0-alpha.3 applications.
pub(in super::super) const ALPHA3_CHECKLIST: &str = "upgrading-an-alpha3-application-to-alpha4";
/// Its checklist for 13.0.0-alpha.4 applications.
pub(in super::super) const ALPHA4_CHECKLIST: &str = "upgrading-an-alpha4-application-to-alpha5";
/// Its checklist for 13.0.0-alpha.5 applications, which also explains the
/// alpha.6 changes that later rules locate.
pub(in super::super) const ALPHA5_CHECKLIST: &str = "upgrading-an-alpha5-application-to-alpha6";
/// Its checklist for 13.0.0-alpha.6 applications, the changes of
/// 13.0.0-rc.1.
pub(in super::super) const ALPHA6_CHECKLIST: &str = "upgrading-an-alpha6-application-to-rc1";
/// Its checklist for 13.0.0-rc.1 applications, the changes of 13.0.0-rc.2.
pub(in super::super) const RC1_CHECKLIST: &str = "upgrading-an-rc1-application-to-rc2";
/// Its checklist for 13.0.0-rc.2 and later release candidates, the changes
/// of 13.0.0.
pub(in super::super) const RC2_CHECKLIST: &str = "upgrading-an-rc2-application-to-1300";
/// Its checklist for 13.0 applications (and 13.1 prereleases), the changes
/// of 13.1.
pub(in super::super) const V13_1_CHECKLIST: &str = "upgrading-a-130-application-to-131";

/// The checklist for an application on the 13.0 prerelease `current`, if
/// the guide has one: alpha.2 to alpha.6 and rc.1 have their own, a later
/// release candidate gets the rc.2 one, and a later alpha or a beta the
/// alpha.6 one. alpha.1 has none.
fn prerelease_checklist(current: &Version) -> Option<&'static str> {
    let pre = current.pre.as_str();
    match pre.strip_prefix("alpha.").map(str::parse::<u64>) {
        Some(Ok(2)) => Some(ALPHA2_CHECKLIST),
        Some(Ok(3)) => Some(ALPHA3_CHECKLIST),
        Some(Ok(4)) => Some(ALPHA4_CHECKLIST),
        Some(Ok(5)) => Some(ALPHA5_CHECKLIST),
        Some(Ok(number)) if number >= 6 => Some(ALPHA6_CHECKLIST),
        Some(_) => None,
        None if pre.starts_with("alpha") => None,
        None => match pre.strip_prefix("rc.").map(str::parse::<u64>) {
            Some(Ok(1)) => Some(RC1_CHECKLIST),
            Some(Ok(number)) if number >= 2 => Some(RC2_CHECKLIST),
            _ => Some(ALPHA6_CHECKLIST),
        },
    }
}

/// The checklists, in order, for an application on `current` upgrading to
/// `target`: a 13.0 prerelease gets its own (none for alpha.1, which needs the
/// table), and a 13.0 prerelease or release, or a 13.1 prerelease, also gets
/// the 13.0 to 13.1 one when `target` is 13.1 or later. Other versions get
/// none.
fn checklists(current: &Version, target: &Version) -> Vec<&'static str> {
    let first = match (
        current.major,
        current.minor,
        current.patch,
        current.pre.is_empty(),
    ) {
        (13, 0, 0, false) => match prerelease_checklist(current) {
            Some(checklist) => Some(checklist),
            None => return Vec::new(),
        },
        (13, 0, _, true) | (13, 1, 0, false) => None,
        _ => return Vec::new(),
    };
    let mut found: Vec<&'static str> = first.into_iter().collect();
    if target.major == 13 && target.minor >= 1 {
        found.push(V13_1_CHECKLIST);
    }
    found
}

/// The parts of the guide the plan links, in reading order: the checklists
/// for the project's version (or the `--from` version) and `target`, or, for
/// a v12 project, alpha.1, an unknown version, a version without a checklist
/// or `--all-rules`, only the table of changes from 12.1.0 that holds every
/// finding's row.
pub(in super::super) fn guide_urls(selection: &RuleSelection, target: &Version) -> Vec<String> {
    let found = selection
        .baseline()
        .filter(|_| !selection.all_rules)
        .map(|baseline| checklists(baseline, target))
        .unwrap_or_default();
    if found.is_empty() {
        return vec![rules::MIGRATION_GUIDE_URL.to_string()];
    }
    found
        .into_iter()
        .map(|anchor| format!("{GUIDE}#{anchor}"))
        .collect()
}
