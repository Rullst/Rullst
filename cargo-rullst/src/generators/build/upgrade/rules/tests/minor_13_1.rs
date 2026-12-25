//! Review rules for 13.1 changes that still build: the SQLite advisory
//! exception, the queue worker handle and shutdown signals that 13.0 printed
//! or taught, and the AI, Mail, Studio and Nexus behaviour without
//! `[app] behavior`. Each rule has a fixture it reports and one it does not.

use super::super::files::{
    advisory_ignore_lines, env_mail_driver_lines, old_libsqlite3_lock_lines, requirement_below_fix,
    toml_mail_driver_line,
};
use super::files::Project;
use super::*;

fn lines(source: &str, code: &str) -> Vec<usize> {
    scan_with(source, "main.rs", &WorkspaceFacts::default())
        .into_iter()
        .filter(|(found, _)| *found == code)
        .map(|(_, line)| line)
        .collect()
}

const NONE: [usize; 0] = [];
const WORKER: &str = "V13-WORKER-HANDLE-DROPPED";
const SHUTDOWN: &str = "V13-SHUTDOWN-CTRL-C-ONLY";
const GUARDRAIL: &str = "V13-AI-GUARDRAIL-IMAGES";
const TRUNCATED: &str = "V13-AI-TRUNCATED-REPLIES";
const MAIL: &str = "V13-MAIL-MOCK-CHECKS";
const LOCAL_ACCESS: &str = "V13-LOCAL-ACCESS-ERRORS";
const ADVISORY: &str = "V13-AUDIT-IGNORE-SQLITE-ADVISORY";
const LIBSQLITE: &str = "V13-LIBSQLITE3-SYS-UPDATE";

/// The 13.0 `make:worker` line, `_` and a `?` on a worker's shutdown are
/// reported; the 13.1 printout is not.
#[test]
fn a_dropped_worker_handle_is_reported_and_a_kept_one_is_not() {
    let printed_by_13_0 = r#"#[rullst::runtime::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let worker = rullst::queue::Worker::new(&queue);
    let _worker_handle = workers::start_workers(worker)?; // Keep this handle alive
    let _: rullst::queue::WorkerHandle = start_workers(other)?;
    rullst::Server::new(app).run(3000).await?;
    worker_handle.shutdown().await?;
    Ok(())
}
"#;
    assert_eq!(lines(printed_by_13_0, WORKER), [4, 5, 7]);
    let printed_by_13_1 = r#"async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let worker_handle = workers::start_workers(worker)?;
    let _server = build_server();
    rullst::Server::new(app).run(3000).await?;
    if let Err(error) = worker_handle.shutdown().await {
        tracing::warn!(%error, "queue worker reported an error before it stopped");
    }
    scheduler.shutdown().await?;
    Ok(())
}
"#;
    assert_eq!(lines(printed_by_13_1, WORKER), NONE);
    let method = "fn f() { let _ = app.start_workers(worker); let _guard = app.start(worker); }\n";
    assert_eq!(lines(method, WORKER), [1]);
    for other in [
        "async fn f() { worker.shutdown(grace).await?; }\n",
        "async fn f() { worker_handle.close().await?; }\n",
        "async fn f() { worker_handle.shutdown()?; }\n",
    ] {
        assert_eq!(lines(other, WORKER), NONE, "{other}");
    }
    // A name bound to a worker handle in the file is followed, whatever it
    // is called; without such a binding, the receiver's name decides.
    for (source, expected) in [
        (
            "async fn f() { let handle = workers::start_workers(worker)?; handle.shutdown().await?; }\n",
            &[1][..],
        ),
        (
            "async fn f() { let mut queue_handle = app.start_workers(worker)?; queue_handle.shutdown().await?; }\n",
            &[1],
        ),
        (
            "async fn f() { let handle = worker.run()?; handle.shutdown().await?; }\n",
            &[1],
        ),
        (
            "async fn f() { let jobs = rullst::queue::Worker::new(&queue).run()?; jobs.shutdown().await?; }\n",
            &[1],
        ),
        (
            "async fn f() { let handle: rullst::queue::WorkerHandle = make()?; handle.shutdown().await?; }\n",
            &[1],
        ),
        ("async fn f() { rt_worker_pool.shutdown().await?; }\n", &[1]),
        (
            "async fn f() { handle.shutdown().await?; }\n",
            NONE.as_slice(),
        ),
        (
            "async fn f() { let handle = server.run()?; handle.shutdown().await?; }\n",
            NONE.as_slice(),
        ),
        (
            "async fn f() { let handle = worker.start()?; handle.shutdown().await?; }\n",
            NONE.as_slice(),
        ),
        (
            "async fn f() { let handle = worker.run(queue)?; handle.shutdown().await?; }\n",
            NONE.as_slice(),
        ),
        (
            "async fn f() { let handle = make()?; handle.shutdown().await?; }\n",
            NONE.as_slice(),
        ),
        (
            "async fn f() { let handle = start_workers(worker)?; let handle = telemetry()?; handle.shutdown().await?; }\n",
            NONE.as_slice(),
        ),
        (
            "async fn f() { let handle = start_workers(worker)?; state.handle.shutdown().await?; }\n",
            NONE.as_slice(),
        ),
    ] {
        assert_eq!(lines(source, WORKER), expected, "{source}");
    }
    // The `?` location carries a note that says why.
    let context = rust::FileContext {
        text: printed_by_13_0,
        file_name: "main.rs",
        path: Path::new("main.rs"),
        facts: &WorkspaceFacts::default(),
    };
    let mut collector = Collector::default();
    rust::scan_source(&context, &mut collector).unwrap();
    let mut findings = Vec::new();
    collector.finish(Path::new("main.rs"), &mut findings);
    let notes: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule.code == WORKER)
        .map(|finding| (finding.line, finding.note.is_some()))
        .collect();
    assert_eq!(notes, [(4, false), (5, false), (7, true)]);
}

/// Tutorial 34 of 13.0 waited only for `ctrl_c`; `shutdown_signal` or a
/// `SIGTERM` handler of the application's own is not reported.
#[test]
fn a_ctrl_c_only_shutdown_is_reported() {
    let tutorial_13_0 = r#"async fn serve(app: rullst::Router, sse: RealtimeSse) -> Result<(), rullst::ServerError> {
    let shutdown = async move {
        let _ = rullst::async_runtime::tokio::signal::ctrl_c().await;
        sse.shutdown();
    };
    rullst::Server::new(app).run_with_shutdown(3000, shutdown).await
}
"#;
    assert_eq!(lines(tutorial_13_0, SHUTDOWN), [6]);
    let in_a_macro = "fn f() { tokio::select! { _ = tokio::signal::ctrl_c() => {} }; server.run_with_shutdown(3000, stop).await; }\n";
    assert_eq!(lines(in_a_macro, SHUTDOWN), [1]);
    for handled in [
        tutorial_13_0.replace(
            "let _ = rullst::async_runtime::tokio::signal::ctrl_c().await;",
            "rullst::server::builder::shutdown_signal().await;",
        ),
        tutorial_13_0.replace(
            "sse.shutdown();",
            "let mut term = signal(SignalKind::terminate())?; term.recv().await;",
        ),
        // `run_with_shutdown` named without a call, and no `ctrl_c`.
        "fn f() { let run = Server::run_with_shutdown; server.run_with_shutdown(3000, stop).await; }\n"
            .to_string(),
    ] {
        assert_eq!(lines(&handled, SHUTDOWN), NONE, "{handled}");
    }
}

/// The AI rules are reported once per file, at the first line.
#[test]
fn ai_clients_are_reported_once_per_file() {
    let source = r#"use rullst::ai::{AiClient, OpenAiCompatibleProvider};
fn client() -> AiClient {
    let provider = OpenAiCompatibleProvider::deepseek("key");
    AiClient::new(provider)
}
fn auto() -> AiClient { AiClient::auto()? }
"#;
    assert_eq!(lines(source, GUARDRAIL), [1]);
    assert_eq!(lines(source, TRUNCATED), [1]);
    let auto_only = "fn auto() -> Result<AiClient, AiError> {\n    AiClient::auto()\n}\n";
    assert_eq!(lines(auto_only, GUARDRAIL), [1]);
    assert_eq!(lines(auto_only, TRUNCATED), [2]);
    // Anthropic and OpenAI replies were already refused when cut.
    let anthropic = "fn a() { let p = AnthropicProvider::new(\"k\"); }\n";
    assert_eq!(lines(anthropic, GUARDRAIL), [1]);
    assert_eq!(lines(anthropic, TRUNCATED), NONE);
    assert_eq!(lines("fn f() { AiClient::new(p); }\n", TRUNCATED), NONE);
    // Comments and strings never match.
    let mentions = "// AiClient::auto()\nconst NOTE: &str = \"OpenAiCompatibleProvider\";\n";
    assert_eq!(lines(mentions, GUARDRAIL), NONE);
    assert_eq!(lines(mentions, TRUNCATED), NONE);
    // One marker on the first line reviews the file.
    let marked = format!("// rullst-upgrade: reviewed V13-AI-GUARDRAIL-IMAGES\n{source}");
    let mut collector = Collector::default();
    let context = rust::FileContext {
        text: &marked,
        file_name: "ai.rs",
        path: Path::new("ai.rs"),
        facts: &WorkspaceFacts::default(),
    };
    rust::scan_source(&context, &mut collector).unwrap();
    let dropped = collector.drop_reviewed(&marked);
    assert_eq!(dropped.len(), 1);
    let mut findings = Vec::new();
    collector.finish(Path::new("ai.rs"), &mut findings);
    assert!(
        !findings
            .iter()
            .any(|finding| finding.rule.code == GUARDRAIL)
    );
}

#[test]
fn smtp_and_ses_drivers_in_code_are_reported_once_per_file() {
    let source = r#"fn mailer() -> SmtpDriver {
    std::env::set_var("MAIL_DRIVER", "smtp");
    SmtpDriver::try_new("mock_smtp", 25, None, None)?
}
"#;
    assert_eq!(lines(source, MAIL), [1]);
    let set_var = "fn t() { std::env::set_var(\"MAIL_DRIVER\", \"ses\"); }\n";
    assert_eq!(lines(set_var, MAIL), [1]);
    for other in [
        "fn t() { std::env::set_var(\"MAIL_DRIVER\", \"memory\"); }\n",
        "fn t() { let driver = ResendDriver::try_new(\"mock_resend\"); }\n",
        "fn t() { let name = \"smtp\"; }\n",
    ] {
        assert_eq!(lines(other, MAIL), NONE, "{other}");
    }
}

#[test]
fn local_access_matches_without_the_new_variant_are_reported() {
    let source = r#"fn studio(router: Router) -> Result<Router, StudioBuildError> {
    match LocalStudioAccess::new().protect_router(router) {
        Err(StudioBuildError::LocalAccessRequiresDebugBuild) => Ok(Router::new()),
        other => other,
    }
}
"#;
    assert_eq!(lines(source, LOCAL_ACCESS), [3]);
    let updated = source.replace(
        "Err(StudioBuildError::LocalAccessRequiresDebugBuild)",
        "Err(StudioBuildError::LocalAccessRequiresDebugBuild | StudioBuildError::LocalAccessRequiresDevelopmentEnvironment)",
    );
    assert_eq!(lines(&updated, LOCAL_ACCESS), NONE);
}

/// The line of the 13.0 CI workflow is reported; its comments and a
/// workflow without the exception are not.
#[test]
fn audit_steps_that_ignore_the_sqlite_advisory_are_reported() {
    let workflow_13_0 = "      # RUSTSEC-2026-0459 is SQLite < 3.54, bundled by libsqlite3-sys 0.37,\n      - name: Audit Cargo.lock against the RustSec database\n        run: |\n          if [ \"$(date -u +%Y%m%d)\" -le 20270128 ]; then\n            cargo audit --ignore RUSTSEC-2026-0459\n          else\n            cargo audit\n          fi\n";
    assert_eq!(advisory_ignore_lines(workflow_13_0), [5]);
    assert_eq!(
        advisory_ignore_lines(
            "      - uses: rustsec/audit-check@v2\n        with:\n          ignore: RUSTSEC-2026-0459\n"
        ),
        [3]
    );
    assert_eq!(
        advisory_ignore_lines(
            "      - run: cargo audit\n      - run: cargo audit --ignore RUSTSEC-2025-0001\n"
        ),
        NONE
    );
    let project = Project::new();
    project
        .write(".github/workflows/ci.yml", workflow_13_0)
        .write("Makefile", "audit:\n\tcargo audit --ignore=RUSTSEC-2026-0459\n")
        .write(
            "deny.toml",
            "[advisories]\n# RUSTSEC-2026-0459 until sqlx moves\nignore = [\n  \"RUSTSEC-2026-0459\",\n]\n",
        )
        .write(".cargo/audit.toml", "[advisories]\nignore = []\n");
    let mut found: Vec<_> = project
        .findings("[package]\nname = \"app\"\n")
        .into_iter()
        .filter(|(_, code, _)| *code == ADVISORY)
        .collect();
    found.sort();
    assert_eq!(
        found,
        [
            (".github/workflows/ci.yml".to_string(), ADVISORY, 5),
            ("Makefile".to_string(), ADVISORY, 2),
            ("deny.toml".to_string(), ADVISORY, 4),
        ]
    );
    let updated = Project::new();
    updated.write(
        ".github/workflows/ci.yml",
        "      - name: Audit Cargo.lock against the RustSec database\n        run: cargo audit\n",
    );
    assert!(
        updated
            .findings("[package]\nname = \"app\"\n")
            .iter()
            .all(|(_, code, _)| *code != ADVISORY)
    );
}

#[test]
fn a_libsqlite3_sys_below_0_39_is_reported_in_the_lock_and_manifests() {
    let lock = "[[package]]\nname = \"libsqlite3-sys\"\nversion = \"0.37.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n\n[[package]]\nname = \"libsqlite3-sys-shim\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"other\"\nversion = \"0.30.0\"\n";
    assert_eq!(old_libsqlite3_lock_lines(lock), [2]);
    for fixed in ["0.39.0", "0.40.0"] {
        assert_eq!(
            old_libsqlite3_lock_lines(&lock.replace("0.37.0", fixed)),
            NONE
        );
    }
    for below in [
        "0.37",
        "=0.37.0",
        "~0.30.1",
        ">=0.30, <0.39",
        "0.38.9",
        "<0.39",
        ">=0.30, <=0.38.9",
        "0.38.*",
        "=0.39.0-beta.1",
    ] {
        assert!(requirement_below_fix(below), "{below}");
    }
    for admits in [
        "0.40",
        "0.39",
        "=0.39.5",
        ">=0.30",
        ">=0.30, <0.41",
        "<=0.39.0",
        "<0.40",
        ">0.38",
        "=0.41.0",
        "~0",
        "*",
        "not a requirement",
    ] {
        assert!(!requirement_below_fix(admits), "{admits}");
    }
    let manifest = "[package]\nname = \"app\"\n\n[dependencies]\nlibsqlite3-sys = { version = \"0.37\", features = [\"bundled\"] }\n";
    let project = Project::new();
    project.write("Cargo.lock", lock);
    let found: Vec<_> = project
        .findings(manifest)
        .into_iter()
        .filter(|(_, code, _)| *code == LIBSQLITE)
        .collect();
    assert_eq!(
        found,
        [
            ("Cargo.lock".to_string(), LIBSQLITE, 2),
            ("Cargo.toml".to_string(), LIBSQLITE, 5),
        ]
    );
    // A lock file reached through a symbolic link is not read.
    #[cfg(unix)]
    {
        let linked = Project::new();
        linked.write("elsewhere.lock", lock);
        std::os::unix::fs::symlink(
            linked.root().join("elsewhere.lock"),
            linked.root().join("Cargo.lock"),
        )
        .unwrap();
        assert!(
            linked
                .findings("[package]\nname = \"app\"\n")
                .iter()
                .all(|(_, code, _)| *code != LIBSQLITE)
        );
    }
    let updated = Project::new();
    updated.write("Cargo.lock", &lock.replace("0.37.0", "0.40.0"));
    assert!(
        updated
            .findings(&manifest.replace("0.37", "0.40"))
            .iter()
            .all(|(_, code, _)| *code != LIBSQLITE)
    );
}

#[test]
fn mail_driver_settings_that_select_smtp_or_ses_are_reported() {
    assert_eq!(
        env_mail_driver_lines(
            "MAIL_DRIVER=smtp\nMAIL_HOST=mock_smtp\nexport MAIL_DRIVER=\"SES\" # local\nMAIL_DRIVER=log\n"
        ),
        [1, 3]
    );
    assert_eq!(
        env_mail_driver_lines("MAIL_DRIVER=resend\nSMTP_DRIVER=smtp\n"),
        NONE
    );
    assert_eq!(
        toml_mail_driver_line(
            "[app]\ndriver = \"smtp\"\n[mail]\nfrom = \"a@b\"\ndriver = \"aws_ses\"\n"
        ),
        Some(5)
    );
    assert_eq!(toml_mail_driver_line("[mail]\ndriver = \"memory\"\n"), None);
    let project = Project::new();
    project
        .write(".env", "MAIL_DRIVER=smtp\n")
        .write(".env.test", "MAIL_DRIVER=ses\n")
        .write(".envrc", "MAIL_DRIVER=smtp\n")
        .write("Rullst.toml", "[mail]\ndriver = \"smtp\"\n");
    let found: Vec<_> = project
        .findings("[package]\nname = \"app\"\n")
        .into_iter()
        .filter(|(_, code, _)| *code == MAIL)
        .collect();
    assert_eq!(
        found,
        [
            (".env".to_string(), MAIL, 1),
            (".env.test".to_string(), MAIL, 1),
            ("Rullst.toml".to_string(), MAIL, 2),
        ]
    );
}

/// The rules are dated 13.1.0, so a 13.0 project and a 13.1 candidate run
/// them and a 13.1.0 project does not.
#[test]
fn the_rules_are_introduced_in_13_1_0() {
    let v13 = semver::Version::parse("13.0.0").unwrap();
    let rc1 = semver::Version::parse("13.1.0-rc.1").unwrap();
    let rc2 = semver::Version::parse("13.1.0-rc.2").unwrap();
    let v13_1 = semver::Version::parse("13.1.0").unwrap();
    for code in [
        WORKER,
        SHUTDOWN,
        GUARDRAIL,
        TRUNCATED,
        MAIL,
        LOCAL_ACCESS,
        ADVISORY,
        LIBSQLITE,
    ] {
        let rule = CATALOG.iter().find(|rule| rule.code == code).unwrap();
        assert_eq!(rule.kind, FindingKind::Review, "{code}");
        assert!(
            [&v13, &rc1, &rc2]
                .into_iter()
                .all(|version| rule.introduced_after(version)),
            "{code}"
        );
        assert!(!rule.introduced_after(&v13_1), "{code}");
    }
}
