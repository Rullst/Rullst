//! Materialized contract for `cargo rullst make:chat`: the generated chat is
//! built inside a generated project, its migration is applied, rolled back and
//! applied again, and its routes are exercised behind test tenant and user
//! contexts. Parsing the templates alone let a scaffold that could not compile
//! through. The PostgreSQL, MySQL and MariaDB profiles compile the same output
//! in `generated_cli_profiles.rs`.

#![allow(clippy::expect_used, clippy::panic)]

use cargo_rullst::generators::audit::scan_idor_vulnerabilities;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

#[path = "support/nested_cargo.rs"]
mod nested_cargo;

const CHAT_OUTPUTS: [&str; 2] = [
    "src/models/realtime_chat.rs",
    "src/controllers/realtime_chat.rs",
];

/// A generated project, removed when the test ends.
struct GeneratedProject {
    path: PathBuf,
}

impl GeneratedProject {
    fn new(case: &str) -> Self {
        Self {
            path: std::env::temp_dir().join(format!(
                "rullst-realtime-chat-{case}-{}",
                rand::random::<u64>()
            )),
        }
    }
}

impl Drop for GeneratedProject {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn workspace() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("workspace root")
}

fn target_root() -> PathBuf {
    std::env::var_os("CARGO_TARGET_DIR")
        .filter(|value| !value.is_empty())
        .map(|value| workspace().join(value))
        .unwrap_or_else(|| workspace().join("target"))
}

fn output_text(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn rullst(directory: &Path, arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_rullst"))
        .current_dir(directory)
        .args(arguments)
        .env("RULLST_DISABLE_UPDATE_CHECK", "1")
        .output()
        .unwrap_or_else(|error| panic!("run rullst {arguments:?}: {error}"))
}

fn generate(project: &GeneratedProject, database: &str) {
    let path = project.path.to_str().expect("UTF-8 temporary path");
    let generated = rullst(
        workspace(),
        &[
            "new",
            path,
            "--default",
            "--blueprint",
            "blank",
            "--database",
            database,
            "--skip-initial-migration",
        ],
    );
    assert!(
        generated.status.success(),
        "{database} project generation failed\n{}",
        output_text(&generated)
    );
}

/// Runs a nested Cargo command in the generated project, one at a time.
fn cargo(project: &Path, arguments: &[&str]) -> Output {
    let target_root = target_root();
    nested_cargo::output(
        Command::new(env!("CARGO"))
            .current_dir(project)
            .args(arguments)
            .env("CARGO_TARGET_DIR", &target_root)
            .env("CARGO_NET_OFFLINE", "true")
            .env(
                "CARGO_BUILD_JOBS",
                std::env::var("RULLST_GENERATED_BUILD_JOBS").unwrap_or_else(|_| "1".to_owned()),
            ),
        &target_root,
    )
    .unwrap_or_else(|error| panic!("run cargo {arguments:?}: {error}"))
}

fn assert_cargo(project: &Path, arguments: &[&str]) -> String {
    let output = cargo(project, arguments);
    let text = output_text(&output);
    assert!(
        output.status.success(),
        "generated chat project: cargo {arguments:?} failed\n{text}"
    );
    text
}

/// Mounts the generated router behind test identities and exercises tenant
/// isolation, membership, the unique keys, reports, stream slots and
/// moderation against the migrated SQLite database.
const CONTRACT: &str = r#"#![allow(dead_code)]

#[path = "../controllers/mod.rs"]
mod controllers;
#[path = "../models/mod.rs"]
mod models;

use controllers::realtime_chat::{ChatHub, router};
use models::realtime_chat::{ChatMessageReport, ChatRoom, ChatRoomMember};
use rullst::db::RowSnapshot;
use rullst::orm::Error as OrmError;
use rullst::security::TenantContext;
use rullst::security::runtime::UserContext;
use rullst::web::axum::body::{Body, HttpBody, to_bytes};
use rullst::web::axum::http::{Request, StatusCode, header};
use rullst::web::axum::response::Response;
use rullst::web::axum::{Extension, Router};
use rullst::web::tower::ServiceExt;
use std::time::Duration;

type Failure = Box<dyn std::error::Error>;

fn signed_in(hub: &ChatHub, tenant: &str, user: &str, roles: &[&str]) -> Result<Router, Failure> {
    let user = UserContext::new(user, roles.iter().map(|role| role.to_string()).collect());
    Ok(router(hub.clone())
        .layer(Extension(user))
        .layer(Extension(TenantContext::try_new(tenant)?)))
}

async fn send(app: &Router, method: &str, uri: &str, form: Option<&str>) -> Result<Response, Failure> {
    let mut request = Request::builder().method(method).uri(uri);
    let body = match form {
        Some(form) => {
            request = request.header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
            Body::from(form.to_owned())
        }
        None => Body::empty(),
    };
    Ok(app.clone().oneshot(request.body(body)?).await?)
}

async fn status(app: &Router, method: &str, uri: &str, form: Option<&str>) -> Result<StatusCode, Failure> {
    Ok(send(app, method, uri, form).await?.status())
}

async fn page(app: &Router, uri: &str) -> Result<String, Failure> {
    let response = send(app, "GET", uri, None).await?;
    assert_eq!(response.status(), StatusCode::OK, "GET {uri}");
    let bytes = to_bytes(response.into_body(), 1 << 20).await?;
    Ok(String::from_utf8(bytes.to_vec())?)
}

/// The next data of an open event stream, waiting at most five seconds.
async fn next_data(stream: &mut Body) -> Result<String, Failure> {
    loop {
        let frame = std::future::poll_fn(|context| std::pin::Pin::new(&mut *stream).poll_frame(context));
        let Some(frame) = tokio::time::timeout(Duration::from_secs(5), frame).await? else {
            return Err("the stream ended".into());
        };
        if let Ok(data) = frame?.into_data() {
            return Ok(String::from_utf8(data.to_vec())?);
        }
    }
}

async fn room(tenant: &str, slug: &str) -> Result<ChatRoom, OrmError> {
    let mut room = ChatRoom {
        id: 0,
        tenant_id: tenant.to_owned(),
        slug: slug.to_owned(),
        title: format!("{tenant} {slug} room"),
        created_by: "seed".to_owned(),
        created_at: 1,
        snapshot: RowSnapshot::default(),
    };
    room.save().await?;
    Ok(room)
}

async fn member(tenant: &str, room_id: i32, user: &str, role: &str) -> Result<(), OrmError> {
    let mut member = ChatRoomMember {
        id: 0,
        tenant_id: tenant.to_owned(),
        room_id,
        user_id: user.to_owned(),
        role: role.to_owned(),
        muted_until: 0,
        banned: 0,
        joined_at: 1,
        snapshot: RowSnapshot::default(),
    };
    member.save().await?;
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Failure> {
    rullst::orm::Orm::init("sqlite://db.sqlite?mode=rwc").await?;

    // The migration keys slugs per tenant and memberships per member and room,
    // and a membership needs an existing room.
    let general = room("acme", "general").await?;
    let other = room("globex", "general").await?;
    assert!(matches!(room("acme", "general").await, Err(OrmError::UniqueViolation { .. })));
    member("acme", general.id, "alice", "member").await?;
    member("acme", general.id, "mona", "moderator").await?;
    member("globex", other.id, "bob", "member").await?;
    // An e-mail address is no presence identity; an empty id no owner.
    member("acme", general.id, "carol@example.com", "member").await?;
    member("acme", general.id, "", "member").await?;
    member("acme", general.id, "adam", "member").await?;
    assert!(matches!(
        member("acme", general.id, "alice", "member").await,
        Err(OrmError::UniqueViolation { .. })
    ));
    assert!(member("acme", other.id.saturating_add(1_000), "carol", "member").await.is_err());

    let hub = ChatHub::new();
    let alice = signed_in(&hub, "acme", "alice", &[])?;
    let mona = signed_in(&hub, "acme", "mona", &[])?;
    let eve = signed_in(&hub, "acme", "eve", &["admin"])?;
    let bob = signed_in(&hub, "globex", "bob", &[])?;
    let carol = signed_in(&hub, "acme", "carol@example.com", &[])?;
    let nameless = signed_in(&hub, "acme", "", &[])?;
    let adam = signed_in(&hub, "acme", "adam", &["admin"])?;
    let room_uri = format!("/chat/rooms/{}", general.id);
    let messages_uri = format!("{room_uri}/messages");

    // Members see their room; a non-member (even an admin) and another
    // tenant's member do not.
    let shown = page(&alice, &room_uri).await?;
    assert!(shown.contains("<title>acme general room</title>"), "{shown}");
    assert!(shown.contains("/static/htmx-ext-sse-2.2.4.js"), "{shown}");
    assert_eq!(status(&eve, "GET", &room_uri, None).await?, StatusCode::FORBIDDEN);
    assert_eq!(status(&bob, "GET", &room_uri, None).await?, StatusCode::NOT_FOUND);

    let posted = send(&alice, "POST", &messages_uri, Some("body=hello+from+alice")).await?;
    assert_eq!(posted.status(), StatusCode::CREATED);
    assert_eq!(status(&bob, "POST", &messages_uri, Some("body=intrusion")).await?, StatusCode::FORBIDDEN);
    assert_eq!(status(&eve, "POST", &messages_uri, Some("body=intrusion")).await?, StatusCode::FORBIDDEN);
    let history = ChatRoom::recent_messages("acme", general.id, 100).await?;
    assert_eq!(history.len(), 1);
    let message_id = history[0].id;
    assert!(page(&mona, &room_uri).await?.contains("hello from alice"));
    assert!(ChatRoom::recent_messages("globex", general.id, 100).await?.is_empty());

    // One report per member and message; another tenant cannot report it.
    let report_uri = format!("{messages_uri}/{message_id}/report");
    assert_eq!(status(&mona, "POST", &report_uri, Some("reason=spam")).await?, StatusCode::CREATED);
    assert_eq!(status(&mona, "POST", &report_uri, Some("reason=spam")).await?, StatusCode::CONFLICT);
    assert_eq!(status(&bob, "POST", &report_uri, Some("reason=spam")).await?, StatusCode::FORBIDDEN);
    let foreign_report = format!("/chat/rooms/{}/messages/{message_id}/report", other.id);
    assert_eq!(status(&bob, "POST", &foreign_report, Some("reason=spam")).await?, StatusCode::NOT_FOUND);
    assert_eq!(
        ChatMessageReport::query().where_eq("message_id", message_id).get().await?.len(),
        1
    );

    // Live streams: members only, at most four open per member; closing one
    // frees its slot, and other members keep theirs.
    let events_uri = format!("{room_uri}/events");
    assert_eq!(status(&eve, "GET", &events_uri, None).await?, StatusCode::FORBIDDEN);
    assert_eq!(status(&bob, "GET", &events_uri, None).await?, StatusCode::FORBIDDEN);
    let mut streams = Vec::new();
    for _ in 0..4 {
        let stream = send(&alice, "GET", &events_uri, None).await?;
        assert_eq!(stream.status(), StatusCode::OK);
        assert_eq!(stream.headers()[header::CONTENT_TYPE], "text/event-stream");
        streams.push(stream);
    }
    assert_eq!(status(&alice, "GET", &events_uri, None).await?, StatusCode::TOO_MANY_REQUESTS);
    let moderator_stream = send(&mona, "GET", &events_uri, None).await?;
    assert_eq!(moderator_stream.status(), StatusCode::OK);
    let other_tenant_stream = send(&bob, "GET", &format!("/chat/rooms/{}/events", other.id), None).await?;
    assert_eq!(other_tenant_stream.status(), StatusCode::OK);
    // Presence refuses the identity; the member still gets the stream.
    let carol_stream = send(&carol, "GET", &events_uri, None).await?;
    assert_eq!(carol_stream.status(), StatusCode::OK);
    drop(carol_stream);
    drop(streams.pop());
    streams.push(send(&alice, "GET", &events_uri, None).await?);
    assert_eq!(streams.last().map(Response::status), Some(StatusCode::OK));
    drop(streams);

    // Moderation: only a room moderator or an admin member acts, and only on
    // this tenant's room.
    let moderate_uri = format!("{room_uri}/moderate");
    assert_eq!(
        status(&alice, "POST", &moderate_uri, Some("action=ban_member&target_user_id=mona")).await?,
        StatusCode::FORBIDDEN
    );
    let hide = format!("action=hide_message&message_id={message_id}");
    // A member with an empty user id is no moderator and no admin.
    assert_eq!(status(&nameless, "POST", &moderate_uri, Some(&hide)).await?, StatusCode::FORBIDDEN);
    let watcher = send(&alice, "GET", &events_uri, None).await?;
    assert_eq!(watcher.status(), StatusCode::OK);
    let mut watcher = watcher.into_body();
    assert_eq!(status(&mona, "POST", &moderate_uri, Some(&hide)).await?, StatusCode::OK);
    // The open page deletes the hidden message out of band.
    let mut seen = String::new();
    while !seen.contains("hx-swap-oob") {
        seen.push_str(&next_data(&mut watcher).await?);
    }
    assert!(seen.contains(&format!("<li id=\"chat-msg-{message_id}\" hx-swap-oob=\"delete\"></li>")), "{seen}");
    // An admin who is a member moderates without the moderator role.
    assert_eq!(status(&adam, "POST", &moderate_uri, Some(&hide)).await?, StatusCode::OK);
    assert!(!page(&alice, &room_uri).await?.contains("hello from alice"));
    assert_eq!(
        status(&mona, "POST", &moderate_uri, Some("action=mute_member&target_user_id=alice")).await?,
        StatusCode::OK
    );
    assert_eq!(status(&alice, "POST", &messages_uri, Some("body=still+here")).await?, StatusCode::FORBIDDEN);
    assert_eq!(
        status(&mona, "POST", &moderate_uri, Some("action=ban_member&target_user_id=bob")).await?,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        status(&mona, "POST", &moderate_uri, Some("action=ban_member&target_user_id=alice")).await?,
        StatusCode::OK
    );
    assert_eq!(status(&alice, "GET", &room_uri, None).await?, StatusCode::FORBIDDEN);
    assert_eq!(status(&alice, "GET", &events_uri, None).await?, StatusCode::FORBIDDEN);

    // Shutdown ends the open streams, so none holds the server's drain.
    hub.clone().end_streams_after(async {}).await;
    tokio::time::timeout(Duration::from_secs(5), to_bytes(watcher, 1 << 20)).await??;
    let late = send(&mona, "GET", &events_uri, None).await?;
    let late = tokio::time::timeout(Duration::from_secs(5), to_bytes(late.into_body(), 1 << 20)).await??;
    let late = String::from_utf8(late.to_vec())?;
    assert!(late.contains(": shutting down"), "{late}");

    println!("realtime chat contract passed");
    Ok(())
}
"#;

#[test]
fn realtime_chat_scaffold_compiles_migrates_and_isolates_tenants_on_sqlite() {
    let project = GeneratedProject::new("sqlite");
    generate(&project, "sqlite");

    let scaffolded = rullst(&project.path, &["make:chat"]);
    assert!(
        scaffolded.status.success(),
        "make:chat failed\n{}",
        output_text(&scaffolded)
    );
    let manifest = fs::read_to_string(project.path.join("Cargo.toml")).expect("manifest");
    let parsed: toml::Value = toml::from_str(&manifest).expect("valid generated manifest");
    let package = parsed["package"]["name"]
        .as_str()
        .expect("generated package name")
        .to_owned();
    let features = parsed["dependencies"]["rullst"]["features"]
        .as_array()
        .expect("rullst features");
    for required in ["orm", "security"] {
        assert_eq!(
            features
                .iter()
                .filter(|feature| feature.as_str() == Some(required))
                .count(),
            1,
            "feature {required} must be enabled exactly once"
        );
    }
    let (idor_count, idor_findings) = scan_idor_vulnerabilities(&project.path.join("src"));
    assert_eq!(
        idor_count, 0,
        "chat routes lack an access boundary: {idor_findings:#?}"
    );

    fs::create_dir_all(project.path.join("src/bin")).expect("contract bin directory");
    fs::write(
        project.path.join("src/bin/realtime_chat_contract.rs"),
        CONTRACT,
    )
    .expect("write realtime chat contract");
    fs::copy(
        workspace().join("Cargo.lock"),
        project.path.join("Cargo.lock"),
    )
    .expect("copy workspace lockfile");

    // The generated CI runs strict Clippy; the starter's own tests must pass
    // with the chat module in the crate.
    assert_cargo(
        &project.path,
        &[
            "clippy",
            "--offline",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    );
    let tested = assert_cargo(&project.path, &["test", "--offline", "--bin", &package]);
    assert!(
        tested.contains("security_tests::production_responses_carry_the_security_headers ... ok"),
        "the generated tests did not run\n{tested}"
    );

    let run = |arguments: &[&str]| assert_cargo(&project.path, arguments);
    let migrated = run(&[
        "run",
        "--offline",
        "--quiet",
        "--bin",
        &package,
        "--",
        "db:migrate",
    ]);
    assert!(
        migrated.contains("create_realtime_chat_tables"),
        "{migrated}"
    );
    let contract = run(&[
        "run",
        "--offline",
        "--quiet",
        "--bin",
        "realtime_chat_contract",
    ]);
    assert!(
        contract.contains("realtime chat contract passed"),
        "{contract}"
    );
    let rolled_back = run(&[
        "run",
        "--offline",
        "--quiet",
        "--bin",
        &package,
        "--",
        "db:rollback",
    ]);
    assert!(
        rolled_back.contains("Rolling back:")
            && rolled_back.contains("create_realtime_chat_tables"),
        "{rolled_back}"
    );
    let migrated_again = run(&[
        "run",
        "--offline",
        "--quiet",
        "--bin",
        &package,
        "--",
        "db:migrate",
    ]);
    assert!(
        migrated_again.contains("create_realtime_chat_tables"),
        "{migrated_again}"
    );

    let controller_before =
        fs::read_to_string(project.path.join(CHAT_OUTPUTS[1])).expect("generated controller");
    let rerun = rullst(&project.path, &["make:chat"]);
    assert!(!rerun.status.success(), "a second make:chat must refuse");
    assert!(output_text(&rerun).contains("refusing to overwrite"));
    assert_eq!(
        fs::read_to_string(project.path.join(CHAT_OUTPUTS[1])).expect("preserved controller"),
        controller_before
    );

    let cleaned = cargo(&project.path, &["clean", "--package", &package]);
    assert!(cleaned.status.success(), "{}", output_text(&cleaned));
}

#[test]
fn realtime_chat_scaffold_refuses_turso_primary_projects_without_writing() {
    let project = GeneratedProject::new("turso");
    let path = project.path.to_str().expect("UTF-8 temporary path");
    let generated = rullst(
        workspace(),
        &[
            "new",
            path,
            "--default",
            "--api",
            "--database",
            "turso",
            "--skip-initial-migration",
        ],
    );
    assert!(
        generated.status.success(),
        "Turso project generation failed\n{}",
        output_text(&generated)
    );
    let manifest = fs::read_to_string(project.path.join("Cargo.toml")).expect("manifest");
    let migrations_before = fs::read_dir(project.path.join("src/migrations"))
        .map(|entries| entries.count())
        .unwrap_or(0);

    let refused = rullst(&project.path, &["make:chat"]);
    let text = output_text(&refused);
    assert!(!refused.status.success(), "{text}");
    assert!(
        text.contains(
            "make:chat needs the SQLx database layer (SQLite, PostgreSQL, MySQL or MariaDB)"
        ),
        "{text}"
    );
    assert!(text.contains("nothing was written"), "{text}");
    for path in CHAT_OUTPUTS {
        assert!(!project.path.join(path).exists(), "{path} was written");
    }
    assert_eq!(
        fs::read_to_string(project.path.join("Cargo.toml")).expect("manifest"),
        manifest
    );
    assert_eq!(
        fs::read_dir(project.path.join("src/migrations"))
            .map(|entries| entries.count())
            .unwrap_or(0),
        migrations_before
    );
}
