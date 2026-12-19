use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "upgrade_cli/rule_selection.rs"]
mod rule_selection;

struct Fixture {
    root: PathBuf,
}

impl Fixture {
    fn new(name: &str, dependency_requirement: &str, fake_version: &str, source: &str) -> Self {
        let root = std::env::temp_dir().join(format!(
            "rullst-upgrade-cli-{name}-{}",
            rand::random::<u64>()
        ));
        let app = root.join("app");
        let framework = root.join("framework");
        std::fs::create_dir_all(app.join("src")).expect("app directory");
        std::fs::create_dir_all(framework.join("src")).expect("framework directory");
        std::fs::write(
            framework.join("Cargo.toml"),
            format!(
                "[package]\nname = \"rullst\"\nversion = \"{fake_version}\"\nedition = \"2024\"\n"
            ),
        )
        .expect("framework manifest");
        std::fs::write(framework.join("src/lib.rs"), "pub fn marker() {}\n")
            .expect("framework source");
        std::fs::write(
            app.join("Cargo.toml"),
            format!(
                "[package]\nname = \"upgrade-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrullst = {{ version = \"{dependency_requirement}\", path = \"../framework\", default-features = false }}\n"
            ),
        )
        .expect("app manifest");
        std::fs::write(app.join("src/main.rs"), source).expect("app source");
        Self { root }
    }

    fn app(&self) -> PathBuf {
        self.root.join("app")
    }

    fn run(&self, arguments: &[&str]) -> Output {
        self.run_at(&self.app(), arguments)
    }

    fn run_at(&self, directory: &Path, arguments: &[&str]) -> Output {
        self.command(directory, arguments)
            .output()
            .expect("upgrade command")
    }

    /// The command in `directory`, with the fixture's own `target/` (the
    /// test runner's `CARGO_TARGET_DIR` is not inherited).
    fn command(&self, directory: &Path, arguments: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_cargo-rullst"));
        command
            .args(arguments)
            .current_dir(directory)
            .env("RULLST_DISABLE_UPDATE_CHECK", "1")
            .env("CARGO_NET_OFFLINE", "true")
            .env_remove("CARGO_TARGET_DIR")
            .env_remove("CARGO_BUILD_TARGET_DIR");
        command
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn output_text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn contains_report(backup_root: &Path) -> bool {
    std::fs::read_dir(backup_root)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .any(|entry| {
            entry.path().join("report.md").is_file() && entry.path().join("report.json").is_file()
        })
}

fn first_backup(backup_root: &Path) -> PathBuf {
    std::fs::read_dir(backup_root)
        .expect("backup root")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|path| path.join("report.md").is_file())
        .expect("upgrade backup")
}

#[test]
fn an_older_target_never_downgrades_requirements_or_the_lockfile() {
    // The old command pinned both projects to the older CLI version, and
    // `cargo fix` then moved the lockfile down.
    let pinned = Fixture::new("downgrade-pin", "=13.9.0", "13.9.0", "fn main() {}\n");
    let locked = Fixture::new(
        "downgrade-lock",
        env!("CARGO_PKG_VERSION"),
        "13.9.0",
        "fn main() {}\n",
    );
    let lockfile = "version = 4\n\n[[package]]\nname = \"rullst\"\nversion = \"13.9.0\"\n";
    std::fs::write(locked.app().join("Cargo.lock"), lockfile).expect("lockfile");

    for (fixture, current) in [
        (&pinned, "requirement `=13.9.0`"),
        (&locked, "13.9.0 in Cargo.lock"),
    ] {
        let manifest = std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("manifest");
        let output = fixture.run(&["upgrade"]);
        let text = output_text(&output);
        assert!(!output.status.success(), "{text}");
        assert!(text.contains("would downgrade `rullst`"), "{text}");
        assert!(text.contains(current), "{text}");
        assert_eq!(
            std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("manifest"),
            manifest
        );
        assert!(!fixture.app().join("target/rullst-upgrades").exists());
    }
    assert_eq!(
        std::fs::read_to_string(locked.app().join("Cargo.lock")).expect("lockfile"),
        lockfile
    );
}

#[test]
fn dry_run_reports_the_plan_without_writing() {
    let fixture = Fixture::new("dry-run", "12", "12.0.0", "fn main() {}\n");
    let manifest = std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("manifest");

    let output = fixture.run(&["upgrade", "--dry-run"]);

    assert!(output.status.success(), "{}", output_text(&output));
    let text = output_text(&output);
    assert!(text.contains("DRY RUN"));
    assert!(text.contains("Cargo.toml"));
    assert_eq!(
        std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("manifest after"),
        manifest
    );
    assert!(!fixture.app().join("Cargo.lock").exists());
}

#[test]
fn retired_pre_v12_sources_are_rejected_with_guidance() {
    for (name, requirement, version) in [
        ("retired-v5", "5", "5.0.0"),
        ("retired-v6", "6", "6.0.0"),
        ("retired-v11", "11", "11.0.0"),
    ] {
        let fixture = Fixture::new(name, requirement, version, "fn main() {}\n");
        let manifest = std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("manifest");

        let output = fixture.run(&["upgrade", "--dry-run"]);

        let text = output_text(&output);
        assert!(!output.status.success(), "{name}: {text}");
        assert!(
            text.contains(&format!("depends on Rullst v{requirement}")),
            "{name}: {text}"
        );
        assert!(text.contains("--version '^12'"), "{name}: {text}");
        // The binary reports the Display message, not the Debug variant.
        assert!(!text.contains("RetiredSourceMajor"), "{name}: {text}");
        assert_eq!(
            std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("manifest after"),
            manifest
        );
        assert!(!fixture.app().join("Cargo.lock").exists());
    }
}

#[test]
fn json_dry_run_is_versioned_and_machine_readable() {
    let fixture = Fixture::new("json-dry-run", "12", "12.0.0", "fn main() {}\n");

    let output = fixture.run(&["upgrade", "--dry-run", "--json"]);

    assert!(output.status.success(), "{}", output_text(&output));
    let report = serde_json::from_slice::<serde_json::Value>(&output.stdout)
        .expect("stdout must contain only JSON");
    assert_eq!(report["schema_version"], "rullst.upgrade-plan.v1");
    assert_eq!(report["rule_catalog"], "rullst-upgrade-rules-v4");
    assert_eq!(report["production_ready"], false);
    assert_eq!(report["source_findings"], serde_json::json!([]));
    assert_eq!(
        report["finding_counts"],
        serde_json::json!({"must_change": 0, "review": 0, "reviewed": 0})
    );
    assert_eq!(report["unscanned_sources"], serde_json::json!([]));
    // A v12 application is planned with every rule.
    assert_eq!(
        report["rule_selection"],
        serde_json::json!({
            "current_version": "12.0.0",
            "from_version": null,
            "all_rules": false,
            "skipped_rules": 0,
            "hidden_findings": 0,
            "hidden_by_rule": {},
            "target_rules_skipped": false
        })
    );
}

#[test]
fn json_findings_extend_the_v1_schema_with_kind_and_migration_row() {
    let source = "// render_page(&htmx, \"comment\", body)\nfn page(htmx: &Htmx, x: &str) -> String {\n    let _ = html! { <a onclick={x}>\"Go\"</a> };\n    render_page(htmx, \"Home\", String::new())\n}\nfn main() {}\n";
    let fixture = Fixture::new("json-findings", "12", "12.0.0", source);
    std::fs::write(fixture.app().join("src/broken.rs"), "fn broken( {\n").expect("broken source");

    let output = fixture.run(&["upgrade", "--dry-run", "--json"]);

    assert!(output.status.success(), "{}", output_text(&output));
    let report = serde_json::from_slice::<serde_json::Value>(&output.stdout)
        .expect("stdout must contain only JSON");
    assert_eq!(report["schema_version"], "rullst.upgrade-plan.v1");
    assert_eq!(
        report["source_findings"],
        serde_json::json!([
            {
                "path": "src/main.rs",
                "line": 3,
                "code": "V13-HTML-DYNAMIC-EVENT-HANDLER",
                "severity": "BLOCKER",
                "kind": "must-change",
                "introduced_in": "13.0.0-alpha.1",
                "message": "a dynamic value in an `on*`/`hx-on*` attribute of `html!` no longer compiles",
                "migration_row": "`html!` event handlers",
                "migration_url": "https://rullst.github.io/Rullst/book/migration-v13.html#changes-from-the-published-1210-source",
                "note": null
            },
            {
                "path": "src/main.rs",
                "line": 4,
                "code": "V13-RENDER-PAGE-LANGUAGE",
                "severity": "REVIEW",
                "kind": "review",
                "introduced_in": "13.0.0-alpha.1",
                "message": "`render_page` declares `lang=\"pt-BR\"`; English pages should use `render_page_with_lang`",
                "migration_row": "Starter page language",
                "migration_url": "https://rullst.github.io/Rullst/book/migration-v13.html#changes-from-the-published-1210-source",
                "note": null
            }
        ])
    );
    assert_eq!(
        report["finding_counts"],
        serde_json::json!({"must_change": 1, "review": 1, "reviewed": 0})
    );
    assert_eq!(
        report["unscanned_sources"],
        serde_json::json!(["src/broken.rs"])
    );

    let human = output_text(&fixture.run(&["upgrade", "--dry-run"]));
    assert!(human.contains("Source findings (rullst-upgrade-rules-v4): 1 must-change, 1 review"));
    assert!(human.contains("MUST-CHANGE src/main.rs:3 [V13-HTML-DYNAMIC-EVENT-HANDLER]"));
    assert!(human.contains("migration-v13 row: Starter page language"));
    assert!(human.contains("NOT SCANNED src/broken.rs"));
    assert!(human.contains("Migration guide: "));
    assert!(!human.contains("cargo rullst ai"));
}

#[test]
fn virtual_workspace_updates_only_cargo_metadata_members() {
    let root = std::env::temp_dir().join(format!(
        "rullst-upgrade-cli-workspace-{}",
        rand::random::<u64>()
    ));
    for directory in ["app/src", "framework/src", "excluded/src"] {
        std::fs::create_dir_all(root.join(directory)).expect("workspace directory");
    }
    std::fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"app\"]\nexclude = [\"framework\", \"excluded\"]\nresolver = \"3\"\n",
    )
    .expect("workspace manifest");
    std::fs::write(
        root.join("framework/Cargo.toml"),
        "[package]\nname = \"rullst\"\nversion = \"12.0.0\"\nedition = \"2024\"\n",
    )
    .expect("framework manifest");
    std::fs::write(root.join("framework/src/lib.rs"), "pub fn marker() {}\n")
        .expect("framework source");
    std::fs::write(
        root.join("app/Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrullst = { version = \"12\", path = \"../framework\" }\n",
    )
    .expect("app manifest");
    std::fs::write(root.join("app/src/main.rs"), "fn main() {}\n").expect("app source");
    std::fs::write(
        root.join("excluded/Cargo.toml"),
        "[package]\nname = \"excluded\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrullst = \"4\"\n",
    )
    .expect("excluded manifest");
    std::fs::write(root.join("excluded/src/main.rs"), "fn main() {}\n").expect("excluded source");
    let fixture = Fixture { root };

    let output = fixture.run_at(&fixture.root, &["upgrade", "--dry-run"]);

    assert!(output.status.success(), "{}", output_text(&output));
    let text = output_text(&output);
    assert!(text.contains("app/Cargo.toml"));
    assert!(!text.contains("excluded/Cargo.toml"));
    assert!(
        std::fs::read_to_string(fixture.root.join("excluded/Cargo.toml"))
            .expect("excluded manifest after")
            .contains("rullst = \"4\"")
    );
}

/// #1022: the backup follows `CARGO_TARGET_DIR`, and `--restore` finds it.
#[test]
fn the_backup_goes_to_cargos_target_directory() {
    let fixture = Fixture::new(
        "target-dir",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_VERSION"),
        "fn main() {}\n",
    );
    let target_dir = fixture.root.join("shared-target");
    let run = |arguments: &[&str]| {
        fixture
            .command(&fixture.app(), arguments)
            .env("CARGO_TARGET_DIR", &target_dir)
            .output()
            .expect("upgrade command")
    };
    let output = run(&["upgrade"]);
    assert!(output.status.success(), "{}", output_text(&output));
    let upgrades = target_dir.join("rullst-upgrades");
    assert!(
        output_text(&output).contains("Writing the upgrade backup and report under "),
        "{}",
        output_text(&output)
    );
    assert!(contains_report(&upgrades));
    assert!(!fixture.app().join("target").exists());
    let backup = first_backup(&upgrades);
    std::fs::write(fixture.app().join("Cargo.toml"), "corrupted\n").expect("corrupt manifest");
    let restore = run(&[
        "upgrade",
        "--restore",
        backup.to_str().expect("UTF-8 backup path"),
    ]);
    assert!(restore.status.success(), "{}", output_text(&restore));
    assert!(
        std::fs::read_to_string(fixture.app().join("Cargo.toml"))
            .expect("restored manifest")
            .contains("name = \"upgrade-fixture\"")
    );
}

#[test]
fn successful_upgrade_changes_the_manifest_and_keeps_a_review_report() {
    let fixture = Fixture::new(
        "success",
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_PKG_VERSION"),
        "fn main() {}\n",
    );
    let original_manifest =
        std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("manifest before");

    let output = fixture.run(&["upgrade"]);

    assert!(output.status.success(), "{}", output_text(&output));
    // Standard output is a pipe here, so the Cargo gates are announced as
    // plain lines instead of an animated spinner.
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in [
        "Applying compiler-provided migrations...\n",
        "Validating the migrated feature selection...\n",
    ] {
        assert!(stdout.contains(line), "{stdout}");
    }
    assert!(!stdout.contains('\r'), "{stdout:?}");
    assert!(!stdout.contains("\u{1b}[K"), "{stdout:?}");
    let manifest = std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("manifest");
    let expected_version = format!("version = \"={}\"", env!("CARGO_PKG_VERSION"));
    assert!(manifest.contains(&expected_version));
    assert!(fixture.app().join("Cargo.lock").is_file());
    assert!(contains_report(
        &fixture.app().join("target/rullst-upgrades")
    ));

    let backup = first_backup(&fixture.app().join("target/rullst-upgrades"));
    std::fs::write(fixture.app().join("Cargo.toml"), "corrupted\n").expect("corrupt manifest");
    let restore = fixture.run(&[
        "upgrade",
        "--restore",
        backup.to_str().expect("UTF-8 backup path"),
    ]);
    assert!(restore.status.success(), "{}", output_text(&restore));
    assert_eq!(
        std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("restored manifest"),
        original_manifest
    );
    assert!(!fixture.app().join("Cargo.lock").exists());
}

#[test]
fn failed_upgrade_restores_manifest_source_and_absent_lockfile() {
    let fixture = Fixture::new("rollback", "12", "12.0.0", "fn main() {}\n");
    let original_manifest =
        std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("manifest");
    let original_source =
        std::fs::read_to_string(fixture.app().join("src/main.rs")).expect("source");

    let output = fixture.run(&["upgrade"]);

    assert!(!output.status.success(), "upgrade unexpectedly succeeded");
    assert!(output_text(&output).contains("were restored"));
    assert_eq!(
        std::fs::read_to_string(fixture.app().join("Cargo.toml")).expect("manifest after"),
        original_manifest
    );
    assert_eq!(
        std::fs::read_to_string(fixture.app().join("src/main.rs")).expect("source after"),
        original_source
    );
    assert!(!fixture.app().join("Cargo.lock").exists());
    assert!(contains_report(
        &fixture.app().join("target/rullst-upgrades")
    ));
}

#[test]
fn failed_workspace_upgrade_restores_every_member_atomically() {
    let root = std::env::temp_dir().join(format!(
        "rullst-upgrade-cli-multi-{}",
        rand::random::<u64>()
    ));
    for directory in ["app-a/src", "app-b/src", "framework/src"] {
        fs::create_dir_all(root.join(directory)).expect("workspace directory");
    }
    fs::write(
        root.join("Cargo.toml"),
        "[workspace]\nmembers = [\"app-a\", \"app-b\"]\nexclude = [\"framework\"]\nresolver = \"3\"\n",
    )
    .expect("workspace manifest");
    fs::write(
        root.join("framework/Cargo.toml"),
        "[package]\nname = \"rullst\"\nversion = \"12.0.0\"\nedition = \"2024\"\n",
    )
    .expect("framework manifest");
    fs::write(root.join("framework/src/lib.rs"), "pub fn marker() {}\n").expect("framework source");

    let mut originals = Vec::new();
    for member in ["app-a", "app-b"] {
        let manifest = format!(
            "[package]\nname = \"{member}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrullst = {{ version = \"12\", path = \"../framework\" }}\n"
        );
        fs::write(root.join(member).join("Cargo.toml"), &manifest).expect("member manifest");
        fs::write(root.join(member).join("src/main.rs"), "fn main() {}\n").expect("member source");
        originals.push((member, manifest));
    }
    let fixture = Fixture { root };

    let output = fixture.run_at(&fixture.root, &["upgrade"]);

    assert!(!output.status.success(), "upgrade unexpectedly succeeded");
    assert!(output_text(&output).contains("were restored"));
    for (member, original) in originals {
        assert_eq!(
            fs::read_to_string(fixture.root.join(member).join("Cargo.toml"))
                .expect("restored member manifest"),
            original,
            "{member} was not restored atomically"
        );
    }
    assert!(contains_report(
        &fixture.root.join("target/rullst-upgrades")
    ));
}

#[test]
fn keep_on_failure_preserves_review_state_until_explicit_restore() {
    let fixture = Fixture::new("keep", "12", "12.0.0", "fn main() {}\n");
    let original_manifest =
        fs::read_to_string(fixture.app().join("Cargo.toml")).expect("original manifest");

    let output = fixture.run(&["upgrade", "--keep-on-failure"]);

    assert!(!output.status.success(), "upgrade unexpectedly succeeded");
    assert!(output_text(&output).contains("edited files were kept by request"));
    let edited = fs::read_to_string(fixture.app().join("Cargo.toml")).expect("edited manifest");
    let expected_version = format!("version = \"={}\"", env!("CARGO_PKG_VERSION"));
    assert!(edited.contains(&expected_version));

    let backup = first_backup(&fixture.app().join("target/rullst-upgrades"));
    let restore = fixture.run(&[
        "upgrade",
        "--restore",
        backup.to_str().expect("UTF-8 backup path"),
    ]);
    assert!(restore.status.success(), "{}", output_text(&restore));
    assert_eq!(
        fs::read_to_string(fixture.app().join("Cargo.toml")).expect("restored manifest"),
        original_manifest
    );
}

#[cfg(unix)]
#[test]
fn symlinked_rust_sources_fail_before_the_upgrade_transaction() {
    use std::os::unix::fs::symlink;

    let fixture = Fixture::new("source-symlink", "12", "12.0.0", "fn main() {}\n");
    let manifest_path = fixture.app().join("Cargo.toml");
    let original_manifest = fs::read_to_string(&manifest_path).expect("original manifest");
    let outside_source = fixture.root.join("outside.rs");
    fs::write(&outside_source, "#[routes]\nfn outside() {}\n").expect("outside source");
    fs::remove_file(fixture.app().join("src/main.rs")).expect("remove regular source");
    symlink(&outside_source, fixture.app().join("src/main.rs")).expect("source symlink");

    let output = fixture.run(&["upgrade", "--dry-run"]);

    assert!(!output.status.success(), "symlinked source was accepted");
    assert!(output_text(&output).contains("refusing to scan symlinked Rust source"));
    assert_eq!(
        fs::read_to_string(manifest_path).expect("manifest after rejection"),
        original_manifest
    );
    assert!(!fixture.app().join("target/rullst-upgrades").exists());
}
