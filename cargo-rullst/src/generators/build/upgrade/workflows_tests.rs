//! #1008: the upgrade rewrites `RULLST_CLI_VERSION` pins of the previous
//! version and leaves every other pin for review.

use super::*;

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

#[test]
fn only_an_exact_pin_of_the_previous_version_is_rewritten() {
    let to = "13.1.0-rc.2";
    for (line, expected) in [
        (
            "  RULLST_CLI_VERSION: \"13.0.0\"",
            Some("  RULLST_CLI_VERSION: \"13.1.0-rc.2\""),
        ),
        (
            "  RULLST_CLI_VERSION: '13.0.0' # pinned",
            Some("  RULLST_CLI_VERSION: '13.1.0-rc.2' # pinned"),
        ),
        (
            "  RULLST_CLI_VERSION:13.0.0\n",
            Some("  RULLST_CLI_VERSION:13.1.0-rc.2\n"),
        ),
        (
            "export RULLST_CLI_VERSION=13.0.0",
            Some("export RULLST_CLI_VERSION=13.1.0-rc.2"),
        ),
        ("  RULLST_CLI_VERSION: \"13.0.0-rc.1\"", None),
        ("  RULLST_CLI_VERSION: 13.0.0.1", None),
        ("  RULLST_CLI_VERSION: \"13.0.0", None),
        ("  RULLST_CLI_VERSION: \"=13.0.0\"", None),
        ("  RULLST_CLI_VERSION: ${{ inputs.version }}", None),
        ("  # RULLST_CLI_VERSION: \"13.0.0\"", None),
        ("  OLD_RULLST_CLI_VERSION: \"13.0.0\"", None),
        ("  RULLST_CLI_VERSION \"13.0.0\"", None),
        (
            "  - run: cargo install cargo-rullst --version =13.0.0",
            None,
        ),
    ] {
        assert_eq!(rewrite(line, "13.0.0", to).as_deref(), expected, "{line}");
    }
    // From a release candidate to its stable release.
    let pin = "  RULLST_CLI_VERSION: \"13.1.0-rc.2\"";
    assert_eq!(
        rewrite(pin, "13.1.0-rc.2", "13.1.0").as_deref(),
        Some("  RULLST_CLI_VERSION: \"13.1.0\"")
    );
}

fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    for (relative, text) in files {
        let path = root.path().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    root
}

const FOOTPRINT: &str = "env:\r\n  RULLST_CLI_VERSION: \"13.0.0\"\r\njobs:\r\n  x:\r\n    env:\r\n      RULLST_CLI_VERSION: \"13.0.0\"\r\n      RULLST_CLI_VERSION: \"12.3.0\"\r\n";

#[test]
fn planned_pins_are_rewritten_keeping_the_rest_of_the_file() {
    let root = project(&[
        (".github/workflows/footprint.yml", FOOTPRINT),
        (
            ".github/workflows/security.yaml",
            "env:\n  RULLST_CLI_VERSION: 13.0.0\n",
        ),
        (
            ".github/workflows/notes.txt",
            "RULLST_CLI_VERSION: 13.0.0\n",
        ),
        (
            ".github/workflows/nested/ci.yml",
            "RULLST_CLI_VERSION: 13.0.0\n",
        ),
        ("ci.yml", "RULLST_CLI_VERSION: 13.0.0\n"),
    ]);
    let target = v("13.1.0-rc.2");
    let edits = plan(root.path(), Some(&v("13.0.0")), &target);
    let workflows = root.path().join(".github/workflows");
    assert_eq!(
        edits,
        [
            WorkflowPinEdit {
                path: workflows.join("footprint.yml"),
                line: 2,
                from: "13.0.0".into(),
                to: "13.1.0-rc.2".into(),
            },
            WorkflowPinEdit {
                path: workflows.join("footprint.yml"),
                line: 6,
                from: "13.0.0".into(),
                to: "13.1.0-rc.2".into(),
            },
            WorkflowPinEdit {
                path: workflows.join("security.yaml"),
                line: 2,
                from: "13.0.0".into(),
                to: "13.1.0-rc.2".into(),
            },
        ]
    );
    apply(root.path(), &edits).unwrap();
    assert_eq!(
        std::fs::read_to_string(workflows.join("footprint.yml")).unwrap(),
        FOOTPRINT.replace("\"13.0.0\"", "\"13.1.0-rc.2\"")
    );
    assert_eq!(
        std::fs::read_to_string(workflows.join("security.yaml")).unwrap(),
        "env:\n  RULLST_CLI_VERSION: 13.1.0-rc.2\n"
    );
    // Nothing to do without a previous version, or when it is the target.
    assert_eq!(plan(root.path(), None, &target), []);
    assert_eq!(plan(root.path(), Some(&target), &target), []);
    // A file edited after the plan is refused, and left as it is.
    let stale = plan(root.path(), Some(&target), &v("13.1.0"));
    std::fs::write(
        workflows.join("security.yaml"),
        "env:\n  RULLST_CLI_VERSION: 13.0.9\n",
    )
    .unwrap();
    let error = apply(root.path(), &stale).unwrap_err().to_string();
    assert_eq!(
        error,
        ".github/workflows/security.yaml changed after the upgrade was planned; review it and run the upgrade again"
    );
    std::fs::write(workflows.join("security.yaml"), "env:\n").unwrap();
    assert!(apply(root.path(), &stale[2..]).is_err());
    assert_eq!(
        std::fs::read_to_string(workflows.join("security.yaml")).unwrap(),
        "env:\n"
    );
}

#[cfg(unix)]
#[test]
fn linked_workflows_are_left_alone() {
    let root = project(&[("elsewhere.yml", "RULLST_CLI_VERSION: 13.0.0\n")]);
    std::fs::create_dir_all(root.path().join(".github/workflows")).unwrap();
    std::os::unix::fs::symlink(
        root.path().join("elsewhere.yml"),
        root.path().join(".github/workflows/ci.yml"),
    )
    .unwrap();
    assert_eq!(plan(root.path(), Some(&v("13.0.0")), &v("13.1.0")), []);
}

#[test]
fn only_the_review_findings_of_rewritten_pins_are_dropped() {
    use super::super::rules::{CATALOG, SourceFinding};
    let rule = |code: &str| *CATALOG.iter().find(|rule| rule.code == code).unwrap();
    let ci = PathBuf::from("/p/.github/workflows/ci.yml");
    let other = PathBuf::from("/p/.github/workflows/other.yml");
    let finding = |code: &str, path: &PathBuf, line: usize| SourceFinding {
        rule: rule(code),
        path: path.clone(),
        line,
        note: None,
    };
    let pins = [WorkflowPinEdit {
        path: ci.clone(),
        line: 4,
        from: "13.0.0".into(),
        to: "13.1.0".into(),
    }];
    let mut findings = vec![
        finding("V13-WORKFLOW-CLI-PIN", &ci, 4),
        finding("V13-WORKFLOW-CLI-PIN", &ci, 5),
        finding("V13-WORKFLOW-CLI-PIN", &other, 4),
        finding("V13-CLI-AI-REMOVED", &ci, 4),
    ];
    drop_rewritten(&mut findings, &pins);
    let kept: Vec<(&str, &Path, usize)> = findings
        .iter()
        .map(|finding| (finding.rule.code, finding.path.as_path(), finding.line))
        .collect();
    assert_eq!(
        kept,
        [
            ("V13-WORKFLOW-CLI-PIN", ci.as_path(), 5),
            ("V13-WORKFLOW-CLI-PIN", other.as_path(), 4),
            ("V13-CLI-AI-REMOVED", ci.as_path(), 4),
        ]
    );
}

/// A workflow of up to 1 MiB is read; a larger one is left alone.
#[test]
fn workflows_up_to_one_mebibyte_are_read() {
    let pin = "RULLST_CLI_VERSION: 13.0.0\n";
    let sized = |bytes: usize| format!("{pin}#{}\n", "x".repeat(bytes - pin.len() - 2));
    let root = project(&[
        (".github/workflows/a.yml", &sized(4096)),
        (".github/workflows/b.yml", &sized(1024 * 1024)),
        (".github/workflows/c.yml", &sized(1024 * 1024 + 1)),
    ]);
    let planned: Vec<String> = plan(root.path(), Some(&v("13.0.0")), &v("13.1.0"))
        .into_iter()
        .map(|edit| {
            edit.path
                .file_name()
                .unwrap()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    assert_eq!(planned, ["a.yml", "b.yml"]);
}
