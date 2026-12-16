//! State-directory selection, project key names and test-harness detection.
use super::*;
use std::collections::HashMap;

fn env(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<OsString> {
    let map: HashMap<String, OsString> = pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), OsString::from(value)))
        .collect();
    move |name| map.get(name).cloned()
}

#[cfg(not(windows))]
#[test]
fn unix_state_directory_follows_xdg_then_home() {
    assert_eq!(
        state_directory(env(&[("XDG_STATE_HOME", "/state"), ("HOME", "/home/ana")])),
        Some(PathBuf::from("/state/rullst/dev-keys"))
    );
    assert_eq!(
        state_directory(env(&[("HOME", "/home/ana")])),
        Some(PathBuf::from("/home/ana/.local/state/rullst/dev-keys"))
    );
    // Relative or empty values are ignored, as the XDG specification says.
    assert_eq!(
        state_directory(env(&[
            ("XDG_STATE_HOME", "relative"),
            ("HOME", "/home/ana")
        ])),
        Some(PathBuf::from("/home/ana/.local/state/rullst/dev-keys"))
    );
    assert_eq!(
        state_directory(env(&[("XDG_STATE_HOME", ""), ("HOME", "")])),
        None
    );
    assert_eq!(state_directory(env(&[("LOCALAPPDATA", "/local")])), None);
}

#[cfg(windows)]
#[test]
fn windows_state_directory_is_local_app_data() {
    assert_eq!(
        state_directory(env(&[("LOCALAPPDATA", r"C:\Users\ana\AppData\Local")])),
        Some(PathBuf::from(r"C:\Users\ana\AppData\Local\rullst\dev-keys"))
    );
    assert_eq!(
        state_directory(env(&[
            ("XDG_STATE_HOME", r"C:\state"),
            ("HOME", r"C:\Users\ana")
        ])),
        None
    );
    assert_eq!(state_directory(env(&[("LOCALAPPDATA", "relative")])), None);
}

#[test]
fn each_project_has_its_own_key_file() {
    let directory = Path::new("keys");
    let first = key_file(directory, Path::new("/work/app"));
    assert_eq!(first, key_file(directory, Path::new("/work/app")));
    assert_ne!(first, key_file(directory, Path::new("/work/other")));
    assert_eq!(first.parent(), Some(directory));
    let name = first.file_name().unwrap().to_str().unwrap();
    // SHA-256("/work/app"), first 16 bytes.
    assert_eq!(name, "70467eff2e0a236497f0693901c782c6.key");
}

#[test]
fn only_binaries_in_a_cargo_deps_directory_are_test_harnesses() {
    for (exe, harness) in [
        ("/app/target/debug/deps/app-1a2b3c", true),
        (
            "/app/target/x86_64-unknown-linux-gnu/release/deps/api_test-9f",
            true,
        ),
        ("/app/target/debug/app", false),
        ("/app/target/debug/examples/demo", false),
        ("/usr/local/bin/app", false),
        ("/opt/deps-tools/app", false),
        ("app", false),
    ] {
        assert_eq!(is_test_harness(Some(Path::new(exe))), harness, "{exe}");
    }
    assert!(!is_test_harness(None));
}

#[test]
fn cargo_1_100_unit_outputs_named_after_their_hash_are_test_harnesses() {
    for (exe, harness) in [
        (
            "/app/target/debug/build/app/3118568949efac95/out/app-3118568949efac95",
            true,
        ),
        (
            "/app/target/x86_64-unknown-linux-gnu/release/build/api/26bf57fd586e43e4/out/api_test-26bf57fd586e43e4",
            true,
        ),
        (
            "C:/app/target/debug/build/app/3826049d58c6b36d/out/app-3826049d58c6b36d.exe",
            true,
        ),
        // The executable must sit in the unit's `out` directory,
        (
            "/app/target/debug/build/app/3118568949efac95/bin/app-3118568949efac95",
            false,
        ),
        // under `build/<package>`,
        (
            "/app/target/debug/other/app/3118568949efac95/out/app-3118568949efac95",
            false,
        ),
        // and be named `<name>-<hash>` after that unit.
        (
            "/app/target/debug/build/app/3118568949efac95/out/app",
            false,
        ),
        (
            "/app/target/debug/build/app/3118568949efac95/out/app3118568949efac95",
            false,
        ),
        (
            "/app/target/debug/build/app/3118568949efac95/out/app-8c88e79794d4d2b1",
            false,
        ),
        ("/opt/app/out/app", false),
        ("out/app", false),
    ] {
        assert_eq!(is_test_harness(Some(Path::new(exe))), harness, "{exe}");
    }
}

#[test]
fn replacing_an_unusable_key_file_creates_a_new_private_file() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("project.key");
    fs::write(&file, "unusable").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
    }
    // Without `replace`, an existing file is never touched.
    assert_eq!(
        persist(&file, "first", false).unwrap_err().kind(),
        std::io::ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "unusable");

    persist(&file, "replacement", true).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "replacement");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    // Replacing a file that another process already removed also works.
    fs::remove_file(&file).unwrap();
    persist(&file, "again", true).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "again");
}

#[cfg(unix)]
#[test]
fn replacing_a_key_file_never_writes_through_a_symbolic_link() {
    let directory = tempfile::tempdir().unwrap();
    let elsewhere = directory.path().join("elsewhere");
    fs::write(&elsewhere, "kept").unwrap();
    let file = directory.path().join("project.key");
    std::os::unix::fs::symlink(&elsewhere, &file).unwrap();

    persist(&file, "replacement", true).unwrap();
    assert_eq!(fs::read_to_string(&elsewhere).unwrap(), "kept");
    assert!(fs::symlink_metadata(&file).unwrap().file_type().is_file());
    assert_eq!(fs::read_to_string(&file).unwrap(), "replacement");
}

#[test]
fn a_new_key_file_is_published_whole_and_private() {
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("project.key");
    persist(&file, "created", false).unwrap();
    assert_eq!(fs::read_to_string(&file).unwrap(), "created");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&file).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
    persist(&file, "replaced", true).unwrap();
    // No temporary name is left behind by either publication.
    let names: Vec<_> = fs::read_dir(directory.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(names, vec![std::ffi::OsString::from("project.key")]);
    assert_eq!(fs::read_to_string(&file).unwrap(), "replaced");
}

#[test]
fn temporary_names_stay_in_the_directory_and_differ() {
    let file = Path::new("state").join("project.key");
    let first = temporary_path(&file);
    let second = temporary_path(&file);
    assert_ne!(first, second);
    assert_eq!(first.parent(), file.parent());
    let name = first.file_name().unwrap().to_str().unwrap();
    assert!(
        name.starts_with(".project.key.") && name.ends_with(".tmp"),
        "{name}"
    );
    assert_eq!(name.len(), ".project.key.".len() + 16 + ".tmp".len());
}
