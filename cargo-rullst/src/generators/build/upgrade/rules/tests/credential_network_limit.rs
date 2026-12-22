//! `V13-CREDENTIAL-NETWORK-LIMIT`: the `credential_rate_limit` that an
//! earlier CLI wrote, without a share per IPv6 /48, is reported; the
//! controller this CLI writes is not.

use super::super::files::auth_controller_line;
use super::files::Project;
use super::*;

const CODE: &str = "V13-CREDENTIAL-NETWORK-LIMIT";
const CONTROLLER: &str = "src/controllers/auth_controller.rs";

/// The limit as the 13.0 CLI wrote it; `fn credential_rate_limit` on line 7.
const EARLIER_CONTROLLER: &str = "use rullst::server::{Next, Request, Response};
const CREDENTIAL_ATTEMPTS_PER_MINUTE: f64 = 10.0;
static CREDENTIAL_LIMITER: LazyLock<rullst::RateLimiter> = LazyLock::new(|| {
    rullst::RateLimiter::new(rullst::RateLimitConfig::per_minute(CREDENTIAL_ATTEMPTS_PER_MINUTE))
});
/// Route middleware for `POST /login`.
pub async fn credential_rate_limit(request: Request, next: Next) -> Response {
    rullst::rate_limit_middleware(rullst::RateLimiter::clone(&CREDENTIAL_LIMITER), request, next)
        .await
}
";

fn findings(project: &Project) -> Vec<(String, &'static str, usize)> {
    project
        .findings("[package]\nname = \"app\"\n")
        .into_iter()
        .filter(|(_, code, _)| *code == CODE)
        .collect()
}

#[test]
fn a_limit_of_an_earlier_cli_is_reported_at_its_definition() {
    let project = Project::new();
    project.write(CONTROLLER, EARLIER_CONTROLLER);
    assert_eq!(findings(&project), [(CONTROLLER.to_string(), CODE, 7)]);
    let rule = &catalog::CREDENTIAL_NETWORK_LIMIT;
    assert_eq!(rule.code, CODE);
    assert_eq!(rule.kind, FindingKind::Review);
    assert_eq!(rule.introduced, "13.1.0");
    assert!(rule.guidance.contains(&format!("reviewed {CODE}")));
    assert!(CATALOG.iter().any(|listed| listed.code == CODE));
}

#[test]
fn the_controller_this_cli_writes_is_not_reported() {
    let controller = crate::generators::auth::controllers::render_auth_controller(None);
    let project = Project::new();
    project.write(CONTROLLER, &controller);
    assert_eq!(findings(&project), []);
    // It is the generated file: without its checks it is reported.
    assert!(auth_controller_line(&controller.replace("check_and_consume", "peek")).is_some());
    let without_share = controller.replace(
        "NETWORK_CREDENTIAL_LIMITER.check_and_consume(&network)",
        "true",
    );
    assert!(auth_controller_line(&without_share).is_some());
}

#[test]
fn the_limit_needs_two_budget_checks_in_code() {
    let limit = |body: &str| {
        format!(
            "pub async fn credential_rate_limit(request: Request, next: Next) -> Response {{ {body} }}\n"
        )
    };
    let one = "fn admits(key: &str) -> bool { CLIENT.check_and_consume(key) && shared(key) }\n";
    let two = "fn shared(key: &str) -> bool { NETWORK.check_and_consume(key) }\n";
    assert_eq!(auth_controller_line(EARLIER_CONTROLLER), Some(7));
    // Checks in the functions it calls, directly or not, count.
    assert_eq!(
        auth_controller_line(&format!("{}{one}{two}", limit("admits(&key)"))),
        None
    );
    assert_eq!(
        auth_controller_line(&format!("{two}{one}{}", limit("admits(&key)"))),
        None
    );
    assert_eq!(
        auth_controller_line(&format!("{}{one}", limit("admits(&key)"))),
        Some(1)
    );
    assert_eq!(
        auth_controller_line(&limit(
            "A.check_and_consume(&k) && k.map(|k| B.check_and_consume(&k))"
        )),
        None
    );
    // A function calling itself is read once.
    let again = "fn admits(key: &str) -> bool { CLIENT.check_and_consume(key) || admits(key) }\n";
    assert_eq!(
        auth_controller_line(&format!("{}{again}", limit("admits(&key)"))),
        Some(1)
    );
    // Checks elsewhere in the file do not.
    let elsewhere = "fn login_by_email(email: &str) -> bool { EMAIL.check_and_consume(email) }\n\
                     fn login_by_account(id: &str) -> bool { ACCOUNT.check_and_consume(id) }\n";
    assert_eq!(
        auth_controller_line(&format!("{EARLIER_CONTROLLER}{elsewhere}")),
        Some(7)
    );
    assert_eq!(
        auth_controller_line(&format!("{EARLIER_CONTROLLER}{one}{two}{two}")),
        Some(7)
    );
    // Nor do functions of another module of the same name, or a signature
    // without a body.
    assert_eq!(
        auth_controller_line(&format!(
            "{}trait T {{ fn admits(&self); }}\n",
            limit("limits::admits(&key)")
        )),
        Some(1)
    );
    // Names in comments and strings are not code.
    let mentioned = "// CLIENT.check_and_consume(key); NETWORK.check_and_consume(key)\nconst NOTE: &str = \"a.check_and_consume(k) b.check_and_consume(k)\";\n";
    assert_eq!(
        auth_controller_line(&format!("{mentioned}{EARLIER_CONTROLLER}")),
        Some(9)
    );
    assert_eq!(
        auth_controller_line(&limit(
            "// A.check_and_consume(&k) B.check_and_consume(&k)\n\"x.check_and_consume(k)\""
        )),
        Some(1)
    );
}

#[test]
fn other_files_at_that_path_are_not_reported() {
    for controller in [
        // No generated middleware: an application's own limit.
        EARLIER_CONTROLLER.replace("credential_rate_limit", "login_limit"),
        // Called or layered, not defined.
        "fn router() { layer(credential_rate_limit); credential_rate_limit(a, b); }\n".to_owned(),
        "fn credential_rate_limit( { x }".to_owned(),
    ] {
        assert_eq!(auth_controller_line(&controller), None, "{controller}");
    }
    let project = Project::new();
    project.write("src/controllers/login.rs", EARLIER_CONTROLLER);
    assert_eq!(findings(&project), []);
}

#[test]
fn a_marker_reviews_it_and_every_package_is_read() {
    let project = Project::new();
    let manifest = "[package]\nname = \"app\"\n";
    project.write("Cargo.toml", manifest).write(
        CONTROLLER,
        &EARLIER_CONTROLLER.replace(
            "pub async fn credential_rate_limit",
            &format!("// rullst-upgrade: reviewed {CODE}: limited at the proxy\npub async fn credential_rate_limit"),
        ),
    );
    let plans = [super::files::plan(
        project.root().join("Cargo.toml"),
        manifest,
    )];
    let scan = scan_workspace(project.root(), &plans, &semver::Version::new(13, 1, 0)).unwrap();
    assert!(
        !scan
            .findings
            .iter()
            .any(|finding| finding.rule.code == CODE)
    );
    assert!(scan.reviewed.iter().any(|rule| rule.code == CODE));

    let project = Project::new();
    project
        .write("apps/web/Cargo.toml", "[package]\nname = \"web\"\n")
        .write(&format!("apps/web/{CONTROLLER}"), EARLIER_CONTROLLER);
    let root = project.root();
    let plans = [
        super::files::plan(root.join("Cargo.toml"), "[package]\nname = \"app\"\n"),
        super::files::plan(
            root.join("apps/web/Cargo.toml"),
            "[package]\nname = \"web\"\n",
        ),
    ];
    let found: Vec<(std::path::PathBuf, usize)> =
        super::super::files::project_findings(root, &plans, &semver::Version::new(13, 1, 0))
            .0
            .into_iter()
            .filter(|finding| finding.rule.code == CODE)
            .map(|finding| {
                (
                    finding.path.strip_prefix(root).unwrap().to_owned(),
                    finding.line,
                )
            })
            .collect();
    assert_eq!(
        found,
        [(std::path::Path::new("apps/web").join(CONTROLLER), 7)]
    );
}
