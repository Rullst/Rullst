//! The generated flow bounds sign-in starts, and a provider added to a flow
//! of an earlier CLI still builds against it.

use super::super::project::flow_takes_client;
use super::*;

/// Where `needle` starts in `source`.
fn at(source: &str, needle: &str) -> usize {
    source
        .find(needle)
        .unwrap_or_else(|| panic!("missing: {needle}"))
}

#[test]
fn the_generated_start_passes_the_budgets_then_replaces_the_earlier_attempt() {
    let (_temporary, root) = starter(crate::blueprints::SAAS_BLUEPRINT_ID, false, "Sqlite");
    let notes = installed(&root);
    assert!(notes.iter().all(|note| !note.contains("earlier CLI")));
    let flow = read(&root, "src/controllers/oauth/mod.rs");
    // The global budget follows the store's limit and an attempt's lifetime.
    assert!(flow.contains("const MAX_LIVE_CHALLENGES: u32 = 10_000;"));
    assert!(flow.contains(
        "(MAX_LIVE_CHALLENGES as u64 / (MAX_CHALLENGE_LIFETIME_SECONDS / 60 + 1)) as f64;"
    ));
    assert!(flow.contains("const NETWORK_STARTS_PER_MINUTE: f64 = 60.0;"));
    // One limiter for each budget; a store limit below the divisor still
    // leaves one start a minute.
    let limiter = |name: &str, per_minute: &str| {
        let limiter = &flow[at(
            &flow,
            &format!("static {name}: LazyLock<rullst::RateLimiter>"),
        )..];
        let limiter = &limiter[..at(limiter, "});")];
        assert!(
            limiter.contains("rullst::RateLimitConfig::per_minute("),
            "{name}"
        );
        assert!(limiter.contains(&format!("{per_minute},\n")), "{name}");
    };
    limiter("ALL_STARTS", "STARTS_PER_MINUTE.max(1.0)");
    limiter("NETWORK_STARTS", "NETWORK_STARTS_PER_MINUTE");
    assert!(flow.contains("pub(crate) type Client = Option<Extension<ConnectInfo<SocketAddr>>>;"));
    // A network over its share is refused before it can take from the
    // budget of all clients.
    let admits = &flow[at(&flow, "fn admits_start(client: &Client) -> bool {")..];
    let admits = &admits[..at(admits, "\n}\n")];
    let network = at(admits, "!NETWORK_STARTS.check_and_consume(&network)");
    let all = at(admits, "if ALL_STARTS.check_and_consume(\"all clients\") {");
    assert!(network < at(admits, "return false;") && at(admits, "return false;") < all);
    // Only a refusal by the budget of all clients is logged: at most once a
    // minute, by a function that is given no client.
    assert!(all < at(admits, "report_refusal();\n    false"));
    assert_eq!(admits.matches("report_refusal()").count(), 1);
    assert!(flow.contains(
        "static REFUSAL_REPORTS: LazyLock<rullst::RateLimiter> =\n    LazyLock::new(|| rullst::RateLimiter::new(rullst::RateLimitConfig::per_minute(1.0)));"
    ));
    let report = &flow[at(&flow, "fn report_refusal() {")..];
    let report = &report[..at(report, "\n}\n")];
    assert!(report.contains("if REFUSAL_REPORTS.check_and_consume(\"all clients\") {"));
    assert_eq!(report.matches("eprintln!(").count(), 1);
    assert!(report.contains("STARTS_PER_MINUTE) is refusing starts\""));
    assert!(flow.contains("IpAddr::V4(_) => None,"));
    assert!(flow.contains("Some(format!(\"{a:x}:{b:x}:{c:x}::/48\"))"));

    // In `start`: the budgets, then the store, then the discard, then the
    // new challenge.
    let start = &flow[at(&flow, "pub(crate) async fn start<P: Provider + ?Sized>(")..];
    let start = &start[..at(start, "\n}\n")];
    assert!(start.contains("    client: &Client,\n) -> Response {"));
    let budget = at(
        start,
        "if !admits_start(client) {\n        return too_many(page);",
    );
    let store = at(start, "challenges().await");
    let discard = at(
        start,
        "discard_previous(store, provider_name, page.challenge.as_deref()).await;",
    );
    let begin = at(start, "begin_login(store, provider, options).await");
    assert!(budget < store && store < discard && discard < begin);

    // The discard names the attempt as the callback does, and its failure
    // is only logged.
    assert!(flow.contains("challenge: presented_challenge(headers),"));
    assert!(flow.contains("let challenge_id = presented_challenge(headers);"));
    let discard = &flow[at(&flow, "async fn discard_previous(")..];
    let discard = &discard[..at(discard, "\n}\n")];
    assert!(discard.contains("presented.and_then(|value| ChallengeId::parse(value).ok())"));
    assert!(discard.contains("if let Err(error) = store.remove(&id).await {"));
    assert!(!discard.contains("return Err") && !discard.contains("refused("));
    // A budget refusal keeps the browser's challenge cookie.
    let too_many = &flow[at(&flow, "fn too_many(page: &PageContext) -> Response {")..];
    let too_many = &too_many[..at(too_many, "\n}\n")];
    assert!(too_many.contains("StatusCode::TOO_MANY_REQUESTS"));
    assert!(!too_many.contains("clear()"));

    let google = read(&root, "src/controllers/oauth/google.rs");
    assert!(google.contains("    headers: HeaderMap,\n    client: super::Client,\n"));
    assert!(google.contains("&page,\n        false,\n        &client,\n    )\n    .await"));
}

#[test]
fn every_provider_passes_the_client_address_to_a_current_flow() {
    let (_temporary, root) = starter(crate::blueprints::SAAS_BLUEPRINT_ID, false, "Sqlite");
    for name in ["google", "github", "microsoft", "apple"] {
        let notes = installed_provider(&root, name);
        assert!(notes.iter().all(|note| note != EARLIER_FLOW), "{name}");
        let module = read(&root, &format!("src/controllers/oauth/{name}.rs"));
        assert_eq!(
            module.matches("client: super::Client,").count(),
            1,
            "{name}"
        );
        assert_eq!(module.matches("&client,").count(), 1, "{name}");
    }
    assert!(flow_takes_client(&read(
        &root,
        "src/controllers/oauth/mod.rs"
    )));
}

/// The shared flow as an earlier CLI wrote it: no `Client` type and a
/// `start` of six parameters.
fn earlier_flow(current: &str) -> String {
    let earlier = current
        .replace(
            "pub(crate) type Client = Option<Extension<ConnectInfo<SocketAddr>>>;\n",
            "",
        )
        .replace(
            "    cross_site_post: bool,\n    client: &Client,\n",
            "    cross_site_post: bool,\n",
        )
        .replace(
            "fn admits_start(client: &Client) -> bool {",
            "fn admits_start() -> bool {",
        )
        .replace("if !admits_start(client) {", "if !admits_start() {");
    assert_ne!(earlier, current);
    earlier
}

#[test]
fn a_provider_added_to_an_earlier_flow_calls_it_as_before_and_says_so() {
    let (_temporary, root) = starter(crate::blueprints::SAAS_BLUEPRINT_ID, false, "Sqlite");
    installed(&root);
    let path = root.join("src/controllers/oauth/mod.rs");
    let earlier = earlier_flow(&fs::read_to_string(&path).unwrap());
    assert!(!flow_takes_client(&earlier));
    fs::write(&path, earlier).unwrap();
    for name in ["github", "microsoft", "apple"] {
        let notes = installed_provider(&root, name);
        assert_eq!(
            notes.iter().filter(|note| *note == EARLIER_FLOW).count(),
            1,
            "{name}"
        );
        let module = read(&root, &format!("src/controllers/oauth/{name}.rs"));
        assert!(
            !module.contains("Client,") && !module.contains("&client"),
            "{name}"
        );
        assert!(module.contains("    headers: HeaderMap,\n    csrf: Option<Extension<"));
        let last = if name == "apple" {
            "cross_site_post"
        } else {
            "false"
        };
        assert!(
            module.contains(&format!("&page,\n        {last},\n    )\n    .await")),
            "{name}: {module}"
        );
    }
    assert!(EARLIER_FLOW.contains("V13-OAUTH-START-LIMITS"));
}

#[test]
fn a_flow_takes_the_client_only_with_the_type_and_the_seventh_parameter() {
    let seven = "fn start(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8, client: &Client) {}";
    let six = "fn start(a: u8, b: u8, c: u8, d: u8, e: u8, f: u8) {}";
    let alias = "pub(crate) type Client = Option<u8>;";
    assert!(flow_takes_client(&format!("{alias}\n{seven}\n")));
    assert!(!flow_takes_client(&format!("{alias}\n{six}\n")));
    assert!(!flow_takes_client(&format!("{seven}\n")));
    assert!(!flow_takes_client(&format!("type Other = u8;\n{seven}\n")));
    // Another function of seven parameters is not `start`.
    assert!(!flow_takes_client(&format!(
        "{alias}\n{}\n{six}\n",
        seven.replace("fn start", "fn finish")
    )));
    assert!(!flow_takes_client("fn start( {"));
}

#[test]
fn a_provider_template_must_pass_the_client_exactly_once() {
    let template = format!("fn start(\n{CLIENT_PARAMETER}) {{ super::start(1{CLIENT_ARGUMENT} }}");
    assert_eq!(provider_module(&template, true).unwrap(), template);
    assert_eq!(
        provider_module(&template, false).unwrap(),
        "fn start(\n) { super::start(1).await }"
    );
    for broken in [
        template.replace(CLIENT_PARAMETER, ""),
        template.replace(CLIENT_ARGUMENT, ")"),
        format!("{template}{CLIENT_PARAMETER}"),
        format!("{template}{CLIENT_ARGUMENT}"),
    ] {
        for current in [true, false] {
            assert!(provider_module(&broken, current).is_err(), "{broken}");
        }
    }
}
