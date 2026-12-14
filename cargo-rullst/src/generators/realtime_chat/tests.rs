#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::*;
use tempfile::tempdir;

#[test]
fn emitted_realtime_chat_rust_parses_and_enforces_security_invariants() {
    for backend in [ProjectOrmBackend::Sqlx, ProjectOrmBackend::Turso] {
        let models = render_models(backend);
        let controller = render_controller(backend);
        let migration = render_migration("m20261214000000_create_realtime_chat_tables", backend);

        syn::parse_file(models).expect("realtime chat models must parse");
        syn::parse_file(&controller).expect("realtime chat controller must parse");
        syn::parse_file(&migration).expect("realtime chat migration must parse");

        // Zero panic paths, zero inline scripts/styles, zero direct axum imports.
        for source in [models, controller.as_str(), migration.as_str()] {
            assert!(!source.contains(".unwrap("), "found unwrap in template");
            assert!(!source.contains(".expect("), "found expect in template");
            assert!(!source.contains("panic!("), "found panic! in template");
            assert!(!source.contains("<script"), "found inline script");
            assert!(!source.contains("style=\""), "found inline style");
            assert!(!source.contains("use axum"), "found direct axum import");
        }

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
        assert!(
            migration.contains("drop_if_exists(\"realtime_chat_reports\")")
                || migration.contains("DROP TABLE realtime_chat_reports")
        );
    }

    // SQLx models carry RowSnapshot; Turso models declare full_row_save.
    let sqlx_models = render_models(ProjectOrmBackend::Sqlx);
    assert_eq!(sqlx_models.matches("pub snapshot: RowSnapshot,").count(), 4);
    let turso_models = render_models(ProjectOrmBackend::Turso);
    assert_eq!(
        turso_models
            .matches(", backend = \"turso\", full_row_save)]")
            .count(),
        4
    );
}

#[test]
fn scaffold_writes_files_registers_modules_updates_manifest_and_refuses_overwrite() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();

    fs::create_dir_all(root.join("src")).unwrap();
    fs::write(
        root.join("Cargo.toml"),
        "[package]\nname = \"chat_app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrullst = { version = \"13\", default-features = false, features = [\"strict-sqlite\"] }\n",
    )
    .unwrap();
    fs::write(root.join("src/main.rs"), "fn main() {}\n").unwrap();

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
fn scaffold_refuses_non_rullst_directory() {
    let dir = tempdir().expect("tempdir");
    let err = scaffold_realtime_chat_in(dir.path()).unwrap_err();
    assert!(err.to_string().contains("Rullst project"));
}
