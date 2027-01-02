use super::*;

#[test]
fn turso_migration_template_is_reversible_and_panic_free() {
    let source = render_migration(
        "m20260829000000_create_widgets",
        "widgets",
        ProjectOrmBackend::Turso,
    );
    assert!(source.contains("TursoMigration::new"));
    assert!(source.contains("CREATE TABLE widgets"));
    assert!(source.contains("DROP TABLE widgets"));
    assert!(!source.contains("unwrap("));
    syn::parse_file(&source).expect("generated Turso migration should parse");
}

#[test]
fn sqlx_migration_template_uses_the_facade_paths() {
    let source = render_migration(
        "m20261014000000_create_widgets",
        "widgets",
        ProjectOrmBackend::Sqlx,
    );
    for expected in [
        "use rullst::db::schema::{Schema, Migration};",
        "use rullst::db::async_trait;",
        "\"m20261014000000_create_widgets\"",
        "async fn up(&self) -> Result<(), rullst::orm::Error> {",
        "Schema::create(\"widgets\", |table| {",
        "async fn down(&self) -> Result<(), rullst::orm::Error> {",
        "Schema::drop_if_exists(\"widgets\").await",
    ] {
        assert!(source.contains(expected), "{expected}\n{source}");
    }
    assert!(!source.contains("rullst_orm"), "{source}");
    syn::parse_file(&source).expect("generated SQLx migration should parse");
}

#[test]
fn framework_tables_and_comment_only_diffs_do_not_produce_migrations() {
    use super::super::schema_diff::{ParsedField, ParsedTable};
    let field = |name: &str| ParsedField {
        name: name.to_string(),
        rust_type: "String".to_string(),
        is_option: false,
    };
    let posts = |fields: Vec<ParsedField>| ParsedTable {
        table_name: "posts".to_string(),
        struct_name: "Post".to_string(),
        fields,
    };
    let columns = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    let mut db_schema = std::collections::HashMap::new();
    db_schema.insert("posts".to_string(), columns(&["id", "title"]));
    db_schema.insert(
        "migrations".to_string(),
        columns(&["id", "migration", "batch"]),
    );
    db_schema.insert("rullst_jobs".to_string(), columns(&["id", "payload"]));

    let synced = vec![posts(vec![field("id"), field("title")])];
    assert!(
        render_auto_migration("m0_auto_sync", &synced, &db_schema)
            .unwrap()
            .is_none()
    );
    assert!(destructive_differences(&synced, &db_schema).is_empty());

    db_schema.insert("legacy".to_string(), columns(&["id"]));
    let removed_column = vec![posts(vec![field("id")])];
    assert!(
        render_auto_migration("m0_auto_sync", &removed_column, &db_schema)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        destructive_differences(&removed_column, &db_schema),
        [
            ("legacy".to_string(), None),
            ("posts".to_string(), Some("title".to_string()))
        ]
    );

    let added = vec![posts(vec![field("id"), field("title"), field("body")])];
    let source = render_auto_migration("m0_auto_sync", &added, &db_schema)
        .unwrap()
        .expect("an added column produces a migration");
    assert!(source.contains("ALTER TABLE posts ADD COLUMN body TEXT NOT NULL DEFAULT ''"));
    assert!(source.contains("// Schema::drop_if_exists(\"legacy\")"));
    assert!(!source.contains("\"migrations\""));
    assert!(!source.contains("rullst_jobs"));
    syn::parse_file(&source).expect("auto migration should parse");
}

#[test]
fn migration_names_keep_leading_m_and_reject_invalid_module_names() {
    assert_eq!(
        migration_snake_name("modify_users_email").unwrap(),
        "modify_users_email"
    );
    assert_eq!(
        migration_snake_name("Migrate-Legacy-Data").unwrap(),
        "migrate_legacy_data"
    );
    for invalid in ["add_index.v2", "", "drop table", "café"] {
        assert!(
            migration_snake_name(invalid).is_err(),
            "{invalid} must be rejected"
        );
    }
    assert!(is_migration_module_name("m20261001000000_modify_users"));
    assert!(!is_migration_module_name("m20261001000000_add_index.v2"));
    assert!(!is_migration_module_name("match"));
}

#[test]
fn auto_migration_for_a_new_table_parses_with_balanced_braces() {
    use super::super::schema_diff::{ParsedField, ParsedTable};
    let field = |name: &str| ParsedField {
        name: name.to_string(),
        rust_type: "String".to_string(),
        is_option: false,
    };
    let tables = vec![ParsedTable {
        table_name: "posts".to_string(),
        struct_name: "Post".to_string(),
        fields: vec![field("id"), field("title"), field("created_at")],
    }];
    let source = render_auto_migration(
        "m20261001000000_auto_sync",
        &tables,
        &std::collections::HashMap::new(),
    )
    .unwrap()
    .expect("a missing table produces a migration");
    assert!(source.contains("Schema::create(\"posts\", |table| {"));
    assert!(source.contains("        }).await?;"));
    assert!(source.contains("use rullst::db::schema::{Schema, Migration};"));
    assert!(source.contains("async fn up(&self) -> Result<(), rullst::orm::Error> {"));
    assert!(source.contains("async fn down(&self) -> Result<(), rullst::orm::Error> {"));
    assert!(!source.contains("rullst_orm"), "{source}");
    assert!(!source.contains("}})"));
    syn::parse_file(&source).expect("generated auto migration should parse");
    assert!(
        render_auto_migration("m0_auto_sync", &[], &std::collections::HashMap::new())
            .unwrap()
            .is_none()
    );
}

#[test]
fn auto_migration_columns_follow_the_rust_field_types() {
    use super::super::schema_diff::{ParsedField, ParsedTable};
    let field = |name: &str, rust_type: &str, is_option: bool| ParsedField {
        name: name.to_string(),
        rust_type: rust_type.to_string(),
        is_option,
    };
    let table = |name: &str, fields: Vec<ParsedField>| ParsedTable {
        table_name: name.to_string(),
        struct_name: "Model".to_string(),
        fields,
    };
    let posts = table(
        "posts",
        vec![
            field("id", "i32", false),
            field("title", "String", false),
            field("views", "i64", false),
            field("rank", "i32", true),
            field("score", "f64", false),
            field("published", "bool", false),
            field("published_at", "DateTime", true),
            field("seen_at", "Timestamp", true),
            field("born_on", "Date", false),
            field("opens", "Time", true),
        ],
    );
    let source = render_auto_migration(
        "m0_auto_sync",
        std::slice::from_ref(&posts),
        &std::collections::HashMap::new(),
    )
    .unwrap()
    .expect("a missing table produces a migration");
    for line in [
        "table.string(\"title\").not_null();",
        "table.big_integer(\"views\").not_null();",
        "table.integer(\"rank\");",
        "table.float(\"score\").not_null();",
        "table.boolean(\"published\").not_null();",
        "table.timestamp(\"published_at\");",
        "table.timestamp_tz(\"seen_at\");",
        "table.date(\"born_on\").not_null();",
        "table.time(\"opens\");",
    ] {
        assert!(source.contains(line), "{line}\n{source}");
    }
    assert!(!source.contains("table.string(\"views\")"));
    syn::parse_file(&source).expect("typed auto migration should parse");

    // Existing rows get a typed backfill for required columns.
    let mut db_schema = std::collections::HashMap::new();
    db_schema.insert(
        "posts".to_string(),
        vec!["id".to_string(), "title".to_string(), "born_on".to_string()],
    );
    let source = render_auto_migration("m0_auto_sync", &[posts], &db_schema)
        .unwrap()
        .expect("added columns produce a migration");
    for statement in [
        "ALTER TABLE posts ADD COLUMN views BIGINT NOT NULL DEFAULT 0",
        "ALTER TABLE posts ADD COLUMN rank INTEGER\")",
        "ALTER TABLE posts ADD COLUMN score REAL NOT NULL DEFAULT 0.0",
        "ALTER TABLE posts ADD COLUMN published INTEGER NOT NULL DEFAULT 0",
        "Schema::table(\"posts\", |table| {\n            table.timestamp(\"published_at\");\n        }).await?;",
        "Schema::table(\"posts\", |table| {\n            table.timestamp_tz(\"seen_at\");\n        }).await?;",
        "Schema::table(\"posts\", |table| {\n            table.time(\"opens\");\n        }).await?;",
    ] {
        assert!(source.contains(statement), "{statement}\n{source}");
    }
    assert!(source.contains("// Existing rows receive DEFAULT 0; review before applying."));
    assert!(!source.contains("ADD COLUMN views TEXT"));
    assert!(!source.contains("ADD COLUMN published_at"));
    syn::parse_file(&source).expect("typed ALTER migration should parse");

    // Unmappable types and required columns without a neutral value fail
    // before anything is written, naming every offending field.
    let error = render_auto_migration(
        "m0_auto_sync",
        &[
            table(
                "files",
                vec![
                    field("payload", "Vec", false),
                    field("id_ref", "Uuid", true),
                ],
            ),
            table("posts", vec![field("archived_at", "DateTime", false)]),
        ],
        &db_schema,
    )
    .expect_err("unsupported columns are refused");
    let message = error.to_string();
    assert!(
        message.contains("`files.payload` has type `Vec`"),
        "{message}"
    );
    assert!(
        message.contains("`files.id_ref` has type `Uuid`"),
        "{message}"
    );
    assert!(
        message.contains("`posts.archived_at` is a required `DateTime`"),
        "{message}"
    );
}

/// A model part way through the 13.0.0-alpha.6 upgrade still has chrono
/// types: its `DateTime<Utc>` is not the civil `DateTime`, so no column is
/// guessed for any of them.
#[test]
fn chrono_fields_are_refused_with_the_upgrade_rule() {
    use super::super::schema_diff::{ParsedField, ParsedTable};
    let field = |name: &str, rust_type: &str, is_option: bool| ParsedField {
        name: name.to_string(),
        rust_type: rust_type.to_string(),
        is_option,
    };
    let table = |name: &str, fields: Vec<ParsedField>| ParsedTable {
        table_name: name.to_string(),
        struct_name: "Model".to_string(),
        fields,
    };
    for (rust_type, shown) in [
        (
            crate::generators::schema_diff::CHRONO_DATE_TIME,
            "DateTime<Tz>",
        ),
        ("NaiveDateTime", "NaiveDateTime"),
        ("NaiveDate", "NaiveDate"),
        ("NaiveTime", "NaiveTime"),
    ] {
        let error = render_auto_migration(
            "m0_auto_sync",
            &[table("posts", vec![field("at", rust_type, true)])],
            &std::collections::HashMap::new(),
        )
        .expect_err("chrono types are refused");
        let message = error.to_string();
        assert!(
            message.contains(&format!("`posts.at` has chrono's `{shown}`"))
                && message.contains("V13-ORM-CHRONO-TYPES"),
            "{message}"
        );
    }
}

/// Every SQLx migration the CLI writes, like `make:migration`, imports through
/// `rullst::db` and returns the facade's `rullst::orm::Error`. Only the ORM's
/// own artisan template, for projects without the facade, names `rullst_orm`.
#[test]
fn every_cli_migration_template_uses_the_facade_paths() {
    let templates = [
        (
            "blank",
            include_str!(
                "../blueprints/blank/src/migrations/m20260601000000_create_users_table.rs.template"
            ),
        ),
        (
            "saas",
            include_str!(
                "../blueprints/saas/src/migrations/m20260601000000_create_users_table.rs.template"
            ),
        ),
        (
            "billing",
            include_str!("billing_migration_sqlx.rs.template"),
        ),
        ("oauth", include_str!("oauth/migration.rs.template")),
        ("mfa", include_str!("auth/mfa/migration.rs.template")),
        (
            "password reset",
            include_str!("auth/password_reset_migration.rs.template"),
        ),
    ];
    for (name, source) in templates {
        assert_facade_migration(name, source);
    }
    // The tutorial and the SaaS journey insert these into CLI-generated
    // migrations; packaged crates do not ship them.
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for path in [
        "docs/src/tutorials/zero-to-complete-app/create_notes.rs",
        "examples/saas/migration.rs",
    ] {
        if let Ok(source) = std::fs::read_to_string(root.join(path)) {
            assert_facade_migration(path, &source);
        }
    }
}

fn assert_facade_migration(name: &str, source: &str) {
    assert_eq!(
        source.matches("Result<(), rullst::orm::Error>").count(),
        2,
        "{name}"
    );
    assert!(source.contains("async_trait"), "{name}");
    assert!(source.contains("Migration"), "{name}");
    assert!(!source.contains("rullst_orm"), "{name}");
    assert!(!source.contains("RullstError"), "{name}");
}

#[test]
fn a_migration_in_a_directory_of_its_own_is_registered() {
    let directory = tempfile::tempdir().unwrap();
    for (name, file) in [
        ("m2_big", "mod.rs"),
        ("m3_data", "x.sql"),
        ("models", "mod.rs"),
    ] {
        std::fs::create_dir(directory.path().join(name)).unwrap();
        std::fs::write(directory.path().join(name).join(file), "").unwrap();
    }
    for file in ["m1_a.rs", "mod.rs", "seeds.rs", "m4_notes.txt"] {
        std::fs::write(directory.path().join(file), "").unwrap();
    }
    assert_eq!(
        migration_files(directory.path()).unwrap(),
        ["m1_a", "m2_big"]
    );
    assert!(
        migration_files(&directory.path().join("none"))
            .unwrap()
            .is_empty()
    );
}

/// A helper has no `MigrationImpl`: listing it broke the build of the project.
#[test]
fn a_helper_that_starts_with_m_is_not_a_migration() {
    let directory = tempfile::tempdir().unwrap();
    for (file, source) in [
        ("m1_a.rs", ""),
        ("my-notes.rs", "// Not a module."),
        ("my_helpers.rs", "pub fn name() -> &'static str { \"a\" }"),
        ("my_table.rs", "pub struct MigrationImpl;"),
        ("my_turso.rs", "pub fn migration() -> M { build() }"),
    ] {
        std::fs::write(directory.path().join(file), source).unwrap();
    }
    assert_eq!(
        migration_files(directory.path()).unwrap(),
        ["m1_a", "my_table", "my_turso"]
    );
}

#[test]
fn only_a_public_item_makes_a_migration() {
    for source in [
        "pub(crate) struct MigrationImpl {}",
        "pub enum MigrationImpl { Only }",
        "pub type MigrationImpl = Shared;",
        "pub use super::shared::Users as MigrationImpl;",
        "table!(MigrationImpl, \"users\");",
        "pub const fn migration() -> M { M }",
        // Does not parse.
        "pub struct MigrationImpl; }",
        "pub fn migration() -> M { ",
    ] {
        assert!(has_migration_item(source), "{source}");
    }
    for source in [
        "// Used by every MigrationImpl.",
        "use super::m1_a::MigrationImpl;",
        "pub use super::shared::MigrationImplBase;",
        "struct MigrationImpl;",
        "enum MigrationImpl {}",
        "type MigrationImpl = Shared;",
        "pub struct Other;",
        "pub enum Other {}",
        "pub type Other = Shared;",
        "fn migration() {}",
        "pub fn other() {}",
        "table!(MigrationImpls);",
        "pub const NAME: &str = \"MigrationImpl\";",
        "}",
    ] {
        assert!(!has_migration_item(source), "{source}");
    }
}
