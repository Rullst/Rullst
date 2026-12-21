//! `[app] behavior` opt-in reporting for `cargo rullst upgrade`.

use rullst_core::config::{BehaviorVersion, RullstConfig};
use semver::Version;
use std::path::Path;

const MAX_FILE_BYTES: u64 = 1024 * 1024;

/// Opt-in default changes available when upgrading a project whose
/// `[app] behavior` is behind the target minor release.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BehaviorUpgradeSummary {
    pub(super) current: BehaviorVersion,
    pub(super) latest: BehaviorVersion,
    pub(super) opt_in_changes: Vec<(&'static str, &'static str)>,
}

fn read_behavior_version(root: &Path) -> Option<BehaviorVersion> {
    let path = root.join("Rullst.toml");
    let metadata = match std::fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        // Without `Rullst.toml`, an application runs with the 13.0 defaults;
        // a library crate has no `[app]` to set.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return builds_binary(root).then_some(BehaviorVersion::V13_0);
        }
        Err(_) => return None,
    };
    if !metadata.is_file() || metadata.len() > MAX_FILE_BYTES {
        return None;
    }
    let text = std::fs::read_to_string(&path).ok()?;
    let config = RullstConfig::from_toml(&text).ok()?;
    Some(config.app.behavior)
}

/// Whether the package at `root` builds an executable: `src/main.rs`,
/// `src/bin/` or a `[[bin]]` target.
fn builds_binary(root: &Path) -> bool {
    root.join("src/main.rs").is_file()
        || root.join("src/bin").is_dir()
        || std::fs::read_to_string(root.join("Cargo.toml"))
            .is_ok_and(|manifest| manifest.lines().any(|line| line.trim() == "[[bin]]"))
}

/// Reports opt-in `[app] behavior` changes for a `13.x` target minor when the
/// project's configured behavior version is still earlier.
pub(super) fn summary(root: &Path, target: &Version) -> Option<BehaviorUpgradeSummary> {
    if target.major != 13 || target.minor == 0 {
        return None;
    }
    let current = read_behavior_version(root)?;
    let latest = BehaviorVersion::latest();
    if current >= latest {
        return None;
    }
    Some(BehaviorUpgradeSummary {
        current,
        latest,
        opt_in_changes: OPT_IN_CHANGES.to_vec(),
    })
}

/// What `behavior = "13.1"` changes, as `cargo rullst upgrade` prints it.
const OPT_IN_CHANGES: [(&str, &str); 4] = [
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
        "the Core WAF adds rules in staging and production (inline `<svg`, `onload`/`onerror`/`onfocus`/`onmouseover` with spaces before `=`, numeric character references, a second percent-decoding pass, the content of MySQL `/*! */` comments) that also refuse ordinary content such as an inline SVG icon, `window.onload = init` or an already-encoded URL; run in development first, read the `rullst::security::waf` warnings and list the body fields that take such content in [security] waf_body_exempt_fields, or a route whose whole body does in [security] waf_body_exempt_paths",
    ),
    (
        "13.1",
        "Server::rate_limit decides before the WAF and CSRF: a client over its budget gets 429 before its request is screened, and requests that the WAF, CSRF, lifecycle admission or Traffic Shield refuse now take a token too; a custom RateLimiter::with_key_extractor runs before the WAF step and CSRF, so it no longer sees an extension that a MachineRequestVerifier attached, nor CsrfToken; Server::shield admits just before it, so a request it sheds gets 503 before its head is screened or its body read, and an overloaded server that is also draining answers with Traffic Shield's 503 instead of lifecycle admission's",
    ),
];

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{report, rules::SourceScan};
    use super::*;

    #[test]
    fn behavior_summary_requires_13_1_or_newer_target_and_older_project_config() {
        let root = tempfile::tempdir().unwrap();
        let v13_0 = Version::parse("13.0.0").unwrap();
        let v13_1_rc = Version::parse("13.1.0-rc.1").unwrap();
        let v13_1 = Version::parse("13.1.0").unwrap();

        // A library crate without Rullst.toml has no `[app]` to set (#1011).
        assert_eq!(summary(root.path(), &v13_1_rc), None);
        std::fs::write(
            root.path().join("Cargo.toml"),
            "[lib]\n[[bin]]\nname = \"app\"\n",
        )
        .unwrap();
        assert!(summary(root.path(), &v13_1_rc).is_some());
        std::fs::write(root.path().join("Cargo.toml"), "[lib]\n").unwrap();
        std::fs::create_dir_all(root.path().join("src/bin")).unwrap();
        assert!(summary(root.path(), &v13_1_rc).is_some());
        std::fs::remove_dir(root.path().join("src/bin")).unwrap();
        assert_eq!(summary(root.path(), &v13_1_rc), None);
        std::fs::write(root.path().join("src/main.rs"), "fn main() {}\n").unwrap();

        // An application without Rullst.toml runs with the 13.0 defaults:
        // omitted for 13.0.0, shown for 13.1+.
        assert_eq!(summary(root.path(), &v13_0), None);
        let rc_summary = summary(root.path(), &v13_1_rc).unwrap();
        assert_eq!(rc_summary.current, BehaviorVersion::V13_0);
        assert_eq!(rc_summary.latest, BehaviorVersion::V13_1);

        std::fs::write(
            root.path().join("Rullst.toml"),
            "[app]\nbehavior = \"13.0\"\n",
        )
        .unwrap();
        assert!(summary(root.path(), &v13_1).is_some());

        std::fs::write(
            root.path().join("Rullst.toml"),
            "[app]\nbehavior = \"13.1\"\n",
        )
        .unwrap();
        assert_eq!(summary(root.path(), &v13_1), None);

        std::fs::write(root.path().join("Rullst.toml"), "[app\nbroken").unwrap();
        assert_eq!(summary(root.path(), &v13_1), None);
    }

    #[test]
    fn upgrade_reports_include_opt_in_behavior_only_for_13_1_targets() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(
            root.path().join("Rullst.toml"),
            "[app]\nbehavior = \"13.0\"\n",
        )
        .unwrap();
        let v13_0 = Version::parse("13.0.0").unwrap();
        let v13_1 = Version::parse("13.1.0").unwrap();
        let scan = SourceScan::default();

        let text_13_0 = report::plan_text(root.path(), &v13_0, &[], &scan);
        assert!(!text_13_0.contains("Behavior defaults ([app] behavior):"));
        let json_13_0: serde_json::Value = serde_json::from_str(
            &report::render_json_report(root.path(), &v13_0, &[], &scan).unwrap(),
        )
        .unwrap();
        assert_eq!(json_13_0["behavior_version"], serde_json::Value::Null);

        let text_13_1 = report::plan_text(root.path(), &v13_1, &[], &scan);
        assert!(text_13_1.contains("Behavior defaults ([app] behavior): project uses 13.0; target 13.1.0 offers 13.1 (opt-in)"));
        assert!(text_13_1.contains("RULLST_ENV"));
        // A handler that extracts the owned configuration answers 500 under
        // the opt-in (RSR-CS-04): the line names the type to extract.
        assert!(text_13_1.contains(
            "  - 13.1: Server's security baseline installs only Extension<Arc<SecurityConfig>> instead of cloning SecurityConfig on every request: a handler or middleware that extracts Extension<SecurityConfig> must extract Extension<Arc<SecurityConfig>>, or its route answers 500\n"
        ));
        // The WAF rules of the opt-in refuse ordinary content too.
        assert!(text_13_1.contains(
            "  - 13.1: the Core WAF adds rules in staging and production (inline `<svg`"
        ));
        assert!(text_13_1.contains(
            "list the body fields that take such content in [security] waf_body_exempt_fields, or a route whose whole body does in [security] waf_body_exempt_paths\n"
        ));
        // The server's rate limiter moves ahead of the WAF and CSRF.
        assert!(text_13_1.contains(
            "  - 13.1: Server::rate_limit decides before the WAF and CSRF: a client over its budget gets 429 before its request is screened"
        ));

        let md_13_1 = report::render_report(root.path(), &v13_1, &[], &scan);
        assert!(md_13_1.contains("## Behavior defaults"));
        assert!(md_13_1.contains("behavior = \"13.1\""));

        let json_13_1: serde_json::Value = serde_json::from_str(
            &report::render_json_report(root.path(), &v13_1, &[], &scan).unwrap(),
        )
        .unwrap();
        assert_eq!(json_13_1["behavior_version"]["current"], "13.0");
        assert_eq!(json_13_1["behavior_version"]["latest"], "13.1");
        assert_eq!(
            json_13_1["behavior_version"]["opt_in_changes"][0]["version"],
            "13.1"
        );
        let changes = json_13_1["behavior_version"]["opt_in_changes"]
            .as_array()
            .unwrap();
        assert_eq!(changes.len(), 4);
        assert!(
            changes[2]["summary"]
                .as_str()
                .unwrap()
                .starts_with("the Core WAF adds rules")
        );
    }
}
