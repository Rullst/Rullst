#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

const CLI: &str = "13.1.0";
const CLI_RC: &str = "13.1.0-rc.2";

fn older(requirement: &str, locked: Option<&str>, cli: &str) -> bool {
    matches!(verdict(Some(requirement), locked, cli), Verdict::Older(_))
}

#[test]
fn requirements_that_admit_13_0_are_older_for_a_13_1_cli() {
    for requirement in [
        "13",
        "13.0",
        "13.0.0",
        "^13.0.0",
        "=13.0.0",
        "~13.0",
        "13.*",
        "13.0.*",
        ">=13.0, <14",
        "13.0.0-rc.2",
        "=13.0.0-alpha.2",
        "12",
        "*",
        "<14",
        ">=12",
    ] {
        assert!(older(requirement, None, CLI), "{requirement}");
        assert!(older(requirement, None, CLI_RC), "{requirement} (rc CLI)");
    }
}

#[test]
fn requirements_on_13_1_or_newer_are_current() {
    for requirement in [
        "13.1",
        "13.1.0",
        "^13.1.0",
        "=13.1.0",
        "~13.1",
        "13.1.*",
        "13.2",
        ">=13.1, <14",
        ">13.0",
        ">13",
        "14",
    ] {
        assert_eq!(
            verdict(Some(requirement), None, CLI),
            Verdict::Current,
            "{requirement}"
        );
    }
    // The CLI's own release candidate, or a requirement that admits it.
    for requirement in ["=13.1.0-rc.2", "=13.1.0-rc.3", "13.1.0-rc.1"] {
        assert_eq!(
            verdict(Some(requirement), None, CLI_RC),
            Verdict::Current,
            "{requirement}"
        );
    }
    // A patch release adds no items: 13.1.0 is current for a 13.1.1 CLI.
    assert_eq!(
        verdict(Some("=13.1.0"), Some("13.1.0"), "13.1.1"),
        Verdict::Current
    );
    // `>13.0.0` admits 13.0.1.
    assert!(older(">13.0.0", None, CLI));
}

#[test]
fn a_lock_file_on_the_cli_minor_makes_a_caret_pin_current() {
    assert_eq!(
        verdict(Some("13.0.0"), Some("13.1.0"), CLI),
        Verdict::Current
    );
    assert_eq!(
        verdict(Some("13"), Some("13.1.0-rc.2"), CLI_RC),
        Verdict::Current
    );
    let Verdict::Older(pin) = verdict(Some("13.0.0"), Some("13.0.4"), CLI) else {
        panic!("a lock on 13.0 is older");
    };
    assert_eq!(pin.locked.as_deref(), Some("13.0.4"));
    // An unparsable lock version does not count.
    assert!(older("13.0.0", Some("not a version"), CLI));
}

#[test]
fn an_earlier_prerelease_of_the_cli_minor_is_older() {
    // A later candidate may generate code that uses items it added.
    for cli in [CLI_RC, CLI] {
        assert!(older("=13.1.0-rc.1", None, cli), "{cli}");
        assert!(older("=13.1.0-rc.1", Some("13.1.0-rc.1"), cli), "{cli}");
        assert!(older("13.1.0-rc.1", Some("13.1.0-rc.1"), cli), "{cli}");
    }
    let Verdict::Older(pin) = verdict(Some("=13.1.0-rc.1"), None, CLI_RC) else {
        panic!("an earlier candidate is older");
    };
    assert!(
        pin.to_string()
            .contains("admits a release older than 13.1.0-rc.2, "),
        "{pin}"
    );
}

#[test]
fn path_git_and_workspace_dependencies_are_not_compared() {
    for source in ["path", "git", "workspace"] {
        assert_eq!(
            verdict(Some(source), Some("13.0.0"), CLI),
            Verdict::NotCompared
        );
    }
    assert_eq!(verdict(None, None, CLI), Verdict::NotCompared);
    assert_eq!(
        verdict(Some("not a requirement"), None, CLI),
        Verdict::NotCompared
    );
    assert_eq!(verdict(Some("13.0"), None, "dev"), Verdict::NotCompared);
}

#[test]
fn the_error_names_the_pin_the_target_and_the_upgrade_path() {
    let Verdict::Older(pin) = verdict(Some("13.0"), Some("13.0.0"), CLI_RC) else {
        panic!("13.0 is older");
    };
    assert_eq!(pin.target(), "13.1");
    assert_eq!(pin.suggested_requirement(), "=13.1.0-rc.2");
    assert_eq!(
        pin.to_string(),
        "the project's rullst requirement \"13.0\" (Cargo.lock: 13.0.0) admits a release older \
         than 13.1, and cargo-rullst 13.1.0-rc.2 generates code that uses items added in 13.1; \
         nothing was written"
    );
    let fix = pin.fix();
    assert!(fix.contains("`cargo rullst upgrade --dry-run`, then `cargo rullst upgrade`"));
    assert!(fix.contains("`rullst = \"=13.1.0-rc.2\"`"));
    assert!(fix.contains("`--allow-older-rullst`"));
    let Verdict::Older(stable) = verdict(Some("13"), None, CLI) else {
        panic!("13 is older");
    };
    assert_eq!(stable.suggested_requirement(), "13.1.0");
    assert!(!stable.to_string().contains("Cargo.lock"));
}

#[test]
fn the_highest_locked_rullst_is_read() {
    let lock = "version = 4\n\n[[package]]\nname = \"rullst-core\"\nversion = \"13.2.0\"\n\n\
                [[package]]\nname = \"rullst\"\nversion = \"13.0.1\"\n\n[[package]]\nname = \
                \"rullst\"\nversion = \"13.1.0-rc.1\"\n";
    assert_eq!(locked_rullst(lock).as_deref(), Some("13.1.0-rc.1"));
    assert_eq!(locked_rullst("version = 4\n"), None);
    assert_eq!(locked_rullst("not toml ["), None);
}

#[test]
fn only_generators_of_rust_code_are_checked() {
    assert!(checks("make:controller"));
    assert!(checks("make:privacy"));
    assert!(!checks("make:k8s"));
    assert!(!checks("doctor"));
    assert!(!checks("new"));
}

fn project(manifest: &str, lock: Option<&str>) -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("Cargo.toml"), manifest).unwrap();
    if let Some(lock) = lock {
        std::fs::write(directory.path().join("Cargo.lock"), lock).unwrap();
    }
    directory
}

const MANIFEST_13_0: &str =
    "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nrullst = \"13.0\"\n";

#[test]
fn ensure_stops_an_older_pin_before_any_generator_runs() {
    let app = project(MANIFEST_13_0, None);
    let error = ensure_current_pin("make:controller", false, app.path()).unwrap_err();
    assert_eq!(error.requirement, "13.0");
    assert_eq!(error.locked, None);
    // From a subdirectory too.
    let src = app.path().join("src");
    std::fs::create_dir(&src).unwrap();
    assert!(ensure_current_pin("make:model", false, &src).is_err());
    // The flag, and generators without Rust code, skip the check.
    assert_eq!(
        ensure_current_pin("make:controller", true, app.path()),
        Ok(())
    );
    assert_eq!(ensure_current_pin("make:k8s", false, app.path()), Ok(()));
}

#[test]
fn ensure_accepts_current_pins_locks_and_path_dependencies() {
    let cli = env!("CARGO_PKG_VERSION");
    let exact = project(
        &format!(
            "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nrullst = {{ version = \"={cli}\", default-features = false }}\n"
        ),
        None,
    );
    assert_eq!(
        ensure_current_pin("make:controller", false, exact.path()),
        Ok(())
    );
    let path = project(
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n\n[dependencies]\nrullst = { path = \"../Rullst/rullst\" }\n",
        None,
    );
    assert_eq!(
        ensure_current_pin("make:controller", false, path.path()),
        Ok(())
    );
    let locked = project(
        MANIFEST_13_0,
        Some(&format!(
            "version = 4\n\n[[package]]\nname = \"rullst\"\nversion = \"{cli}\"\n"
        )),
    );
    assert_eq!(
        ensure_current_pin("make:controller", false, locked.path()),
        Ok(())
    );
    // Outside a project the generator reports that itself.
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(
        ensure_current_pin("make:controller", false, empty.path()),
        Ok(())
    );
}

#[test]
fn a_project_newer_than_the_cli_is_found_through_its_lock() {
    let lock = "version = 4\n\n[[package]]\nname = \"rullst\"\nversion = \"13.1.0\"\n";
    let app = project(MANIFEST_13_0, Some(lock));
    let newer = |cli| newer_project(app.path(), cli);
    assert_eq!(newer("13.1.0-rc.2").as_deref(), Some("13.1.0"));
    assert_eq!(newer("13.0.9").as_deref(), Some("13.1.0"));
    assert_eq!(newer("13.1.0"), None);
    assert_eq!(newer("13.1.1"), None);
    let unlocked = project(MANIFEST_13_0, None);
    assert_eq!(newer_project(unlocked.path(), "12.0.0"), None);
    let empty = tempfile::tempdir().unwrap();
    assert_eq!(newer_project(empty.path(), "12.0.0"), None);
}
