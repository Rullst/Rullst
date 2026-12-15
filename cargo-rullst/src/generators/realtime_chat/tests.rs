#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;
use tempfile::tempdir;

// Parsing proves only the syntax: `tests/realtime_chat_scaffold_cli.rs`
// compiles the output in a generated project and exercises its routes.
#[test]
fn emitted_realtime_chat_rust_parses_and_enforces_security_invariants() {
    let models = render_models();
    let controller = render_controller();
    let migration = render_migration("m20261214000000_create_realtime_chat_tables");

    syn::parse_file(models).expect("realtime chat models must parse");
    syn::parse_file(controller).expect("realtime chat controller must parse");
    syn::parse_file(&migration).expect("realtime chat migration must parse");

    // Zero panic paths, zero inline scripts/styles, zero direct axum imports.
    for source in [models, controller, migration.as_str()] {
        assert!(!source.contains(".unwrap("), "found unwrap in template");
        assert!(!source.contains(".expect("), "found expect in template");
        assert!(!source.contains("panic!("), "found panic! in template");
        assert!(!source.contains("<script"), "found inline script");
        assert!(!source.contains("style=\""), "found inline style");
        assert!(!source.contains("use axum"), "found direct axum import");
        assert!(!source.contains("turso"), "the scaffold is SQLx-only");
    }

    // `html!` is a crate-root macro: `rullst::html` the module has no `html`.
    assert!(controller.contains("use rullst::html;\nuse rullst::html::Markup;\n"));
    assert!(!controller.contains("html::{"));
    // `RullstValue` has no `From<&String>`: tenant lookups go through the
    // `&str` model helpers.
    assert!(!controller.contains("where_eq"));

    // Security, tenant isolation, SSE revalidation, presence, rate limit, moderation.
    for required in [
        "TenantContext",
        "TenantRealtime",
        "TenantPresence",
        "impl Drop for PresenceGuard",
        "subscribe_revalidated",
        "RateLimiter",
        "RbacGuard::authorize_owner_or_role",
        "CsrfToken",
        "// rullst-access: owner",
        "// rullst-access: role",
        "hide_message",
        "mute_member",
        "ban_member",
    ] {
        assert!(
            controller.contains(required),
            "controller missing required marker `{required}`"
        );
    }

    // Reversible migration covers all four tenant-scoped tables.
    for table in [
        "realtime_chat_rooms",
        "realtime_chat_members",
        "realtime_chat_messages",
        "realtime_chat_reports",
    ] {
        assert!(migration.contains(table), "migration missing {table}");
    }
    assert!(migration.contains("drop_if_exists(\"realtime_chat_reports\")"));
    assert_eq!(
        render_models()
            .matches("pub snapshot: RowSnapshot,")
            .count(),
        4
    );
}

fn write_project(root: &Path, dependencies: &str) {
    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        format!(
            "[package]\nname = \"chat_app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{dependencies}"
        ),
    )
    .unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();
}

#[test]
fn scaffold_writes_files_registers_modules_updates_manifest_and_refuses_overwrite() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    write_project(
        root,
        "rullst = { version = \"13\", default-features = false, features = [\"strict-sqlite\"] }\n",
    );

    scaffold_realtime_chat_in(root).expect("initial make:chat scaffold succeeds");

    assert!(root.join(MODEL_PATH).exists());
    assert!(root.join(CONTROLLER_PATH).exists());
    assert!(root.join("src/models/mod.rs").exists());
    assert!(root.join("src/controllers/mod.rs").exists());

    let main_rs = fs::read_to_string(root.join("src/main.rs")).unwrap();
    assert!(main_rs.contains("mod models;"));
    assert!(main_rs.contains("mod controllers;"));

    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    let parsed: toml::Value = toml::from_str(&manifest).unwrap();
    let features = parsed["dependencies"]["rullst"]["features"]
        .as_array()
        .unwrap();
    assert!(features.iter().any(|f| f.as_str() == Some("orm")));
    assert!(features.iter().any(|f| f.as_str() == Some("security")));

    // Second run refuses to overwrite existing scaffold.
    let err = scaffold_realtime_chat_in(root).unwrap_err();
    assert!(err.to_string().contains("refusing to overwrite"));
}

#[test]
fn turso_primary_projects_are_refused_before_anything_is_written() {
    assert!(require_sqlx(ProjectOrmBackend::Sqlx).is_ok());
    let error = require_sqlx(ProjectOrmBackend::Turso).expect_err("Turso is refused");
    assert_eq!(error.kind(), ErrorKind::Unsupported);
    assert_eq!(
        error.to_string(),
        "make:chat needs the SQLx database layer (SQLite, PostgreSQL, MySQL or MariaDB): its models and controller use SQLx query builders, and there is no Turso version of them. Realtime chat cannot be generated in this Turso-primary project; nothing was written"
    );

    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    let dependencies = "rullst = { version = \"13\", default-features = false, features = [\"orm\", \"orm-turso\"] }\nrullst-orm = { version = \"13\", default-features = false, features = [\"turso\"] }\n";
    write_project(root, dependencies);
    let manifest = fs::read_to_string(root.join("Cargo.toml")).unwrap();
    assert_eq!(project_orm_backend_in(root), ProjectOrmBackend::Turso);

    let err = scaffold_realtime_chat_in(root).expect_err("Turso-primary project is refused");
    assert_eq!(err.to_string(), TURSO_REFUSAL);
    assert_eq!(
        fs::read_to_string(root.join("Cargo.toml")).unwrap(),
        manifest
    );
    assert_eq!(
        fs::read_to_string(root.join("src/main.rs")).unwrap(),
        "fn main() {}\n"
    );
    for written in ["src/models", "src/controllers", "src/migrations"] {
        assert!(!root.join(written).exists(), "{written} was written");
    }

    // An additive Turso integration next to a SQLx primary is not refused.
    let hybrid = tempdir().expect("tempdir");
    write_project(
        hybrid.path(),
        &format!("{dependencies}sqlx = {{ version = \"0.9\", default-features = false }}\n"),
    );
    assert_eq!(
        project_orm_backend_in(hybrid.path()),
        ProjectOrmBackend::Sqlx
    );
}

#[test]
fn scaffold_refuses_non_rullst_directory() {
    let dir = tempdir().expect("tempdir");
    let err = scaffold_realtime_chat_in(dir.path()).unwrap_err();
    assert!(err.to_string().contains("Rullst project"));
}
