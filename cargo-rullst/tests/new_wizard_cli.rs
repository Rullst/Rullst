//! `cargo rullst new` outside a terminal: dry runs, the never-prompt rule and
//! the next steps; `cargo rullst tour` as a plain list. No project is built;
//! `rustfmt` checks that the generated sources are formatted.
use std::{
    fs,
    path::Path,
    process::{Command, Output, Stdio},
};

fn cli(root: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rullst"))
        .current_dir(root)
        .args(args)
        .env("RULLST_DISABLE_UPDATE_CHECK", "true")
        .env_remove("PORT")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn count_files(root: &Path) -> usize {
    let mut count = 0;
    for entry in fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if entry.file_name() == ".git" {
            // `--vcs git` (the default) metadata, not generated project files.
            continue;
        }
        if kind.is_dir() {
            count += count_files(&entry.path());
        } else if kind.is_file() {
            count += 1;
        }
    }
    count
}

/// The Rust sources below `root`, outside `.git`.
fn rust_sources(root: &Path, sources: &mut Vec<std::path::PathBuf>) {
    for entry in fs::read_dir(root).unwrap() {
        let entry = entry.unwrap();
        let kind = entry.file_type().unwrap();
        if kind.is_dir() && entry.file_name() != ".git" {
            rust_sources(&entry.path(), sources);
        } else if kind.is_file() && entry.path().extension().is_some_and(|ext| ext == "rs") {
            sources.push(entry.path());
        }
    }
}

/// Fails unless every Rust source of `project` is as `cargo fmt` (rustfmt,
/// edition 2024) writes it: the generated workflow checks this first.
fn assert_formatted(project: &Path, profile: &[&str]) {
    let mut sources = Vec::new();
    rust_sources(project, &mut sources);
    assert!(!sources.is_empty(), "{profile:?}");
    let check = Command::new("rustfmt")
        .current_dir(project)
        .args(["--edition", "2024", "--check"])
        .args(&sources)
        .output()
        .expect("rustfmt runs");
    assert!(
        check.status.success(),
        "{profile:?}: the starter is not formatted\n{}",
        text(&check)
    );
}

fn previewed_count(output: &str) -> usize {
    let line = output
        .lines()
        .find(|line| line.contains("files will be written"))
        .unwrap_or_else(|| panic!("no file count in:\n{output}"));
    line.split_whitespace()
        .find_map(|word| word.parse().ok())
        .unwrap()
}

#[test]
fn dry_runs_preview_exactly_the_files_a_real_run_writes_and_write_nothing() {
    let temporary = tempfile::tempdir().unwrap();
    let profiles: [&[&str]; 6] = [
        &["--blueprint", "blank"],
        &["--blueprint", "blank", "--api", "--no-database", "--docker"],
        &[
            "--blueprint",
            "saas",
            "--database",
            "postgres",
            "--ai",
            "--redis",
        ],
        &["--blueprint", "api"],
        &["--blueprint", "saas", "--database", "mysql", "--surrealdb"],
        &["--docker", "--database", "turso"],
    ];
    for (index, profile) in profiles.iter().enumerate() {
        let name = format!("profile-{index}");
        let mut arguments = vec![
            "new",
            name.as_str(),
            "--default",
            "--skip-initial-migration",
        ];
        arguments.extend_from_slice(profile);

        let mut dry = arguments.clone();
        dry.push("--dry-run");
        let preview = cli(temporary.path(), &dry);
        let preview_text = text(&preview);
        assert!(preview.status.success(), "{preview_text}");
        assert!(preview_text.contains("Dry run: nothing was created."));
        assert!(preview_text.contains("Runs         no commands; files only"));
        assert_eq!(
            preview_text.contains("Blank/API only; no Nexus, Studio, Schema or SQLx ORM"),
            profile.contains(&"turso"),
            "{profile:?}: only a Turso primary repeats its limits"
        );
        assert!(
            !preview_text.contains('\x1b'),
            "plain output outside a terminal"
        );
        assert!(!temporary.path().join(&name).exists(), "{profile:?}");

        let created = cli(temporary.path(), &arguments);
        assert!(created.status.success(), "{}", text(&created));
        assert_formatted(&temporary.path().join(&name), profile);
        assert_eq!(
            previewed_count(&preview_text),
            count_files(&temporary.path().join(&name)),
            "{profile:?}: the preview must list what generation writes"
        );
        // No starter writes an empty database file (development creates
        // `db.sqlite` on first start); a `--no-database` image gets no
        // SQLite DATABASE_URL either.
        let sqlite = !profile
            .iter()
            .any(|flag| ["--no-database", "postgres", "mysql", "turso"].contains(flag));
        let project = temporary.path().join(&name);
        assert!(!project.join("rullst.db").exists(), "{profile:?}");
        if let Ok(dockerfile) = fs::read_to_string(project.join("Dockerfile")) {
            assert_eq!(
                dockerfile.contains("DATABASE_URL=sqlite"),
                sqlite,
                "{profile:?}"
            );
        }

        let again = cli(temporary.path(), &dry);
        assert!(
            !again.status.success(),
            "an existing destination is reported"
        );
        assert!(text(&again).contains("already exists"));
    }
}

#[test]
fn moved_blueprints_point_to_their_examples_and_write_nothing() {
    let temporary = tempfile::tempdir().unwrap();
    for (name, example, title) in [
        ("lms", "lms", "The `lms` starter is now an example"),
        ("blog", "blog", "The `blog` starter is now an example"),
        ("portfolio", "blog", "The `portfolio` starter was removed"),
        ("erp", "blog", "The `erp` starter was removed"),
    ] {
        for extra in [&["--default"][..], &["--dry-run"], &[]] {
            let mut arguments = vec!["new", "app", "--blueprint", name];
            arguments.extend_from_slice(extra);
            let output = cli(temporary.path(), &arguments);
            let message = text(&output);
            assert_eq!(output.status.code(), Some(1), "{arguments:?}: {message}");
            assert!(message.contains(title), "{message}");
            assert!(
                message.contains(&format!(
                    "https://github.com/Rullst/Rullst/tree/main/examples/{example}"
                )),
                "{message}"
            );
            assert!(
                message.contains(&format!("examples/{example}")),
                "{message}"
            );
            assert!(
                !message.contains("interactive terminal"),
                "refused before any question: {message}"
            );
            assert_eq!(
                fs::read_dir(temporary.path()).unwrap().count(),
                0,
                "{arguments:?} wrote something"
            );
        }
    }
}

#[test]
fn without_a_terminal_new_never_prompts_and_creates_nothing() {
    let temporary = tempfile::tempdir().unwrap();
    for arguments in [
        &["new", "app"][..],
        &["new"],
        &["new", "app", "--blueprint", "saas", "--database", "sqlite"],
        &["new", "app", "--dry-run"],
    ] {
        let output = cli(temporary.path(), arguments);
        let message = text(&output);
        assert!(!output.status.success(), "{arguments:?}");
        assert!(message.contains("interactive terminal"), "{message}");
        assert!(message.contains("--default"), "{message}");
        assert!(!temporary.path().join("app").exists());
    }
}

#[test]
fn creation_ends_with_numbered_steps_to_the_welcome_page() {
    let temporary = tempfile::tempdir().unwrap();
    let html = cli(
        temporary.path(),
        &["new", "hello", "--default", "--skip-initial-migration"],
    );
    let output = text(&html);
    assert!(html.status.success(), "{output}");
    for expected in [
        "✨ Project 'hello' created successfully!",
        "Next steps",
        "  1  cd hello",
        "  2  cargo rullst dev",
        "  3  open http://127.0.0.1:3000   your generated welcome page",
        "cargo rullst tour",
    ] {
        assert!(output.contains(expected), "{expected}:\n{output}");
    }
    assert!(!output.contains("How to run:"));

    let api = Command::new(env!("CARGO_BIN_EXE_rullst"))
        .current_dir(temporary.path())
        .args([
            "new",
            "service",
            "--default",
            "--api",
            "--no-database",
            "--skip-initial-migration",
        ])
        .env("RULLST_DISABLE_UPDATE_CHECK", "true")
        .env("PORT", "4123")
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let output = text(&api);
    assert!(api.status.success(), "{output}");
    assert!(output.contains("curl http://127.0.0.1:4123/"), "{output}");
    assert!(
        output.contains("builds and serves with live reload"),
        "{output}"
    );
}

#[test]
fn the_tour_prints_its_steps_without_a_terminal() {
    let temporary = tempfile::tempdir().unwrap();
    for arguments in [&["tour", "--list"][..], &["tour"]] {
        let output = cli(temporary.path(), arguments);
        let listing = text(&output);
        assert!(output.status.success(), "{listing}");
        assert!(listing.starts_with("Rullst tour · 7 steps\n"), "{listing}");
        for expected in [
            "1. Create a project  (new)",
            "   Example  cargo rullst new tour-demo --default --dry-run",
            "4. Generate code  (make:*)",
            "7. Work with AI  (generate:ai-context)",
        ] {
            assert!(listing.contains(expected), "{expected}:\n{listing}");
        }
        assert!(!listing.contains('\x1b'));
    }
    assert_eq!(fs::read_dir(temporary.path()).unwrap().count(), 0);
}
