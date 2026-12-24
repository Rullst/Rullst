//! Unit tests for Artisan CLI argument translation and Studio endpoints.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::artisan::runner::{ArtisanError, run_artisan_command, translate_artisan_args};
use crate::artisan::studio_server::{
    handle_rollback_migrations, handle_run_migrations, handle_run_seeders,
};
use crate::artisan::studio_views::{
    is_ai_configured, studio_ai_handler, studio_capital_handler, studio_data_handler,
    studio_home_handler, studio_security_handler, studio_telemetry_handler, studio_traces_handler,
};
use crate::server::ServerError;
use crate::server::database_url::{resolve_project_database, resolve_project_database_url};

#[test]
fn test_translate_artisan_args_none() {
    // No args
    assert!(translate_artisan_args(&[]).is_none());
    // Only 1 arg (the binary name)
    assert!(translate_artisan_args(&["cargo-rullst".to_string()]).is_none());
    // Non-matching command
    assert!(translate_artisan_args(&["cargo-rullst".to_string(), "run".to_string()]).is_none());
}

#[test]
fn test_translate_artisan_args_translation() {
    let args = vec!["artisan".to_string(), "db:migrate".to_string()];
    let expected = vec!["artisan".to_string(), "migrate".to_string()];
    assert_eq!(translate_artisan_args(&args), Some(expected));

    let args_rollback = vec!["artisan".to_string(), "db:rollback".to_string()];
    let expected_rollback = vec!["artisan".to_string(), "migrate:rollback".to_string()];
    assert_eq!(
        translate_artisan_args(&args_rollback),
        Some(expected_rollback)
    );

    let args_with_extra = vec![
        "artisan".to_string(),
        "db:migrate".to_string(),
        "--force".to_string(),
    ];
    let expected_with_extra = vec![
        "artisan".to_string(),
        "migrate".to_string(),
        "--force".to_string(),
    ];
    assert_eq!(
        translate_artisan_args(&args_with_extra),
        Some(expected_with_extra)
    );
}

#[tokio::test]
async fn test_check_and_run_artisan_noop() {
    // Calling check_and_run_artisan in test execution should return Ok(())
    // because the command line arguments won't match any artisan commands.
    let result = check_and_run_artisan(vec![], vec![]).await;
    assert!(result.is_ok());
}

#[tokio::test]
async fn test_all_studio_views_and_api_handlers() {
    let _ = is_ai_configured();

    // 1. Home Control Center
    let home_html = studio_home_handler().await;
    assert!(home_html.0.contains("Control Center"));

    // 2. Data / Database Tools
    let data_html = studio_data_handler().await;
    assert!(data_html.0.contains("Database Tools") || data_html.0.contains("Database"));

    // 3. AI Playground
    let ai_html = studio_ai_handler().await;
    assert!(ai_html.0.contains("AI Playground") || ai_html.0.contains("AI"));

    // 4. Telemetry
    let telem_html = studio_telemetry_handler().await;
    assert!(telem_html.0.contains("Telemetry") || telem_html.0.contains("Radar"));

    // 5. Capital
    let cap_html = studio_capital_handler().await;
    assert!(cap_html.0.contains("Capital") || cap_html.0.contains("Revenue"));

    // 6. Security Threat Radar
    let sec_html = studio_security_handler().await;
    assert!(sec_html.0.contains("Threat Radar") || sec_html.0.contains("Security"));

    // 7. Process-local span records
    let trace_html = studio_traces_handler().await;
    assert!(trace_html.0.contains("Local Span Records"));
    assert!(trace_html.0.contains("SpanCollector"));
}

async fn assert_registry_operation_fails_closed(
    response: impl axum::response::IntoResponse,
    operation: &str,
) {
    let response = response.into_response();
    assert_eq!(response.status(), axum::http::StatusCode::NOT_IMPLEMENTED);
    assert_eq!(
        response.headers().get(axum::http::header::CONTENT_TYPE),
        Some(&axum::http::HeaderValue::from_static("application/json"))
    );
    let body = axum::body::to_bytes(response.into_body(), 4 * 1024)
        .await
        .expect("bounded Studio registry error body");
    let payload: serde_json::Value =
        serde_json::from_slice(&body).expect("Studio registry error JSON");
    assert_eq!(payload["success"], false);
    assert!(
        payload["message"]
            .as_str()
            .is_some_and(|message| message.contains(operation))
    );
    assert!(
        payload["message"]
            .as_str()
            .is_some_and(|message| message.contains("explicitly supplied application registry"))
    );
}

#[tokio::test]
async fn studio_mutations_never_claim_success_without_an_application_registry() {
    assert_registry_operation_fails_closed(handle_run_migrations().await, "run migrations").await;
    assert_registry_operation_fails_closed(
        handle_rollback_migrations().await,
        "roll back migrations",
    )
    .await;
    assert_registry_operation_fails_closed(handle_run_seeders().await, "run seeders").await;
}

/// A process environment containing at most `DATABASE_URL`.
fn environment(
    database_url: Option<&'static str>,
) -> impl Fn(&str) -> Result<Option<String>, ServerError> {
    move |name| {
        Ok(database_url
            .filter(|_| name == "DATABASE_URL")
            .map(str::to_string))
    }
}

/// A unique project directory under the system temporary directory, removed on drop.
struct ProjectDir(std::path::PathBuf);

impl ProjectDir {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
}

impl Drop for ProjectDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn project(dotenv: Option<&str>, rullst_toml: Option<&str>) -> ProjectDir {
    let project =
        ProjectDir(std::env::temp_dir().join(format!("rullst-artisan-{}", uuid::Uuid::new_v4())));
    std::fs::create_dir_all(project.path()).expect("temporary project");
    if let Some(dotenv) = dotenv {
        std::fs::write(project.path().join(".env"), dotenv).expect(".env");
    }
    if let Some(rullst_toml) = rullst_toml {
        std::fs::write(project.path().join("Rullst.toml"), rullst_toml).expect("Rullst.toml");
    }
    project
}

#[tokio::test]
async fn artisan_database_url_uses_server_precedence() {
    let project = project(
        Some("DATABASE_URL=sqlite://stale-dev.db\n"),
        Some("[database]\nurl = \"sqlite://from-toml.db\"\n"),
    );
    let resolve = |explicit: Option<&'static str>, database_url: Option<&'static str>| {
        resolve_project_database_url(project.path(), explicit, environment(database_url))
    };

    // A deployment's process environment wins over a stale `.env`.
    assert_eq!(
        resolve(None, Some("postgres://prod"))
            .await
            .unwrap()
            .as_deref(),
        Some("postgres://prod")
    );
    // `.env` supplies the URL only when the process environment has none.
    assert_eq!(
        resolve(None, None).await.unwrap().as_deref(),
        Some("sqlite://stale-dev.db")
    );
    // A `Server::with_db` value wins over every file and variable.
    assert_eq!(
        resolve(Some("postgres://explicit"), Some("postgres://prod"))
            .await
            .unwrap()
            .as_deref(),
        Some("postgres://explicit")
    );

    let toml_only = self::project(None, Some("[database]\nurl = \"sqlite://from-toml.db\"\n"));
    assert_eq!(
        resolve_project_database_url(toml_only.path(), None, environment(None))
            .await
            .unwrap()
            .as_deref(),
        Some("sqlite://from-toml.db")
    );
}

/// Artisan applies the `[database]` pool settings of `Rullst.toml` as
/// `Server` does, so `db:migrate` on a new database already sets its journal.
#[tokio::test]
async fn artisan_reads_the_sqlite_journal_mode_of_rullst_toml() {
    use rullst_orm::{OrmConfig, SqliteJournalMode};
    let wal = project(
        None,
        Some("[database]\nurl = \"sqlite://app.db\"\nsqlite_journal_mode = \"wal\"\n"),
    );
    let (url, config) = resolve_project_database(wal.path(), None, environment(None))
        .await
        .unwrap();
    assert_eq!(url.as_deref(), Some("sqlite://app.db"));
    assert_eq!(
        config,
        OrmConfig::default().with_sqlite_journal_mode(SqliteJournalMode::Wal)
    );

    // Without the key nothing is set: existing projects keep their journal.
    let plain = project(None, Some("[database]\nurl = \"sqlite://app.db\"\n"));
    let (_, config) = resolve_project_database(plain.path(), None, environment(None))
        .await
        .unwrap();
    assert_eq!(config, OrmConfig::default());
}

/// The pool size, query timeout and single-statement save of `Rullst.toml`
/// reach the pool that Artisan (and `Server`) opens; a value out of range
/// stops it first.
#[tokio::test]
async fn artisan_reads_the_pool_settings_of_rullst_toml() {
    use rullst_orm::OrmConfig;
    let sized = project(
        None,
        Some(
            "[database]\nurl = \"sqlite://app.db\"\nmax_connections = 24\nquery_timeout_seconds = 0\nsingle_statement_save = true\n",
        ),
    );
    let (_, config) = resolve_project_database(sized.path(), None, environment(None))
        .await
        .unwrap();
    assert_eq!(
        config,
        OrmConfig::default()
            .with_max_connections(24)
            .with_query_timeout_seconds(0)
            .with_single_statement_save(true)
    );

    // `[app] behavior` decides whether ended transactions are reported.
    for (behavior, expected) in [
        ("13.0", OrmConfig::default()),
        ("13.1", OrmConfig::default().with_strict_transactions(true)),
    ] {
        let toml =
            format!("[app]\nbehavior = \"{behavior}\"\n[database]\nurl = \"sqlite://app.db\"\n");
        let versioned = project(None, Some(&toml));
        let (_, config) = resolve_project_database(versioned.path(), None, environment(None))
            .await
            .unwrap();
        assert_eq!(config, expected, "{behavior}");
    }

    for (toml, setting) in [
        ("max_connections = 0", "max_connections"),
        ("query_timeout_seconds = 86401", "query_timeout_seconds"),
    ] {
        let refused = project(
            None,
            Some(&format!("[database]\nurl = \"sqlite://app.db\"\n{toml}\n")),
        );
        let error = resolve_project_database(refused.path(), None, environment(None))
            .await
            .expect_err(toml)
            .to_string();
        assert!(error.contains(&format!("[database] {setting}")), "{error}");
    }
}

#[tokio::test]
async fn artisan_database_url_reads_only_the_database_table_with_a_toml_parser() {
    let url = "postgres://app:secret@db/app?sslmode=require&application_name=rullst";
    let project = project(
        None,
        Some(&format!(
            "[database]\nurl = \"{url}\"\n\n[cache]\nurl = \"redis://127.0.0.1/\"\n"
        )),
    );
    assert_eq!(
        resolve_project_database_url(project.path(), None, environment(None))
            .await
            .unwrap()
            .as_deref(),
        Some(url)
    );

    // Neither a `url` key in another table nor a stray SQLite file selects a database.
    let unrelated = self::project(None, Some("[cache]\nurl = \"redis://127.0.0.1/\"\n"));
    std::fs::write(unrelated.path().join("rullst.db"), b"").unwrap();
    assert_eq!(
        resolve_project_database_url(unrelated.path(), None, environment(None))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn artisan_database_url_errors_never_echo_configuration_content() {
    let canary = "artisan-secret-canary";
    for (dotenv, rullst_toml) in [
        (
            Some(format!("DATABASE_URL=\"postgres://owner:{canary}@db\n")),
            None,
        ),
        (
            None,
            Some(format!(
                "[database]\nurl = \"postgres://owner:{canary}@db\n"
            )),
        ),
    ] {
        let project = project(dotenv.as_deref(), rullst_toml.as_deref());
        let error = resolve_project_database_url(project.path(), None, environment(None))
            .await
            .expect_err("malformed configuration must fail");
        assert!(matches!(error, ServerError::Configuration(_)));
        assert!(!format!("{error} {error:?}").contains(canary));
    }
}

#[tokio::test]
async fn artisan_command_fails_without_a_configured_database() {
    let project = project(None, None);
    std::fs::write(project.path().join("rullst.db"), b"").unwrap();
    for command in ["db:migrate", "db:rollback", "db:status", "db:seed"] {
        let args = translate_artisan_args(&["app".to_string(), command.to_string()]).unwrap();
        let error = run_artisan_command(
            command,
            &args,
            Some((vec![], vec![])),
            None,
            project.path(),
            environment(None),
        )
        .await
        .expect_err("a database command needs a configured database");
        assert!(matches!(&error, ArtisanError::DatabaseNotConfigured(name) if name == command));
        assert!(error.to_string().contains("DATABASE_URL"));
    }
    assert!(!project.path().join("db.sqlite").exists());
}

#[tokio::test]
async fn artisan_command_propagates_configuration_and_database_failures() {
    let canary = "artisan-command-canary";
    let malformed = project(
        Some(&format!("DATABASE_URL=\"postgres://owner:{canary}@db\n")),
        None,
    );
    let args = translate_artisan_args(&["app".to_string(), "db:migrate".to_string()]).unwrap();
    let error = run_artisan_command(
        "db:migrate",
        &args,
        Some((vec![], vec![])),
        None,
        malformed.path(),
        environment(None),
    )
    .await
    .expect_err("malformed .env must fail");
    assert!(matches!(error, ArtisanError::Configuration(_)));
    assert!(!error.to_string().contains(canary));

    // `Orm::init` rejects the unconfigured placeholder before connecting.
    let empty = project(None, None);
    let error = run_artisan_command(
        "db:migrate",
        &args,
        Some((vec![], vec![])),
        None,
        empty.path(),
        environment(Some("postgres://[your-database-id]/app")),
    )
    .await
    .expect_err("an initialization failure must not be discarded");
    assert!(matches!(error, ArtisanError::Database(_)));
    assert!(rullst_orm::Orm::try_pool().is_err());
}

#[tokio::test]
async fn server_intercepted_database_commands_fail_without_a_registry() {
    let project = project(None, None);
    for command in ["db:migrate", "db:rollback", "db:status", "db:seed"] {
        let args = translate_artisan_args(&["app".to_string(), command.to_string()]).unwrap();
        // A configured database must not turn an empty registry into success.
        let error = run_artisan_command(
            command,
            &args,
            None,
            Some("sqlite::memory:"),
            project.path(),
            environment(None),
        )
        .await
        .expect_err("Server::run has no migration or seeder registry");
        assert!(matches!(&error, ArtisanError::RegistryMissing(name) if name == command));
        assert!(error.to_string().contains("rullst::artisan!"));
    }
}

#[tokio::test]
async fn studio_reports_a_port_that_is_already_in_use() {
    let occupied = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = occupied.local_addr().unwrap();
    let error = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        crate::artisan::studio_server::serve_studio_at(address),
    )
    .await
    .expect("a failed bind returns instead of serving")
    .unwrap_err();
    assert_eq!(error.kind(), std::io::ErrorKind::AddrInUse);

    let message = ArtisanError::Studio(error).to_string();
    assert!(message.contains("could not serve"), "{message}");
}

#[tokio::test]
async fn ai_is_configured_only_by_a_non_blank_provider_key() {
    const KEYS: [&str; 4] = [
        "GEMINI_API_KEY",
        "OPENAI_API_KEY",
        "ANTHROPIC_API_KEY",
        "DEEPSEEK_API_KEY",
    ];
    let _lock = crate::server::TEST_ENV_LOCK.lock().await;
    let saved = KEYS.map(|key| (key, std::env::var_os(key)));
    // SAFETY: the shared test lock serializes the environment changes made by
    // this crate's tests, as in the other environment tests.
    unsafe {
        for key in KEYS {
            std::env::remove_var(key);
        }
    }
    let without_key = is_ai_configured();
    unsafe { std::env::set_var("DEEPSEEK_API_KEY", "  ") };
    let blank_key = is_ai_configured();
    unsafe { std::env::set_var("DEEPSEEK_API_KEY", "fixture-value") };
    let with_key = is_ai_configured();
    unsafe {
        for (key, value) in &saved {
            match value {
                Some(value) => std::env::set_var(key, value),
                None => std::env::remove_var(key),
            }
        }
    }
    assert!(!without_key);
    assert!(!blank_key);
    assert!(with_key);
}

#[test]
fn translate_artisan_args_forwards_db_backup_and_restore() {
    assert_eq!(
        translate_artisan_args(&["app".into(), "db:backup".into()]),
        Some(vec!["app".into(), "db:backup".into()])
    );
    assert_eq!(
        translate_artisan_args(&[
            "app".into(),
            "db:restore".into(),
            "--latest".into(),
            "--force".into(),
        ]),
        Some(vec![
            "app".into(),
            "db:restore".into(),
            "--latest".into(),
            "--force".into(),
        ])
    );
}

#[cfg(any(
    feature = "strict-sqlite",
    feature = "drivers-all",
    feature = "queue-sqlite"
))]
#[tokio::test]
async fn artisan_db_backup_and_restore_roundtrip_without_registry() {
    use sqlx::{ConnectOptions as _, Connection as _};

    let dir = project(None, None);
    let db_path = dir.path().join("app.db");
    let backup_dir = dir.path().join("backups");
    let db_str = db_path.to_string_lossy().replace('\\', "/");
    let backup_str = backup_dir.to_string_lossy().replace('\\', "/");
    let dotenv = format!(
        "DATABASE_URL=sqlite://{db_str}?mode=rwc\nRULLST_BACKUP_DRIVER=local\nRULLST_BACKUP_LOCAL_DIR={backup_str}\n",
    );
    std::fs::write(dir.path().join(".env"), dotenv).unwrap();

    // Seed a SQLite DB with a table & row using SqliteConnection directly
    // (safe even when `strict-postgres` is also enabled under `--all-features`).
    let opts = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&db_path)
        .create_if_missing(true);
    let mut conn = sqlx::sqlite::SqliteConnection::connect_with(&opts)
        .await
        .unwrap();
    sqlx::query("CREATE TABLE widgets (name TEXT NOT NULL)")
        .execute(&mut conn)
        .await
        .unwrap();
    sqlx::query("INSERT INTO widgets (name) VALUES ('gear')")
        .execute(&mut conn)
        .await
        .unwrap();
    conn.close().await.unwrap();

    let backup_args = translate_artisan_args(&["app".into(), "db:backup".into()]).unwrap();
    run_artisan_command(
        "db:backup",
        &backup_args,
        None,
        None,
        dir.path(),
        environment(None),
    )
    .await
    .unwrap();
    assert!(backup_dir.join("backups/sqlite/index.json").exists());

    // Overwrite live database file, then restore --latest --force
    std::fs::write(&db_path, b"SQLite format 3\0overwritten").unwrap();
    let restore_args = translate_artisan_args(&[
        "app".into(),
        "db:restore".into(),
        "--latest".into(),
        "--force".into(),
    ])
    .unwrap();
    run_artisan_command(
        "db:restore",
        &restore_args,
        None,
        None,
        dir.path(),
        environment(None),
    )
    .await
    .unwrap();

    let mut conn = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&db_path)
        .read_only(true)
        .connect()
        .await
        .unwrap();
    let name: String = sqlx::query_scalar("SELECT name FROM widgets")
        .fetch_one(&mut conn)
        .await
        .unwrap();
    let _ = conn.close().await;
    assert_eq!(name, "gear");
}

#[test]
fn artisan_parse_restore_args_covers_flags_keys_and_errors() {
    use super::backup::{RestoreTarget, parse_restore_args};

    let hex = "a".repeat(64);
    let (target, opts) = parse_restore_args(&[
        "--force".into(),
        "--sha256".into(),
        hex.clone(),
        "--no-previous-backup".into(),
        "--app-stopped".into(),
        "--latest".into(),
    ])
    .unwrap();
    assert_eq!(target, RestoreTarget::Latest);
    assert!(opts.overwrite_existing);
    assert!(!opts.keep_previous_backup);
    assert!(opts.application_stopped);
    assert_eq!(opts.expected_sha256.as_deref(), Some(hex.as_str()));

    let (target, opts) = parse_restore_args(&["backups/sqlite/snap.db".into()]).unwrap();
    assert_eq!(
        target,
        RestoreTarget::Key("backups/sqlite/snap.db".to_string())
    );
    assert!(!opts.overwrite_existing);
    assert!(opts.keep_previous_backup);
    assert!(!opts.application_stopped);
    assert_eq!(opts.expected_sha256, None);

    assert!(parse_restore_args(&[]).is_err());
    assert!(parse_restore_args(&["--unknown".into()]).is_err());
    assert!(parse_restore_args(&["--unknown".into(), "--latest".into()]).is_err());
    assert!(parse_restore_args(&["--sha256".into()]).is_err());
    assert!(parse_restore_args(&["--latest".into(), "key.db".into()]).is_err());
    assert!(parse_restore_args(&["a.db".into(), "b.db".into()]).is_err());
}
