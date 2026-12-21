//! Opt-in v13 declaration consumer for the recognized authenticated SaaS starter.
use super::{consumer_files as writes, consumer_support};
use clap::{Arg, ArgMatches, Command};
use std::{
    io,
    path::{Path, PathBuf},
};
use toml_edit::DocumentMut;

mod routing;
use writes::Edit;

pub(crate) fn command() -> Command {
    Command::new("make:age-gate")
        .about("Add an explicit first-party age declaration to a SaaS dashboard; answers are declared, not verified")
        .arg(Arg::new("blueprint").long("blueprint").default_value("saas").value_parser(["saas"]))
        .arg(
            Arg::new("privacy-source")
                .long("privacy-source")
                .value_parser(clap::value_parser!(PathBuf))
                .help("Explicit local privacy source matching this CLI; defaults to the matching registry version"),
        )
        .arg(
            Arg::new("minimum-age")
                .long("minimum-age")
                .required(true)
                .value_parser(clap::value_parser!(u8).range(1..=120))
                .help("Minimum age in whole years (1 to 120) that a visitor declares to reach /dashboard; your policy decision, not a legal default"),
        )
        .arg(
            Arg::new("policy-version")
                .long("policy-version")
                .required(true)
                .help("Identifier of this policy, recorded with every age decision; use a new one when the policy changes (letters, digits, _ - . :, at most 128)"),
        )
        .arg(
            Arg::new("tenant-ref")
                .long("tenant-ref")
                .required(true)
                .help("Server-owned SaaS tenant, fixed at generation"),
        )
        .arg(
            Arg::new("replay-store")
                .long("replay-store")
                .required(true)
                .value_parser(["sqlite", "postgres"]),
        )
}

pub(crate) fn run(matches: &ArgMatches) -> Result<(), Box<dyn std::error::Error>> {
    let root = std::env::current_dir()?;
    let source = matches
        .get_one::<PathBuf>("privacy-source")
        .map(PathBuf::as_path);
    let minimum = *matches
        .get_one::<u8>("minimum-age")
        .ok_or_else(|| invalid("minimum age is required"))?;
    let version = argument(matches, "policy-version")?;
    let tenant = argument(matches, "tenant-ref")?;
    let consumer = argument(matches, "blueprint")?;
    let profile = argument(matches, "replay-store")?;
    let edits = plan(&root, source, minimum, version, tenant, profile, consumer)?;
    writes::apply(&edits)?;
    println!(
        "Age declaration installed for /dashboard. Configure the required private key and replay store in AGE_GATE.md before starting the app. Answers remain declared, not verified."
    );
    Ok(())
}

fn argument<'a>(matches: &'a ArgMatches, name: &str) -> Result<&'a str, io::Error> {
    matches
        .get_one::<String>(name)
        .map(String::as_str)
        .ok_or_else(|| invalid("required age-gate argument is missing"))
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn plan(
    root: &Path,
    source: Option<&Path>,
    minimum: u8,
    version: &str,
    tenant: &str,
    profile: &str,
    consumer: &str,
) -> Result<Vec<Edit>, Box<dyn std::error::Error>> {
    if consumer != "saas" {
        return Err(invalid("make:age-gate supports only the SaaS dashboard").into());
    }
    for token in [version, tenant] {
        if token.is_empty()
            || token.len() > 128
            || !token
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b':'))
        {
            return Err(invalid(
                "policy version and tenant reference must be bounded opaque ASCII tokens",
            )
            .into());
        }
    }
    let source = consumer_support::privacy_source(source, "src/age_assurance/challenge_tokens.rs")?;
    // Links above the project are the developer's; links beneath it are refused.
    let root = &writes::project_root(root)?;
    let manifest_path = root.join("Cargo.toml");
    let manifest = writes::read(&manifest_path)?;
    let mut parsed = manifest.parse::<DocumentMut>()?;
    consumer_support::recognized_auth(
        root,
        consumer,
        "A custom authentication is not supported; review its integration separately",
    )?;
    let mut edits = Vec::new();
    let main_path = root.join("src/main.rs");
    let main = writes::read(&main_path)?;
    let startup = "rullst::artisan!(crate::migrations::get_migrations());";
    if main.matches(startup).count() != 1 {
        return Err(invalid("unrecognized SaaS startup shape").into());
    }
    let mut main_updated = main.replacen(
        startup,
        &format!("{startup}\n    controllers::age_controller::initialize().await?;"),
        1,
    );
    let lib_path = root.join("src/lib.rs");
    let (router_path, router) = if lib_path.exists() {
        (lib_path.clone(), writes::read(&lib_path)?)
    } else {
        (main_path.clone(), main_updated.clone())
    };
    let updated_router = routing::protect(&router)?;
    if router_path == main_path {
        main_updated = updated_router;
    } else {
        edits.push(Edit::replace(router_path, router, updated_router));
    }
    syn::parse_file(&main_updated)?;
    edits.push(Edit::replace(main_path, main, main_updated));

    let registry = root.join("src/controllers/mod.rs");
    let previous = writes::read(&registry)?;
    let updated = format!("{previous}\npub mod age_controller;\n");
    syn::parse_file(&updated)?;
    edits.push(Edit::replace(registry, previous, updated));

    let (store_type, store_open) = match profile {
        "sqlite" => (
            "SqliteReplayStore",
            "SqliteReplayStore::open(database, 10_000).await?",
        ),
        "postgres" => (
            "PostgresReplayStore",
            "PostgresReplayStore::connect(database, 10_000).await?",
        ),
        _ => return Err(invalid("unsupported age replay store").into()),
    };
    let config = include_str!("config.rs.template")
        .replace("__STORE_TYPE__", store_type)
        .replace("__STORE_OPEN__", store_open)
        .replace("__POLICY_VERSION__", &format!("{version:?}"))
        .replace("__TENANT_REF__", &format!("{tenant:?}"))
        .replace("__AUDIENCE__", "\"saas-dashboard\"")
        .replace("__MINIMUM_AGE__", &minimum.to_string());
    for (name, content) in [
        (
            "src/controllers/age_controller.rs",
            include_str!("controller.rs.template").to_owned(),
        ),
        ("src/controllers/age_gate/config.rs", config),
        (
            "src/controllers/age_gate/page.rs",
            include_str!("page.rs.template").to_owned(),
        ),
    ] {
        syn::parse_file(&content)?;
        edits.push(Edit::create(
            root.join(name),
            consumer_support::formatted(&content)?,
        )?);
    }
    consumer_support::privacy_dependency(
        root,
        &mut parsed,
        source.as_deref(),
        &["challenge-tokens", profile],
    )?;
    for (name, version) in [("ring", "0.17"), ("hex", "0.4")] {
        if parsed["dependencies"].get(name).is_none() {
            parsed["dependencies"][name] = toml_edit::value(version);
        }
    }
    if profile == "postgres" {
        // `connect` never creates the schema: generate the deployment step.
        consumer_support::default_run(&mut parsed)?;
        let init = include_str!("init_postgres.rs.template");
        syn::parse_file(init)?;
        edits.push(Edit::create(
            root.join("src/bin/age-init.rs"),
            consumer_support::formatted(init)?,
        )?);
    }
    edits.push(Edit::replace(manifest_path, manifest, parsed.to_string()));
    edits.push(Edit::create(
        root.join("AGE_GATE.md"),
        include_str!("README.md.template").replace("__PROFILE__", profile),
    )?);
    Ok(edits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_policy_options_explain_their_values() {
        let help = command().render_long_help().to_string();
        for text in [
            "Minimum age in whole years (1 to 120)",
            "Identifier of this policy, recorded with every age decision",
        ] {
            assert!(help.contains(text), "{help}");
        }
        assert!(!help.contains("preview"), "{help}");
    }

    #[test]
    fn generated_dashboard_binds_only_the_fixed_tenant() {
        let temporary = tempfile::tempdir().unwrap();
        // A symlinked parent, as macOS spells its temporary directory.
        let root = &writes::symlinked_project(temporary.path());
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"consumer\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrullst = \"13\"\n",
        )
        .unwrap();
        crate::blueprints::apply(
            crate::blueprints::SAAS_BLUEPRINT_ID,
            root,
            "consumer",
            "consumer",
            false,
            false,
            true,
            "Active Record",
            "Zero-Bundle HTMX",
        )
        .unwrap();
        for tenant in ["", "tenant/other", "tenant?school=x"] {
            assert!(plan(root, None, 18, "dashboard-v1", tenant, "sqlite", "saas").is_err());
        }
        // A link beneath the project is still refused, and nothing is written through it.
        #[cfg(unix)]
        {
            let outside = temporary.path().join("outside");
            std::fs::create_dir(&outside).unwrap();
            let linked = root.join("src/controllers/age_gate");
            std::os::unix::fs::symlink(&outside, &linked).unwrap();
            assert!(
                plan(
                    root,
                    None,
                    18,
                    "dashboard-v1",
                    "tenant-alpha",
                    "sqlite",
                    "saas"
                )
                .is_err()
            );
            std::fs::remove_file(&linked).unwrap();
            assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
        }
        let edits = plan(
            root,
            None,
            18,
            "dashboard-v1",
            "tenant-alpha",
            "sqlite",
            "saas",
        )
        .unwrap();
        writes::apply(&edits).unwrap();
        let controllers = root.join("src/controllers");
        let config = std::fs::read_to_string(controllers.join("age_gate/config.rs")).unwrap();
        assert!(config.contains("const TENANT_REF: &str = \"tenant-alpha\";"));
        let page = std::fs::read_to_string(controllers.join("age_gate/page.rs")).unwrap();
        assert!(page.contains("action=\"/dashboard\""));
        assert!(!controllers.join("age_gate/selection.rs").exists());
        // SQLite opens its own file: no initialization binary.
        assert!(!root.join("src/bin/age-init.rs").exists());
        for name in [
            "age_controller.rs",
            "age_gate/config.rs",
            "age_gate/page.rs",
        ] {
            let source = std::fs::read_to_string(controllers.join(name)).unwrap();
            for removed in ["school", "TenantContext", "Option<String>"] {
                assert!(!source.contains(removed), "{name} still contains {removed}");
            }
        }
    }

    #[test]
    fn a_postgres_replay_store_gets_its_initialization_binary() {
        let temporary = tempfile::tempdir().unwrap();
        let root = &temporary.path().canonicalize().unwrap();
        std::fs::write(
            root.join("Cargo.toml"),
            "[package]\nname = \"consumer\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\nrullst = \"13\"\n",
        )
        .unwrap();
        crate::blueprints::apply(
            crate::blueprints::SAAS_BLUEPRINT_ID,
            root,
            "consumer",
            "consumer",
            false,
            false,
            true,
            "Active Record",
            "Zero-Bundle HTMX",
        )
        .unwrap();
        let edits = plan(
            root,
            None,
            18,
            "dashboard-v1",
            "tenant-alpha",
            "postgres",
            "saas",
        )
        .unwrap();
        writes::apply(&edits).unwrap();
        let init = std::fs::read_to_string(root.join("src/bin/age-init.rs")).unwrap();
        assert!(init.contains("PostgresReplayStore::initialize(database, 10_000)"));
        assert!(init.contains("RULLST_AGE_REPLAY_DATABASE"));
        let config =
            std::fs::read_to_string(root.join("src/controllers/age_gate/config.rs")).unwrap();
        assert!(config.contains("PostgresReplayStore::connect(database, 10_000)"));
        let manifest = std::fs::read_to_string(root.join("Cargo.toml")).unwrap();
        assert!(
            manifest.contains("default-run = \"consumer\""),
            "{manifest}"
        );
        let guide = std::fs::read_to_string(root.join("AGE_GATE.md")).unwrap();
        assert!(guide.contains("cargo run --bin age-init"));
    }
}
