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
        // The one script element loads the SSE extension from `static/`.
        assert_eq!(
            source.matches("<script").count(),
            source
                .matches("<script nonce?={nonce} src=\"/static/htmx-ext-sse-2.2.4.js\"></script>")
                .count(),
            "found inline script"
        );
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
        "impl Drop for StreamSlot",
        "hub.sse.channel_revalidated(&hub.channels, &channel, revalidator)",
        "RateLimiter",
        "const MAX_STREAMS_PER_MEMBER: usize = 4;",
        "report_limiter: RateLimiter::new(10, Duration::from_secs(60)),",
        "Err(rullst::orm::Error::UniqueViolation { .. }) =>",
        "RbacGuard::authorize_owner_or_role(user, &member.user_id, \"admin\")",
        "if actor.role != \"moderator\" && RbacGuard::authorize(&user, \"admin\").is_err() {",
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

#[test]
fn the_chat_page_streams_ends_on_shutdown_and_hides_moderated_messages() {
    let controller = render_controller();
    // The empty owner id accepted any context with an empty user id as owner.
    assert!(!controller.contains("authorize_owner_or_role(&user, \"\""));
    // Every member route goes through the owner check on the loaded row.
    assert_eq!(
        controller
            .matches("membership(&tenant, room_id, &user).await")
            .count(),
        5
    );
    assert_eq!(
        controller
            .matches("ChatRoom::active_member(&tenant.tenant_id")
            .count(),
        1
    );
    // The page loads htmx through Core's layout, then the SSE extension.
    assert!(controller.contains("render_page_with_head(&htmx, \"en\", &room.title, head, page)"));
    // Open streams end when the server drains, on the signals Server::run uses.
    assert!(
        controller.contains("self.end_streams_after(rullst::server::builder::shutdown_signal())")
    );
    assert!(controller.contains("signal.await;\n        self.sse.shutdown();"));
    // An identity presence refuses streams without presence instead of 400.
    assert!(
        controller.contains("if presence.user_joined(&guard.room_key, &user.user_id).is_ok() {")
    );
    // The stream subscribes before the member joins presence.
    let subscribed = controller
        .find("let response = hub.sse.channel_revalidated(")
        .unwrap();
    let joined = controller
        .find("presence.user_joined(&guard.room_key")
        .unwrap();
    assert!(subscribed < joined);
    assert!(!controller.contains("user_joined(&room_key, &user.user_id).is_err()"));
    // A hidden message leaves open pages through an out-of-band delete.
    assert!(controller.contains("hx-swap-oob=\"delete\""));
    assert!(!controller.contains("\"moderation\""));
    for step in [
        "run_with_shutdown(3000, hub.shutdown_signal())",
        "ChatRoomMember",
        "htmx-ext-sse",
    ] {
        assert!(NEXT_STEPS.iter().any(|line| line.contains(step)), "{step}");
    }
}

#[test]
fn migration_keys_memberships_and_reports_and_indexes_history() {
    let migration = render_migration("m20261214000000_create_realtime_chat_tables");
    for key in [
        ".unique(&[\"tenant_id\", \"slug\"]).name(\"realtime_chat_rooms_slug_unique\")",
        ".unique(&[\"tenant_id\", \"room_id\", \"user_id\"])\n                .name(\"realtime_chat_members_member_unique\")",
        ".index(&[\"tenant_id\", \"room_id\", \"hidden\", \"id\"])\n                .name(\"realtime_chat_messages_history_index\")",
        ".unique(&[\"tenant_id\", \"message_id\", \"reporter_id\"])\n                .name(\"realtime_chat_reports_reporter_unique\")",
        ".index(&[\"tenant_id\", \"room_id\", \"status\"])\n                .name(\"realtime_chat_reports_status_index\")",
    ] {
        assert!(migration.contains(key), "migration missing {key}");
    }
    // Every room reference cascades; a report also follows its message.
    assert_eq!(
        migration
            .matches(".foreign_id(\"room_id\", \"realtime_chat_rooms\")")
            .count(),
        3
    );
    assert!(migration.contains(".foreign_id(\"message_id\", \"realtime_chat_messages\")"));
    // MySQL and MariaDB cannot key a TEXT column.
    for column in [
        "table.string(\"tenant_id\").not_null().col_type = TENANT_ID.to_string();",
        "table.string(\"user_id\").not_null().col_type = USER_ID.to_string();",
        "table.string(\"reporter_id\").not_null().col_type = USER_ID.to_string();",
        "table.string(\"slug\").not_null().col_type = \"VARCHAR(191)\".to_string();",
        "table.string(\"status\").not_null().col_type = \"VARCHAR(16)\".to_string();",
    ] {
        assert!(migration.contains(column), "migration missing {column}");
    }
    assert_eq!(
        migration
            .matches("table.string(\"tenant_id\").not_null().col_type = TENANT_ID")
            .count(),
        4
    );
    assert!(migration.contains("const TENANT_ID: &str = \"VARCHAR(128)\";"));
    assert!(migration.contains("const USER_ID: &str = \"VARCHAR(191)\";"));
    // A second membership row is never read as the member's state.
    assert!(render_models().contains("Ok(if rows.len() == 1 { rows.pop() } else { None })"));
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

/// Every file under `root`, with its content, to compare a project before
/// and after a refused run.
fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(dir) = pending.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path.clone());
            }
            let content = if path.is_file() {
                fs::read(&path).unwrap()
            } else {
                Vec::new()
            };
            files.push((path, content));
        }
    }
    files.sort();
    files
}

#[test]
fn a_failed_plan_writes_nothing_and_a_rerun_succeeds() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    write_project(
        root,
        "rullst = { version = \"13\", features = [\"orm\"] }\n",
    );
    // A migration file whose name cannot be a module stops the plan after the
    // manifest, models and controllers were prepared.
    fs::create_dir_all(root.join("src/migrations")).unwrap();
    let bad = root.join("src/migrations/m1_bad.name.rs");
    fs::write(&bad, "").unwrap();
    let before = snapshot(root);
    let error = scaffold_realtime_chat_in(root).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("is not a valid migration module name"),
        "{error}"
    );
    assert_eq!(snapshot(root), before);

    fs::remove_file(&bad).unwrap();
    scaffold_realtime_chat_in(root).expect("the rerun succeeds");
    let index = fs::read_to_string(root.join("src/migrations/mod.rs")).unwrap();
    assert!(index.contains("_create_realtime_chat_tables;"), "{index}");
    let models = fs::read_to_string(root.join("src/models/mod.rs")).unwrap();
    assert_eq!(models, "pub mod realtime_chat;\n");
}

#[test]
fn a_project_without_an_entry_file_is_refused_before_writing() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    write_project(root, "rullst = \"13\"\n");
    fs::remove_file(root.join("src/main.rs")).unwrap();
    let before = snapshot(root);
    let error = scaffold_realtime_chat_in(root).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Rullst project has neither src/lib.rs nor src/main.rs"
    );
    assert_eq!(snapshot(root), before);
}

#[test]
fn an_existing_output_is_named_and_nothing_is_written() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    write_project(root, "rullst = \"13\"\n");
    fs::create_dir_all(root.join("src/controllers")).unwrap();
    fs::write(root.join(CONTROLLER_PATH), "// mine\n").unwrap();
    let before = snapshot(root);
    let error = scaffold_realtime_chat_in(root).unwrap_err();
    let expected = format!(
        "refusing to overwrite existing realtime chat scaffold: {}; nothing was written",
        crate::generators::slash_path(&root.join(CONTROLLER_PATH))
    );
    assert_eq!(error.to_string(), expected);
    assert_eq!(snapshot(root), before);
}

#[cfg(unix)]
#[test]
fn a_dangling_symlink_output_is_refused_and_not_followed() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    write_project(root, "rullst = \"13\"\n");
    fs::create_dir_all(root.join("src/models")).unwrap();
    let target = root.join("elsewhere.rs");
    std::os::unix::fs::symlink(&target, root.join(MODEL_PATH)).unwrap();
    let before = snapshot(root);
    let error = scaffold_realtime_chat_in(root).unwrap_err();
    assert!(
        error.to_string().contains("refusing to overwrite"),
        "{error}"
    );
    assert!(!target.exists());
    assert_eq!(snapshot(root), before);
}

/// A write refused after the model was written removes the `src/models`
/// folder the model created, not only the file.
#[cfg(unix)]
#[test]
fn a_late_refusal_leaves_no_empty_folder() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    write_project(root, "rullst = \"13\"\n");
    fs::create_dir_all(root.join("src/controllers")).unwrap();
    let target = root.join("elsewhere.rs");
    std::os::unix::fs::symlink(&target, root.join(CONTROLLER_PATH)).unwrap();
    let before = snapshot(root);
    let error = scaffold_realtime_chat_in(root).unwrap_err();
    assert!(
        error.to_string().contains("refusing to overwrite"),
        "{error}"
    );
    assert!(!root.join("src/models").exists());
    assert_eq!(snapshot(root), before);
}

#[cfg(unix)]
#[test]
fn a_symlinked_module_directory_is_refused_before_writing() {
    let dir = tempdir().expect("tempdir");
    let root = dir.path();
    write_project(root, "rullst = \"13\"\n");
    let outside = tempdir().expect("tempdir");
    std::os::unix::fs::symlink(outside.path(), root.join("src/models")).unwrap();
    let before = snapshot(root);
    let error = scaffold_realtime_chat_in(root).unwrap_err();
    assert!(
        error.to_string().contains("must not contain symlinks"),
        "{error}"
    );
    assert_eq!(snapshot(root), before);
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
}
