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

/// Two projects sharing one target directory: each backup restores only
/// into the project it was made for.
#[test]
fn a_shared_target_directory_restores_a_backup_only_into_its_project() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let a = first.path().canonicalize().unwrap();
    let b = second.path().canonicalize().unwrap();
    let target_dir = shared.path().join("target");
    package(&a);
    let plans = package(&b);
    std::fs::write(b.join("Cargo.toml"), "[package]\nname = \"b\"\n").unwrap();
    let backup = UpgradeBackup::create_in(&b, &target_dir, &plans, &[]).unwrap();
    assert_eq!(
        std::fs::read(backup.root().join("project")).unwrap(),
        owner_bytes(&b)
    );

    let error = UpgradeBackup::restore_from_in(&a, &target_dir, backup.root())
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "invalid upgrade backup: backup was made for another project"
    );
    assert_eq!(
        std::fs::read_to_string(a.join("Cargo.toml")).unwrap(),
        "[package]\n"
    );
    assert!(!a.join("Cargo.lock").exists() && !b.join("Cargo.lock").exists());
    std::fs::write(b.join("Cargo.toml"), "changed").unwrap();
    UpgradeBackup::restore_from_in(&b, &target_dir, backup.root()).unwrap();
    assert_eq!(
        std::fs::read_to_string(b.join("Cargo.toml")).unwrap(),
        "[package]\nname = \"b\"\n"
    );

    // A backup that records no project is refused outside the project.
    std::fs::remove_file(backup.root().join("project")).unwrap();
    let error = UpgradeBackup::restore_from_in(&b, &target_dir, backup.root())
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "invalid upgrade backup: backup records no project; only a backup in this project's target/rullst-upgrades may omit it"
    );
}

/// A backup another project wrote into this project's `target` (its
/// `CARGO_TARGET_DIR`) is refused; one of this project that records no
/// project, as earlier releases wrote them, still restores.
#[test]
fn the_project_target_directory_checks_the_recorded_project() {
    let first = tempfile::tempdir().unwrap();
    let second = tempfile::tempdir().unwrap();
    let a = first.path().canonicalize().unwrap();
    let b = second.path().canonicalize().unwrap();
    let own = package(&a);
    let plans = package(&b);
    let foreign = UpgradeBackup::create_in(&b, &a.join("target"), &plans, &[]).unwrap();
    assert!(foreign.root().starts_with(a.join("target/rullst-upgrades")));
    let error = UpgradeBackup::restore_from_in(&a, &a.join("target"), foreign.root())
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "invalid upgrade backup: backup was made for another project"
    );

    let legacy = UpgradeBackup::create(&a, &own).unwrap();
    std::fs::remove_file(legacy.root().join("project")).unwrap();
    std::fs::write(a.join("Cargo.toml"), "changed").unwrap();
    UpgradeBackup::restore_from_in(&a, &a.join("target"), legacy.root()).unwrap();
    assert_eq!(
        std::fs::read_to_string(a.join("Cargo.toml")).unwrap(),
        "[package]\n"
    );
}

/// The project record is read up to 64 KiB.
#[test]
fn a_project_record_holds_at_most_64_kib() {
    let project = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let plans = package(&root);
    let target_dir = shared.path().join("target");
    let backup = UpgradeBackup::create_in(&root, &target_dir, &plans, &[]).unwrap();
    let restore = |record: Vec<u8>| {
        std::fs::write(backup.root().join("project"), record).unwrap();
        UpgradeBackup::restore_from_in(&root, &target_dir, backup.root())
            .unwrap_err()
            .to_string()
    };
    assert_eq!(
        restore(vec![b'x'; 64 * 1024]),
        "invalid upgrade backup: backup was made for another project"
    );
    assert_eq!(
        restore(vec![b'x'; 64 * 1024 + 1]),
        "invalid upgrade backup: project record exceeds 64 KiB"
    );
}

fn owner_bytes(path: &Path) -> Vec<u8> {
    path.to_string_lossy().into_owned().into_bytes()
}

/// Outside the project, the upgrades directory is created private and a
/// directory others can write is refused, for a new backup and a restore.
#[cfg(unix)]
#[test]
fn an_outside_upgrades_directory_must_be_private() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    let set = |path: &Path, mode: u32| {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    };
    let project = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let root = project.path().canonicalize().unwrap();
    let plans = package(&root);
    let target_dir = shared.path().join("target");
    let backup = UpgradeBackup::create_in(&root, &target_dir, &plans, &[]).unwrap();
    let upgrades = backup.root().parent().unwrap().to_path_buf();
    assert_eq!(mode(&upgrades), 0o700);
    assert_eq!(mode(backup.root()), 0o700);
    let refused = "invalid upgrade backup: an upgrades directory outside the project must belong to the current user and not be writable by group or others";

    for (directory, writable) in [(backup.root(), 0o720), (upgrades.as_path(), 0o702)] {
        set(directory, writable);
        let error = UpgradeBackup::restore_from_in(&root, &target_dir, backup.root())
            .unwrap_err()
            .to_string();
        assert_eq!(error, refused);
        set(directory, 0o700);
    }
    set(&upgrades, 0o755);
    UpgradeBackup::restore_from_in(&root, &target_dir, backup.root()).unwrap();
    set(&upgrades, 0o770);
    let error = UpgradeBackup::create_in(&root, &target_dir, &plans, &[])
        .unwrap_err()
        .to_string();
    assert_eq!(error, refused);
}

/// An existing upgrades directory is reused; any other failure to create
/// it is reported.
#[test]
fn creating_the_upgrades_directory_reports_errors_other_than_existing() {
    let directory = tempfile::tempdir().unwrap();
    let upgrades = directory.path().join("rullst-upgrades");
    owner::create_private(&upgrades).unwrap();
    owner::create_private(&upgrades).unwrap();
    assert!(upgrades.is_dir());
    let error =
        owner::create_private(&directory.path().join("missing/rullst-upgrades")).unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
}
