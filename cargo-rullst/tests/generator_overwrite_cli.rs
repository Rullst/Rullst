//! Generators keep existing application files and schema history intact.

#![allow(clippy::expect_used, clippy::panic)]

use std::{
    fs,
    path::PathBuf,
    process::{Command, Output},
};

struct Project {
    root: PathBuf,
}

impl Project {
    fn new() -> Self {
        let root =
            std::env::temp_dir().join(format!("rullst-cli-overwrite-{}", rand::random::<u64>()));
        fs::create_dir_all(root.join("src")).expect("project source");
        fs::write(
            root.join("Cargo.toml"),
            // A strict database profile: `auth` keeps login sessions in it.
            concat!("[package]\nname = \"overwrite-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrullst = { version = \"=", env!("CARGO_PKG_VERSION"), "\", features = [\"strict-sqlite\"] }\n"),
        )
        .expect("project manifest");
        fs::write(root.join("src/main.rs"), "fn main() {}\n").expect("project entry point");
        Self { root }
    }

    /// A project whose entry point registers the SQL migration runner, which
    /// `auth` and `make:mfa` require.
    fn with_migration_runner() -> Self {
        let project = Self::new();
        fs::write(
            project.path("src/main.rs"),
            "pub mod migrations;\n\nfn main() {\n    rullst::artisan!(crate::migrations::get_migrations());\n}\n",
        )
        .expect("migration runner entry point");
        project
    }

    fn run(&self, arguments: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_rullst"))
            .current_dir(&self.root)
            .args(arguments)
            .env("RULLST_DISABLE_UPDATE_CHECK", "1")
            .env("NO_COLOR", "1")
            .output()
            .unwrap_or_else(|error| panic!("run {arguments:?}: {error}"))
    }

    fn succeeds(&self, arguments: &[&str]) -> String {
        let output = self.run(arguments);
        let text = text(&output);
        assert!(output.status.success(), "{arguments:?} failed:\n{text}");
        text
    }

    fn fails(&self, arguments: &[&str]) -> String {
        let output = self.run(arguments);
        let text = text(&output);
        assert!(!output.status.success(), "{arguments:?} passed:\n{text}");
        text
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    fn read(&self, relative: &str) -> String {
        fs::read_to_string(self.path(relative))
            .unwrap_or_else(|error| panic!("{relative}: {error}"))
    }

    fn migrations_ending_with(&self, suffix: &str) -> Vec<PathBuf> {
        let directory = self.path("src/migrations");
        if !directory.exists() {
            return Vec::new();
        }
        fs::read_dir(directory)
            .expect("migration directory")
            .map(|entry| entry.expect("migration entry").path())
            .filter(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.ends_with(suffix))
            })
            .collect()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn assert_unchanged(project: &Project, relative: &str, expected: &str) {
    assert_eq!(project.read(relative), expected, "{relative} was replaced");
}

#[test]
fn repeated_model_and_resource_scaffolds_keep_one_create_migration() {
    let project = Project::new();
    project.succeeds(&["make:model", "Post", "--migration"]);
    assert_eq!(project.migrations_ending_with("_create_posts.rs").len(), 1);
    let model = project.read("src/models/post.rs");

    let resource = project.succeeds(&["make:resource", "Post"]);
    assert!(
        resource.contains("Skipping the create migration"),
        "{resource}"
    );
    project.succeeds(&["make:model", "Post", "-m"]);
    assert_eq!(project.migrations_ending_with("_create_posts.rs").len(), 1);
    assert_unchanged(&project, "src/models/post.rs", &model);

    // A starter-owned `_table` migration also counts as the table's creator.
    fs::write(
        project.path("src/migrations/m20260601000000_create_users_table.rs"),
        "// starter migration\n",
    )
    .expect("starter migration");
    project.succeeds(&["make:model", "User", "--migration"]);
    assert!(
        project
            .migrations_ending_with("_create_users.rs")
            .is_empty()
    );
    assert!(project.path("src/models/user.rs").is_file());
}

fn sqlite_database(project: &Project) -> String {
    let path = project.path("introspection.sqlite");
    let portable_path = path.to_string_lossy().replace('\\', "/");
    #[cfg(windows)]
    let url = format!("sqlite:///{portable_path}?mode=rwc");
    #[cfg(not(windows))]
    let url = format!("sqlite://{portable_path}?mode=rwc");
    tokio::runtime::Runtime::new()
        .expect("SQLite fixture runtime")
        .block_on(async {
            let pool = sqlx::SqlitePool::connect(&url)
                .await
                .expect("SQLite fixture connection");
            sqlx::query("CREATE TABLE accounts (id INTEGER PRIMARY KEY, name TEXT NOT NULL)")
                .execute(&pool)
                .await
                .expect("SQLite fixture schema");
            pool.close().await;
        });
    url
}

#[test]
fn database_model_generation_keeps_existing_models_and_module_declarations() {
    let project = Project::new();
    let url = sqlite_database(&project);
    fs::create_dir_all(project.path("src/models")).expect("models directory");
    let index = "pub mod user;\npub mod subscription;";
    fs::write(project.path("src/models/mod.rs"), index).expect("module index");
    fs::write(project.path("src/models/accounts.rs"), "// customized\n").expect("model");
    let arguments = ["generate:models", "--driver", "sqlite", "--url", &url];

    let refused = project.fails(&arguments);
    assert!(refused.contains("refusing to overwrite"), "{refused}");
    assert!(refused.contains("accounts.rs"), "{refused}");
    assert_unchanged(&project, "src/models/accounts.rs", "// customized\n");
    assert_unchanged(&project, "src/models/mod.rs", index);

    fs::remove_file(project.path("src/models/accounts.rs")).expect("move model aside");
    project.succeeds(&["make:models-from-db", "--driver", "sqlite", "--url", &url]);
    assert_eq!(
        project.read("src/models/mod.rs"),
        "pub mod user;\npub mod subscription;\npub mod accounts;\n"
    );
    assert!(
        project
            .read("src/models/accounts.rs")
            .contains("pub id: i32")
    );
}

#[test]
fn kubernetes_manifests_are_never_replaced_or_written_through_links() {
    let project = Project::new();
    project.succeeds(&["make:k8s"]);
    let customized = "# customized registry and secrets\n";
    fs::write(project.path("k8s/deployment.yaml"), customized).expect("custom manifest");
    fs::remove_file(project.path("k8s/ingress.yaml")).expect("remove one manifest");
    let refused = project.fails(&["make:k8s"]);
    assert!(refused.contains("k8s/deployment.yaml"), "{refused}");
    assert_unchanged(&project, "k8s/deployment.yaml", customized);
    assert!(
        !project.path("k8s/ingress.yaml").exists(),
        "a refused run must not write any manifest"
    );

    #[cfg(unix)]
    {
        let linked = Project::new();
        let outside = linked.path("outside");
        fs::create_dir_all(&outside).expect("outside directory");
        std::os::unix::fs::symlink(&outside, linked.path("k8s")).expect("k8s link");
        assert!(linked.fails(&["make:k8s"]).contains("symlink"));
        assert_eq!(fs::read_dir(&outside).expect("outside").count(), 0);
    }
}

#[test]
fn packaging_generators_name_the_binary_after_the_parsed_package() {
    // Line matching took the library name from a [lib] table before
    // [package], and `app` from `name="shop"` or kept a trailing comment.
    let project = Project::new();
    fs::write(
        project.path("Cargo.toml"),
        "[lib]\nname = \"shop_core\"\npath = \"src/lib.rs\"\n\n[package]\nname=\"shop\" # storefront\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrullst = \"13\"\n",
    )
    .expect("project manifest");
    project.succeeds(&["dockerize"]);
    let dockerfile = project.read("Dockerfile");
    assert!(
        dockerfile.contains("/app/target/release/shop /app/shop\n"),
        "{dockerfile}"
    );
    assert!(dockerfile.contains("CMD [\"/app/shop\"]"), "{dockerfile}");
}

#[test]
fn packaging_generators_refuse_to_replace_customized_files() {
    let project = Project::new();
    let customized = "# customized\n";
    fs::write(project.path("Dockerfile"), customized).expect("custom packaging file");
    let refused = project.fails(&["dockerize"]);
    assert!(refused.contains("refusing to overwrite"), "{refused}");
    assert_unchanged(&project, "Dockerfile", customized);

    #[cfg(unix)]
    {
        let linked = Project::new();
        let outside = linked.path("outside-ignore");
        std::os::unix::fs::symlink(&outside, linked.path(".dockerignore"))
            .expect("dangling .dockerignore link");
        assert!(linked.fails(&["dockerize"]).contains("symlink"));
        assert!(!linked.path("Dockerfile").exists());
        assert!(!outside.exists());
    }
}

#[test]
fn auth_scaffold_never_replaces_account_files_or_duplicates_the_users_table() {
    let customized = Project::with_migration_runner();
    fs::create_dir_all(customized.path("src/models")).expect("models directory");
    let model = "// customized User with NexusModel\n";
    fs::write(customized.path("src/models/user.rs"), model).expect("custom model");
    let manifest = customized.read("Cargo.toml");
    let refused = customized.fails(&["auth"]);
    assert!(refused.contains("src/models/user.rs"), "{refused}");
    assert_unchanged(&customized, "src/models/user.rs", model);
    assert_unchanged(&customized, "Cargo.toml", &manifest);
    assert!(
        !customized
            .path("src/controllers/auth_controller.rs")
            .exists()
    );
    assert!(customized.migrations_ending_with(".rs").is_empty());

    let starter = Project::with_migration_runner();
    fs::create_dir_all(starter.path("src/migrations")).expect("migrations directory");
    let users = "// starter users table\n";
    let starter_migration = "src/migrations/m20260601000000_create_users_table.rs";
    fs::write(starter.path(starter_migration), users).expect("starter migration");
    // A users migration auth does not recognize is never extended.
    let refused = starter.fails(&["auth"]);
    assert!(
        refused.contains("refusing to change the users table"),
        "{refused}"
    );
    assert_unchanged(&starter, starter_migration, users);
    assert_eq!(
        starter
            .migrations_ending_with("_create_users_table.rs")
            .len(),
        1
    );
    assert!(!starter.path("src/models/user.rs").exists());

    let resets = Project::with_migration_runner();
    fs::create_dir_all(resets.path("src/migrations")).expect("migrations directory");
    let tokens = "// existing reset tokens table\n";
    let reset_migration = "src/migrations/m20260601000001_create_password_reset_tokens_table.rs";
    fs::write(resets.path(reset_migration), tokens).expect("reset migration");
    let refused = resets.fails(&["auth"]);
    assert!(
        refused.contains("second password_reset_tokens migration"),
        "{refused}"
    );
    assert_unchanged(&resets, reset_migration, tokens);
    assert!(!resets.path("src/models/user.rs").exists());

    // A second run finds every account file and writes nothing.
    let repeated = Project::with_migration_runner();
    repeated.succeeds(&["auth"]);
    let controller = repeated.read("src/controllers/auth_controller.rs");
    let again = repeated.succeeds(&["auth"]);
    assert!(
        again.contains("Authentication is already scaffolded"),
        "{again}"
    );
    assert!(again.contains("nothing was written"), "{again}");
    assert_eq!(
        repeated
            .migrations_ending_with("_create_users_table.rs")
            .len(),
        1
    );
    assert_eq!(
        repeated
            .migrations_ending_with("_create_password_reset_tokens_table.rs")
            .len(),
        1
    );
    assert_unchanged(&repeated, "src/controllers/auth_controller.rs", &controller);
}

#[test]
fn auth_scaffold_enables_auth_registers_modules_and_rejects_turso() {
    let project = Project::with_migration_runner();
    project.succeeds(&["auth"]);
    // The sessions migration references `users`, which this run creates, so
    // its name sorts after the users migration's (#827).
    let users = project.migrations_ending_with("_create_users_table.rs");
    let sessions = project.migrations_ending_with("_create_rullst_auth_sessions_table.rs");
    assert_eq!((users.len(), sessions.len()), (1, 1));
    assert!(
        users[0].file_name() < sessions[0].file_name(),
        "{users:?} {sessions:?}"
    );
    let manifest: toml::Value = toml::from_str(&project.read("Cargo.toml")).expect("manifest");
    let features = manifest["dependencies"]["rullst"]["features"]
        .as_array()
        .expect("rullst features");
    for feature in ["orm", "auth", "mail"] {
        assert!(features.iter().any(|value| value.as_str() == Some(feature)));
    }
    let root = project.read("src/main.rs");
    for module in ["controllers", "middlewares", "models", "pages"] {
        assert!(root.contains(&format!("pub mod {module};")), "{root}");
    }
    for (index, module) in [
        ("src/controllers/mod.rs", "auth_controller"),
        ("src/controllers/mod.rs", "password_controller"),
        ("src/middlewares/mod.rs", "auth_middleware"),
        ("src/models/mod.rs", "user"),
        ("src/models/mod.rs", "password_reset"),
        ("src/pages/mod.rs", "auth"),
    ] {
        assert!(project.read(index).contains(&format!("pub mod {module};")));
    }
    let resets = project.migrations_ending_with("_create_password_reset_tokens_table.rs");
    assert_eq!(resets.len(), 1);
    let reset_module = resets[0]
        .file_stem()
        .and_then(|stem| stem.to_str())
        .expect("migration name");
    assert!(
        project
            .read("src/migrations/mod.rs")
            .contains(&format!("{reset_module}::MigrationImpl"))
    );
    syn::parse_file(&root).expect("registered root module parses");

    let turso = Project::new();
    fs::write(
        turso.path("Cargo.toml"),
        concat!("[package]\nname = \"turso-fixture\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrullst = { version = \"=", env!("CARGO_PKG_VERSION"), "\", features = [\"orm\", \"orm-turso\"] }\n"),
    )
    .expect("Turso manifest");
    let refused = turso.fails(&["auth"]);
    assert!(refused.contains("Turso-primary"), "{refused}");
    assert!(!turso.path("src/migrations").exists());
    assert!(!turso.path("src/models").exists());
}

#[test]
fn mfa_scaffold_is_server_side_registered_and_never_overwrites() {
    let project = Project::with_migration_runner();
    project.succeeds(&["auth"]);
    // The project's own modules in the migrations index survive the scaffold.
    let index = project.read("src/migrations/mod.rs");
    fs::write(
        project.path("src/migrations/mod.rs"),
        format!("{index}\npub mod seeds;\n"),
    )
    .expect("project module in the migrations index");
    fs::write(project.path("src/migrations/seeds.rs"), "").expect("seeds module");
    project.succeeds(&["make:mfa"]);
    let index = project.read("src/migrations/mod.rs");
    assert!(index.contains("\npub mod seeds;\n"), "{index}");
    assert!(!index.contains("seeds::MigrationImpl"), "{index}");
    assert!(!index.contains("Do not edit manually"), "{index}");
    let controller = project.read("src/controllers/mfa.rs");
    // The first line is what an earlier `make:oauth` looks for.
    assert!(controller.contains("\npub use challenge::second_step;\n"));
    assert!(controller.contains("\npub use challenge::second_step_at;\n"));
    let factor = project.read("src/controllers/mfa/factor.rs");
    assert!(factor.contains("verify_totp_step_after"));
    assert!(!factor.contains("pub secret: String,\n    pub code"));
    // The password sign-in of `cargo rullst auth` asks for the code.
    assert!(project.read("src/controllers/auth_controller.rs").contains(
        "crate::controllers::mfa::second_step_at(user.id, user.session_epoch, \"/dashboard\")"
    ));
    assert!(project.read("src/pages/mod.rs").contains("pub mod mfa;"));
    assert!(
        project
            .read("src/controllers/mod.rs")
            .contains("pub mod mfa;")
    );
    assert!(
        project
            .read("src/migrations/mod.rs")
            .contains("create_user_mfa_factors_table")
    );
    let manifest: toml::Value = toml::from_str(&project.read("Cargo.toml")).expect("manifest");
    let features = manifest["dependencies"]["rullst"]["features"]
        .as_array()
        .expect("rullst features");
    assert!(
        features
            .iter()
            .any(|value| value.as_str() == Some("security"))
    );

    let refused = project.fails(&["make:mfa"]);
    assert!(refused.contains("src/controllers/mfa.rs"), "{refused}");
    assert_unchanged(&project, "src/controllers/mfa.rs", &controller);
    assert_eq!(
        project
            .migrations_ending_with("_create_user_mfa_factors_table.rs")
            .len(),
        1
    );

    let customized = Project::with_migration_runner();
    fs::create_dir_all(customized.path("src/controllers")).expect("controllers directory");
    fs::write(customized.path("src/controllers/mfa.rs"), "// mine\n").expect("custom MFA");
    customized.fails(&["make:mfa"]);
    assert_unchanged(&customized, "src/controllers/mfa.rs", "// mine\n");
    assert!(customized.migrations_ending_with(".rs").is_empty());
}

#[test]
fn account_scaffolds_refuse_projects_without_a_migration_runner() {
    // A `--no-database` starter: the users migration would never compile or run.
    let project = Project::new();
    let manifest = project.read("Cargo.toml");
    let main = project.read("src/main.rs");
    for command in ["auth", "make:mfa"] {
        let refused = project.fails(&[command]);
        assert!(refused.contains("no migration runner"), "{refused}");
        assert_unchanged(&project, "Cargo.toml", &manifest);
        assert_unchanged(&project, "src/main.rs", &main);
        for generated in ["src/migrations", "src/models", "src/controllers"] {
            assert!(
                !project.path(generated).exists(),
                "{command} wrote {generated}"
            );
        }
    }

    let project = Project::with_migration_runner();
    project.succeeds(&["auth"]);
    for source in ["src/models/user.rs", "src/controllers/auth_controller.rs"] {
        let source = project.read(source);
        assert!(!source.contains("rullst_orm"), "{source}");
    }
}

/// A `get_migrations()` that is the project's own code is never replaced: each
/// command writes its files, then fails with the lines to add.
#[test]
fn commands_leave_an_own_get_migrations_alone_and_name_the_missing_lines() {
    const INDEX: &str = "src/migrations/mod.rs";
    for ending in ["\n", "\r\n"] {
        let project = Project::with_migration_runner();
        fs::create_dir_all(project.path("src/migrations")).expect("migrations");
        fs::write(project.path("src/migrations/plugin.rs"), "").expect("plugin");
        let own = "pub mod plugin;\n\npub fn get_migrations() -> Vec<Box<dyn rullst::db::schema::Migration>> {\n    let mut all = vec![];\n    all.extend(plugin::migrations());\n    all\n}\n".replace('\n', ending);
        fs::write(project.path(INDEX), &own).expect("own index");
        for (command, suffixes) in [
            (&["make:migration", "add_index"][..], &["_add_index.rs"][..]),
            (
                &["make:model", "Post", "--migration"],
                &["_create_posts.rs"],
            ),
            (
                &["auth"],
                &[
                    "_create_users_table.rs",
                    "_create_password_reset_tokens_table.rs",
                    "_create_rullst_auth_sessions_table.rs",
                ],
            ),
            (&["make:mfa"], &["_create_user_mfa_factors_table.rs"]),
            (&["make:chat"], &["_create_realtime_chat_tables.rs"]),
        ] {
            let message = project.fails(command);
            assert_eq!(project.read(INDEX), own, "{command:?}");
            for suffix in suffixes {
                let written = project.migrations_ending_with(suffix);
                assert_eq!(written.len(), 1, "{command:?}: {suffix}");
                let module = written[0]
                    .file_stem()
                    .and_then(|stem| stem.to_str())
                    .expect("migration name");
                for step in [
                    format!("Box::new({module}::MigrationImpl)"),
                    format!("pub mod {module};"),
                ] {
                    assert!(message.contains(&step), "{command:?}: {step}\n{message}");
                }
            }
        }
        // The whole command ran, and one without a migration succeeds.
        assert!(project.read("src/controllers/mod.rs").contains("mfa"));
        project.succeeds(&["make:controller", "Post"]);
    }
}

/// A `mod.rs` that does not parse stops a command before its first write.
#[test]
fn commands_write_nothing_beside_a_migration_index_with_a_syntax_error() {
    let project = Project::with_migration_runner();
    project.succeeds(&["auth"]);
    let index = project.path("src/migrations/mod.rs");
    let broken = format!("{}pub mod seeds\n", project.read("src/migrations/mod.rs"));
    fs::write(&index, &broken).expect("broken index");
    let sources = || {
        [
            "src",
            "src/migrations",
            "src/models",
            "src/controllers",
            "src/pages",
        ]
        .into_iter()
        .flat_map(|directory| fs::read_dir(project.path(directory)).expect(directory))
        .map(|entry| entry.expect("source entry").path())
        .map(|path| (fs::read_to_string(&path).unwrap_or_default(), path))
        .collect::<std::collections::BTreeSet<_>>()
    };
    let before = sources();
    for command in [
        &["make:migration", "add_index"][..],
        &["make:model", "Post", "--migration"],
        &["make:resource", "Post"],
        &["auth"],
        &["make:mfa"],
        &["make:oauth", "google"],
        &["make:billing"],
        &["make:chat"],
        &["make:chat-session"],
        &["make:migration:auto"],
    ] {
        let message = project.fails(command);
        assert!(
            message.contains("nothing was written"),
            "{command:?}: {message}"
        );
        assert_eq!(sources(), before, "{command:?}");
    }
    project.succeeds(&["make:controller", "Post"]);
}
