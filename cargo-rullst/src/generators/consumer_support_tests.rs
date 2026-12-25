use super::*;

const REMEDY: &str = "Review a custom authentication separately.";

#[test]
fn registered_sessions_are_recognized_by_their_public_async_start() {
    let directory = tempfile::tempdir().unwrap();
    // The generators read through `consumer_files::project_root`, which
    // resolves links above the project (macOS: `/var` -> `/private/var`).
    let root = &directory.path().canonicalize().unwrap();
    assert!(!registers_sessions(root));
    let middleware = root.join("src/middlewares/auth_middleware.rs");
    fs::create_dir_all(middleware.parent().unwrap()).unwrap();
    for (source, registered) in [
        ("pub async fn start_session() {}", true),
        ("async fn start_session() {}", false),
        ("pub fn start_session() {}", false),
        ("pub async fn start() {}", false),
        ("pub const start_session: () = ();", false),
        ("not rust {", false),
    ] {
        fs::write(&middleware, source).unwrap();
        assert_eq!(registers_sessions(root), registered, "{source}");
    }
    fs::write(
        &middleware,
        crate::generators::auth::controllers::render_auth_middleware(true),
    )
    .unwrap();
    assert!(registers_sessions(root));
}

#[test]
fn only_the_recognized_saas_authentication_is_accepted() {
    let directory = tempfile::tempdir().unwrap();
    // Scaffolds refuse symlinked paths, and macOS keeps temporary
    // directories below the `/var` -> `/private/var` link.
    let root = directory.path().canonicalize().unwrap();
    assert!(recognized_auth(root.as_path(), "lms", REMEDY).is_err());
    let baseline = crate::blueprints::saas::file_manifest(
        "unused",
        false,
        "Active Record",
        "Zero-Bundle HTMX",
    );
    for name in [
        "src/middlewares/auth_middleware.rs",
        "src/controllers/auth_controller.rs",
    ] {
        let (_, content) = baseline.iter().find(|(path, _)| *path == name).unwrap();
        let path = root.as_path().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }
    recognized_auth(root.as_path(), "saas", REMEDY).unwrap();
    // The controller as `make:mfa` leaves it is still recognized.
    let controller = root.as_path().join("src/controllers/auth_controller.rs");
    let starter = fs::read_to_string(&controller).unwrap();
    let wired = crate::generators::auth::mfa::wired_logins(&starter).unwrap();
    let [earlier, wired] = wired.try_into().expect("two wired controllers");
    assert!(earlier.contains("mfa::second_step(user.id, \"/dashboard\")"));
    assert!(wired.contains("mfa::second_step_at(user.id, user.session_epoch, \"/dashboard\")"));
    for wired in [&earlier, &wired] {
        fs::write(&controller, wired).unwrap();
        recognized_auth(root.as_path(), "saas", REMEDY).unwrap();
    }
    // Another edit of the same file is not.
    fs::write(&controller, format!("{wired}\nfn custom() {{}}\n")).unwrap();
    let error = recognized_auth(root.as_path(), "saas", REMEDY)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("src/controllers/auth_controller.rs differs from the starter's"),
        "{error}"
    );
    fs::write(&controller, &starter).unwrap();
    let middleware = root.as_path().join("src/middlewares/auth_middleware.rs");
    let edited = format!(
        "{}\nfn custom() {{}}\n",
        fs::read_to_string(&middleware).unwrap()
    );
    fs::write(&middleware, edited).unwrap();
    let error = recognized_auth(root.as_path(), "saas", REMEDY)
        .unwrap_err()
        .to_string();
    assert!(
        error.ends_with(&format!(
            "and src/middlewares/auth_middleware.rs differs from the starter's. {REMEDY}"
        )),
        "{error}"
    );
    assert!(
        error.starts_with("this generator installs only into the recognized SaaS authentication")
    );
    fs::remove_file(root.as_path().join("src/controllers/auth_controller.rs")).unwrap();
    fs::write(
        &middleware,
        &baseline
            .iter()
            .find(|(path, _)| *path == "src/middlewares/auth_middleware.rs")
            .unwrap()
            .1,
    )
    .unwrap();
    let error = recognized_auth(root.as_path(), "saas", REMEDY)
        .unwrap_err()
        .to_string();
    assert!(
        error.ends_with(&format!(
            "and src/controllers/auth_controller.rs is missing. {REMEDY}"
        )),
        "{error}"
    );
    // A file that cannot be read for another reason (here a directory in
    // its place) is reported as that I/O error, not as a missing file.
    fs::create_dir(root.as_path().join("src/controllers/auth_controller.rs")).unwrap();
    let error = recognized_auth(root.as_path(), "saas", REMEDY).unwrap_err();
    assert!(error.downcast_ref::<io::Error>().is_some(), "{error}");
    assert!(!error.to_string().contains("is missing"), "{error}");
}

#[test]
fn a_second_binary_keeps_cargo_run_on_the_application() {
    let mut manifest: DocumentMut = "[package]\nname = \"shop\"\n".parse().unwrap();
    default_run(&mut manifest).unwrap();
    assert_eq!(manifest["package"]["default-run"].as_str(), Some("shop"));
    let mut chosen: DocumentMut = "[package]\nname = \"shop\"\ndefault-run = \"server\"\n"
        .parse()
        .unwrap();
    default_run(&mut chosen).unwrap();
    assert_eq!(chosen["package"]["default-run"].as_str(), Some("server"));
    for custom in [
        "[package]\nname = \"shop\"\nautobins = false\n",
        "[package]\nname = \"shop\"\n\n[[bin]]\nname = \"shop\"\npath = \"src/main.rs\"\n",
    ] {
        let mut manifest: DocumentMut = custom.parse().unwrap();
        assert!(default_run(&mut manifest).is_err(), "{custom}");
    }
    let mut nameless: DocumentMut = "[package]\nversion = \"0.1.0\"\n".parse().unwrap();
    assert!(default_run(&mut nameless).is_err());
    let mut workspace: DocumentMut = "[workspace]\nmembers = []\n".parse().unwrap();
    assert!(default_run(&mut workspace).is_err());
}

#[test]
fn a_privacy_source_must_be_this_version_of_the_package() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR")).join("../rullst-privacy");
    assert_eq!(
        privacy_source(Some(&workspace), "src/lib.rs").unwrap(),
        Some(workspace.canonicalize().unwrap())
    );
    assert_eq!(privacy_source(None, "src/lib.rs").unwrap(), None);
    let version = env!("CARGO_PKG_VERSION");
    for (name, package_version, module) in [
        ("other-privacy", version, true),
        ("rullst-privacy", "0.0.1", true),
        ("rullst-privacy", version, false),
    ] {
        let source = tempfile::tempdir().unwrap();
        fs::write(
            source.path().join("Cargo.toml"),
            format!("[package]\nname = \"{name}\"\nversion = \"{package_version}\"\n"),
        )
        .unwrap();
        if module {
            fs::create_dir(source.path().join("src")).unwrap();
            fs::write(source.path().join("src/lib.rs"), "").unwrap();
        }
        assert!(
            privacy_source(Some(source.path()), "src/lib.rs").is_err(),
            "{name} {package_version} {module}"
        );
    }
}

#[test]
fn formatting_equivalence_preserves_semantic_changes() {
    assert!(equivalent("// comment\nfn one() {}", "fn one ( ) { }").unwrap());
    assert!(equivalent("fn one() { call(1); }", "fn one() { call(1,); }").unwrap());
    assert!(!equivalent("fn one() {}", "fn two() {}").unwrap());
}

/// What the generators write for this CLI: exact for a prerelease (`=…-rc.N`),
/// the plain version for a stable release.
fn cli_requirement() -> String {
    crate::generators::project::cargo_toml::version_requirement(env!("CARGO_PKG_VERSION"))
}

#[test]
fn compatible_consumers_merge_features_but_cannot_replace_another_source() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().canonicalize().unwrap();
    let mut manifest: DocumentMut = "[dependencies]\nrullst = \"12.1.0\"\n".parse().unwrap();
    privacy_dependency(
        root.path(),
        &mut manifest,
        Some(&source),
        &["consent-sqlite"],
    )
    .unwrap();
    privacy_dependency(
        root.path(),
        &mut manifest,
        Some(&source),
        &["challenge-tokens", "sqlite"],
    )
    .unwrap();
    let combined = manifest.to_string();
    for name in ["consent-sqlite", "challenge-tokens", "sqlite"] {
        assert!(combined.contains(name));
    }
    let other = tempfile::tempdir().unwrap();
    assert!(
        privacy_dependency(root.path(), &mut manifest, Some(other.path()), &["sqlite"]).is_err()
    );
    assert!(privacy_dependency(root.path(), &mut manifest, None, &["sqlite"]).is_err());
    assert_eq!(manifest.to_string(), combined);
    for change in [
        combined.replace("false", "true"),
        combined.replace(&cli_requirement(), "13"),
        combined.replace("consent-sqlite", "unknown"),
    ] {
        let mut altered = change.parse().unwrap();
        assert!(privacy_dependency(root.path(), &mut altered, Some(&source), &["sqlite"]).is_err());
        assert_eq!(altered.to_string(), change);
    }
}

#[test]
fn a_privacy_pin_from_another_release_names_the_upgrade_and_writes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let manifest = "[dependencies]\nrullst = \"=13.0.0\"\nrullst-privacy = { version = \"=13.0.0\", default-features = false, features = [\"sqlite\"] }\n";
    let mut document: DocumentMut = manifest.parse().unwrap();
    let error = privacy_dependency(root.path(), &mut document, None, &["consent-sqlite"])
        .unwrap_err()
        .to_string();
    assert!(error.contains("\"=13.0.0\""), "{error}");
    assert!(
        error.contains(&format!("\"{}\"", cli_requirement())),
        "{error}"
    );
    assert!(error.contains("cargo rullst upgrade"), "{error}");
    assert_eq!(document.to_string(), manifest);
}

#[test]
fn registry_consumers_preserve_exact_version_features_and_source() {
    let root = tempfile::tempdir().unwrap();
    let mut manifest: DocumentMut = "[dependencies]\nrullst = \"13\"\n".parse().unwrap();
    privacy_dependency(root.path(), &mut manifest, None, &["consent-sqlite"]).unwrap();
    privacy_dependency(
        root.path(),
        &mut manifest,
        None,
        &["challenge-tokens", "postgres"],
    )
    .unwrap();
    let original = manifest.to_string();
    let table = manifest["dependencies"]["rullst-privacy"]
        .as_inline_table()
        .unwrap();
    assert!(table.get("path").is_none());
    assert_eq!(table["version"].as_str().unwrap(), cli_requirement());
    assert_eq!(table["features"].as_array().unwrap().len(), 3);
    assert!(
        privacy_dependency(root.path(), &mut manifest, Some(root.path()), &["sqlite"]).is_err()
    );
    assert_eq!(original, manifest.to_string());
    for extra in [
        "git = 'https://example.invalid/repo'",
        "registry = 'other'",
        "optional = true",
        "package = 'other'",
    ] {
        let changed = original.replace("default-features", &format!("{extra}, default-features"));
        let mut manifest = changed.parse().unwrap();
        assert!(privacy_dependency(root.path(), &mut manifest, None, &["sqlite"]).is_err());
        assert_eq!(manifest.to_string(), changed);
    }
}
