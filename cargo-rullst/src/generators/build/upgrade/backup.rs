use super::manifest::ManifestUpgradePlan;
use std::path::{Path, PathBuf};
use walkdir::{DirEntry, WalkDir};

#[path = "backup/owner.rs"]
mod owner;
#[path = "backup/restore.rs"]
mod restore;
#[cfg(test)]
#[path = "backup/target_dir_tests.rs"]
mod target_dir_tests;

#[derive(Debug)]
pub(super) struct UpgradeBackup {
    project_root: PathBuf,
    root: PathBuf,
    report_path: PathBuf,
}

/// The directory, under Cargo's target directory, that holds the backups.
const UPGRADES: &str = "rullst-upgrades";

/// The Cargo target directory of the project at `root`: `cargo metadata`'s
/// `target_directory`, which follows `CARGO_TARGET_DIR` and
/// `build.target-dir`; when Cargo cannot say (a manifest a failed upgrade
/// left broken), `CARGO_TARGET_DIR` or `<root>/target`.
pub(super) fn cargo_target_dir(root: &Path) -> PathBuf {
    std::process::Command::new("cargo")
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .stderr(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| target_directory(&output.stdout))
        .unwrap_or_else(|| fallback_target_dir(root, std::env::var_os("CARGO_TARGET_DIR")))
}

/// `configured` (`CARGO_TARGET_DIR`, relative to `root`) unless empty, else
/// `<root>/target`.
fn fallback_target_dir(root: &Path, configured: Option<std::ffi::OsString>) -> PathBuf {
    configured
        .filter(|configured| !configured.is_empty())
        .map_or_else(|| root.join("target"), |configured| root.join(configured))
}

/// The absolute `target_directory` of a `cargo metadata` document.
fn target_directory(metadata: &[u8]) -> Option<PathBuf> {
    let document: serde_json::Value = serde_json::from_slice(metadata).ok()?;
    let directory = PathBuf::from(document.get("target_directory")?.as_str()?);
    directory.is_absolute().then_some(directory)
}

/// The directory that holds the backups for `target_dir`, created if
/// missing, and checked to contain no symlink: from the project root when
/// the target directory is inside the project, else from the target
/// directory itself, where it must also be private to the current user.
fn upgrades_directory(
    project_root: &Path,
    target_dir: &Path,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if let Ok(inside) = target_dir.strip_prefix(project_root) {
        let relative = inside.join(UPGRADES);
        restore::validate_directory_creation(project_root, &relative)?;
        return Ok(project_root.join(relative));
    }
    std::fs::create_dir_all(target_dir)?;
    let target_dir = target_dir.canonicalize()?;
    restore::validate_directory_creation(&target_dir, Path::new(UPGRADES))?;
    let upgrades = target_dir.join(UPGRADES);
    owner::create_private(&upgrades)?;
    restore::validate_directory_creation(&target_dir, Path::new(UPGRADES))?;
    owner::check_private(&upgrades)?;
    Ok(upgrades)
}

impl UpgradeBackup {
    #[cfg(test)]
    pub(super) fn create(
        project_root: &Path,
        plans: &[ManifestUpgradePlan],
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let target_dir = project_root.canonicalize()?.join("target");
        Self::create_in(project_root, &target_dir, plans, &[])
    }

    /// Snapshots the manifests of `plans`, `Cargo.lock`, the packages' Rust
    /// sources and `extra` files of the project into a new directory under
    /// `<target_dir>/rullst-upgrades`.
    pub(super) fn create_in(
        project_root: &Path,
        target_dir: &Path,
        plans: &[ManifestUpgradePlan],
        extra: &[PathBuf],
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let project_root = project_root.canonicalize()?;
        let run_id = format!(
            "{}-{:016x}",
            crate::clock::compact_utc(crate::clock::now()?),
            rand::random::<u64>()
        );
        let root = upgrades_directory(&project_root, target_dir)?.join(run_id);
        let files_root = root.join("files");
        let mut builder = std::fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(&files_root)?;

        let mut originals = plans
            .iter()
            .map(|plan| {
                let relative = restore::project_relative_path(&project_root, &plan.path)?;
                restore::validate_relative_restore_path(&relative)?;
                restore::validate_file(&project_root, &relative)?;
                Ok(project_root.join(relative))
            })
            .collect::<Result<Vec<_>, restore::RestoreError>>()?;
        let package_roots = originals
            .iter()
            .zip(plans)
            .filter(|(_, plan)| plan.is_package)
            .filter_map(|(path, _)| path.parent().map(Path::to_path_buf))
            .collect::<Vec<_>>();
        originals.push(project_root.join("Cargo.lock"));
        for path in extra {
            let relative = restore::project_relative_path(&project_root, path)?;
            restore::validate_relative_restore_path(&relative)?;
            originals.push(project_root.join(relative));
        }
        for package_root in package_roots {
            originals.extend(rust_sources(&package_root)?);
        }
        originals.sort();
        originals.dedup();
        if originals.len() > restore::MAX_ENTRIES {
            return Err("upgrade snapshot exceeds the file count limit".into());
        }

        let mut index = String::new();
        let mut total_bytes = 0u64;
        for original in originals {
            let relative = original.strip_prefix(&project_root)?;
            restore::validate_relative_restore_path(relative)?;
            let metadata = restore::validate_file(&project_root, relative)?;
            if let Some(metadata) = metadata {
                total_bytes = total_bytes
                    .checked_add(metadata.len())
                    .ok_or("upgrade snapshot size overflow")?;
                if metadata.len() > restore::MAX_FILE_BYTES
                    || total_bytes > restore::MAX_TOTAL_BYTES
                {
                    return Err("upgrade snapshot exceeds 64 MiB/file or 512 MiB/backup".into());
                }
                let snapshot = files_root.join(relative);
                if let Some(parent) = snapshot.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                std::fs::copy(&original, &snapshot)?;
                index.push_str(&format!("present\t{}\n", relative.display()));
            } else {
                if relative != Path::new("Cargo.lock") {
                    return Err(
                        "only the root Cargo.lock may be absent from an upgrade snapshot".into(),
                    );
                }
                index.push_str(&format!("absent\t{}\n", relative.display()));
            }
            if index.len() as u64 > restore::MAX_INDEX_BYTES {
                return Err("upgrade snapshot index exceeds 8 MiB".into());
            }
        }
        std::fs::write(root.join("index.tsv"), index)?;
        owner::record(&root, &project_root)?;
        let report_path = root.join("report.md");

        Ok(Self {
            project_root,
            root,
            report_path,
        })
    }

    pub(super) fn restore(&self) -> Result<(), Box<dyn std::error::Error>> {
        let parent = self.root.parent().and_then(Path::parent);
        restore::restore_from_in(&self.project_root, parent, &self.root)?;
        Ok(())
    }

    #[cfg(test)]
    pub(super) fn restore_from(
        project_root: &Path,
        requested: &Path,
    ) -> Result<PathBuf, Box<dyn std::error::Error>> {
        Ok(restore::restore_from(project_root, requested)?)
    }

    /// Restores the backup at `requested`, which must be inside
    /// `<project>/target/rullst-upgrades` or `<target_dir>/rullst-upgrades`.
    pub(super) fn restore_from_in(
        project_root: &Path,
        target_dir: &Path,
        requested: &Path,
    ) -> Result<PathBuf, Box<dyn std::error::Error>> {
        Ok(restore::restore_from_in(
            project_root,
            Some(target_dir),
            requested,
        )?)
    }

    pub(super) fn write_reports(
        &self,
        markdown: &str,
        json: &str,
    ) -> Result<PathBuf, Box<dyn std::error::Error>> {
        std::fs::write(&self.report_path, markdown)?;
        std::fs::write(self.root.join("report.json"), json)?;
        Ok(self.report_path.clone())
    }

    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    pub(super) fn report_path(&self) -> &Path {
        &self.report_path
    }
}

fn rust_sources(project_root: &Path) -> Result<Vec<PathBuf>, Box<dyn std::error::Error>> {
    let mut sources = Vec::new();
    for entry in WalkDir::new(project_root)
        .follow_links(false)
        .into_iter()
        .filter_entry(included_entry)
    {
        let entry = entry?;
        let is_rust = entry.path().extension().and_then(|value| value.to_str()) == Some("rs");
        if is_rust && entry.file_type().is_symlink() {
            return Err(format!(
                "refusing to upgrade a workspace with symlinked Rust source {}",
                crate::term::display_path(entry.path())
            )
            .into());
        }
        if is_rust && entry.file_type().is_file() {
            sources.push(entry.into_path());
        }
    }
    Ok(sources)
}

fn included_entry(entry: &DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return true;
    }
    !entry.path().join("Cargo.toml").is_file()
        && !matches!(
            entry.file_name().to_str(),
            Some(".git" | ".rullst" | "node_modules" | "target" | "vendor")
        )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn snapshot_accepts_a_project_root_alias_but_rejects_a_linked_manifest() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path().join("actual");
        let alias = directory.path().join("alias");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("Cargo.toml"), "original").unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        std::os::unix::fs::symlink(&root, &alias).unwrap();
        let plans = vec![ManifestUpgradePlan {
            path: alias.join("Cargo.toml"),
            original: String::new(),
            updated: String::new(),
            is_package: true,
            matched: 1,
            source_majors: Default::default(),
            source_versions: Vec::new(),
            changes: Vec::new(),
            warnings: Vec::new(),
        }];
        let backup = UpgradeBackup::create(&alias, &plans).unwrap();
        std::fs::write(root.join("Cargo.toml"), "changed").unwrap();
        backup.restore().unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("Cargo.toml")).unwrap(),
            "original"
        );
        std::fs::rename(root.join("Cargo.toml"), root.join("other.toml")).unwrap();
        std::os::unix::fs::symlink("other.toml", root.join("Cargo.toml")).unwrap();
        assert!(UpgradeBackup::create(&alias, &plans).is_err());
    }

    #[test]
    fn restores_existing_files_and_removes_a_created_lockfile() {
        let root =
            std::env::temp_dir().join(format!("rullst-upgrade-backup-{}", rand::random::<u64>()));
        std::fs::create_dir_all(root.join("src")).unwrap();
        let manifest_path = root.join("Cargo.toml");
        std::fs::write(&manifest_path, "[dependencies]\nrullst = \"5\"\n").unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        let plans = vec![ManifestUpgradePlan {
            path: manifest_path.clone(),
            original: String::new(),
            updated: String::new(),
            is_package: true,
            matched: 1,
            source_majors: std::collections::BTreeSet::new(),
            source_versions: Vec::new(),
            changes: Vec::new(),
            warnings: Vec::new(),
        }];

        let backup = UpgradeBackup::create(&root, &plans).unwrap();
        std::fs::write(&manifest_path, "changed").unwrap();
        std::fs::write(root.join("src/main.rs"), "changed").unwrap();
        std::fs::write(root.join("Cargo.lock"), "created").unwrap();
        backup.restore().unwrap();

        assert_eq!(
            std::fs::read_to_string(manifest_path).unwrap(),
            "[dependencies]\nrullst = \"5\"\n"
        );
        assert_eq!(
            std::fs::read_to_string(root.join("src/main.rs")).unwrap(),
            "fn main() {}\n"
        );
        assert!(!root.join("Cargo.lock").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn persisted_backup_can_be_restored_but_cannot_escape_the_project() {
        let root = std::env::temp_dir().join(format!(
            "rullst-upgrade-persisted-backup-{}",
            rand::random::<u64>()
        ));
        std::fs::create_dir_all(root.join("src")).unwrap();
        let manifest_path = root.join("Cargo.toml");
        std::fs::write(&manifest_path, "[dependencies]\nrullst = \"5\"\n").unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        let plans = vec![ManifestUpgradePlan {
            path: manifest_path.clone(),
            original: String::new(),
            updated: String::new(),
            is_package: true,
            matched: 1,
            source_majors: std::collections::BTreeSet::new(),
            source_versions: Vec::new(),
            changes: Vec::new(),
            warnings: Vec::new(),
        }];
        let backup = UpgradeBackup::create(&root, &plans).unwrap();
        let backup_root = backup.root().to_path_buf();
        std::fs::write(&manifest_path, "changed").unwrap();

        UpgradeBackup::restore_from(&root, &backup_root).unwrap();
        assert_eq!(
            std::fs::read_to_string(&manifest_path).unwrap(),
            "[dependencies]\nrullst = \"5\"\n"
        );
        assert!(UpgradeBackup::restore_from(&root, root.parent().unwrap()).is_err());
        std::fs::write(backup_root.join("index.tsv"), "present\t../Cargo.toml\n").unwrap();
        assert!(UpgradeBackup::restore_from(&root, &backup_root).is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    fn package_plan(manifest: PathBuf) -> Vec<ManifestUpgradePlan> {
        vec![ManifestUpgradePlan {
            path: manifest,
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

    fn package(root: &Path) -> Vec<ManifestUpgradePlan> {
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("Cargo.toml"), "[package]\n").unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
        package_plan(root.join("Cargo.toml"))
    }

    /// The snapshot holds the package's own sources: not a nested package's,
    /// nor those under build output, VCS, tool or vendored directories.
    #[test]
    fn the_snapshot_skips_nested_packages_and_tool_directories() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let plans = package(root);
        std::fs::create_dir_all(root.join("nested/src")).unwrap();
        std::fs::write(root.join("nested/Cargo.toml"), "[package]\n").unwrap();
        std::fs::write(root.join("nested/src/lib.rs"), "").unwrap();
        for skipped in [".git", ".rullst", "node_modules", "target", "vendor"] {
            std::fs::create_dir_all(root.join(skipped).join("src")).unwrap();
            std::fs::write(root.join(skipped).join("src/lib.rs"), "").unwrap();
        }
        std::fs::create_dir_all(root.join("src/models")).unwrap();
        std::fs::write(root.join("src/models/user.rs"), "").unwrap();
        std::fs::write(root.join("src/notes.txt"), "").unwrap();

        let backup = UpgradeBackup::create(root, &plans).unwrap();
        // The index spells paths with the platform's separator.
        let main = Path::new("src").join("main.rs");
        let user = Path::new("src").join("models").join("user.rs");
        assert_eq!(
            std::fs::read_to_string(backup.root().join("index.tsv")).unwrap(),
            format!(
                "absent\tCargo.lock\npresent\tCargo.toml\npresent\t{}\npresent\t{}\n",
                main.display(),
                user.display()
            )
        );
    }

    /// Only a symlinked Rust source stops the snapshot; Unix-only because
    /// creating a symlink on Windows needs a privilege the runners lack.
    #[cfg(unix)]
    #[test]
    fn a_symlink_that_is_not_rust_source_is_left_alone() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let plans = package(root);
        std::os::unix::fs::symlink("main.rs", root.join("src/main.txt")).unwrap();
        UpgradeBackup::create(root, &plans).unwrap();
        std::os::unix::fs::symlink("main.rs", root.join("src/alias.rs")).unwrap();
        let error = UpgradeBackup::create(root, &plans).unwrap_err().to_string();
        assert!(
            error.starts_with("refusing to upgrade a workspace with symlinked Rust source "),
            "{error}"
        );
    }

    #[test]
    fn reports_are_written_next_to_the_snapshot() {
        let directory = tempfile::tempdir().unwrap();
        let backup = UpgradeBackup::create(directory.path(), &package(directory.path())).unwrap();
        let report = backup.write_reports("# Upgrade\n", "{}").unwrap();
        assert_eq!(report, backup.root().join("report.md"));
        assert_eq!(report, backup.report_path());
        assert_eq!(std::fs::read_to_string(&report).unwrap(), "# Upgrade\n");
        assert_eq!(
            std::fs::read_to_string(backup.root().join("report.json")).unwrap(),
            "{}"
        );
    }

    /// A source of exactly 64 MiB is saved; one byte more is refused before
    /// anything is copied.
    #[test]
    fn a_source_file_may_hold_at_most_64_mib() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let plans = package(root);
        let source = std::fs::File::options()
            .write(true)
            .open(root.join("src/main.rs"))
            .unwrap();
        source.set_len(restore::MAX_FILE_BYTES).unwrap();
        let backup = UpgradeBackup::create(root, &plans).unwrap();
        assert_eq!(
            std::fs::metadata(backup.root().join("files/src/main.rs"))
                .unwrap()
                .len(),
            restore::MAX_FILE_BYTES
        );
        std::fs::remove_dir_all(root.join("target")).unwrap();
        source.set_len(restore::MAX_FILE_BYTES + 1).unwrap();
        let error = UpgradeBackup::create(root, &plans).unwrap_err().to_string();
        assert_eq!(
            error,
            "upgrade snapshot exceeds 64 MiB/file or 512 MiB/backup"
        );
    }
}
