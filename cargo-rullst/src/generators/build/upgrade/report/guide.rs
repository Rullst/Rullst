//! The sections of the v13 migration guide a plan links: the checklist for
//! the project's version, then the ones of every later release up to the
//! target, or the table of changes from 12.1.0.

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

/// The checklists in reading order, each with the release it ends at.
const CHAIN: [(&str, &str); 8] = [
    (ALPHA2_CHECKLIST, "13.0.0-alpha.3"),
    (ALPHA3_CHECKLIST, "13.0.0-alpha.4"),
    (ALPHA4_CHECKLIST, "13.0.0-alpha.5"),
    (ALPHA5_CHECKLIST, "13.0.0-alpha.6"),
    (ALPHA6_CHECKLIST, "13.0.0-rc.1"),
    (RC1_CHECKLIST, "13.0.0-rc.2"),
    (RC2_CHECKLIST, "13.0.0"),
    // The 13.1 prereleases carry the changes of 13.1 too.
    (V13_1_CHECKLIST, "13.1.0-alpha"),
];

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
/// `target`: the project's own one, then each later one whose release `target`
/// has reached. A 13.0 prerelease starts at its own (alpha.1 has none and
/// needs the table), a 13.0 release or a 13.1 prerelease at the 13.0 to 13.1
/// one, which applies only to a 13.1 or later target. Other versions get none.
fn checklists(current: &Version, target: &Version) -> Vec<&'static str> {
    let own = match (
        current.major,
        current.minor,
        current.patch,
        current.pre.is_empty(),
    ) {
        (13, 0, 0, false) => prerelease_checklist(current),
        (13, 0, _, true) | (13, 1, 0, false) => Some(V13_1_CHECKLIST),
        _ => None,
    };
    let reached = |release: &str| {
        target.major == 13 && Version::parse(release).is_ok_and(|release| release <= *target)
    };
    CHAIN
        .iter()
        .skip_while(|(checklist, _)| own != Some(*checklist))
        .filter(|(checklist, release)| {
            // A prerelease's own checklist is linked even for its own version.
            (own == Some(*checklist) && *checklist != V13_1_CHECKLIST) || reached(release)
        })
        .map(|(checklist, _)| *checklist)
        .collect()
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
