use super::*;
use crate::blueprints::BLANK_BLUEPRINT_ID;

#[test]
fn generated_environment_uses_the_canonical_rullst_name() {
    let root = std::env::temp_dir().join(format!("rullst-env-name-{}", rand::random::<u64>()));
    fs::create_dir_all(&root).expect("temporary project");

    generate_env_and_configs(
        &root,
        false,
        "Sqlite",
        &[],
        BLANK_BLUEPRINT_ID,
        "0123456789abcdef0123456789abcdef",
    )
    .expect("environment scaffold");

    for filename in [".env", ".env.example"] {
        let generated =
            fs::read_to_string(root.join(filename)).expect("generated environment file");
        assert!(generated.contains("RULLST_ENV=development"));
        assert!(!generated.contains("APP_ENV="));
        // An empty MAIL_FROM is unset; the driver stays a comment so the
        // development log fallback keeps working when the file is loaded.
        assert!(generated.contains("\nMAIL_FROM=\n"));
        assert!(generated.contains("\n# MAIL_DRIVER=resend\n"));
        assert!(
            !generated
                .lines()
                .any(|line| line.starts_with("MAIL_DRIVER="))
        );
    }

    fs::remove_dir_all(root).expect("temporary project cleanup");
}

#[test]
fn host_linker_selection_stays_out_of_the_repository() {
    let root = tempfile::tempdir().expect("temporary project");
    generate_env_and_configs(
        root.path(),
        false,
        "Sqlite",
        &[],
        BLANK_BLUEPRINT_ID,
        "0123456789abcdef0123456789abcdef",
    )
    .expect("environment scaffold");

    let config = fs::read_to_string(root.path().join(".cargo/config.toml")).expect("Cargo config");
    assert!(config.contains("Host-local"));
    let gitignore = fs::read_to_string(root.path().join(".gitignore")).expect("gitignore");
    assert!(gitignore.lines().any(|line| line == "/.cargo/config.toml"));
}

#[test]
fn selected_persistence_integrations_get_offline_safe_development_values() {
    let root = std::env::temp_dir().join(format!("rullst-polyglot-env-{}", rand::random::<u64>()));
    fs::create_dir_all(&root).expect("temporary project");

    generate_env_and_configs(
        &root,
        true,
        "MariaDB",
        &[PolyglotIntegration::Turso, PolyglotIntegration::SurrealDb],
        BLANK_BLUEPRINT_ID,
        "0123456789abcdef0123456789abcdef",
    )
    .expect("polyglot environment scaffold");

    let development = fs::read_to_string(root.join(".env")).expect("development env");
    let example = fs::read_to_string(root.join(".env.example")).expect("example env");
    assert!(development.contains("DATABASE_URL=mysql://"));
    assert!(development.contains("TURSO_DATABASE_URL=mock_local"));
    assert!(!development.contains("MONGODB_URL") && !development.contains("DUCKDB_PATH"));
    assert!(!development.contains("QDRANT_URL") && !example.contains("QDRANT_URL"));
    assert!(development.contains("SURREALDB_URL=mock_local"));
    assert!(example.contains("TURSO_DATABASE_URL=\n"));
    assert!(example.contains("SURREALDB_URL=\n"));

    fs::remove_dir_all(root).expect("temporary project cleanup");
}

#[test]
fn turso_primary_has_no_fictitious_sqlx_database_url() {
    let root = std::env::temp_dir().join(format!("rullst-turso-env-{}", rand::random::<u64>()));
    fs::create_dir_all(&root).expect("temporary project");

    generate_env_and_configs(
        &root,
        true,
        "Turso",
        &[PolyglotIntegration::Turso],
        BLANK_BLUEPRINT_ID,
        "0123456789abcdef0123456789abcdef",
    )
    .expect("Turso-primary environment scaffold");

    let development = fs::read_to_string(root.join(".env")).expect("development env");
    assert!(
        !development
            .lines()
            .any(|line| line.starts_with("DATABASE_URL="))
    );
    assert!(development.contains("TURSO_DATABASE_URL=mock_local"));
    assert!(development.contains("TURSO_OFFLINE_PATH=turso-development.db"));
    let rullst_toml = fs::read_to_string(root.join("Rullst.toml")).expect("Rullst.toml");
    assert!(!rullst_toml.contains("[database]"));
    let parsed = rullst_core::config::RullstConfig::from_toml(&rullst_toml).expect("valid TOML");
    assert_eq!(
        parsed.app.behavior,
        rullst_core::config::BehaviorVersion::V13_1
    );
    assert!(parsed.database.url.is_none());

    fs::remove_dir_all(root).expect("temporary project cleanup");
}

#[test]
fn account_starters_list_the_origin_of_password_reset_links() {
    for (blueprint, listed) in [
        (crate::blueprints::SAAS_BLUEPRINT_ID, true),
        (BLANK_BLUEPRINT_ID, false),
    ] {
        let root = tempfile::tempdir().expect("temporary project");
        generate_env_and_configs(
            root.path(),
            false,
            "Sqlite",
            &[],
            blueprint,
            "0123456789abcdef0123456789abcdef",
        )
        .expect("environment scaffold");
        for filename in [".env", ".env.example"] {
            let generated =
                fs::read_to_string(root.path().join(filename)).expect("environment file");
            assert_eq!(
                generated.contains("\nRULLST_PUBLIC_ORIGIN=\n"),
                listed,
                "{blueprint} {filename}"
            );
            assert_eq!(
                generated.contains(
                    "# Canonical HTTPS origin (no path) that password reset emails link to"
                ),
                listed,
                "{blueprint} {filename}"
            );
            assert_eq!(
                generated.contains(
                    "# Product name in the subject and heading of account emails; unset, the\n# package name is used.\nAPP_NAME=\n"
                ),
                listed,
                "{blueprint} {filename}"
            );
        }
    }
}

#[test]
fn the_json_api_token_is_random_in_env_and_empty_in_the_example() {
    let root = tempfile::tempdir().expect("temporary project");
    generate_env_and_configs(
        root.path(),
        false,
        "Sqlite",
        &[],
        BLANK_BLUEPRINT_ID,
        "0123456789abcdef0123456789abcdef",
    )
    .expect("environment scaffold");
    append_api_token(root.path()).expect("API token");

    let read = |file: &str| fs::read_to_string(root.path().join(file)).expect("environment file");
    let token = read(".env")
        .lines()
        .find_map(|line| line.strip_prefix("API_TOKEN=").map(str::to_owned))
        .expect("API_TOKEN entry");
    // `MachineEndpoint::bearer` accepts 32 to 200 graphic ASCII bytes.
    assert_eq!(token.len(), 48);
    assert!(token.bytes().all(|byte| byte.is_ascii_alphanumeric()));
    assert!(read(".env.example").ends_with("\nAPI_TOKEN=\n"));
}

/// Staging refuses empty billing credentials, so the development file names
/// the local fixture explicitly while the example stays empty.
#[test]
fn saas_billing_uses_explicit_mock_values_in_env_and_none_in_the_example() {
    let root = tempfile::tempdir().expect("temporary project");
    generate_env_and_configs(
        root.path(),
        true,
        "Sqlite",
        &[],
        SAAS_BLUEPRINT_ID,
        "0123456789abcdef0123456789abcdef",
    )
    .expect("SaaS environment scaffold");
    let read = |file: &str| fs::read_to_string(root.path().join(file)).expect("environment file");
    let (development, example) = (read(".env"), read(".env.example"));
    assert!(development.contains("\nBILLING_API_KEY=mock_billing_api_key\n"));
    assert!(development.contains("\nBILLING_WEBHOOK_SECRET=mock_billing_webhook_secret\n"));
    assert!(example.contains("\nBILLING_API_KEY=\nBILLING_WEBHOOK_SECRET=\n"));
    assert!(!development.contains("__BILLING") && !example.contains("__BILLING"));
}

#[test]
fn cargo_config_selects_the_linker_for_x86_64_and_aarch64_linux() {
    for linker in ["mold", "lld"] {
        let config: toml::Value = toml::from_str(&cargo_config(Some(linker))).expect("valid TOML");
        for target in LINUX_TARGETS {
            let flags = config["target"][target]["rustflags"]
                .as_array()
                .expect("rustflags array");
            assert!(
                flags.contains(&toml::Value::from(format!("link-arg=-fuse-ld={linker}"))),
                "{target}: {flags:?}"
            );
        }
    }
    let plain: toml::Value = toml::from_str(&cargo_config(None)).expect("valid TOML");
    for target in LINUX_TARGETS {
        assert_eq!(
            plain["target"][target]["rustflags"],
            toml::Value::from(vec!["-C", "split-debuginfo=unpacked"])
        );
    }
}

/// Blank and SaaS mount the monitor only after its commented wiring in
/// `src/main.rs` is enabled; their environment files name the token setting,
/// commented out, so nothing is configured by default.
#[test]
fn web_starters_list_the_monitor_token_commented_out() {
    for (blueprint, listed) in [(BLANK_BLUEPRINT_ID, true), (SAAS_BLUEPRINT_ID, true)] {
        let root = tempfile::tempdir().expect("temporary project");
        generate_env_and_configs(
            root.path(),
            true,
            "Sqlite",
            &[],
            blueprint,
            "0123456789abcdef0123456789abcdef",
        )
        .expect("environment scaffold");
        for filename in [".env", ".env.example"] {
            let generated = fs::read_to_string(root.path().join(filename)).expect(filename);
            assert_eq!(
                generated.contains(
                    "\n# ── Production monitor (off) ──\n# Bearer tokens for GET /_rullst/monitor/v1, read only after you uncomment\n# `with_monitor` in src/main.rs. Use at least 32 random bytes per token, e.g.\n# `openssl rand -base64 32`; separate several with commas. Guide:\n# https://rullst.github.io/Rullst/book/production-monitoring.html\n# RULLST_MONITOR_TOKENS=\n"
                ),
                listed,
                "{blueprint} {filename}"
            );
            assert!(
                !generated
                    .lines()
                    .any(|line| line.starts_with("RULLST_MONITOR_TOKENS")),
                "{blueprint} {filename}: the monitor stays unconfigured"
            );
        }
    }
}

/// No starter writes an empty database file: development creates `db.sqlite`
/// from `DATABASE_URL` on first start, and the container uses its volume.
#[test]
fn no_starter_writes_an_empty_database_file() {
    for (db_needed, provider) in [
        (true, "Sqlite"),
        // `--no-database` keeps the `Sqlite` provider name.
        (false, "Sqlite"),
        (true, "Postgres"),
        (true, "MySQL"),
        (true, "Turso"),
    ] {
        let root = tempfile::tempdir().expect("temporary project");
        generate_env_and_configs(
            root.path(),
            db_needed,
            provider,
            &[],
            BLANK_BLUEPRINT_ID,
            "0123456789abcdef0123456789abcdef",
        )
        .expect("environment scaffold");
        for name in ["rullst.db", "db.sqlite"] {
            assert!(
                !root.path().join(name).exists(),
                "{provider} with db_needed={db_needed}: {name}"
            );
        }
        if db_needed && provider == "Sqlite" {
            let env = std::fs::read_to_string(root.path().join(".env")).expect(".env");
            assert!(
                env.contains("DATABASE_URL=sqlite://db.sqlite?mode=rwc"),
                "{env}"
            );
        }
    }
}

/// New SQLite projects choose the write-ahead log in `Rullst.toml`, with the
/// reason and the way back on the line above; server databases get no key.
#[test]
fn sqlite_projects_choose_wal_in_rullst_toml() {
    for (provider, journal) in [("Sqlite", Some("wal")), ("Postgres", None), ("MySQL", None)] {
        let root = tempfile::tempdir().expect("temporary project");
        generate_env_and_configs(
            root.path(),
            true,
            provider,
            &[],
            BLANK_BLUEPRINT_ID,
            "0123456789abcdef0123456789abcdef",
        )
        .expect("environment scaffold");
        let text = fs::read_to_string(root.path().join("Rullst.toml")).expect("Rullst.toml");
        let config: toml::Table = toml::from_str(&text).expect("valid TOML");
        assert_eq!(
            config["database"]
                .get("sqlite_journal_mode")
                .and_then(toml::Value::as_str),
            journal,
            "{provider}"
        );
        assert_eq!(
            text.contains(SQLITE_WAL_SETTING),
            journal.is_some(),
            "{provider}"
        );
    }
    assert!(SQLITE_WAL_SETTING.starts_with("# WAL: "));
    assert!(SQLITE_WAL_SETTING.contains("set \"delete\" for a database on NFS/SMB storage"));
}

/// Each provider's connection string in the development and example
/// environment files; Turso and a database-free project get none.
#[test]
fn environment_files_name_the_database_url_of_the_chosen_provider() {
    for (provider, url) in [
        ("Postgres", "postgres://user:password@localhost:5432/db"),
        ("MySQL", "mysql://user:password@localhost:3306/db"),
        ("MariaDB", "mysql://user:password@localhost:3306/db"),
        ("Sqlite", "sqlite://db.sqlite?mode=rwc"),
    ] {
        let root = tempfile::tempdir().expect("temporary project");
        generate_env_and_configs(
            root.path(),
            true,
            provider,
            &[],
            BLANK_BLUEPRINT_ID,
            "0123456789abcdef0123456789abcdef",
        )
        .expect("environment scaffold");
        for filename in [".env", ".env.example"] {
            let generated = fs::read_to_string(root.path().join(filename)).expect("environment");
            let urls: Vec<&str> = generated
                .lines()
                .filter(|line| line.starts_with("DATABASE_URL="))
                .collect();
            assert_eq!(
                urls,
                [format!("DATABASE_URL={url}")],
                "{provider} {filename}"
            );
        }
    }
}

/// Runs the scaffold in the project that a parent test names; otherwise does
/// nothing. The parent controls `PATH`, which `has_binary` searches.
#[cfg(target_os = "linux")]
#[test]
fn linker_child_fixture() {
    let Some(project) = std::env::var_os("RULLST_LINKER_PROJECT") else {
        return;
    };
    generate_env_and_configs(
        Path::new(&project),
        false,
        "Sqlite",
        &[],
        BLANK_BLUEPRINT_ID,
        "0123456789abcdef0123456789abcdef",
    )
    .expect("environment scaffold");
}

/// The linker named in the generated `.cargo/config.toml` when only the given
/// programs are on `PATH` (and a `which` that looks them up there).
#[cfg(target_os = "linux")]
fn linker_with(programs: &[&str]) -> Vec<String> {
    use std::os::unix::fs::PermissionsExt;
    let tools = tempfile::tempdir().expect("fake programs");
    let project = tempfile::tempdir().expect("temporary project");
    let write = |name: &str, body: &str| {
        let path = tools.path().join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).expect("fake program");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("executable");
        // Another test's fork may briefly hold the new file open for writing
        // (ETXTBSY); run it once so the child never sees that.
        for _ in 0..100 {
            match std::process::Command::new(&path).arg("probe").output() {
                Err(error) if error.raw_os_error() == Some(26) => {
                    std::thread::sleep(std::time::Duration::from_millis(20));
                }
                _ => return,
            }
        }
        panic!("{name} stayed busy");
    };
    write(
        "which",
        "IFS=:\nfor dir in $PATH; do [ -x \"$dir/$1\" ] && exit 0; done\nexit 1",
    );
    for program in programs {
        write(program, "exit 0");
    }
    let output = std::process::Command::new(std::env::current_exe().expect("test binary"))
        .args([
            "--exact",
            "generators::project::env_config::tests::linker_child_fixture",
        ])
        .env("PATH", tools.path())
        .env("RULLST_LINKER_PROJECT", project.path())
        .stdin(std::process::Stdio::null())
        .output()
        .expect("child test process");
    assert!(output.status.success(), "{output:?}");
    let config: toml::Value = toml::from_str(
        &fs::read_to_string(project.path().join(".cargo/config.toml")).expect("config"),
    )
    .expect("valid TOML");
    config["target"]["x86_64-unknown-linux-gnu"]["rustflags"]
        .as_array()
        .expect("rustflags array")
        .iter()
        .filter_map(|flag| flag.as_str()?.strip_prefix("link-arg=-fuse-ld="))
        .map(str::to_string)
        .collect()
}

/// A new project's `.cargo/config.toml` selects mold when the machine has it,
/// else lld or lld-link, else no linker.
#[cfg(target_os = "linux")]
#[test]
fn the_linker_comes_from_the_programs_found_on_the_machine() {
    assert_eq!(linker_with(&[]), Vec::<String>::new());
    assert_eq!(linker_with(&["mold"]), ["mold"]);
    assert_eq!(linker_with(&["mold", "lld", "lld-link"]), ["mold"]);
    assert_eq!(linker_with(&["lld"]), ["lld"]);
    assert_eq!(linker_with(&["lld-link"]), ["lld"]);
}

#[test]
fn new_projects_set_app_behavior_13_1_in_rullst_toml() {
    for (db_needed, db_provider, blueprint) in [
        (false, "Sqlite", BLANK_BLUEPRINT_ID),
        (true, "Sqlite", BLANK_BLUEPRINT_ID),
        (true, "Postgres", crate::blueprints::SAAS_BLUEPRINT_ID),
    ] {
        let root = tempfile::tempdir().expect("temporary project");
        generate_env_and_configs(
            root.path(),
            db_needed,
            db_provider,
            &[],
            blueprint,
            "0123456789abcdef0123456789abcdef",
        )
        .expect("environment scaffold");
        let text = fs::read_to_string(root.path().join("Rullst.toml")).expect("Rullst.toml");
        let parsed =
            rullst_core::config::RullstConfig::from_toml(&text).expect("valid Rullst.toml");
        assert_eq!(
            parsed.app.behavior,
            rullst_core::config::BehaviorVersion::V13_1
        );
        // The comment names each of the changes the setting switches on.
        let comment = text
            .split("behavior = \"13.1\"")
            .next()
            .expect("comment before the setting");
        for change in [
            "RULLST_ENV",
            "Extension<SecurityConfig>",
            "the WAF adds rules",
            "Server::rate_limit",
            "CSRF cookie is not set",
            "transactions are strict",
            "migration-v13.html#what-app-behavior--131-switches",
        ] {
            assert!(comment.contains(change), "{change}: {comment}");
        }
    }
}
