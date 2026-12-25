//! Rules over Cargo manifests and generated project files. Only regular
//! files of bounded size are read (never through a symlink), and a finding
//! records a line number, never file contents.

use super::alpha6_passkeys::passkey_features;
use super::catalog::*;
use super::{ManifestUpgradePlan, Rule, SourceFinding, WorkspaceFacts};
use semver::Version;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

#[path = "files/alpha6.rs"]
mod alpha6;
#[path = "files/csrf_scripts.rs"]
mod csrf_scripts;
#[path = "files/deploy.rs"]
mod deploy;
#[path = "files/features.rs"]
mod features;
#[path = "files/footprint.rs"]
mod footprint;
#[path = "files/generated_limits.rs"]
mod generated_limits;
#[path = "files/generated_statements.rs"]
mod generated_statements;
#[path = "files/gitignore.rs"]
mod gitignore;
#[path = "files/htmx.rs"]
mod htmx;
#[path = "files/minor_13_1.rs"]
mod minor_13_1;
#[path = "files/script_tokens.rs"]
mod script_tokens;
#[path = "files/scripts.rs"]
mod scripts;
#[path = "files/webhooks.rs"]
mod webhooks;
pub(super) use alpha6::csrf_static_paths;
#[cfg(test)]
pub(super) use csrf_scripts::{
    compared_lines as csrf_compared_lines, comparisons as csrf_comparisons,
};
use features::{
    SQLX_RING_TLS, enables_sqlx_macros, feature_reference, has_feature, nexus_without_assistant,
};
#[cfg(test)]
pub(super) use generated_limits::{age_controller_line, auth_controller_line, oauth_flow_line};
#[cfg(test)]
pub(super) use generated_statements::{mfa_challenge_line, mfa_step_up_line, password_reset_line};
#[cfg(test)]
pub(super) use minor_13_1::{
    advisory_ignore_lines, env_mail_driver_lines, old_libsqlite3_lock_lines, requirement_below_fix,
    toml_mail_driver_line,
};
#[cfg(test)]
pub(super) use scripts::{
    passes_removed_blueprint, runs_academy_doctor, runs_island_command, runs_live_command,
    runs_migration_auto, runs_removed_cli_command, runs_removed_deploy_target,
    runs_removed_generator, runs_removed_update_command,
};

const MAX_FILE_BYTES: u64 = 1024 * 1024;
const MAX_YAML_ENTRIES: usize = 5_000;
const DEPENDENCY_SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

/// The sorted names `root` lists. A fixed name is scanned only when the
/// directory lists it exactly: on a case-insensitive file system (macOS,
/// Windows) `Justfile` would otherwise open `justfile` a second time.
fn root_names(root: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .take(MAX_YAML_ENTRIES)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

fn finding(rule: &'static Rule, path: PathBuf, line: usize) -> SourceFinding {
    SourceFinding {
        rule,
        path,
        line: line.max(1),
        note: None,
    }
}

/// A regular, bounded UTF-8 file; `None` for anything else.
fn read_small(path: &Path) -> Option<String> {
    let metadata = std::fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > MAX_FILE_BYTES {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

/// The 1-based line of the first line satisfying `matches`.
fn line_of(text: &str, matches: impl Fn(&str) -> bool) -> Option<usize> {
    text.lines()
        .position(|line| matches(line.trim()))
        .map(|index| index + 1)
}

/// The 1-based lines satisfying `matches`, ascending.
fn lines_of(text: &str, matches: impl Fn(&str) -> bool) -> Vec<usize> {
    text.lines()
        .enumerate()
        .filter(|(_, line)| matches(line.trim()))
        .map(|(index, _)| index + 1)
        .collect()
}

/// The line declaring dependency `key` (`key = ...` or `[...dependencies.key]`).
fn dependency_line(text: &str, key: &str) -> usize {
    line_of(text, |line| {
        let declared = line
            .strip_prefix(key)
            .or_else(|| {
                line.strip_prefix('"')
                    .and_then(|rest| rest.strip_prefix(key))
                    .and_then(|rest| rest.strip_prefix('"'))
            })
            .is_some_and(|rest| rest.trim_start().starts_with('='));
        declared || (line.starts_with('[') && line.ends_with(&format!("dependencies.{key}]")))
    })
    .unwrap_or(1)
}

/// `(key, package, declaration)` for every dependency of a manifest.
fn dependencies(document: &toml::Value) -> Vec<(String, String, toml::Value)> {
    let mut tables = Vec::new();
    for section in DEPENDENCY_SECTIONS {
        tables.extend(document.get(section).and_then(toml::Value::as_table));
    }
    if let Some(targets) = document.get("target").and_then(toml::Value::as_table) {
        for target in targets.values() {
            for section in DEPENDENCY_SECTIONS {
                tables.extend(target.get(section).and_then(toml::Value::as_table));
            }
        }
    }
    tables.extend(
        document
            .get("workspace")
            .and_then(|workspace| workspace.get("dependencies"))
            .and_then(toml::Value::as_table),
    );
    tables
        .into_iter()
        .flat_map(|table| table.iter())
        .map(|(key, value)| {
            let package = value
                .get("package")
                .and_then(toml::Value::as_str)
                .unwrap_or(key)
                .to_string();
            (key.clone(), package, value.clone())
        })
        .collect()
}

/// A dependency that keeps its default features and selects no SQLx driver:
/// `rullst` and `rullst-orm` defaults included one up to 13.0.0-alpha.2.
fn relies_on_default_driver(declaration: &toml::Value) -> bool {
    let defaults = declaration
        .get("default-features")
        .or_else(|| declaration.get("default_features"))
        .and_then(toml::Value::as_bool)
        .unwrap_or(true);
    let selects_driver = declaration
        .get("features")
        .and_then(toml::Value::as_array)
        .is_some_and(|features| {
            features
                .iter()
                .filter_map(toml::Value::as_str)
                .any(|feature| {
                    matches!(
                        feature,
                        "drivers-all" | "strict-sqlite" | "strict-postgres" | "strict-mysql"
                    )
                })
        });
    defaults && !selects_driver
}

/// The lowest major and minor a declaration's requirement admits.
fn minimum(declaration: &toml::Value) -> Option<(u64, u64)> {
    let requirement = declaration
        .as_str()
        .or_else(|| declaration.get("version").and_then(toml::Value::as_str))?;
    let parsed = semver::VersionReq::parse(requirement).ok()?;
    let comparator = parsed.comparators.first()?;
    Some((comparator.major, comparator.minor.unwrap_or(0)))
}

/// The features v13 removed from a Rullst package, with their rule:
/// `V13-POLYGLOT-FEATURE`, `V13-OFFLINE-SYNC-REMOVED`,
/// `V13-ORM-ADAPTERS-REMOVED`, `V13-ORM-QDRANT-REMOVED` and
/// `V13-IOT-SIMULATORS-REMOVED`.
fn removed_features(package: &str) -> &'static [(&'static str, &'static Rule)] {
    match package {
        "rullst" => &[
            ("orm-polyglot", &POLYGLOT_FEATURE),
            ("offline-sync", &OFFLINE_SYNC_REMOVED),
            ("orm-mongodb", &ORM_ADAPTERS_REMOVED),
            ("orm-duckdb", &ORM_ADAPTERS_REMOVED),
            ("orm-qdrant", &ORM_QDRANT_REMOVED),
        ],
        "rullst-core" => &[("offline-sync", &OFFLINE_SYNC_REMOVED)],
        "rullst-iot" => &[("experimental-simulators", &IOT_SIMULATORS_REMOVED)],
        "rullst-orm" => &[
            ("polyglot", &POLYGLOT_FEATURE),
            ("mongodb", &ORM_ADAPTERS_REMOVED),
            ("duckdb", &ORM_ADAPTERS_REMOVED),
            ("qdrant", &ORM_QDRANT_REMOVED),
        ],
        _ => &[],
    }
}

/// The rule of the first removed feature a dependency declaration enables.
fn enabled_removed_feature(package: &str, declaration: &toml::Value) -> Option<&'static Rule> {
    let features = declaration
        .get("features")
        .and_then(toml::Value::as_array)?;
    removed_features(package)
        .iter()
        .find(|(removed, _)| {
            features
                .iter()
                .any(|feature| feature.as_str() == Some(removed))
        })
        .map(|(_, rule)| *rule)
}

/// The line and rule of the first `[features]` entry that enables a removed
/// feature through a dependency key, such as `"rullst/orm-polyglot"`.
fn removed_feature_reference(
    document: &toml::Value,
    text: &str,
    packages: &BTreeMap<String, String>,
) -> Option<(usize, &'static Rule)> {
    feature_reference(document, text, packages, |package, feature| {
        removed_features(package)
            .iter()
            .find(|(removed, _)| *removed == feature)
            .map(|(_, rule)| *rule)
    })
}

/// Manifest findings and the workspace facts that Rust rules depend on.
pub(super) fn manifest_findings(
    plans: &[ManifestUpgradePlan],
) -> (Vec<SourceFinding>, WorkspaceFacts) {
    let mut findings = Vec::new();
    let mut facts = WorkspaceFacts::default();
    let mut alpha6 = alpha6::Alpha6Manifests::default();
    for plan in plans {
        let Ok(document) = toml::from_str::<toml::Value>(&plan.original) else {
            continue;
        };
        let declared = dependencies(&document);
        let packages: BTreeMap<String, String> = declared
            .iter()
            .map(|(key, package, _)| (key.clone(), package.clone()))
            .collect();
        // The SQLx TLS rules once per manifest, like a review rule in Rust.
        let mut sqlx_tls = [None; SQLX_RING_TLS.len()];
        for (key, package, declaration) in declared {
            if let Some(rule) = enabled_removed_feature(&package, &declaration) {
                findings.push(finding(
                    rule,
                    plan.path.clone(),
                    dependency_line(&plan.original, &key),
                ));
            }
            let inherited = declaration
                .get("workspace")
                .and_then(toml::Value::as_bool)
                .unwrap_or(false);
            if !inherited && nexus_without_assistant(&package, &declaration) {
                findings.push(finding(
                    &NEXUS_AI_FEATURE,
                    plan.path.clone(),
                    dependency_line(&plan.original, &key),
                ));
            }
            facts.passkeys |= has_feature(&declaration, passkey_features(&package));
            alpha6.declaration(
                (plan.path.as_path(), plan.original.as_str()),
                (key.as_str(), package.as_str()),
                &declaration,
                &mut facts,
            );
            match package.as_str() {
                "sqlx" => {
                    facts.sqlx_macros |= enables_sqlx_macros(&declaration);
                    for (line, (features, _)) in sqlx_tls.iter_mut().zip(SQLX_RING_TLS) {
                        if line.is_none() && has_feature(&declaration, features) {
                            *line = Some(dependency_line(&plan.original, &key));
                        }
                    }
                }
                "rullst-labs-runner" => findings.push(finding(
                    &LABS_RUNNER,
                    plan.path.clone(),
                    dependency_line(&plan.original, &key),
                )),
                "rullst" | "rullst-orm" if !inherited && relies_on_default_driver(&declaration) => {
                    let rule = if package == "rullst" {
                        &RULLST_DEFAULT_FEATURES
                    } else {
                        &ORM_DEFAULT_FEATURES
                    };
                    findings.push(finding(
                        rule,
                        plan.path.clone(),
                        dependency_line(&plan.original, &key),
                    ));
                }
                _ => {}
            }
        }
        facts.passkeys |=
            feature_reference(&document, &plan.original, &packages, |package, name| {
                passkey_features(package).contains(&name).then_some(())
            })
            .is_some();
        alpha6.features(&document, &plan.original, &packages, &mut facts);
        if let Some((line, rule)) = removed_feature_reference(&document, &plan.original, &packages)
        {
            findings.push(finding(rule, plan.path.clone(), line));
        }
        for (line, (features, rule)) in sqlx_tls.into_iter().zip(SQLX_RING_TLS) {
            let line = line.or_else(|| {
                feature_reference(&document, &plan.original, &packages, |package, feature| {
                    (package == "sqlx" && features.contains(&feature)).then_some(())
                })
                .map(|(line, ())| line)
            });
            if let Some(line) = line {
                findings.push(finding(rule, plan.path.clone(), line));
            }
        }
    }
    findings.extend(alpha6.findings());
    (findings, facts)
}

/// The root package name, when the root manifest declares a package.
fn package_name(root: &Path, plans: &[ManifestUpgradePlan]) -> Option<(PathBuf, String, usize)> {
    let manifest = root.join("Cargo.toml");
    let plan = plans.iter().find(|plan| plan.path == manifest)?;
    let document = toml::from_str::<toml::Value>(&plan.original).ok()?;
    let name = document.get("package")?.get("name")?.as_str()?.to_string();
    let line = line_of(&plan.original, |line| {
        line.strip_prefix("name")
            .is_some_and(|rest| rest.trim_start().starts_with('='))
    })
    .unwrap_or(1);
    Some((manifest, name, line))
}

/// The line of a `[mail]` or `[mailer]` `driver` that v13 removed, read like
/// the `Mail` facade reads `Rullst.toml`.
fn removed_mail_driver_line(text: &str) -> Option<usize> {
    let mut in_mail = false;
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.starts_with('[') {
            in_mail = line == "[mail]" || line == "[mailer]";
        } else if in_mail
            && let Some((key, value)) = line.split_once('=')
            && key.trim() == "driver"
            && is_removed_mail_driver(value.split('#').next().unwrap_or(value))
        {
            return Some(index + 1);
        }
    }
    None
}

/// A lowercase DNS label, as Kubernetes object names require.
fn dns_label(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 55
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        && !name.starts_with('-')
        && !name.ends_with('-')
}

/// Findings in generated project files at the workspace root, and the rule
/// of every script line a `rullst-upgrade: reviewed` marker left out.
pub(super) fn project_findings(
    root: &Path,
    plans: &[ManifestUpgradePlan],
    target: &Version,
) -> (Vec<SourceFinding>, Vec<&'static Rule>) {
    let mut findings = Vec::new();
    let mut push = |rule: &'static Rule, relative: &str, line: usize| {
        findings.push(finding(rule, root.join(relative), line));
    };
    let gitignore = read_small(&root.join(".gitignore"));
    // A generated database block (`*.sqlite`) without the journal files.
    if let Some(text) = &gitignore
        && text.contains("*.sqlite")
        && !text.contains("*.sqlite-wal")
    {
        push(&GITIGNORE_DATABASES, ".gitignore", 1);
    }
    if let Some(text) = read_small(&root.join(".cargo/config.toml"))
        && !gitignore
            .as_deref()
            .is_some_and(|ignored| ignored.contains(".cargo/config.toml"))
    {
        for line in lines_of(&text, |line| line.contains("fuse-ld")) {
            push(&LINKER_CONFIG, ".cargo/config.toml", line);
        }
    }
    // Files that only the 12.0 CLI generated: an MSVC flag the linker does
    // not support, an ignored lockfile and an unlocked container build.
    if let Some(text) = read_small(&root.join(".cargo/config.toml")) {
        for line in lines_of(&text, |line| {
            !line.trim_start().starts_with('#') && line.contains("/DEBUG:FASTLINK")
        }) {
            push(&MSVC_FASTLINK, ".cargo/config.toml", line);
        }
    }
    if let Some(text) = &gitignore {
        for line in gitignore::lock_ignoring_lines(text) {
            push(&CARGO_LOCK_IGNORED, ".gitignore", line);
        }
    }
    if let Some(text) = read_small(&root.join("Dockerfile")) {
        for line in lines_of(&text, |line| {
            let line = line.trim_start();
            !line.starts_with('#')
                && line.contains("cargo build")
                && !line.contains("--locked")
                && !line.contains("--frozen")
        }) {
            push(&DOCKER_UNLOCKED_BUILD, "Dockerfile", line);
        }
    }
    if let Some(line) = deploy::dockerfile_without_database_url(root) {
        push(&DEPLOY_SQLITE_URL, "Dockerfile", line);
    }
    for relative in deploy::CADDYFILES {
        let Some(text) = read_small(&root.join(relative)) else {
            continue;
        };
        if let Some(line) = deploy::caddyfile_without_health_checks(&text) {
            push(&DEPLOY_CADDY_HEALTH, relative, line);
        }
        if let Some(line) = deploy::caddyfile_without_encode(&text) {
            push(&DEPLOY_CADDY_ENCODE, relative, line);
        }
    }
    if let Some(text) = read_small(&root.join(".dockerignore"))
        && !(text.contains(".env.*") && text.contains("*.sqlite"))
    {
        push(&DOCKER_CONTEXT, ".dockerignore", 1);
    }
    if read_small(&root.join("Foundry.toml")).is_some() {
        push(&FOUNDRY_SERVICE, "Foundry.toml", 1);
        push(&DEPLOY_GENERATORS_REMOVED, "Foundry.toml", 1);
    }
    // Files the removed deploy targets and generators wrote.
    for file in ["fly.toml", "render.yaml", "railway.json", "railway.toml"] {
        if read_small(&root.join(file)).is_some() {
            push(&DEPLOY_TARGETS_REMOVED, file, 1);
        }
    }
    if read_small(&root.join("flake.nix")).is_some_and(|text| {
        text.contains("Rullst Nix Development Environment")
            || text.contains("description = \"A Rullst Application\"")
    }) {
        push(&DEPLOY_GENERATORS_REMOVED, "flake.nix", 1);
    }
    for file in ["build_buildah.sh", "src/grpc/mod.rs"] {
        if read_small(&root.join(file)).is_some() {
            push(&DEPLOY_GENERATORS_REMOVED, file, 1);
        }
    }
    if let Some(text) = read_small(&root.join("docker-compose.prod.yml"))
        && !text.contains("172.31.250.10")
    {
        push(&VPS_PROXY, "docker-compose.prod.yml", 1);
    }
    // The shell `make:omni` generated: its Tauri configuration or runtime.
    if let Some(shell) = ["omni-app/tauri.conf.json", "omni-app/src/lib.rs"]
        .into_iter()
        .find(|path| read_small(&root.join(path)).is_some())
    {
        push(&OMNI_REMOVED, shell, 1);
    }
    if let Some(text) = read_small(&root.join("rullst-client.ts"))
        && !text.contains("X-CSRF-Token")
    {
        push(&TS_CLIENT_REGENERATE, "rullst-client.ts", 1);
    }
    if let Some(client) = htmx::legacy_client(root) {
        push(&HTMX_2_CLIENT, client, 1);
    }
    for name in [".env", ".env.example"] {
        let Some(text) = read_small(&root.join(name)) else {
            continue;
        };
        for line in lines_of(&text, |line| line.starts_with("OTEL_EXPORTER_OTLP_")) {
            push(&OTLP_ENVIRONMENT, name, line);
        }
        for line in lines_of(&text, removed_mail_setting) {
            push(&MAIL_REMOVED, name, line);
        }
        for line in lines_of(&text, removed_billing_setting) {
            push(&CAPITAL_REMOVED, name, line);
        }
    }
    if let Some(text) = read_small(&root.join("Rullst.toml"))
        && let Some(line) = removed_mail_driver_line(&text)
    {
        push(&MAIL_REMOVED, "Rullst.toml", line);
    }
    for line in webhooks::unregistered_paths(root) {
        push(&SIGNED_WEBHOOK_WAF_BODY, "Rullst.toml", line);
    }
    if let Some((file, line)) = alpha6::sqlite_without_journal_mode(root) {
        push(&SQLITE_WAL_AVAILABLE, file, line);
    }
    let mut scripts: Vec<String> = root_names(root)
        .into_iter()
        .filter(|name| matches!(name.as_str(), "Makefile" | "justfile" | "Justfile"))
        .collect();
    let mut kubernetes = read_small(&root.join("build_buildah.sh")).is_some();
    for entry in WalkDir::new(root)
        .max_depth(4)
        .follow_links(false)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0
                || !matches!(
                    entry.file_name().to_str(),
                    Some("target" | ".git" | "node_modules" | "vendor" | ".rullst")
                )
        })
        .filter_map(Result::ok)
        .take(MAX_YAML_ENTRIES)
    {
        let Ok(relative) = entry.path().strip_prefix(root) else {
            continue;
        };
        let relative = relative.to_string_lossy().replace('\\', "/");
        let extension = entry.path().extension().and_then(|value| value.to_str());
        let in_workflows = relative.starts_with(".github/workflows/");
        if matches!(extension, Some("yml" | "yaml")) && !in_workflows {
            let Some(text) = read_small(entry.path()) else {
                continue;
            };
            kubernetes |= text.contains("apiVersion:") && text.contains("kind:");
            for line in lines_of(&text, |line| line.contains("kubernetes.io/ingress.class")) {
                push(&K8S_INGRESS_TLS, &relative, line);
            }
        } else if in_workflows || (entry.depth() == 1 && extension == Some("sh")) {
            scripts.push(relative);
        }
    }
    let mut reviewed = Vec::new();
    for script in scripts {
        let Some(text) = read_small(&root.join(&script)) else {
            continue;
        };
        for (rule, line) in scripts::script_findings(&text, &mut reviewed) {
            push(rule, &script, line);
        }
        for line in minor_13_1::advisory_ignore_lines(&text) {
            push(&AUDIT_IGNORE_SQLITE_ADVISORY, &script, line);
        }
        if script.starts_with(".github/workflows/")
            && (script.ends_with(".yml") || script.ends_with(".yaml"))
        {
            for line in
                scripts::workflow_cli_pin_findings(&text, &target.to_string(), &mut reviewed)
            {
                push(&WORKFLOW_CLI_PIN, &script, line);
            }
        }
    }
    for (file, line) in footprint::green_mentions(root, &mut reviewed) {
        push(&CLI_GREEN_RENAMED, &file, line);
    }
    for (file, line) in csrf_scripts::comparisons(root) {
        push(&CSRF_TOKEN_COMPARED, &file, line);
    }
    minor_13_1::project_findings(root, plans, &mut findings);
    // Generated files whose limits a later CLI corrected, in the root and in
    // every package of the workspace.
    let mut packages: Vec<&Path> = plans
        .iter()
        .filter(|plan| plan.is_package)
        .filter_map(|plan| plan.path.parent())
        .chain([root])
        .collect();
    packages.sort_unstable();
    packages.dedup();
    for package in packages {
        if let Some(line) = generated_limits::oauth_start_without_limits(package) {
            let flow = package.join(generated_limits::OAUTH_FLOW);
            findings.push(finding(&OAUTH_START_LIMITS, flow, line));
        }
        if let Some(line) = generated_limits::age_gate_without_account_limit(package) {
            let controller = package.join(generated_limits::AGE_CONTROLLER);
            findings.push(finding(&AGE_GATE_ACCOUNT_LIMIT, controller, line));
        }
        if let Some(line) = generated_limits::credential_limit_without_network_share(package) {
            let controller = package.join(generated_limits::AUTH_CONTROLLER);
            findings.push(finding(&CREDENTIAL_NETWORK_LIMIT, controller, line));
        }
        if let Some(line) = generated_statements::mfa_attempts_read_first(package) {
            let challenge = package.join(generated_statements::MFA_CHALLENGE);
            findings.push(finding(&MFA_ATTEMPT_LIMIT, challenge, line));
        }
        if let Some(line) = generated_statements::mfa_step_up_without_share(package) {
            let challenge = package.join(generated_statements::MFA_CHALLENGE);
            findings.push(finding(&MFA_STEP_UP_SHARE, challenge, line));
        }
        if let Some(line) = generated_statements::reset_cooldown_read_first(package) {
            let model = package.join(generated_statements::PASSWORD_RESET);
            findings.push(finding(&PASSWORD_RESET_COOLDOWN, model, line));
        }
    }
    if kubernetes
        && let Some((manifest, name, line)) = package_name(root, plans)
        && !dns_label(&name)
    {
        findings.push(finding(&K8S_NAMES, manifest, line));
    }
    (findings, reviewed)
}
