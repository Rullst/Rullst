//! What a generator writes passes `cargo fmt --check` right after the
//! command, on a starter that passed it before: each command runs alone on a
//! fresh copy of a generated project. Nothing is compiled here.

#![allow(clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

/// Long enough for rustfmt to break lines a short name leaves whole.
const LONG: &str = "QuarterlySubscriptionReconciliationReport";

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn rullst(directory: &Path, arguments: &[&str]) {
    let output = Command::new(env!("CARGO_BIN_EXE_rullst"))
        .current_dir(directory)
        .args(arguments)
        .env("RULLST_DISABLE_UPDATE_CHECK", "1")
        .env("NO_COLOR", "1")
        .output()
        .unwrap_or_else(|error| panic!("run rullst {arguments:?}: {error}"));
    assert!(
        output.status.success(),
        "rullst {arguments:?} failed\n{}",
        text(&output)
    );
}

/// The files `cargo fmt --check` would change, or its error.
fn unformatted(project: &Path) -> Option<String> {
    let output = Command::new(env!("CARGO"))
        .current_dir(project)
        .args(["fmt", "--check"])
        .output()
        .expect("run cargo fmt");
    (!output.status.success()).then(|| text(&output))
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("copied directory");
    for entry in fs::read_dir(from).expect("starter directory") {
        let entry = entry.expect("starter entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("entry type").is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copied file");
        }
    }
}

/// Generates the starter of `new` once, then runs each of `cases`, a
/// sequence of commands, on its own copy.
fn assert_formatted(new: &[&str], cases: &[&[&[&str]]]) {
    let directory = tempfile::tempdir().expect("temporary directory");
    let starter = directory.path().join("starter");
    let mut arguments = vec!["new", "starter", "--default", "--skip-initial-migration"];
    arguments.extend(["--vcs", "none"]);
    arguments.extend(new);
    rullst(directory.path(), &arguments);
    assert_eq!(unformatted(&starter), None, "the starter itself");
    let mut failures = Vec::new();
    for (index, commands) in cases.iter().enumerate() {
        let project = directory.path().join(format!("case-{index}"));
        copy(&starter, &project);
        for command in *commands {
            rullst(&project, command);
        }
        if let Some(difference) = unformatted(&project) {
            failures.push(format!("{new:?} {commands:?}\n{difference}"));
        }
        fs::remove_dir_all(&project).expect("remove the case");
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The generators that take a name, with a short and a long one.
fn assert_named(new: &[&str]) {
    for name in ["Log", LONG] {
        assert_formatted(
            new,
            &[
                &[&["make:controller", name]],
                &[&["make:controller", name, "--api"]],
                &[&["make:model", name, "--migration"]],
                &[&["make:resource", name]],
                &[&["make:resource", name, "--api"]],
                &[&["make:middleware", name]],
                &[&["make:migration", &format!("create_{name}")]],
                &[&["make:worker", name]],
                &[&["make:iot", name]],
                &[&["make:mail", name]],
                &[&["make:mail", name, "--invoice"]],
                &[&["make:mail-dunning", name]],
            ],
        );
    }
}

#[test]
fn account_chat_and_billing_code_is_formatted() {
    assert_formatted(
        &["--blueprint", "blank", "--database", "sqlite"],
        &[
            &[&["auth"], &["make:oauth", "google"], &["make:mfa"]],
            &[&["make:chat"]],
            &[&["make:chat-session"]],
            &[&["make:billing", "--model", LONG]],
            &[&["make:cors"], &["make:jwt"]],
            &[&["make:scalar"]],
            &[&["make:pwa"]],
        ],
    );
}

#[test]
fn named_code_is_formatted() {
    assert_named(&["--blueprint", "blank", "--database", "sqlite"]);
}

/// The SaaS starter declares modules and services of its own, so the
/// generators edit files that already have content.
#[test]
fn additions_to_the_saas_starter_are_formatted() {
    let new = ["--blueprint", "saas"];
    assert_named(&new);
    assert_formatted(
        &new,
        &[
            &[&["make:chat"]],
            &[&["make:chat-session"]],
            &[&["make:oauth", "github"], &["make:mfa"]],
            &[&["make:cors"], &["make:jwt"]],
            &[&["make:pwa"]],
        ],
    );
}

#[test]
fn code_for_projects_without_a_sqlx_database_is_formatted() {
    let cases: [&[&[&str]]; 5] = [
        &[&["make:chat-session"]],
        &[&["make:resource", "Log"]],
        &[&["make:mail", "Log"]],
        &[&["make:worker", "Log"]],
        &[&["make:jwt"]],
    ];
    assert_formatted(&["--database", "turso"], &cases);
    assert_formatted(&["--no-database"], &cases);
}

/// `src/migrations/mod.rs` with no earlier migration, one and several, and
/// when it was not formatted before the command.
#[test]
fn the_migration_index_is_formatted_for_any_number_of_migrations() {
    let directory = tempfile::tempdir().expect("temporary directory");
    for database in ["sqlite", "turso"] {
        for name in [
            "create_logs",
            "create_quarterly_subscription_reconciliations",
        ] {
            let project = format!("{database}_{name}");
            rullst(
                directory.path(),
                &[
                    "new",
                    &project,
                    "--default",
                    "--skip-initial-migration",
                    "--vcs",
                    "none",
                    "--database",
                    database,
                ],
            );
            let project = directory.path().join(project);
            let migrations = project.join("src/migrations");
            for entry in fs::read_dir(&migrations).expect("starter migrations") {
                fs::remove_file(entry.expect("starter migration").path()).expect("remove it");
            }
            for number in 1..=3 {
                rullst(&project, &["make:migration", &format!("{name}_{number}")]);
                assert_eq!(
                    unformatted(&project),
                    None,
                    "{database}: {number} of {name}"
                );
            }
            // The layout of earlier versions for one migration.
            let index = migrations.join("mod.rs");
            let earlier = fs::read_to_string(&index)
                .expect("migration index")
                .replace("vec![", "vec![\n\n");
            fs::write(&index, earlier).expect("unformatted index");
            rullst(&project, &["make:migration", &format!("{name}_4")]);
            assert_eq!(
                unformatted(&project),
                None,
                "{database}: over an earlier layout"
            );
        }
    }
}

/// Rewrites every Rust source below `directory` with CRLF.
fn use_crlf(directory: &Path) {
    for entry in fs::read_dir(directory).expect("source directory") {
        let path = entry.expect("source entry").path();
        if path.is_dir() {
            use_crlf(&path);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let text = fs::read_to_string(&path).expect("source");
            let text = text.replace("\r\n", "\n").replace('\n', "\r\n");
            fs::write(&path, text).expect("CRLF source");
        }
    }
}

/// A Windows checkout with `core.autocrlf`: the files that had CRLF keep it,
/// also where a generator added lines, and the project stays formatted.
#[test]
fn a_crlf_project_stays_formatted_and_keeps_its_line_endings() {
    let directory = tempfile::tempdir().expect("temporary directory");
    rullst(
        directory.path(),
        &[
            "new",
            "windows",
            "--default",
            "--skip-initial-migration",
            "--vcs",
            "none",
            "--database",
            "sqlite",
        ],
    );
    let project = directory.path().join("windows");
    rullst(&project, &["make:controller", "First"]);
    use_crlf(&project.join("src"));
    assert_eq!(unformatted(&project), None, "the CRLF project itself");
    for command in [
        &["make:controller", "Second"][..],
        &["make:migration", "create_logs"],
        &["make:resource", LONG],
        &["make:chat-session"],
        &["auth"],
        &["make:mfa"],
        &["make:jwt"],
    ] {
        rullst(&project, command);
        assert_eq!(unformatted(&project), None, "{command:?}");
        for file in ["main.rs", "controllers/mod.rs", "migrations/mod.rs"] {
            let text = fs::read_to_string(project.join("src").join(file)).expect(file);
            assert!(!text.is_empty(), "{command:?}: {file}");
            assert_eq!(
                text.matches('\n').count(),
                text.matches("\r\n").count(),
                "{command:?}: {file}"
            );
        }
    }
}

/// `newline_style = "Windows"` in the project's rustfmt.toml.
#[test]
fn a_project_with_a_newline_style_stays_formatted() {
    let directory = tempfile::tempdir().expect("temporary directory");
    rullst(
        directory.path(),
        &[
            "new",
            "styled",
            "--default",
            "--skip-initial-migration",
            "--vcs",
            "none",
        ],
    );
    let project = directory.path().join("styled");
    rullst(&project, &["make:controller", "First"]);
    fs::write(
        project.join("rustfmt.toml"),
        "newline_style = \"Windows\"\n",
    )
    .expect("rustfmt.toml");
    let formatted = Command::new(env!("CARGO"))
        .current_dir(&project)
        .arg("fmt")
        .status()
        .expect("run cargo fmt");
    assert!(formatted.success());
    for command in [
        &["make:controller", "Second"][..],
        &["make:migration", "create_logs"],
        &["make:resource", LONG],
        &["auth"],
    ] {
        rullst(&project, command);
        assert_eq!(unformatted(&project), None, "{command:?}");
        let index = fs::read_to_string(project.join("src/migrations/mod.rs")).expect("index");
        assert!(!index.contains("\r\r"), "{command:?}: {index:?}");
    }
}
