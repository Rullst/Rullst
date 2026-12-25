//! `[app] behavior` in the upgrade plan: target and version selection, the
//! packages of a workspace and a `Rullst.toml` that cannot be read.

#![allow(clippy::unwrap_used)]

use super::super::{report, rules::SourceScan};
use super::*;

#[test]
fn behavior_summary_requires_13_1_or_newer_target_and_older_project_config() {
    let root = tempfile::tempdir().unwrap();
    let v13_0 = Version::parse("13.0.0").unwrap();
    let v13_1_rc = Version::parse("13.1.0-rc.1").unwrap();
    let v13_1 = Version::parse("13.1.0").unwrap();

    // A library crate without Rullst.toml has no `[app]` to set (#1011).
    std::fs::create_dir_all(root.path().join("src")).unwrap();
    let source = root.path().join("src/web.rs");
    std::fs::write(&source, "use rullst::Server;\n").unwrap();
    assert_eq!(summary(root.path(), &[], &v13_1_rc), None);
    std::fs::write(
        root.path().join("Cargo.toml"),
        "[lib]\n[[bin]]\nname = \"app\"\n",
    )
    .unwrap();
    assert!(summary(root.path(), &[], &v13_1_rc).is_some());
    std::fs::write(root.path().join("Cargo.toml"), "[lib]\n").unwrap();
    std::fs::create_dir_all(root.path().join("src/bin")).unwrap();
    assert!(summary(root.path(), &[], &v13_1_rc).is_some());
    std::fs::remove_dir(root.path().join("src/bin")).unwrap();
    assert_eq!(summary(root.path(), &[], &v13_1_rc), None);
    std::fs::write(root.path().join("src/main.rs"), "fn main() {}\n").unwrap();

    // Neither has a program that starts no `Server`, such as a generator of
    // static pages.
    std::fs::write(&source, "struct ServerList; // my_Server, Servers\n").unwrap();
    assert_eq!(summary(root.path(), &[], &v13_1_rc), None);
    std::fs::write(&source, "let app = apply_security_baseline(app);\n").unwrap();
    assert!(summary(root.path(), &[], &v13_1_rc).is_some());
    std::fs::write(&source, "use rullst::Server;\n").unwrap();

    // An application without Rullst.toml runs with the 13.0 defaults:
    // omitted for 13.0.0, shown for 13.1+.
    assert_eq!(summary(root.path(), &[], &v13_0), None);
    let rc_summary = summary(root.path(), &[], &v13_1_rc).unwrap();
    assert_eq!(rc_summary.current, Some(BehaviorVersion::V13_0));
    assert!(rc_summary.sources.is_empty());
    assert_eq!(rc_summary.latest, BehaviorVersion::V13_1);

    std::fs::write(
        root.path().join("Rullst.toml"),
        "[app]\nbehavior = \"13.0\"\n",
    )
    .unwrap();
    let behind = summary(root.path(), &[], &v13_1).unwrap();
    assert_eq!(behind.current, Some(BehaviorVersion::V13_0));
    assert_eq!(behind.sources, ["Rullst.toml"]);

    std::fs::write(
        root.path().join("Rullst.toml"),
        "[app]\nbehavior = \"13.1\"\n",
    )
    .unwrap();
    assert_eq!(summary(root.path(), &[], &v13_1), None);

    // A broken file is named instead of silently leaving the section out.
    std::fs::write(root.path().join("Rullst.toml"), "[app\nbroken").unwrap();
    let broken = summary(root.path(), &[], &v13_1).unwrap();
    assert_eq!(broken.current, None);
    assert_eq!(
        broken.unreadable,
        [(
            "Rullst.toml".to_string(),
            "is not a valid Rullst.toml (`cargo rullst doctor` names the error)"
        )]
    );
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
    let json_13_0: serde_json::Value =
        serde_json::from_str(&report::render_json_report(root.path(), &v13_0, &[], &scan).unwrap())
            .unwrap();
    assert_eq!(json_13_0["behavior_version"], serde_json::Value::Null);

    let text_13_1 = report::plan_text(root.path(), &v13_1, &[], &scan);
    assert!(text_13_1.contains(
        "Behavior defaults ([app] behavior): project uses 13.0; target 13.1.0 offers 13.1 (opt-in)"
    ));
    assert!(text_13_1.contains("RULLST_ENV"));
    // A handler that extracts the owned configuration answers 500 under
    // the opt-in: the line names the type to extract.
    assert!(text_13_1.contains(
        "  - 13.1: Server's security baseline installs only Extension<Arc<SecurityConfig>> instead of cloning SecurityConfig on every request: a handler or middleware that extracts Extension<SecurityConfig> must extract Extension<Arc<SecurityConfig>>, or its route answers 500\n"
    ));
    // The WAF rules of the opt-in refuse ordinary content too.
    assert!(
        text_13_1
            .contains("  - 13.1: the Core WAF adds rules in staging and production (inline `<svg`")
    );
    assert!(text_13_1.contains(
        "list the body fields that take such content in [security] waf_body_exempt_fields, or a route whose whole body does in [security] waf_body_exempt_paths\n"
    ));
    // The server's rate limiter moves ahead of the WAF and CSRF.
    assert!(text_13_1.contains(
        "  - 13.1: Server::rate_limit decides before the WAF and CSRF: a client over its budget gets 429 before its request is screened"
    ));

    // The CSRF cookie leaves every response a shared cache may store.
    assert!(text_13_1.contains(
        "  - 13.1: the CSRF middleware no longer sets its rullst_csrf cookie on a response that a shared cache may store"
    ));

    // The ORM reports what PostgreSQL discarded.
    assert!(
        text_13_1.contains(
            "  - 13.1: strict ORM transactions for the pool that Server or Artisan opens"
        )
    );

    let md_13_1 = report::render_report(root.path(), &v13_1, &[], &scan);
    assert!(md_13_1.contains("## Behavior defaults"));
    assert!(md_13_1.contains("behavior = \"13.1\""));

    let json_13_1: serde_json::Value =
        serde_json::from_str(&report::render_json_report(root.path(), &v13_1, &[], &scan).unwrap())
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
    assert_eq!(changes.len(), 6);
    assert!(
        changes[2]["summary"]
            .as_str()
            .unwrap()
            .starts_with("the Core WAF adds rules")
    );
}

/// A package plan of the manifest at `directory/Cargo.toml`.
fn package(directory: &Path, manifest: &str) -> ManifestUpgradePlan {
    std::fs::create_dir_all(directory.join("src")).unwrap();
    std::fs::write(directory.join("Cargo.toml"), manifest).unwrap();
    super::super::manifest::plan_manifest(directory.join("Cargo.toml"), "13.1.0").unwrap()
}

/// A virtual workspace whose application member holds `Rullst.toml`: the
/// section names the member's file, and an application member without one
/// counts as 13.0 only when the project has no `Rullst.toml` at all.
#[test]
fn a_workspace_member_rullst_toml_is_read() {
    let root = tempfile::tempdir().unwrap();
    let target = Version::parse("13.1.0").unwrap();
    std::fs::write(
        root.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\"app\", \"shared\"]\n",
    )
    .unwrap();
    let app = package(
        &root.path().join("app"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n",
    );
    std::fs::write(
        root.path().join("app/src/main.rs"),
        "fn main() { rullst::Server::new(); }\n",
    )
    .unwrap();
    let shared = package(
        &root.path().join("shared"),
        "[package]\nname = \"shared\"\nversion = \"0.1.0\"\n",
    );
    let plans = vec![app, shared];

    // No Rullst.toml anywhere: the application member runs with 13.0.
    let none = summary(root.path(), &plans, &target).unwrap();
    assert_eq!(none.current, Some(BehaviorVersion::V13_0));
    // Without the member plans only the root was read, which builds nothing.
    assert_eq!(summary(root.path(), &[], &target), None);

    std::fs::write(
        root.path().join("app/Rullst.toml"),
        "[app]\nbehavior = \"13.0\"\n",
    )
    .unwrap();
    let member = summary(root.path(), &plans, &target).unwrap();
    assert_eq!(member.sources, ["app/Rullst.toml"]);
    let scan = SourceScan::default();
    let text = report::plan_text(root.path(), &target, &plans, &scan);
    assert!(
        text.contains("Behavior defaults ([app] behavior): project uses 13.0 (app/Rullst.toml); target 13.1.0 offers 13.1 (opt-in)"),
        "{text}"
    );
    let json: serde_json::Value = serde_json::from_str(
        &report::render_json_report(root.path(), &target, &plans, &scan).unwrap(),
    )
    .unwrap();
    assert_eq!(json["behavior_version"]["current"], "13.0");
    assert_eq!(json["behavior_version"]["sources"][0], "app/Rullst.toml");

    // Only the files behind the target are named.
    std::fs::write(
        root.path().join("Rullst.toml"),
        "[app]\nbehavior = \"13.1\"\n",
    )
    .unwrap();
    let mixed = summary(root.path(), &plans, &target).unwrap();
    assert_eq!(mixed.current, Some(BehaviorVersion::V13_0));
    assert_eq!(mixed.sources, ["app/Rullst.toml"]);

    // Opted in: nothing to report.
    std::fs::write(
        root.path().join("app/Rullst.toml"),
        "[app]\nbehavior = \"13.1\"\n",
    )
    .unwrap();
    assert_eq!(summary(root.path(), &plans, &target), None);

    // An unreadable root file leaves the version unknown although an
    // application member has no file of its own.
    std::fs::remove_file(root.path().join("app/Rullst.toml")).unwrap();
    std::fs::write(root.path().join("Rullst.toml"), "[app\nbroken").unwrap();
    let unknown = summary(root.path(), &plans, &target).unwrap();
    assert_eq!(unknown.current, None);
    assert_eq!(unknown.unreadable.len(), 1);
}

/// A `Rullst.toml` that cannot be read gets an explicit line in every
/// format, with the reason, and the opt-in changes stay listed.
#[test]
fn an_unreadable_rullst_toml_is_named() {
    let root = tempfile::tempdir().unwrap();
    let target = Version::parse("13.1.0").unwrap();
    std::fs::write(
        root.path().join("Rullst.toml"),
        "x".repeat(usize::try_from(MAX_FILE_BYTES).unwrap() + 1),
    )
    .unwrap();
    let scan = SourceScan::default();
    let text = report::plan_text(root.path(), &target, &[], &scan);
    assert!(
        text.contains("Behavior defaults ([app] behavior): project uses unknown; could not read Rullst.toml; target 13.1.0 offers 13.1 (opt-in)\n  could not read Rullst.toml: it is larger than 1 MiB; check its `[app] behavior` by hand (https://rullst.github.io/Rullst/book/migration-v13.html#what-app-behavior--131-switches)\n  - 13.1: release builds"),
        "{text}"
    );
    let markdown = report::render_report(root.path(), &target, &[], &scan);
    assert!(
        markdown.contains("- Could not read `Rullst.toml`: it is larger than 1 MiB;"),
        "{markdown}"
    );
    assert!(
        markdown.contains("Project `[app] behavior`: `unknown; could not read Rullst.toml`"),
        "{markdown}"
    );
    let json: serde_json::Value = serde_json::from_str(
        &report::render_json_report(root.path(), &target, &[], &scan).unwrap(),
    )
    .unwrap();
    assert_eq!(json["behavior_version"]["current"], serde_json::Value::Null);
    assert_eq!(
        json["behavior_version"]["unreadable"][0]["reason"],
        "is larger than 1 MiB"
    );

    // A file of exactly the limit is read.
    let mut at_limit = "[app]\nbehavior = \"13.0\"\n#".to_string();
    at_limit.push_str(&"x".repeat(usize::try_from(MAX_FILE_BYTES).unwrap() - at_limit.len()));
    std::fs::write(root.path().join("Rullst.toml"), &at_limit).unwrap();
    let read = summary(root.path(), &[], &target).unwrap();
    assert_eq!(read.current, Some(BehaviorVersion::V13_0));
    assert!(read.unreadable.is_empty());

    // A directory in its place is not a regular file.
    std::fs::remove_file(root.path().join("Rullst.toml")).unwrap();
    std::fs::create_dir(root.path().join("Rullst.toml")).unwrap();
    let directory = summary(root.path(), &[], &target).unwrap();
    assert_eq!(
        directory.unreadable[0].1,
        "is not a regular file (a symbolic link is not followed)"
    );

    // One readable file behind the target and one unreadable: both shown.
    std::fs::remove_dir(root.path().join("Rullst.toml")).unwrap();
    std::fs::write(
        root.path().join("Rullst.toml"),
        "[app]\nbehavior = \"13.0\"\n",
    )
    .unwrap();
    let member = package(
        &root.path().join("worker"),
        "[package]\nname = \"worker\"\nversion = \"0.1.0\"\n",
    );
    std::fs::write(root.path().join("worker/Rullst.toml"), [0xff, 0xfe]).unwrap();
    let both = summary(root.path(), std::slice::from_ref(&member), &target).unwrap();
    assert_eq!(both.current, Some(BehaviorVersion::V13_0));
    assert_eq!(
        both.unreadable,
        [(
            "worker/Rullst.toml".to_string(),
            "could not be read as UTF-8 text"
        )]
    );
    assert_eq!(
        both.text_lines(&target)[0],
        "Behavior defaults ([app] behavior): project uses 13.0 (Rullst.toml); could not read worker/Rullst.toml; target 13.1.0 offers 13.1 (opt-in)"
    );

    // A readable file already at 13.1 next to an unreadable one: the version
    // names the file it comes from, not the whole project.
    std::fs::write(
        root.path().join("Rullst.toml"),
        "[app]\nbehavior = \"13.1\"\n",
    )
    .unwrap();
    let opted = summary(root.path(), &[member], &target).unwrap();
    assert_eq!(opted.current, Some(BehaviorVersion::V13_1));
    assert_eq!(opted.sources, ["Rullst.toml"]);
    assert_eq!(
        opted.text_lines(&target)[0],
        "Behavior defaults ([app] behavior): project uses 13.1 (Rullst.toml); could not read worker/Rullst.toml; target 13.1.0 offers 13.1 (opt-in)"
    );
    assert_eq!(opted.json()["sources"][0], "Rullst.toml");
}
