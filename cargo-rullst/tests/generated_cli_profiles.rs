//! End-to-end compile proof for deterministic `cargo rullst new` profiles.
//!
//! The structural blueprint matrix proves every template variant parses. This
//! suite crosses the distinct primary-database, hot-reload, API, AI, Redis and
//! polyglot boundaries through the public CLI. Rullst v12 deliberately fixes
//! generated projects to Active Record plus `html!` SSR/HTMX. Ordinary
//! profiles execute their test targets and hot-reload routers; the additive
//! polyglot profile compiles here and relies on each ORM adapter's runtime
//! matrix, avoiding redundant generated-test linking and adapter execution.

#![allow(clippy::expect_used, clippy::panic)]

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

#[path = "support/nested_cargo.rs"]
mod nested_cargo;

struct GeneratedProject {
    path: PathBuf,
}

impl GeneratedProject {
    fn new(case: &str) -> Self {
        Self {
            path: std::env::temp_dir().join(format!(
                "rullst-generated-cli-{case}-{}",
                rand::random::<u64>()
            )),
        }
    }
}

impl Drop for GeneratedProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ProfileGroup {
    Basic,
    Relational,
    Polyglot,
}

#[derive(Clone, Copy)]
struct ProfileCase {
    name: &'static str,
    group: ProfileGroup,
    arguments: &'static [&'static str],
    required_rullst_features: &'static [&'static str],
    rejected_rullst_features: &'static [&'static str],
    /// Generators run in the new project before it is built, so their output
    /// compiles against this profile's database backend.
    generators: &'static [&'static str],
    router_returns_result: Option<bool>,
    run_tests: bool,
}

const PROFILE_CASES: [ProfileCase; 7] = [
    ProfileCase {
        name: "blank-no-database-api",
        group: ProfileGroup::Basic,
        arguments: &["--blueprint", "blank", "--api", "--no-database"],
        required_rullst_features: &["studio"],
        rejected_rullst_features: &["orm", "strict-sqlite", "strict-postgres", "strict-mysql"],
        generators: &[],
        router_returns_result: None,
        run_tests: true,
    },
    ProfileCase {
        name: "blank-sqlite",
        group: ProfileGroup::Basic,
        arguments: &["--blueprint", "blank", "--database", "sqlite"],
        required_rullst_features: &["orm", "strict-sqlite", "studio"],
        rejected_rullst_features: &["strict-postgres", "strict-mysql", "nexus", "auth"],
        generators: &[],
        router_returns_result: None,
        run_tests: true,
    },
    ProfileCase {
        name: "saas-sqlite",
        group: ProfileGroup::Basic,
        arguments: &["--blueprint", "saas", "--database", "sqlite"],
        required_rullst_features: &[
            "orm",
            "strict-sqlite",
            "studio",
            "nexus",
            "auth",
            "mail",
            "capital",
        ],
        rejected_rullst_features: &["strict-postgres", "strict-mysql"],
        generators: &[],
        router_returns_result: None,
        run_tests: true,
    },
    ProfileCase {
        name: "blank-postgres",
        group: ProfileGroup::Relational,
        arguments: &["--blueprint", "blank", "--database", "postgres"],
        required_rullst_features: &["orm", "strict-postgres", "studio"],
        rejected_rullst_features: &["strict-sqlite", "strict-mysql", "nexus"],
        // Compiles the SQLx-only make:chat output on this backend.
        generators: &["make:chat"],
        router_returns_result: None,
        run_tests: true,
    },
    ProfileCase {
        name: "api-mysql",
        group: ProfileGroup::Relational,
        arguments: &["--blueprint", "api", "--database", "mysql"],
        required_rullst_features: &["orm", "strict-mysql", "studio"],
        rejected_rullst_features: &["strict-sqlite", "strict-postgres", "nexus"],
        // Compiles the SQLx-only make:chat output on this backend.
        generators: &["make:chat"],
        router_returns_result: None,
        run_tests: true,
    },
    ProfileCase {
        name: "saas-mariadb-ai-redis",
        group: ProfileGroup::Relational,
        arguments: &[
            "--blueprint",
            "saas",
            "--database",
            "mariadb",
            "--ai",
            "--redis",
        ],
        required_rullst_features: &[
            "orm",
            "strict-mysql",
            "studio",
            "nexus",
            "auth",
            "capital",
            "ai",
            "redis",
        ],
        rejected_rullst_features: &["strict-sqlite", "strict-postgres"],
        // Compiles the SQLx-only make:chat output on this backend.
        generators: &["make:chat"],
        router_returns_result: None,
        run_tests: true,
    },
    ProfileCase {
        name: "blank-sqlite-polyglot",
        group: ProfileGroup::Polyglot,
        arguments: &[
            "--blueprint",
            "blank",
            "--database",
            "sqlite",
            "--surrealdb",
            "--turso",
        ],
        required_rullst_features: &["orm", "strict-sqlite", "orm-surrealdb", "orm-turso"],
        rejected_rullst_features: &["strict-postgres", "strict-mysql"],
        generators: &[],
        router_returns_result: None,
        // Runtime behavior for these adapters is exercised in the ORM
        // matrices; this public-CLI proof checks that the project compiles.
        run_tests: false,
    },
];

fn selected_profile_group() -> Option<ProfileGroup> {
    match std::env::var("RULLST_CI_PROFILE_GROUP").as_deref() {
        Err(std::env::VarError::NotPresent) => None,
        Ok("basic") => Some(ProfileGroup::Basic),
        Ok("relational") => Some(ProfileGroup::Relational),
        Ok("polyglot") => Some(ProfileGroup::Polyglot),
        Ok(value) => panic!("unsupported RULLST_CI_PROFILE_GROUP: {value}"),
        Err(error) => panic!("invalid RULLST_CI_PROFILE_GROUP: {error}"),
    }
}

fn output_text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn generated_build_jobs() -> String {
    std::env::var("RULLST_GENERATED_BUILD_JOBS").unwrap_or_else(|_| "1".to_owned())
}

fn rullst_features(project: &Path) -> Vec<String> {
    let manifest = fs::read_to_string(project.join("Cargo.toml")).expect("generated manifest");
    let parsed: toml::Value = toml::from_str(&manifest).expect("valid generated manifest");
    assert_eq!(
        parsed["dependencies"]["rullst"]["default-features"].as_bool(),
        Some(false),
        "generated profile must not inherit the umbrella database defaults"
    );
    parsed["dependencies"]["rullst"]["features"]
        .as_array()
        .expect("rullst feature list")
        .iter()
        .filter_map(toml::Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn add_router_runtime_contract(project: &Path, returns_result: bool) {
    let manifest = fs::read_to_string(project.join("Cargo.toml")).expect("generated manifest");
    let parsed: toml::Value = toml::from_str(&manifest).expect("valid generated manifest");
    let package = parsed["package"]["name"]
        .as_str()
        .expect("generated package name");
    let module = package.replace('-', "_");
    let assertion = if returns_result {
        format!(
            "let result = {module}::router();\n    assert!(result.is_ok(), \"generated router must use offline-safe defaults\");"
        )
    } else {
        format!("let _router = {module}::router();")
    };
    fs::create_dir_all(project.join("tests")).expect("generated tests directory");
    fs::write(
        project.join("tests/generated_router_contract.rs"),
        format!("#[test]\nfn generated_router_constructs() {{\n    {assertion}\n}}\n"),
    )
    .expect("generated router runtime contract");
}

fn clean_generated_package(project: &Path, target_root: &Path) {
    let manifest = fs::read_to_string(project.join("Cargo.toml")).expect("generated manifest");
    let parsed: toml::Value = toml::from_str(&manifest).expect("valid generated manifest");
    let package_name = parsed["package"]["name"]
        .as_str()
        .expect("generated package name");
    let output = nested_cargo::output(
        Command::new(env!("CARGO"))
            .current_dir(project)
            .args(["clean", "--package", package_name])
            .env("CARGO_TARGET_DIR", target_root)
            .env("CARGO_NET_OFFLINE", "true"),
        target_root,
    )
    .expect("clean generated CLI package");
    assert!(
        output.status.success(),
        "generated package cleanup failed\n{}",
        output_text(&output)
    );
}

#[test]
fn public_cli_profiles_compile_across_every_distinct_generation_axis() {
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root");
    let target_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace.join("target"));

    let selected_group = selected_profile_group();
    let selected_cases = PROFILE_CASES
        .into_iter()
        .filter(|case| selected_group.is_none_or(|group| case.group == group));
    let mut selected_count = 0;

    for case in selected_cases {
        selected_count += 1;
        let project = GeneratedProject::new(case.name);
        let generated = Command::new(env!("CARGO_BIN_EXE_rullst"))
            // Invoke the development binary from the matching monorepo so the
            // generated manifest exercises this checkout before its stable
            // packages exist in the registry. Installed stable binaries still
            // emit exact crates.io requirements, as covered by the dependency
            // source unit tests.
            .current_dir(workspace)
            .arg("new")
            .arg(&project.path)
            .arg("--default")
            .args(case.arguments)
            .arg("--skip-initial-migration")
            .env("RULLST_DISABLE_UPDATE_CHECK", "1")
            .output()
            .unwrap_or_else(|error| panic!("{}: run project generator: {error}", case.name));
        assert!(
            generated.status.success(),
            "{}: project generation failed\n{}",
            case.name,
            output_text(&generated)
        );

        for generator in case.generators {
            let scaffolded = Command::new(env!("CARGO_BIN_EXE_rullst"))
                .current_dir(&project.path)
                .arg(generator)
                .env("RULLST_DISABLE_UPDATE_CHECK", "1")
                .output()
                .unwrap_or_else(|error| panic!("{}: run {generator}: {error}", case.name));
            assert!(
                scaffolded.status.success(),
                "{}: {generator} failed\n{}",
                case.name,
                output_text(&scaffolded)
            );
        }

        let features = rullst_features(&project.path);
        for required in case.required_rullst_features {
            assert!(
                features.iter().any(|feature| feature == required),
                "{}: missing rullst feature {required}: {features:?}",
                case.name
            );
        }
        for rejected in case.rejected_rullst_features {
            assert!(
                features.iter().all(|feature| feature != rejected),
                "{}: conflicting rullst feature {rejected}: {features:?}",
                case.name
            );
        }
        if let Some(returns_result) = case.router_returns_result {
            add_router_runtime_contract(&project.path, returns_result);
        }

        let workspace_lock = workspace.join("Cargo.lock");
        if workspace_lock.is_file() {
            fs::copy(workspace_lock, project.path.join("Cargo.lock"))
                .expect("copy reproducible workspace lockfile");
        }
        let cargo_operation = if case.run_tests { "test" } else { "check" };
        let mut cargo = Command::new(env!("CARGO"));
        cargo
            .current_dir(&project.path)
            .args([cargo_operation, "--offline", "--all-targets"])
            .env("CARGO_TARGET_DIR", &target_root)
            // Native C/C++ builds (aws-lc-sys, bundled SQLite) can otherwise
            // exhaust small developer machines outside the larger CI runners.
            .env("CARGO_BUILD_JOBS", generated_build_jobs());
        if case.run_tests {
            cargo
                .env("CARGO_PROFILE_DEV_DEBUG", "0")
                .env("CARGO_PROFILE_TEST_DEBUG", "0")
                .env("CARGO_PROFILE_TEST_INCREMENTAL", "false");
        }
        let tested = nested_cargo::output(&mut cargo, &target_root).unwrap_or_else(|error| {
            panic!(
                "{}: run generated cargo {cargo_operation}: {error}",
                case.name
            )
        });
        assert!(
            tested.status.success(),
            "{}: generated profile cargo {cargo_operation} failed\n{}",
            case.name,
            output_text(&tested)
        );
        if case.run_tests {
            // `src/security_tests.rs` checks the starter's router behind the
            // production baseline; it must run, not only compile.
            let output = output_text(&tested);
            assert!(
                output.contains(
                    "security_tests::production_responses_carry_the_security_headers ... ok"
                ) && output
                    .contains("security_tests::the_waf_refuses_injection_and_accepts_prose ... ok")
                    && output.contains(
                        "security_tests::the_waf_applies_the_rules_of_the_declared_behavior ... ok"
                    )
                    && output.contains(
                        "security_tests::every_page_answers_with_safe_headers_and_sound_html ... ok"
                    ),
                "{}: generated security and page smoke tests did not run\n{output}",
                case.name
            );
        }
        if case.run_tests && case.group == ProfileGroup::Basic {
            // The generated .github/workflows/ci.yml runs strict Clippy; a
            // fresh starter must pass it.
            let clippy = nested_cargo::output(
                Command::new(env!("CARGO"))
                    .current_dir(&project.path)
                    .args([
                        "clippy",
                        "--offline",
                        "--all-targets",
                        "--",
                        "-D",
                        "warnings",
                    ])
                    .env("CARGO_TARGET_DIR", &target_root)
                    .env("CARGO_BUILD_JOBS", generated_build_jobs()),
                &target_root,
            )
            .unwrap_or_else(|error| panic!("{}: run generated Clippy: {error}", case.name));
            assert!(
                clippy.status.success(),
                "{}: generated profile fails `cargo clippy --all-targets -- -D warnings`\n{}",
                case.name,
                output_text(&clippy)
            );
        }
        clean_generated_package(&project.path, &target_root);
    }

    assert!(
        selected_count > 0,
        "profile shard must select at least one case"
    );
}

/// `cargo rullst auth` and `make:mfa` register their modules in the crate
/// root, so their output must compile inside a generated application.
#[test]
fn blank_sqlite_auth_and_mfa_scaffolds_compile() {
    if selected_profile_group().is_some_and(|group| group != ProfileGroup::Basic) {
        return;
    }
    let workspace = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root");
    let target_root = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace.join("target"));
    let project = GeneratedProject::new("blank-auth-mfa");
    let rullst = |directory: &Path, arguments: &[&std::ffi::OsStr]| {
        let output = Command::new(env!("CARGO_BIN_EXE_rullst"))
            .current_dir(directory)
            .args(arguments)
            .env("RULLST_DISABLE_UPDATE_CHECK", "1")
            .output()
            .unwrap_or_else(|error| panic!("run {arguments:?}: {error}"));
        assert!(
            output.status.success(),
            "{arguments:?} failed\n{}",
            output_text(&output)
        );
    };
    rullst(
        workspace,
        &[
            "new".as_ref(),
            project.path.as_os_str(),
            "--default".as_ref(),
            "--blueprint".as_ref(),
            "blank".as_ref(),
            "--database".as_ref(),
            "sqlite".as_ref(),
            "--skip-initial-migration".as_ref(),
        ],
    );
    // The starter keeps its users migration; auth adds the account columns
    // and replaces the starter's `User` with the account model.
    rullst(&project.path, &["auth".as_ref()]);
    rullst(&project.path, &["make:mfa".as_ref()]);
    let features = rullst_features(&project.path);
    for required in ["orm", "auth", "mail", "security"] {
        assert!(features.iter().any(|feature| feature == required));
    }

    let workspace_lock = workspace.join("Cargo.lock");
    if workspace_lock.is_file() {
        fs::copy(workspace_lock, project.path.join("Cargo.lock"))
            .expect("copy reproducible workspace lockfile");
    }
    let checked = nested_cargo::output(
        Command::new(env!("CARGO"))
            .current_dir(&project.path)
            .args(["check", "--offline", "--all-targets"])
            .env("CARGO_TARGET_DIR", &target_root)
            .env("CARGO_BUILD_JOBS", generated_build_jobs()),
        &target_root,
    )
    .expect("run generated cargo check");
    assert!(
        checked.status.success(),
        "generated auth/MFA scaffold cargo check failed\n{}",
        output_text(&checked)
    );
    clean_generated_package(&project.path, &target_root);
}
