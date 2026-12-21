use super::super::files::{
    manifest_findings, project_findings, runs_removed_cli_command, runs_removed_deploy_target,
    runs_removed_generator, runs_removed_update_command,
};
use super::*;

pub(super) fn plan(path: PathBuf, original: &str) -> ManifestUpgradePlan {
    ManifestUpgradePlan {
        path,
        original: original.to_string(),
        updated: original.to_string(),
        is_package: true,
        matched: 1,
        source_majors: BTreeSet::from([12]),
        source_versions: Vec::new(),
        changes: Vec::new(),
        warnings: Vec::new(),
    }
}

pub(super) struct Project {
    root: PathBuf,
}

impl Project {
    pub(super) fn new() -> Self {
        let root =
            std::env::temp_dir().join(format!("rullst-rules-files-{}", rand::random::<u64>()));
        std::fs::create_dir_all(&root).unwrap();
        Self {
            root: root.canonicalize().unwrap(),
        }
    }

    pub(super) fn root(&self) -> &Path {
        &self.root
    }

    pub(super) fn write(&self, relative: &str, text: &str) -> &Self {
        let path = self.root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
        self
    }

    pub(super) fn findings(&self, manifest: &str) -> Vec<(String, &'static str, usize)> {
        let plans = vec![plan(self.root.join("Cargo.toml"), manifest)];
        project_findings(&self.root, &plans, &semver::Version::new(13, 1, 0))
            .0
            .into_iter()
            .map(|finding| {
                let relative = finding.path.strip_prefix(&self.root).unwrap();
                (
                    relative.to_string_lossy().replace('\\', "/"),
                    finding.rule.code,
                    finding.line,
                )
            })
            .collect()
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn manifests_report_removed_and_default_feature_dependencies() {
    let manifest = r#"[package]
name = "app"

[dependencies]
rullst = { version = "12.1.2", default-features = false }
rullst-orm = { version = "12.1.2", features = ["auth"] }
utoipa = "5.3"

[dev-dependencies.runner]
package = "rullst-labs-runner"
version = "12"
"#;
    // Since 13.0.0-alpha.6 Studio takes any utoipa version's document, so a
    // utoipa 5 dependency is no longer reported.
    let (findings, _) = manifest_findings(&[plan(PathBuf::from("Cargo.toml"), manifest)]);
    let found: Vec<_> = findings
        .iter()
        .map(|finding| (finding.rule.code, finding.line))
        .collect();
    assert_eq!(
        found,
        vec![
            ("V13-ORM-DEFAULT-FEATURES", 6),
            ("V13-LABS-RUNNER-REMOVED", 9)
        ]
    );

    // A `rullst` dependency on the defaults, which no longer select a driver.
    for (manifest, line) in [
        ("[dependencies]\nrullst = \"12.1.2\"\n", 2),
        (
            "[dependencies]\nrullst = { version = \"13\", features = [\"auth\"] }\n",
            2,
        ),
        (
            "[package]\nname = \"app\"\n[dependencies.rullst]\nversion = \"13\"\ndefault_features = true\n",
            3,
        ),
    ] {
        let (findings, _) = manifest_findings(&[plan(PathBuf::from("Cargo.toml"), manifest)]);
        let found: Vec<_> = findings
            .iter()
            .map(|finding| (finding.rule.code, finding.line))
            .collect();
        assert_eq!(
            found,
            vec![("V13-RULLST-DEFAULT-FEATURES", line)],
            "{manifest}"
        );
    }
    // Defaults with a selected driver, or no defaults, need no change.
    for manifest in [
        "[dependencies]\nrullst = { version = \"13\", features = [\"strict-sqlite\"] }\n",
        "[dependencies]\nrullst-orm = { version = \"13\", features = [\"drivers-all\"] }\n",
        "[dependencies]\nrullst-orm = { version = \"13\", features = [\"strict-postgres\"] }\n",
        "[dependencies]\nrullst-orm = { version = \"13\", features = [\"strict-mysql\"] }\n",
        "[dependencies]\nrullst = { version = \"13\", default-features = false }\n",
        "[dependencies]\nrullst = { workspace = true }\n",
    ] {
        let (findings, _) = manifest_findings(&[plan(PathBuf::from("Cargo.toml"), manifest)]);
        assert!(findings.is_empty(), "{manifest}: {findings:?}");
    }

    let current = r#"[dependencies]
rullst-orm = { version = "13.0.0-alpha.1", default-features = false, features = ["strict-sqlite"] }
utoipa = { version = "6", features = ["axum_extras"] }
utoipa-axum = "0.3"
[workspace.dependencies]
inherited = { workspace = true, package = "rullst-orm" }
"#;
    let (findings, _) = manifest_findings(&[plan(PathBuf::from("Cargo.toml"), current)]);
    assert!(findings.is_empty());
    let (findings, _) = manifest_findings(&[plan(
        PathBuf::from("Cargo.toml"),
        "[dependencies]\nutoipa-axum = \"0.2\"\n",
    )]);
    assert!(findings.is_empty());
}

#[test]
fn manifests_report_the_removed_aggregate_adapter_features() {
    let manifest = r#"[package]
name = "app"

[dependencies]
rullst = { version = "12.1.2", default-features = false, features = ["orm-polyglot"] }
other = { version = "1", features = ["polyglot", "orm-polyglot"] }

[dependencies.orm]
package = "rullst-orm"
version = "12.1.2"
default-features = false
features = ["strict-sqlite", "polyglot"]

[features]
# edge = ["orm?/polyglot"] enabled every adapter
edge = ["orm?/polyglot"]
"#;
    let (findings, _) = manifest_findings(&[plan(PathBuf::from("Cargo.toml"), manifest)]);
    // Dependency tables may iterate in key order, so compare by line.
    let mut found: Vec<_> = findings
        .iter()
        .map(|finding| (finding.rule.code, finding.line))
        .collect();
    found.sort_by_key(|(_, line)| *line);
    assert_eq!(
        found,
        vec![
            ("V13-POLYGLOT-FEATURE", 5),
            ("V13-POLYGLOT-FEATURE", 8),
            ("V13-POLYGLOT-FEATURE", 16)
        ]
    );

    // Each package has its own name for the removed feature; the individual
    // adapters and unrelated packages are fine.
    let current = r#"[dependencies]
rullst = { version = "13.0.0-alpha.1", default-features = false, features = ["polyglot", "orm-surrealdb"] }
rullst-orm = { version = "13.0.0-alpha.1", default-features = false, features = ["orm-polyglot", "turso"] }
plain = "1"

[features]
mixed = ["rullst/polyglot", "rullst-orm/orm-polyglot", "unknown/orm-polyglot", "dep:plain", "orm-polyglot"]
"#;
    let (findings, _) = manifest_findings(&[plan(PathBuf::from("Cargo.toml"), current)]);
    assert!(findings.is_empty(), "{findings:?}");
}

#[test]
fn manifests_report_the_removed_offline_sync_feature() {
    let manifest = r#"[package]
name = "app"

[dependencies]
rullst = { version = "12.3.0", default-features = false, features = ["orm", "offline-sync"] }
core = { package = "rullst-core", version = "12.3.0", features = ["offline-sync"] }
rullst-orm = { version = "12.3.0", default-features = false, features = ["offline-sync"] }

[features]
sync = ["core/offline-sync"]
"#;
    let (findings, _) = manifest_findings(&[plan(PathBuf::from("Cargo.toml"), manifest)]);
    let mut found: Vec<_> = findings
        .iter()
        .map(|finding| (finding.rule.code, finding.line))
        .collect();
    found.sort_by_key(|(_, line)| *line);
    assert_eq!(
        found,
        vec![
            ("V13-OFFLINE-SYNC-REMOVED", 5),
            ("V13-OFFLINE-SYNC-REMOVED", 6),
            ("V13-OFFLINE-SYNC-REMOVED", 10)
        ]
    );
    // A package enabling both removed features gets one finding.
    let both = "[dependencies]\nrullst = { version = \"12.3.0\", default-features = false, features = [\"offline-sync\", \"orm-polyglot\"] }\n";
    let (findings, _) = manifest_findings(&[plan(PathBuf::from("Cargo.toml"), both)]);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].rule.code, "V13-POLYGLOT-FEATURE");
}

#[test]
fn generated_project_files_are_reviewed() {
    let project = Project::new();
    project
        .write(".gitignore", "/target\n*.sqlite\n")
        .write(".cargo/config.toml", "[target.x]\nrustflags = [\"-C\", \"link-arg=-fuse-ld=mold\"]\n")
        .write(".dockerignore", "target\n.env\n")
        .write("Foundry.toml", "[app]\nport = 3000\n")
        .write("docker-compose.prod.yml", "services:\n  app: {}\n")
        .write("omni-app/tauri.conf.json", "{}\n")
        .write("omni-app/src/lib.rs", "fn run() { tauri::Builder::default(); }\n")
        .write("rullst-client.ts", "export class RullstClient {}\n")
        .write(".env.example", "APP_KEY=\nOTEL_EXPORTER_OTLP_ENDPOINT=http://collector:4318\n")
        .write(
            "k8s/ingress.yaml",
            "apiVersion: networking.k8s.io/v1\nkind: Ingress\nmetadata:\n  annotations:\n    kubernetes.io/ingress.class: nginx\n",
        )
        .write(".github/workflows/release.yml", "steps:\n  - run: cargo rullst omni android --release\n")
        .write("Makefile", "app:\n\tcargo rullst build\nshell:\n\tcargo rullst make:omni --platform desktop\n")
        .write("build.sh", "#!/bin/sh\necho build\n");
    let found = project.findings("[package]\nname = \"my_app\"\n");
    let expected = [
        (".cargo/config.toml", "V13-LINKER-CONFIG", 2),
        (".dockerignore", "V13-DOCKER-CONTEXT", 1),
        (".env.example", "V13-OTLP-ENVIRONMENT", 2),
        (".github/workflows/release.yml", "V13-OMNI-REMOVED", 2),
        (".gitignore", "V13-GITIGNORE-DATABASES", 1),
        ("Cargo.toml", "V13-K8S-NAMES", 2),
        ("Foundry.toml", "V13-DEPLOY-GENERATORS-REMOVED", 1),
        ("Foundry.toml", "V13-FOUNDRY-SERVICE", 1),
        ("Makefile", "V13-OMNI-REMOVED", 4),
        ("docker-compose.prod.yml", "V13-VPS-DEPLOY-PROXY", 1),
        ("k8s/ingress.yaml", "V13-K8S-INGRESS-TLS", 5),
        ("omni-app/tauri.conf.json", "V13-OMNI-REMOVED", 1),
        ("rullst-client.ts", "V13-TS-CLIENT-REGENERATE", 1),
    ];
    let mut found = found;
    found.sort();
    let expected: Vec<_> = expected
        .iter()
        .map(|(path, code, line)| (path.to_string(), *code, *line))
        .collect();
    assert_eq!(found, expected);
}

#[test]
fn scripts_running_the_removed_ai_or_footprint_commands_are_reviewed() {
    let project = Project::new();
    project
        .write(
            ".github/workflows/green.yml",
            "steps:\n  - run: cargo install rullst-ai\n  - run: cargo rullst footprint --json\n",
        )
        .write("justfile", "review:\n    cargo rullst ai review --staged\n")
        .write("deploy.sh", "#!/bin/sh\nrullst ai\n")
        .write(
            "Makefile",
            "context:\n\tcargo rullst generate:ai-context\n\tcargo rullst aide\n\tcargo rullst ai-x\n",
        );
    let mut found = project.findings("[package]\nname = \"my-app\"\n");
    found.sort();
    assert_eq!(
        found,
        [
            (
                ".github/workflows/green.yml".to_string(),
                "V13-CLI-AI-REMOVED",
                3
            ),
            ("deploy.sh".to_string(), "V13-CLI-AI-REMOVED", 2),
            ("justfile".to_string(), "V13-CLI-AI-REMOVED", 2),
        ]
    );
    assert!(runs_removed_cli_command("cargo rullst ai"));
    assert!(runs_removed_cli_command(
        "x=$(cargo rullst ai status --json)"
    ));
    assert!(runs_removed_cli_command("cargo rullst footprint;"));
    assert!(!runs_removed_cli_command("cargo rullst ai:x"));
    assert!(!runs_removed_cli_command("cargo rullst ai_x"));
    assert!(!runs_removed_cli_command("cargo rullst green"));
}

/// A fixed script name is reviewed under the name the directory lists, once,
/// also on case-insensitive file systems where `justfile` opens `Justfile`.
#[test]
fn a_capitalised_justfile_is_reviewed_once_under_its_own_name() {
    let project = Project::new();
    project.write("Justfile", "review:\n    cargo rullst ai review --staged\n");
    assert_eq!(
        project.findings("[package]\nname = \"my-app\"\n"),
        vec![("Justfile".to_string(), "V13-CLI-AI-REMOVED", 2)]
    );
}

#[test]
fn scripts_running_the_removed_self_updater_are_reviewed() {
    let project = Project::new();
    project
        .write(
            ".github/workflows/cli.yml",
            "steps:\n  - run: cargo rullst update project prepare --json\n  - run: cargo rullst update stage --to 13.0.0 --json\n",
        )
        .write(
            "upgrade.sh",
            "#!/bin/sh\ncargo rullst update guided --to 13.0.0 --scope both --root /opt/cli\n",
        );
    let mut found = project.findings("[package]\nname = \"my-app\"\n");
    found.sort();
    assert_eq!(
        found,
        [
            (
                ".github/workflows/cli.yml".to_string(),
                "V13-CLI-SELF-UPDATE-REMOVED",
                3
            ),
            ("upgrade.sh".to_string(), "V13-CLI-SELF-UPDATE-REMOVED", 2),
        ]
    );
    for removed in [
        "cargo rullst update check --json",
        "rullst update verify --to 13.0.0 --directory d",
        "cargo rullst update install apply --root r",
        "cargo rullst update guided --to 13.0.0 --root /opt",
    ] {
        assert!(runs_removed_update_command(removed), "{removed}");
    }
    for kept in [
        "cargo rullst update project verify --prepared p",
        "cargo rullst update guided --to 13.0.0 --project .",
        "cargo update --workspace",
    ] {
        assert!(!runs_removed_update_command(kept), "{kept}");
    }
}

#[test]
fn files_and_scripts_of_the_removed_deploy_targets_and_generators_are_reviewed() {
    let project = Project::new();
    project
        .write("fly.toml", "app = \"demo\"\n")
        .write("render.yaml", "services: []\n")
        .write("railway.json", "{}\n")
        .write("railway.toml", "[build]\n")
        .write(
            "flake.nix",
            "{\n  description = \"A Rullst Application\";\n}\n",
        )
        .write("build_buildah.sh", "#!/bin/sh\nbuildah bud -f Dockerfile -t demo:latest .\n")
        .write("src/grpc/mod.rs", "pub mod users;\n")
        .write(
            ".github/workflows/deploy.yml",
            "steps:\n  - run: cargo rullst deploy --platform=fly\n  - run: cargo rullst foundry:deploy\n",
        );
    let mut found = project.findings("[package]\nname = \"my-app\"\n");
    found.sort();
    let expected: Vec<(String, &str, usize)> = [
        (
            ".github/workflows/deploy.yml",
            "V13-DEPLOY-GENERATORS-REMOVED",
            3,
        ),
        (
            ".github/workflows/deploy.yml",
            "V13-DEPLOY-TARGETS-REMOVED",
            2,
        ),
        ("build_buildah.sh", "V13-DEPLOY-GENERATORS-REMOVED", 1),
        ("flake.nix", "V13-DEPLOY-GENERATORS-REMOVED", 1),
        ("fly.toml", "V13-DEPLOY-TARGETS-REMOVED", 1),
        ("railway.json", "V13-DEPLOY-TARGETS-REMOVED", 1),
        ("railway.toml", "V13-DEPLOY-TARGETS-REMOVED", 1),
        ("render.yaml", "V13-DEPLOY-TARGETS-REMOVED", 1),
        ("src/grpc/mod.rs", "V13-DEPLOY-GENERATORS-REMOVED", 1),
    ]
    .iter()
    .map(|(path, code, line)| (path.to_string(), *code, *line))
    .collect();
    assert_eq!(found, expected);

    for removed in [
        "cargo rullst deploy --platform fly",
        "cargo rullst deploy -p railway",
        "cargo rullst deploy --platform=render",
    ] {
        assert!(runs_removed_deploy_target(removed), "{removed}");
    }
    for kept in [
        "cargo rullst deploy",
        "cargo rullst deploy --platform vps",
        "fly deploy",
    ] {
        assert!(!runs_removed_deploy_target(kept), "{kept}");
    }
    for removed in [
        "cargo rullst foundry:init",
        "cargo rullst nixify",
        "cargo rullst generate:buildah",
        "cargo rullst make:grpc Users",
        "cargo rullst new app --default --nix",
        "cargo rullst new app --buildah --default",
    ] {
        assert!(runs_removed_generator(removed), "{removed}");
    }
    for kept in [
        "cargo rullst new app --default",
        "nix develop --nixpkgs",
        "cargo rullst make:k8s",
    ] {
        assert!(!runs_removed_generator(kept), "{kept}");
    }

    // A hand-written flake is not the generator's.
    let own = Project::new();
    own.write("flake.nix", "{ description = \"my app\"; }\n");
    assert_eq!(own.findings("[package]\nname = \"my-app\"\n"), vec![]);
}

#[test]
fn current_project_files_produce_no_findings() {
    let project = Project::new();
    project
        .write(
            ".gitignore",
            "/target\n.cargo/config.toml\n*.sqlite\n*.sqlite-shm\n*.sqlite-wal\n",
        )
        .write(
            ".cargo/config.toml",
            "rustflags = [\"-C\", \"link-arg=-fuse-ld=mold\"]\n",
        )
        .write(".dockerignore", ".env\n.env.*\n!.env.example\n*.sqlite\n")
        .write(
            "docker-compose.prod.yml",
            "networks:\n  edge:\n    ipv4_address: 172.31.250.10\n",
        )
        // A directory named like the shell, without its files, is not one.
        .write("omni-app/README.md", "Notes about the retired shell\n")
        .write("rullst-client.ts", "headers['X-CSRF-Token'] = token;\n")
        .write(
            "k8s/deployment.yaml",
            "apiVersion: apps/v1\nkind: Deployment\n",
        )
        .write(
            ".github/workflows/ci.yml",
            "steps:\n  - run: cargo rullst make:pwa\n",
        );
    assert_eq!(project.findings("[package]\nname = \"my-app\"\n"), vec![]);
}

/// The build files only the 12.0 CLI generated, and their 12.1 replacements.
#[test]
fn build_files_from_the_12_0_cli_are_reviewed() {
    let project = Project::new();
    project
        .write(
            ".cargo/config.toml",
            "# Rullst linker configuration\n\n[target.x86_64-pc-windows-msvc]\nrustflags = [\"-C\", \"link-arg=/DEBUG:FASTLINK\"]\n",
        )
        .write(".gitignore", "# Rust build artifacts\n/target\n/Cargo.lock\n")
        .write(
            "Dockerfile",
            "FROM rust:1.96 AS builder\n# cargo build --release\nRUN cargo build --release\n",
        );
    assert_eq!(
        project.findings("[package]\nname = \"app\"\n"),
        vec![
            (".cargo/config.toml".to_string(), "V13-MSVC-FASTLINK", 4),
            (".gitignore".to_string(), "V13-CARGO-LOCK-IGNORED", 3),
            ("Dockerfile".to_string(), "V13-DOCKER-UNLOCKED-BUILD", 3),
        ]
    );

    let current = Project::new();
    current
        .write(
            ".cargo/config.toml",
            "# /DEBUG:FASTLINK is not supported\n[target.x86_64-unknown-linux-gnu]\nrustflags = [\"-C\", \"split-debuginfo=unpacked\"]\n",
        )
        .write(
            ".gitignore",
            "/target\n# Commit Cargo.lock for reproducible application/deployment builds.\n!Cargo.lock\n",
        )
        .write(
            "Dockerfile",
            "# Generate and commit Cargo.lock before building this application image.\nRUN cargo build --release --locked\nRUN cargo build --frozen\n",
        );
    assert_eq!(current.findings("[package]\nname = \"app\"\n"), vec![]);
}

#[cfg(unix)]
#[test]
fn symlinked_project_files_are_not_read() {
    let project = Project::new();
    let outside = project.root.with_extension("outside");
    std::fs::write(&outside, "target\n").unwrap();
    std::os::unix::fs::symlink(&outside, project.root.join(".gitignore")).unwrap();
    std::os::unix::fs::symlink(&outside, project.root.join("Foundry.toml")).unwrap();
    assert!(project.findings("[package]\nname = \"app\"\n").is_empty());
    std::fs::remove_file(outside).unwrap();
}

/// A removed `MAIL_DRIVER`, or a setting only removed transports read, in
/// `.env`, `.env.example` or `Rullst.toml` points to its row.
#[test]
fn removed_mail_settings_are_reviewed() {
    let project = Project::new();
    project
        .write(".env", "APP_KEY=x\n# MAIL_DRIVER=sendgrid\nMAIL_DRIVER=\"SendGrid\"\n")
        .write(".env.example", "MAIL_FROM=\nPOSTMARK_SERVER_TOKEN=\n")
        .write(
            "Rullst.toml",
            "[app]\ndriver = \"postmark\"\n[mail]\nfrom = \"ops@example.com\"\ndriver = \"azure-acs\" # ACS\n",
        );
    let mut found = project.findings("[package]\nname = \"app\"\n");
    found.sort();
    let expected: Vec<_> = [(".env", 3), (".env.example", 2), ("Rullst.toml", 5)]
        .iter()
        .map(|(path, line)| (path.to_string(), "V13-MAIL-REMOVED", *line))
        .collect();
    assert_eq!(found, expected);

    let current = Project::new();
    current
        .write(".env", "MAIL_DRIVER=resend\nRESEND_API_KEY=re_x\n")
        .write(".env.example", "# MAIL_DRIVER=resend\nMAIL_FROM=\n")
        .write(
            "Rullst.toml",
            "[mail]\ndriver = \"ses\"\n[queue]\ndriver = \"mailtrap\"\n",
        );
    // SES is current; its fixture checks messages since 13.1.0.
    assert_eq!(
        current.findings("[package]\nname = \"app\"\n"),
        [("Rullst.toml".to_string(), "V13-MAIL-MOCK-CHECKS", 2)]
    );
}

/// Lemon Squeezy, the only removed provider 12.x billing code accepted, is
/// located through `BILLING_PROVIDER` or its `BILLING_STORE_ID` setting, as
/// the 12.3 SaaS starter's `.env.example` declares it.
#[test]
fn removed_billing_settings_are_reviewed() {
    let project = Project::new();
    project
        .write(
            ".env",
            "APP_KEY=x\n# BILLING_PROVIDER=lemonsqueezy\nexport BILLING_PROVIDER=\"LemonSqueezy\"\n",
        )
        .write(".env.example", "BILLING_PROVIDER=stripe\nBILLING_STORE_ID=\n");
    let mut found = project.findings("[package]\nname = \"app\"\n");
    found.sort();
    let expected: Vec<_> = [(".env", 3), (".env.example", 2)]
        .iter()
        .map(|(path, line)| (path.to_string(), "V13-CAPITAL-REMOVED", *line))
        .collect();
    assert_eq!(found, expected);

    let current = Project::new();
    current
        .write(
            ".env",
            "BILLING_PROVIDER=stripe\nBILLING_ACCOUNT_ID=acct_x\n",
        )
        .write(
            ".env.example",
            "# BILLING_STORE_ID=\nBILLING_PROVIDER=stripe\n",
        );
    assert_eq!(current.findings("[package]\nname = \"app\"\n"), vec![]);
}

/// The walk's edges: a `.dockerignore` needs both patterns, skipped
/// directories are not read, a YAML file is a Kubernetes manifest only with
/// both keys, and only root-level shell scripts are read.
#[test]
fn the_project_walk_reads_root_scripts_and_kubernetes_manifests_only() {
    let project = Project::new();
    project
        .write(".dockerignore", ".env\n.env.*\n")
        .write(
            "vendor/ingress.yaml",
            "apiVersion: networking.k8s.io/v1\nkind: Ingress\nmetadata:\n  annotations:\n    kubernetes.io/ingress.class: nginx\n",
        )
        .write("compose.yaml", "kind: local\n")
        .write("deploy.sh", "#!/bin/sh\ncargo rullst make:omni\n")
        .write("scripts/release.sh", "cargo rullst omni build\n")
        .write("NOTES.md", "cargo rullst omni build\n");
    assert_eq!(
        project.findings("[package]\nname = \"my_app\"\n"),
        vec![
            (".dockerignore".to_string(), "V13-DOCKER-CONTEXT", 1),
            ("deploy.sh".to_string(), "V13-OMNI-REMOVED", 2),
        ]
    );
}

/// Project files are read up to 1 MiB; a larger one is skipped.
#[test]
fn project_files_are_read_up_to_1_mib() {
    let project = Project::new();
    project.write("Foundry.toml", &"x".repeat(1024 * 1024));
    assert_eq!(
        project.findings("[package]\nname = \"app\"\n"),
        vec![
            ("Foundry.toml".to_string(), "V13-FOUNDRY-SERVICE", 1),
            (
                "Foundry.toml".to_string(),
                "V13-DEPLOY-GENERATORS-REMOVED",
                1
            ),
        ]
    );
    project.write("Foundry.toml", &"x".repeat(1024 * 1024 + 1));
    assert_eq!(project.findings("[package]\nname = \"app\"\n"), vec![]);
}

#[test]
fn workflow_cli_pins_report_literals_and_respect_reviewed_markers() {
    let project = Project::new();
    project
        .write(
            ".github/workflows/ci.yml",
            "env:\n  RULLST_CLI_VERSION: 13.0.0-alpha.6\n  OTHER_RULLST_CLI_VERSION: 1.0.0\n  DYNAMIC: ${{ inputs.v }}\n  # RULLST_CLI_VERSION: 13.0.0\nsteps:\n  - run: export RULLST_CLI_VERSION=\"13.0.0\"\n  - run: cargo install cargo-rullst --version =13.0.0-alpha.6 --locked\n  - run: cargo install cargo-rullst --version \"=${{ env.RULLST_CLI_VERSION }}\" --locked\n  - run: cargo install cargo-rullst --locked\n  - run: cargo install cargo-rullst --version =13.0.0 # rullst-upgrade: reviewed V13-WORKFLOW-CLI-PIN\n",
        )
        .write(
            ".github/workflows/release.yaml",
            "steps:\n  - run: cargo install cargo-rullst --version=13.0.0 --locked\n  - run: cargo binstall cargo-rullst@13.0.0\n",
        )
        .write(
            "deploy.sh",
            "cargo install cargo-rullst --version =13.0.0 --locked\n",
        )
        .write(
            ".github/workflows/helper.sh",
            "RULLST_CLI_VERSION=13.0.0\n",
        )
        .write(
            "Makefile",
            "RULLST_CLI_VERSION=13.0.0\n",
        );

    assert_eq!(
        project.findings("[package]\nname = \"app\"\n"),
        vec![
            (
                ".github/workflows/ci.yml".to_string(),
                "V13-WORKFLOW-CLI-PIN",
                2
            ),
            (
                ".github/workflows/ci.yml".to_string(),
                "V13-WORKFLOW-CLI-PIN",
                7
            ),
            (
                ".github/workflows/ci.yml".to_string(),
                "V13-WORKFLOW-CLI-PIN",
                8
            ),
            (
                ".github/workflows/release.yaml".to_string(),
                "V13-WORKFLOW-CLI-PIN",
                2
            ),
            (
                ".github/workflows/release.yaml".to_string(),
                "V13-WORKFLOW-CLI-PIN",
                3
            ),
        ]
    );
}
