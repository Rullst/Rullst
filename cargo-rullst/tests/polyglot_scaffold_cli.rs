#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::{fs, process::Command};

#[path = "support/nested_cargo.rs"]
mod nested_cargo;

fn install_workspace_lock(project: &std::path::Path, workspace: &std::path::Path) {
    fs::copy(workspace.join("Cargo.lock"), project.join("Cargo.lock"))
        .expect("copy workspace lockfile into generated Turso project");
}

fn clean_generated_package(project: &std::path::Path, workspace: &std::path::Path) {
    let manifest = fs::read_to_string(project.join("Cargo.toml")).expect("generated manifest");
    let parsed: toml::Value = toml::from_str(&manifest).expect("valid generated manifest");
    let package_name = parsed["package"]["name"]
        .as_str()
        .expect("generated package name");
    let output = nested_cargo::output(
        Command::new("cargo")
            .current_dir(project)
            .args(["clean", "--package", package_name])
            .env("CARGO_TARGET_DIR", workspace.join("target"))
            .env("CARGO_NET_OFFLINE", "true"),
        &workspace.join("target"),
    )
    .expect("clean generated Turso package");
    assert!(
        output.status.success(),
        "generated Turso package cleanup failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn deterministic_cli_materializes_relational_and_specialized_persistence_choices() {
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root");
    let project = std::env::temp_dir().join(format!(
        "rullst-polyglot-scaffold-{}",
        rand::random::<u64>()
    ));
    let output = Command::new(env!("CARGO_BIN_EXE_rullst"))
        .current_dir(workspace)
        .arg("new")
        .arg(&project)
        .args([
            "--default",
            "--database",
            "mariadb",
            "--turso",
            "--surrealdb",
            "--skip-initial-migration",
        ])
        .output()
        .expect("run deterministic project generator");
    assert!(
        output.status.success(),
        "project generation failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let manifest = fs::read_to_string(project.join("Cargo.toml")).expect("generated manifest");
    let parsed: toml::Value = toml::from_str(&manifest).expect("valid generated manifest");
    let rullst_features = parsed["dependencies"]["rullst"]["features"]
        .as_array()
        .expect("umbrella feature array")
        .iter()
        .filter_map(toml::Value::as_str)
        .collect::<Vec<_>>();
    for feature in ["orm-turso", "orm-surrealdb"] {
        assert!(rullst_features.contains(&feature), "missing {feature}");
    }
    assert_eq!(
        parsed["dependencies"]["sqlx"]["features"][2].as_str(),
        Some("mysql")
    );

    let environment = fs::read_to_string(project.join(".env")).expect("generated environment");
    for variable in [
        "DATABASE_URL=mysql://",
        "TURSO_DATABASE_URL=mock_local",
        "SURREALDB_URL=mock_local",
    ] {
        assert!(environment.contains(variable), "missing {variable}");
    }

    fs::remove_dir_all(&project).expect("remove generated test project");
}

#[test]
fn removed_side_store_flags_fail_before_writing_and_name_the_recipe() {
    let temporary = tempfile::tempdir().expect("temporary directory");
    for (flag, recipe) in [
        ("--mongodb", "book/recipes/mongodb.html"),
        ("--duckdb", "book/recipes/duckdb.html"),
        ("--qdrant", "book/recipes/qdrant.html"),
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_rullst"))
            .current_dir(temporary.path())
            .args(["new", "store-app", "--default", flag])
            .output()
            .expect("run the project generator");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{flag}: {stderr}");
        assert!(
            stderr.contains(&format!("{flag} was removed in 13.0.0-alpha.5")),
            "{flag}: {stderr}"
        );
        assert!(stderr.contains(recipe), "{flag}: {stderr}");
        assert!(!temporary.path().join("store-app").exists(), "{flag}");
    }
}

#[test]
fn turso_primary_scaffold_compiles_and_runs_its_real_migration() {
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root");
    let project = std::env::temp_dir().join(format!(
        "rullst-turso-primary-scaffold-{}",
        rand::random::<u64>()
    ));
    let output = Command::new(env!("CARGO_BIN_EXE_rullst"))
        .current_dir(workspace)
        .arg("new")
        .arg(&project)
        .args([
            "--default",
            "--api",
            "--database",
            "turso",
            "--skip-initial-migration",
        ])
        .output()
        .expect("run Turso-primary project generator");
    assert!(
        output.status.success(),
        "Turso-primary generation failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let manifest = fs::read_to_string(project.join("Cargo.toml")).expect("generated manifest");
    assert!(manifest.contains("\"orm-turso\""));
    assert!(!manifest.lines().any(|line| line.starts_with("sqlx = ")));
    let environment = fs::read_to_string(project.join(".env")).expect("generated environment");
    assert!(
        !environment
            .lines()
            .any(|line| line.starts_with("DATABASE_URL="))
    );
    install_workspace_lock(&project, workspace);

    let checked = nested_cargo::output(
        Command::new("cargo")
            .current_dir(&project)
            .arg("check")
            .env("CARGO_TARGET_DIR", workspace.join("target")),
        &workspace.join("target"),
    )
    .expect("check generated Turso-primary project");
    assert!(
        checked.status.success(),
        "generated Turso-primary project did not compile:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&checked.stdout),
        String::from_utf8_lossy(&checked.stderr)
    );

    let migrated = nested_cargo::output(
        Command::new("cargo")
            .current_dir(&project)
            .args(["run", "--quiet", "--", "db:migrate"])
            .env("CARGO_TARGET_DIR", workspace.join("target")),
        &workspace.join("target"),
    )
    .expect("run generated Turso migration");
    assert!(
        migrated.status.success(),
        "generated Turso migration failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&migrated.stdout),
        String::from_utf8_lossy(&migrated.stderr)
    );
    assert!(project.join("turso-development.db").exists());

    let status = nested_cargo::output(
        Command::new("cargo")
            .current_dir(&project)
            .args(["run", "--quiet", "--", "db:status"])
            .env("CARGO_TARGET_DIR", workspace.join("target")),
        &workspace.join("target"),
    )
    .expect("read generated Turso migration status");
    assert!(status.status.success());
    assert!(
        String::from_utf8_lossy(&status.stdout)
            .contains("[applied] m20260829000000_create_users_table")
    );

    let rollback = nested_cargo::output(
        Command::new("cargo")
            .current_dir(&project)
            .args(["run", "--quiet", "--", "db:rollback"])
            .env("CARGO_TARGET_DIR", workspace.join("target")),
        &workspace.join("target"),
    )
    .expect("roll back generated Turso migration");
    assert!(
        rollback.status.success(),
        "generated Turso rollback failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&rollback.stdout),
        String::from_utf8_lossy(&rollback.stderr)
    );
    assert!(
        String::from_utf8_lossy(&rollback.stdout)
            .contains("Rolled back Turso migration m20260829000000_create_users_table")
    );

    // In production an empty URL stops the application before the offline
    // fallback writes its local file; an explicit `mock_` value keeps it.
    let production = |url: &str| {
        nested_cargo::output(
            Command::new("cargo")
                .current_dir(&project)
                .args(["run", "--quiet", "--", "db:status"])
                .env("CARGO_TARGET_DIR", workspace.join("target"))
                .env("RULLST_ENV", "production")
                .env("TURSO_DATABASE_URL", url)
                .env("TURSO_OFFLINE_PATH", "production-offline.db"),
            &workspace.join("target"),
        )
        .expect("run generated Turso project in production")
    };
    let refused = production("");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(!refused.status.success(), "{stderr}");
    assert!(
        stderr.contains("TURSO_DATABASE_URL is empty or unset in the production environment"),
        "{stderr}"
    );
    assert!(!project.join("production-offline.db").exists());
    let mocked = production("mock_production");
    assert!(
        mocked.status.success(),
        "{}",
        String::from_utf8_lossy(&mocked.stderr)
    );
    assert!(project.join("production-offline.db").exists());

    // Staging or production selected only by `.env`, or only by `[app] env`
    // in `Rullst.toml`, refuses an empty URL too, as `Server` would run it.
    let dotenv = fs::read_to_string(project.join(".env")).expect("generated .env");
    assert!(dotenv.contains("RULLST_ENV=development\n"), "{dotenv}");
    let config_path = project.join("Rullst.toml");
    let config = fs::read_to_string(&config_path).ok();
    let from_project_files = |environment: &str| {
        let output = nested_cargo::output(
            Command::new("cargo")
                .current_dir(&project)
                .args(["run", "--quiet", "--", "db:status"])
                .env("CARGO_TARGET_DIR", workspace.join("target"))
                .env_remove("RULLST_ENV")
                .env_remove("APP_ENV")
                .env("TURSO_DATABASE_URL", "")
                .env("TURSO_OFFLINE_PATH", "project-files-offline.db"),
            &workspace.join("target"),
        )
        .expect("run generated Turso project configured by its files");
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        assert!(!output.status.success(), "{environment}: {stderr}");
        assert!(
            stderr.contains(&format!(
                "TURSO_DATABASE_URL is empty or unset in the {environment} environment"
            )),
            "{environment}: {stderr}"
        );
        assert!(!project.join("project-files-offline.db").exists());
    };
    fs::write(
        project.join(".env"),
        dotenv.replace("RULLST_ENV=development\n", "RULLST_ENV=staging\n"),
    )
    .expect("select staging in .env");
    from_project_files("staging");
    fs::write(
        project.join(".env"),
        dotenv.replace("RULLST_ENV=development\n", ""),
    )
    .expect("remove the environment from .env");
    let existing = config.as_deref().unwrap_or_default();
    let updated_config = if let Some(rest) = existing.strip_prefix("[app]\n") {
        format!("[app]\nenv = \"production\"\n{rest}")
    } else {
        format!("[app]\nenv = \"production\"\n\n{existing}")
    };
    fs::write(&config_path, updated_config).expect("select production in Rullst.toml");
    from_project_files("production");
    fs::write(project.join(".env"), &dotenv).expect("restore .env");
    match &config {
        Some(config) => fs::write(&config_path, config).expect("restore Rullst.toml"),
        None => fs::remove_file(&config_path).expect("remove Rullst.toml"),
    }

    clean_generated_package(&project, workspace);
    fs::remove_dir_all(&project).expect("remove generated Turso-primary test project");
}

#[test]
fn turso_primary_make_model_and_migration_remain_on_the_libsql_backend() {
    let workspace = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root");
    let project =
        std::env::temp_dir().join(format!("rullst-turso-generators-{}", rand::random::<u64>()));
    let cli = env!("CARGO_BIN_EXE_rullst");
    let generated = Command::new(cli)
        .current_dir(workspace)
        .arg("new")
        .arg(&project)
        .args([
            "--default",
            "--api",
            "--database",
            "turso",
            "--skip-initial-migration",
        ])
        .output()
        .expect("generate Turso-primary project");
    assert!(generated.status.success());

    let model = Command::new(cli)
        .current_dir(&project)
        .args(["make:model", "Widget", "--migration"])
        .output()
        .expect("generate typed Turso model and migration");
    assert!(
        model.status.success(),
        "make:model failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&model.stdout),
        String::from_utf8_lossy(&model.stderr)
    );
    let migration = Command::new(cli)
        .current_dir(&project)
        .args(["make:migration", "create_audit_entries"])
        .output()
        .expect("generate Turso migration");
    assert!(migration.status.success());

    let model_source =
        fs::read_to_string(project.join("src/models/widget.rs")).expect("generated model");
    assert!(model_source.contains("backend = \"turso\""));
    assert!(!model_source.contains("FromRow"));
    let migrations_mod =
        fs::read_to_string(project.join("src/migrations/mod.rs")).expect("migration registry");
    assert!(migrations_mod.contains("Vec<rullst_orm::polyglot::TursoMigration>"));
    assert!(migrations_mod.contains("::migration()?"));
    install_workspace_lock(&project, workspace);

    let checked = nested_cargo::output(
        Command::new("cargo")
            .current_dir(&project)
            .arg("check")
            .env("CARGO_TARGET_DIR", workspace.join("target")),
        &workspace.join("target"),
    )
    .expect("check Turso project after generators");
    assert!(
        checked.status.success(),
        "generated Turso additions did not compile:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&checked.stdout),
        String::from_utf8_lossy(&checked.stderr)
    );

    let migrated = nested_cargo::output(
        Command::new("cargo")
            .current_dir(&project)
            .args(["run", "--quiet", "--", "db:migrate"])
            .env("CARGO_TARGET_DIR", workspace.join("target")),
        &workspace.join("target"),
    )
    .expect("run all generated Turso migrations");
    assert!(
        migrated.status.success(),
        "generated Turso migrations failed:\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&migrated.stdout),
        String::from_utf8_lossy(&migrated.stderr)
    );
    assert!(String::from_utf8_lossy(&migrated.stdout).contains("Applied 3 Turso migration(s)"));

    clean_generated_package(&project, workspace);
    fs::remove_dir_all(&project).expect("remove generated Turso project");
}
