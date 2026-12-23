//! `V13-OAUTH-START-LIMITS` and `V13-AGE-GATE-ACCOUNT-LIMIT`: the shared
//! flow of `make:oauth` and the controller of `make:age-gate` as an earlier
//! CLI wrote them are reported; the files this CLI writes are not.

use super::super::files::{age_controller_line, oauth_flow_line};
use super::files::Project;
use super::*;

const OAUTH: &str = "V13-OAUTH-START-LIMITS";
const AGE: &str = "V13-AGE-GATE-ACCOUNT-LIMIT";
const FLOW: &str = "src/controllers/oauth/mod.rs";
const CONTROLLER: &str = "src/controllers/age_controller.rs";

/// The start of the flow as the 13.0 CLI wrote it; `begin_login` on line 9.
const EARLIER_FLOW: &str = "use rullst::connect::challenge::{LoginOptions, begin_login};
const MAX_LIVE_CHALLENGES: u32 = 10_000;
pub(crate) async fn start<P: Provider + ?Sized>(provider: &P, options: LoginOptions) -> Response {
    let (store, cookie) = match (challenges().await, challenge_cookie(\"google\")) {
        (Ok(store), Ok(cookie)) => (store, cookie),
        _ => return unavailable(),
    };
    // Stores a fresh challenge.
    match begin_login(store, provider, options).await {
        Ok(redirect) => redirect_with_cookies(redirect.url(), &[redirect.set_cookie(&cookie)]),
        Err(_) => unavailable(),
    }
}
";

/// The controller as the 13.0 CLI wrote it; `.assess(` on line 6.
const EARLIER_CONTROLLER: &str = "pub async fn with_age_gate(mut request: Request, next: Next) -> Response {
    no_store(next.run(request).await)
}
pub async fn submit(Extension(state): Extension<Arc<AgeGateState>>, Form(form): Form<DeclarationForm>) -> Response {
    let challenge = state.tokens.open(&form.challenge, &state.policy, &binding);
    let assessment = state.gate.assess(&state.policy, &binding, &challenge, form.answer).await;
    denied()
}
";

fn findings(project: &Project) -> Vec<(String, &'static str, usize)> {
    project
        .findings("[package]\nname = \"app\"\n")
        .into_iter()
        .filter(|(_, code, _)| [OAUTH, AGE].contains(code))
        .collect()
}

#[test]
fn files_of_an_earlier_cli_are_reported_at_the_call_that_stores() {
    let project = Project::new();
    project
        .write(FLOW, EARLIER_FLOW)
        .write(CONTROLLER, EARLIER_CONTROLLER);
    assert_eq!(
        findings(&project),
        [
            (FLOW.to_string(), OAUTH, 9),
            (CONTROLLER.to_string(), AGE, 6)
        ]
    );
    for rule in [
        &catalog::OAUTH_START_LIMITS,
        &catalog::AGE_GATE_ACCOUNT_LIMIT,
    ] {
        assert_eq!(rule.kind, FindingKind::Review);
        assert_eq!(rule.introduced, "13.1.0");
        assert!(rule.guidance.contains(&format!("reviewed {}", rule.code)));
    }
}

#[test]
fn the_files_this_cli_writes_are_not_reported() {
    let flow = crate::generators::oauth::render_controller(
        "google",
        "rullst::db::sqlx::Sqlite",
        crate::generators::auth::mfa::SecondStep::Absent,
    );
    let controller = include_str!("../../../../age_gate/controller.rs.template");
    // Both are the generated files: without their limits they are reported.
    assert!(oauth_flow_line(&flow.replace("check_and_consume", "peek")).is_some());
    assert!(age_controller_line(&controller.replace("check_and_consume", "peek")).is_some());
    let project = Project::new();
    project.write(FLOW, &flow).write(CONTROLLER, controller);
    assert_eq!(findings(&project), []);
}

#[test]
fn a_flow_needs_both_the_budget_and_the_discard() {
    let budget = "fn admits() -> bool { STARTS.check_and_consume(\"all\") }\n";
    let discard =
        "async fn discard(id: &ChallengeId) { let _ = challenges().await.remove(id).await; }\n";
    assert_eq!(oauth_flow_line(EARLIER_FLOW), Some(9));
    assert_eq!(oauth_flow_line(&format!("{EARLIER_FLOW}{budget}")), Some(9));
    assert_eq!(
        oauth_flow_line(&format!("{EARLIER_FLOW}{discard}")),
        Some(9)
    );
    assert_eq!(
        oauth_flow_line(&format!("{EARLIER_FLOW}{budget}{discard}")),
        None
    );
    // A `.remove(..)` of something else is not the discard.
    let other = "fn forget(map: &mut Map) { map.remove(\"key\"); }\n";
    assert_eq!(
        oauth_flow_line(&format!("{EARLIER_FLOW}{budget}{other}")),
        Some(9)
    );
    // Names in comments and strings are not code.
    let mentioned = "// STARTS.check_and_consume(key); store.remove(&ChallengeId::parse(x)?)\nconst NOTE: &str = \"limiter.check_and_consume(key) store.remove(id) ChallengeId\";\n";
    assert_eq!(
        oauth_flow_line(&format!("{mentioned}{EARLIER_FLOW}")),
        Some(11)
    );
    assert_eq!(
        age_controller_line(&format!(
            "// DECLARATIONS.check_and_consume(id)\n{EARLIER_CONTROLLER}"
        )),
        Some(7)
    );
    assert_eq!(
        age_controller_line(&format!(
            "{EARLIER_CONTROLLER}fn limited(id: i32) -> bool {{ !DECLARATIONS.check_and_consume(&id.to_string()) }}\n"
        )),
        None
    );
}

#[test]
fn other_files_at_those_paths_are_not_reported() {
    for flow in [
        // An application's own flow, without the generated store limit.
        EARLIER_FLOW.replace("MAX_LIVE_CHALLENGES", "CAPACITY"),
        // `begin_login` only imported, defined or mentioned: no call.
        "use rullst::connect::challenge::begin_login;\nconst MAX_LIVE_CHALLENGES: u32 = 1;\n// begin_login(store, provider, options)\n".to_owned(),
        "const MAX_LIVE_CHALLENGES: u32 = 1;\nfn begin_login(x: u8) {}\n".to_owned(),
        "const MAX_LIVE_CHALLENGES: u32 = 1;\nfn a(flow: Flow) { flow.begin_login(1); }\n".to_owned(),
        "fn broken( { begin_login(x); MAX_LIVE_CHALLENGES }".to_owned(),
    ] {
        assert_eq!(oauth_flow_line(&flow), None, "{flow}");
    }
    for controller in [
        // No gate middleware of the generator.
        EARLIER_CONTROLLER.replace("with_age_gate", "with_my_gate"),
        // `with_age_gate` called, not defined; `assess` not a method call.
        "fn a() { with_age_gate(); gate.assess(1); }\n".to_owned(),
        "fn with_age_gate() {}\nfn assess(x: u8) {}\nfn b() { assess(1); }\n".to_owned(),
        "fn with_age_gate( { gate.assess(1) }".to_owned(),
    ] {
        assert_eq!(age_controller_line(&controller), None, "{controller}");
    }
    let project = Project::new();
    project.write("src/main.rs", EARLIER_FLOW);
    assert_eq!(findings(&project), []);
}

#[test]
fn the_first_storing_call_is_the_location_and_a_marker_reviews_it() {
    let twice = format!("{EARLIER_FLOW}async fn again() {{ begin_login(a, b, c).await; }}\n");
    assert_eq!(oauth_flow_line(&twice), Some(9));
    let twice = format!("{EARLIER_CONTROLLER}fn again() {{ gate.assess(1); }}\n");
    assert_eq!(age_controller_line(&twice), Some(6));

    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    let manifest = "[package]\nname = \"app\"\n";
    std::fs::write(root.join("Cargo.toml"), manifest).unwrap();
    let plans = [super::files::plan(root.join("Cargo.toml"), manifest)];
    let write = |relative: &str, text: String| {
        std::fs::create_dir_all(root.join(relative).parent().unwrap()).unwrap();
        std::fs::write(root.join(relative), text).unwrap();
    };
    let marked = |text: &str, call: &str, code: &str| {
        text.replace(
            call,
            &format!("// rullst-upgrade: reviewed {code}: bounded at the proxy\n    {call}"),
        )
    };
    write(FLOW, marked(EARLIER_FLOW, "match begin_login", OAUTH));
    write(
        CONTROLLER,
        marked(EARLIER_CONTROLLER, "let assessment", AGE),
    );
    let scan = scan_workspace(root, &plans, &semver::Version::new(13, 1, 0)).unwrap();
    let ours = |rule: &&Rule| [OAUTH, AGE].contains(&rule.code);
    assert!(!scan.findings.iter().any(|finding| ours(&finding.rule)));
    let mut reviewed: Vec<&str> = scan
        .reviewed
        .iter()
        .filter(|rule| ours(rule))
        .map(|rule| rule.code)
        .collect();
    reviewed.sort_unstable();
    assert_eq!(reviewed, [AGE, OAUTH]);
}

#[test]
fn every_package_of_a_workspace_is_read_once() {
    let project = Project::new();
    project
        .write("apps/web/Cargo.toml", "[package]\nname = \"web\"\n")
        .write(&format!("apps/web/{FLOW}"), EARLIER_FLOW)
        .write(&format!("apps/web/{CONTROLLER}"), EARLIER_CONTROLLER)
        .write(FLOW, EARLIER_FLOW);
    let root = project.root();
    let plans = [
        super::files::plan(root.join("Cargo.toml"), "[package]\nname = \"app\"\n"),
        super::files::plan(
            root.join("apps/web/Cargo.toml"),
            "[package]\nname = \"web\"\n",
        ),
    ];
    let mut found: Vec<(String, &str, usize)> =
        super::super::files::project_findings(root, &plans, &semver::Version::new(13, 1, 0))
            .0
            .into_iter()
            .filter(|finding| [OAUTH, AGE].contains(&finding.rule.code))
            .map(|finding| {
                let relative = finding.path.strip_prefix(root).unwrap();
                (
                    relative.to_string_lossy().replace('\\', "/"),
                    finding.rule.code,
                    finding.line,
                )
            })
            .collect();
    found.sort();
    assert_eq!(
        found,
        [
            (format!("apps/web/{CONTROLLER}"), AGE, 6),
            (format!("apps/web/{FLOW}"), OAUTH, 9),
            (FLOW.to_string(), OAUTH, 9),
        ]
    );
}
