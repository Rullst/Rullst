//! #1022: backups go under Cargo's target directory, wherever it is.

use super::*;

fn package(root: &Path) -> Vec<ManifestUpgradePlan> {
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("Cargo.toml"), "[package]\n").unwrap();
    std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
    vec![ManifestUpgradePlan {
        path: root.join("Cargo.toml"),
        original: String::new(),
        updated: String::new(),
        is_package: true,
        matched: 1,
        source_majors: Default::default(),
        source_versions: Vec::new(),
        changes: Vec::new(),
        warnings: Vec::new(),
    }]
}

#[test]
fn cargo_metadata_names_the_target_directory() {
    let absolute = std::env::temp_dir().join("shared-target");
    let document = serde_json::json!({ "target_directory": absolute, "packages": [] });
    assert_eq!(
        target_directory(document.to_string().as_bytes()),
        Some(absolute)
    );
    assert_eq!(
        target_directory(br#"{"target_directory":"relative"}"#),
        None
    );
    assert_eq!(target_directory(br#"{"target_directory":7}"#), None);
    assert_eq!(target_directory(b"{}"), None);
    assert_eq!(target_directory(b"not json"), None);
}

#[test]
fn without_cargo_metadata_the_environment_or_the_project_target_counts() {
    let root = Path::new("/project");
    assert_eq!(fallback_target_dir(root, None), root.join("target"));
    assert_eq!(
        fallback_target_dir(root, Some("".into())),
        root.join("target")
    );
    assert_eq!(
        fallback_target_dir(root, Some("out".into())),
        root.join("out")
    );
    let shared = std::env::temp_dir().join("shared");
    assert_eq!(
        fallback_target_dir(root, Some(shared.clone().into())),
        shared
    );
}

#[test]
fn an_outside_target_directory_holds_the_backup_and_restores_it() {
    let project = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let plans = package(&root);
    std::fs::create_dir_all(root.join(".github/workflows")).unwrap();
    let workflow = root.join(".github/workflows/ci.yml");
    std::fs::write(&workflow, "RULLST_CLI_VERSION: 13.0.0\n").unwrap();
    let target_dir = shared.path().join("target");

    let backup =
        UpgradeBackup::create_in(&root, &target_dir, &plans, std::slice::from_ref(&workflow))
            .unwrap();
    let upgrades = target_dir.canonicalize().unwrap().join("rullst-upgrades");
    assert_eq!(backup.root().parent(), Some(upgrades.as_path()));
    assert!(
        !root.join("target").exists(),
        "nothing written in the project"
    );
    let index = std::fs::read_to_string(backup.root().join("index.tsv")).unwrap();
    let listed = Path::new(".github").join("workflows").join("ci.yml");
    assert!(
        index.contains(&format!("present\t{}\n", listed.display())),
        "{index}"
    );

    std::fs::write(&workflow, "RULLST_CLI_VERSION: 13.1.0\n").unwrap();
    std::fs::write(root.join("Cargo.toml"), "changed").unwrap();
    backup.restore().unwrap();
    assert_eq!(
        std::fs::read_to_string(&workflow).unwrap(),
        "RULLST_CLI_VERSION: 13.0.0\n"
    );
    assert_eq!(
        std::fs::read_to_string(root.join("Cargo.toml")).unwrap(),
        "[package]\n"
    );

    // `--restore` accepts it given the target directory, from an absolute
    // path; without it, only the project's own directory counts.
    std::fs::write(root.join("Cargo.toml"), "changed").unwrap();
    UpgradeBackup::restore_from_in(&root, &target_dir, backup.root()).unwrap();
    assert_eq!(
        std::fs::read_to_string(root.join("Cargo.toml")).unwrap(),
        "[package]\n"
    );
    assert!(UpgradeBackup::restore_from(&root, backup.root()).is_err());
    // The directory itself, or a path beside it, is not a backup.
    let error = UpgradeBackup::restore_from_in(&root, &target_dir, &upgrades)
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "invalid upgrade backup: backup must be inside a run directory of the rullst-upgrades directory"
    );
    assert!(UpgradeBackup::restore_from_in(&root, &target_dir, shared.path()).is_err());
}

#[test]
fn a_target_directory_inside_the_project_is_checked_from_the_project() {
    let project = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let plans = package(&root);
    let backup = UpgradeBackup::create_in(&root, &root.join("out"), &plans, &[]).unwrap();
    assert_eq!(
        backup.root().parent(),
        Some(root.join("out/rullst-upgrades").as_path())
    );
    std::fs::write(root.join("Cargo.toml"), "changed").unwrap();
    let relative = backup.root().strip_prefix(&root).unwrap().to_path_buf();
    UpgradeBackup::restore_from_in(&root, &root.join("out"), &relative).unwrap();
    assert_eq!(
        std::fs::read_to_string(root.join("Cargo.toml")).unwrap(),
        "[package]\n"
    );
    // An extra file must belong to the project.
    let outside = tempfile::NamedTempFile::new().unwrap();
    assert!(
        UpgradeBackup::create_in(
            &root,
            &root.join("out"),
            &plans,
            &[outside.path().to_path_buf()]
        )
        .is_err()
    );
}

#[cfg(unix)]
#[test]
fn a_linked_upgrades_directory_is_refused() {
    let project = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let plans = package(&root);
    let target_dir = shared.path().join("target");
    std::fs::create_dir_all(&target_dir).unwrap();
    std::os::unix::fs::symlink(shared.path(), target_dir.join("rullst-upgrades")).unwrap();
    assert!(UpgradeBackup::create_in(&root, &target_dir, &plans, &[]).is_err());
}

/// The snapshot contract admits the workflows whose pins an upgrade
/// rewrites, and nothing else outside manifests, lockfile and Rust sources.
#[test]
fn only_workflows_join_the_snapshot_contract() {
    for accepted in [
        ".github/workflows/ci.yml",
        ".github/workflows/x.yaml",
        "src/main.rs",
    ] {
        assert!(
            restore::validate_relative_restore_path(Path::new(accepted)).is_ok(),
            "{accepted}"
        );
    }
    for refused in [
        ".github/ci.yml",
        ".github/workflows/run.sh",
        ".github/workflows/nested/ci.yml",
        "workflows/.github/ci.yml",
        "ci.yml",
        ".gitlab/workflows/ci.yml",
    ] {
        assert!(
            restore::validate_relative_restore_path(Path::new(refused)).is_err(),
            "{refused}"
        );
    }
}
