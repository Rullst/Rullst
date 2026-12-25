//! Upgrade detectors corrected for 13.1.0-rc.2: Nexus builders found by
//! receiver, script lines that only mention a removed command, workflow pins
//! already at the target, a re-included `Cargo.lock` and signed-webhook
//! registrations outside comments.

use super::super::files::runs_removed_cli_command;
use super::files::Project;
use super::*;

fn codes(source: &str, code: &str) -> Vec<usize> {
    scan_with(source, "views.rs", &WorkspaceFacts::default())
        .into_iter()
        .filter(|(found, _)| *found == code)
        .map(|(_, line)| line)
        .collect()
}

const NEXUS: &str = "V13-NEXUS-INFALLIBLE-BUILD-REMOVED";

/// #1015: only a Nexus builder's `.build()` is the removed one.
#[test]
fn nexus_build_is_located_by_its_receiver() {
    let source = r#"use rullst::nexus::Nexus;
fn admin() -> Router {
    let nexus = Nexus::new().with_brand("Shop");
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    nexus.build()
}
fn given(mut admin: Nexus) -> Router {
    admin = admin.with_required_audit();
    admin.into_router()
}
fn typed() -> Router {
    let admin: rullst::nexus::Nexus = Default::default();
    (admin).build()
}
fn tokio_only() {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let other = Client::builder().build();
}
"#;
    assert_eq!(codes(source, NEXUS), [5, 9, 13]);
    // A binding of another function does not leak.
    let scoped = "use rullst::nexus::Nexus;\nfn a() { let nexus = Nexus::new(); }\nfn b(nexus: Builder) { nexus.build(); }\n";
    assert_eq!(codes(scoped, NEXUS), Vec::<usize>::new());
    // `NexusBuilder::…(..)` chains, also behind `&`, count.
    let builder =
        "fn c() { (&NexusBuilder::default()).into_router(); NexusBuilder::new().build(1); }\n";
    assert_eq!(codes(builder, NEXUS), [1]);
}

/// #1014: comments, step names and echoed text only mention the command.
#[test]
fn removed_commands_count_only_where_they_run() {
    for mention in [
        "# Measure with cargo rullst footprint --bench",
        "  - name: Measure with cargo rullst footprint",
        "name: cargo rullst ai",
        "    echo \"### cargo rullst footprint\" >> $GITHUB_STEP_SUMMARY",
        "\t@echo cargo rullst ai status",
        "  - run: printf 'cargo rullst footprint\\n'",
        "    cargo build --release # then cargo rullst footprint",
    ] {
        assert!(!runs_removed_cli_command(mention), "{mention}");
    }
    for runs in [
        "        cargo rullst footprint --bench --json > footprint.json",
        "  - run: cargo rullst footprint --bench",
        "- run: echo start && cargo rullst ai status",
        "  - run: echo start; cargo rullst footprint",
        "\t@cargo rullst ai status",
        "      - \"cargo rullst ai status\"",
        "x=$(cargo rullst ai status --json) | tee out",
    ] {
        assert!(runs_removed_cli_command(runs), "{runs}");
    }
    let project = Project::new();
    project.write(
        ".github/workflows/footprint.yml",
        "# Measure with cargo rullst footprint --bench\nsteps:\n  - name: Measure with cargo rullst footprint\n    run: |\n      echo \"### cargo rullst footprint\"\n      cargo rullst footprint --bench\n",
    );
    let found: Vec<usize> = project
        .findings("[package]\nname = \"app\"\n")
        .into_iter()
        .filter(|(_, code, _)| *code == "V13-CLI-AI-REMOVED")
        .map(|(_, _, line)| line)
        .collect();
    assert_eq!(found, [6]);

    // The names of other workflows run nothing; a matrix of commands does.
    let project = Project::new();
    project.write(
        ".github/workflows/publish.yml",
        "on:\n  workflow_run:\n    workflows: # by name\n      # after both\n      - \"Measure with cargo rullst footprint\"\n\n      - cargo rullst ai\n    types: [completed]\njobs:\n  run:\n    strategy:\n      matrix:\n        cmd:\n          - \"cargo rullst ai status\"\n",
    );
    let found: Vec<usize> = project
        .findings("[package]\nname = \"app\"\n")
        .into_iter()
        .filter(|(_, code, _)| *code == "V13-CLI-AI-REMOVED")
        .map(|(_, _, line)| line)
        .collect();
    assert_eq!(found, [14]);
}

fn pin_lines(project: &Project) -> Vec<usize> {
    project
        .findings("[package]\nname = \"app\"\n")
        .into_iter()
        .filter(|(_, code, _)| *code == "V13-WORKFLOW-CLI-PIN")
        .map(|(_, _, line)| line)
        .collect()
}

/// #1019: a pin already at the target (13.1.0 in these fixtures) is not
/// reported; any other value is.
#[test]
fn workflow_pins_at_the_target_are_not_reported() {
    let project = Project::new();
    project.write(
        ".github/workflows/ci.yml",
        "env:\n  RULLST_CLI_VERSION: \"13.1.0\"\n  RULLST_CLI_VERSION: 13.1.0-rc.1\nsteps:\n  - run: cargo install cargo-rullst --version =13.1.0 --locked\n  - run: cargo install cargo-rullst --version '^13.1.0' --locked\n  - run: cargo binstall cargo-rullst@13.1.0\n  - run: cargo binstall cargo-rullst@13.0.0\n  - run: cargo install cargo-rullst --version=13.1.0 --locked\n",
    );
    assert_eq!(pin_lines(&project), [3, 6, 8]);
}

/// #1015: Git applies `.gitignore` patterns in order.
#[test]
fn a_re_included_cargo_lock_is_not_reported() {
    let lock_lines = |gitignore: &str| -> Vec<usize> {
        let project = Project::new();
        project.write(".gitignore", gitignore);
        project
            .findings("[package]\nname = \"app\"\n")
            .into_iter()
            .filter(|(_, code, _)| *code == "V13-CARGO-LOCK-IGNORED")
            .map(|(_, _, line)| line)
            .collect()
    };
    assert_eq!(
        lock_lines("/target\n**/Cargo.lock\n!/Cargo.lock\n"),
        Vec::<usize>::new()
    );
    assert_eq!(lock_lines("Cargo.lock\n! Cargo.lock\n"), [1]);
    assert_eq!(lock_lines("Cargo.lock\n!Cargo.lock\n/Cargo.lock\n"), [3]);
    assert_eq!(lock_lines("Cargo.lock\n/Cargo.lock\n"), [1, 2]);
    assert_eq!(lock_lines("!Cargo.lock\n"), Vec::<usize>::new());
}

fn webhook_lines(source: &str) -> Vec<usize> {
    let project = Project::new();
    project
        .write(
            "Rullst.toml",
            "[security]\ncsrf_signed_webhook_paths = [\"/webhooks/stripe\"]\n",
        )
        .write("src/main.rs", source);
    project
        .findings("[package]\nname = \"app\"\n")
        .into_iter()
        .filter(|(_, code, _)| *code == "V13-SIGNED-WEBHOOK-WAF-BODY")
        .map(|(_, _, line)| line)
        .collect()
}

/// The Apple callback `make:oauth` lists is no webhook. The exception needs
/// the generated module and names that path only, so a webhook that takes its
/// place, or joins its line, is reported.
#[test]
fn a_form_post_sign_in_callback_is_not_a_webhook() {
    let lines = |paths: &str, module: Option<&str>| {
        let project = Project::new();
        project.write(
            "Rullst.toml",
            &format!("[security]\ncsrf_signed_webhook_paths = [{paths}]\n"),
        );
        if let Some(module) = module {
            project.write(module, "pub fn callback() {}\n");
        }
        project
            .findings("[package]\nname = \"app\"\n")
            .into_iter()
            .filter(|(_, code, _)| *code == "V13-SIGNED-WEBHOOK-WAF-BODY")
            .map(|(_, _, line)| line)
            .collect::<Vec<_>>()
    };
    let apple = Some("src/controllers/oauth/apple.rs");
    let google = Some("src/controllers/oauth/google.rs");
    assert_eq!(
        lines("\"/auth/apple/callback\"", apple),
        Vec::<usize>::new()
    );
    for (paths, module) in [
        ("\"/auth/apple/callback\"", None),
        ("\"/partner/webhook\"", apple),
        ("\"/auth/apple/callback\", \"/partner/webhook\"", apple),
        ("\"/auth/apple/callback/extra\"", apple),
        ("\"/auth/google/callback\"", google),
    ] {
        assert_eq!(lines(paths, module), [2], "{paths} {module:?}");
    }
}

/// #1019: only a real `signed_webhook(..)` call registers a path.
#[test]
fn only_a_signed_webhook_call_registers_a_path() {
    // The text of the issue: a comment above an ordinary route.
    let commented = "fn app() -> Router {\n    // listed in [security] csrf_signed_webhook_paths\n    Router::new().route(\"/webhooks/stripe\", post(handler))\n}\n";
    assert_eq!(webhook_lines(commented), [2]);
    for silent in [
        "/// Registered with signed_webhook(Method::POST, \"/webhooks/stripe\", v).\nfn a() { route(\"/webhooks/stripe\", post(h)); }\n",
        "/* signed_webhook(Method::POST, \"/webhooks/stripe\", v) */\nfn a() { route(\"/webhooks/stripe\", post(h)); }\n",
        "fn a() { let note = \"signed_webhook(\\\"/webhooks/stripe\\\")\"; route(\"/webhooks/stripe\", post(h)); }\n",
        "fn a() { MachineEndpoint::signed_webhook(Method::POST, \"/webhooks/other\", v); route(\"/webhooks/stripe\", post(h)); }\n",
        "fn a() { MachineEndpoint::signed_webhook(Method::POST, path_for(\"/webhooks/stripe\"), v); }\n",
        "const PATH: &str = \"/webhooks/other\";\nfn a() { signed_webhook(Method::POST, PATH, v); route(\"/webhooks/stripe\", post(h)); }\n",
        "fn a() { signed_webhook(Method::POST, PATH, v); }\n",
        "fn a( { signed_webhook(Method::POST, \"/webhooks/stripe\", v); }\n",
    ] {
        assert_eq!(webhook_lines(silent), [2], "{silent}");
    }
    for registered in [
        "fn a() { MachineEndpoint::signed_webhook(Method::POST, \"/webhooks/stripe\", v); }\n",
        "pub const STRIPE: &'static str = \"/webhooks/stripe\";\nfn a() { endpoint.signed_webhook(Method::POST, billing::STRIPE, v); }\n",
        "fn a() { let mut path: &str = \"/webhooks/stripe\"; signed_webhook(Method::POST, path, v); }\n",
        "fn a() { signed_webhook(Method::POST, r\"/webhooks/stripe\", v); }\n",
    ] {
        assert_eq!(
            webhook_lines(registered),
            Vec::<usize>::new(),
            "{registered}"
        );
    }
}
