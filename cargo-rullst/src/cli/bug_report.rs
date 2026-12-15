//! `cargo rullst bug-report`: collects version, enabled Rullst features, and
//! platform details into a summary and prefilled GitHub bug-report URL without
//! sending application source code, secrets, or local paths.

use crate::generators::doctor::probe;
use crate::ui::home::Project;
use clap::{Arg, ArgAction, ArgMatches, Command};
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;
use std::process::{Command as ProcessCommand, Stdio};

pub(crate) const SCHEMA_VERSION: &str = "rullst.cli-bug-report.v1";

const ISSUE_BASE_URL: &str = "https://github.com/Rullst/Rullst/issues/new";
const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
const MAX_LOCKFILE_BYTES: u64 = 4 * 1024 * 1024;
const MAX_URL_BYTES: usize = 2000;
const TRUNCATED_SUFFIX: &str = "\n# ... (truncated)";
const DEPENDENCY_SECTIONS: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];

pub(crate) fn command() -> Command {
    Command::new("bug-report")
        .about("Collect Rullst versions, enabled features and platform, and open a prefilled GitHub issue without sending code")
        .arg(
            Arg::new("no-open")
                .long("no-open")
                .action(ArgAction::SetTrue)
                .help("Print the collected summary and prefilled issue URL without opening a browser"),
        )
        .arg(
            Arg::new("json")
                .long("json")
                .action(ArgAction::SetTrue)
                .help("Print versioned JSON (rullst.cli-bug-report.v1) without opening a browser"),
        )
}

#[derive(Debug, PartialEq, Eq, Serialize)]
pub(crate) struct BugReport {
    pub(crate) schema_version: &'static str,
    pub(crate) schema: &'static str,
    pub(crate) cli_version: &'static str,
    pub(crate) os: &'static str,
    pub(crate) arch: &'static str,
    pub(crate) rustc: Option<String>,
    pub(crate) rullst_versions: Vec<String>,
    pub(crate) crates_and_features: Vec<String>,
    pub(crate) issue_url: String,
}

impl BugReport {
    pub(crate) fn from_sources(
        rustc: Option<String>,
        manifest_toml: Option<&str>,
        lockfile_toml: Option<&str>,
    ) -> Self {
        let os = std::env::consts::OS;
        let arch = std::env::consts::ARCH;
        let cli_version = env!("CARGO_PKG_VERSION");

        let rullst_versions = lockfile_toml
            .map(collect_lockfile_versions)
            .unwrap_or_default();
        let crates_and_features = manifest_toml
            .map(collect_manifest_crates)
            .unwrap_or_default();

        let version_field = if rullst_versions.is_empty() {
            format!("cargo-rullst {cli_version}")
        } else {
            format!("cargo-rullst {cli_version}, {}", rullst_versions.join(", "))
        };
        let crates_field = if crates_and_features.is_empty() {
            "# (no Rullst crate dependencies found in current directory)".to_string()
        } else {
            crates_and_features.join("\n")
        };
        let rustc_display = rustc.as_deref().unwrap_or("rustc not found");
        let platform_field = format!("{os} {arch}, {rustc_display}");
        let issue_url = build_issue_url(&version_field, &crates_field, &platform_field);

        Self {
            schema_version: SCHEMA_VERSION,
            schema: SCHEMA_VERSION,
            cli_version,
            os,
            arch,
            rustc,
            rullst_versions,
            crates_and_features,
            issue_url,
        }
    }

    fn detect() -> Self {
        let project_root = std::env::current_dir().ok().and_then(|cwd| {
            Project::detect(&cwd, |name| std::env::var(name).ok())
                .map(|project| project.root)
                .or(Some(cwd))
        });
        let manifest = project_root
            .as_deref()
            .and_then(|root| read_regular_file(&root.join("Cargo.toml"), MAX_MANIFEST_BYTES));
        let lockfile = project_root
            .as_deref()
            .and_then(|root| read_regular_file(&root.join("Cargo.lock"), MAX_LOCKFILE_BYTES));

        Self::from_sources(
            probe::tool_version("rustc"),
            manifest.as_deref(),
            lockfile.as_deref(),
        )
    }

    pub(crate) fn render_text(&self) -> String {
        let mut out = format!(
            "Rullst bug-report summary\n  CLI: cargo-rullst {}\n  Platform: {} ({})\n  rustc: {}\n",
            self.cli_version,
            self.os,
            self.arch,
            self.rustc.as_deref().unwrap_or("not found"),
        );
        if self.rullst_versions.is_empty() {
            out.push_str("  Cargo.lock Rullst versions: none detected\n");
        } else {
            let _ = writeln!(
                out,
                "  Cargo.lock Rullst versions: {}",
                self.rullst_versions.join(", ")
            );
        }
        if self.crates_and_features.is_empty() {
            out.push_str("  Enabled Rullst crates: none detected in Cargo.toml\n");
        } else {
            out.push_str("  Enabled Rullst crates:\n");
            for entry in &self.crates_and_features {
                let _ = writeln!(out, "    {entry}");
            }
        }
        let _ = writeln!(
            out,
            "\nPrivacy note: only Rullst crate versions, Cargo features and platform info are included (no source code, secrets or local paths).\n\nPrefilled GitHub issue URL:\n  {}",
            self.issue_url
        );
        out
    }
}

/// The packages Rullst publishes, in the order of `.github/release-order.json`
/// (a test keeps the two equal). A package that only shares the `rullst-`
/// prefix, such as an application named `rullst-<customer>`, is not one.
const RELEASED_CRATES: [&str; 20] = [
    "rullst-macros",
    "rullst-orm-macros",
    "rullst-orm",
    "rullst-core",
    "rullst-messaging",
    "rullst-connect",
    "rullst-iot",
    "rullst-security",
    "rullst-ai",
    "rullst-capital",
    "rullst-mail",
    "rullst-auth",
    "rullst-privacy",
    "rullst-supervision",
    "rullst-media",
    "rullst-labs",
    "rullst-nexus",
    "rullst-studio",
    "rullst",
    "cargo-rullst",
];

fn is_rullst_crate(name: &str) -> bool {
    RELEASED_CRATES.contains(&name)
}

fn read_regular_file(path: &Path, max_bytes: u64) -> Option<String> {
    let metadata = fs::symlink_metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > max_bytes {
        return None;
    }
    fs::read_to_string(path).ok()
}

pub(crate) fn collect_lockfile_versions(lock_toml: &str) -> Vec<String> {
    let Ok(document) = toml::from_str::<toml::Value>(lock_toml) else {
        return Vec::new();
    };
    let Some(packages) = document.get("package").and_then(toml::Value::as_array) else {
        return Vec::new();
    };
    let mut versions = BTreeSet::new();
    for package in packages {
        let Some(name) = package.get("name").and_then(toml::Value::as_str) else {
            continue;
        };
        if !is_rullst_crate(name) {
            continue;
        }
        if let Some(version) = package.get("version").and_then(toml::Value::as_str) {
            versions.insert(format!("{name} {version}"));
        }
    }
    versions.into_iter().collect()
}

pub(crate) fn collect_manifest_crates(manifest_toml: &str) -> Vec<String> {
    let Ok(document) = toml::from_str::<toml::Value>(manifest_toml) else {
        return Vec::new();
    };
    let mut tables = Vec::new();
    for section in DEPENDENCY_SECTIONS {
        tables.extend(document.get(section).and_then(toml::Value::as_table));
    }
    if let Some(workspace_deps) = document
        .get("workspace")
        .and_then(|ws| ws.get("dependencies"))
        .and_then(toml::Value::as_table)
    {
        tables.push(workspace_deps);
    }

    let mut entries: BTreeMap<String, (Option<String>, BTreeSet<String>)> = BTreeMap::new();
    for table in tables {
        for (key, value) in table {
            let package = value
                .get("package")
                .and_then(toml::Value::as_str)
                .unwrap_or(key);
            if !is_rullst_crate(package) {
                continue;
            }
            let version = match value {
                toml::Value::String(ver) => Some(ver.clone()),
                toml::Value::Table(dep) => dep
                    .get("version")
                    .and_then(toml::Value::as_str)
                    .map(str::to_owned),
                _ => None,
            };
            let features = value
                .get("features")
                .and_then(toml::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(toml::Value::as_str);

            let slot = entries
                .entry(package.to_string())
                .or_insert_with(|| (None, BTreeSet::new()));
            if slot.0.is_none() {
                slot.0 = version;
            }
            for feature in features {
                slot.1.insert(feature.to_string());
            }
        }
    }

    entries
        .into_iter()
        .map(|(pkg, (version, features))| {
            let quoted_features: Vec<String> =
                features.into_iter().map(|f| format!("{f:?}")).collect();
            match (version, quoted_features.is_empty()) {
                (Some(ver), true) => format!("{pkg} = {ver:?}"),
                (Some(ver), false) => {
                    format!(
                        "{pkg} = {{ version = {ver:?}, features = [{}] }}",
                        quoted_features.join(", ")
                    )
                }
                (None, false) => {
                    format!("{pkg} = {{ features = [{}] }}", quoted_features.join(", "))
                }
                (None, true) => format!("{pkg} = \"*\""),
            }
        })
        .collect()
}

pub(crate) fn percent_encode(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for byte in input.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

fn encode_bounded(input: &str, max_encoded_bytes: usize) -> String {
    let full = percent_encode(input);
    if full.len() <= max_encoded_bytes {
        return full;
    }
    let suffix = percent_encode(TRUNCATED_SUFFIX);
    let Some(budget) = max_encoded_bytes.checked_sub(suffix.len()) else {
        return String::new();
    };
    let mut out = String::new();
    let mut buf = [0_u8; 4];
    for ch in input.chars() {
        let encoded = percent_encode(ch.encode_utf8(&mut buf));
        if out.len() + encoded.len() > budget {
            break;
        }
        out.push_str(&encoded);
    }
    out.push_str(&suffix);
    out
}

pub(crate) fn build_issue_url(
    version_field: &str,
    crates_field: &str,
    platform_field: &str,
) -> String {
    let prefix = format!(
        "{ISSUE_BASE_URL}?template=bug_report.yml&version={}&platform={}&crates-and-features=",
        percent_encode(version_field),
        percent_encode(platform_field),
    );
    let remaining = MAX_URL_BYTES.saturating_sub(prefix.len());
    let encoded_crates = encode_bounded(crates_field, remaining);
    format!("{prefix}{encoded_crates}")
}

fn browser_command(url: &str) -> io::Result<ProcessCommand> {
    #[cfg(target_os = "windows")]
    let mut command = {
        let mut command = ProcessCommand::new("rundll32");
        command.args(["url.dll,FileProtocolHandler", url]);
        command
    };
    #[cfg(target_os = "macos")]
    let mut command = {
        let mut command = ProcessCommand::new("open");
        command.arg(url);
        command
    };
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut command = {
        let mut command = ProcessCommand::new("xdg-open");
        command.arg(url);
        command
    };
    #[cfg(not(any(target_os = "windows", target_os = "macos", unix)))]
    return Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "opening a browser is unsupported on this platform",
    ));

    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(command)
}

pub(crate) fn run(matches: &ArgMatches) -> Result<(), Box<dyn Error>> {
    let report = BugReport::detect();
    if matches.get_flag("json") {
        println!("{}", serde_json::to_string_pretty(&report)?);
        return Ok(());
    }
    print!("{}", report.render_text());
    if matches.get_flag("no-open") {
        return Ok(());
    }
    match browser_command(&report.issue_url).and_then(|mut cmd| cmd.spawn()) {
        Ok(_) => println!("\nOpened the prefilled issue form in your browser."),
        Err(error) => {
            eprintln!(
                "\nCould not open a browser automatically ({error}); open the URL above manually."
            );
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "bug_report_crate_tests.rs"]
mod crate_tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn lockfile_and_manifest_collectors_keep_only_rullst_crates_without_paths() {
        let lock = r#"
[[package]]
name = "private-app"
version = "0.1.0"

[[package]]
name = "rullst"
version = "13.1.0"

[[package]]
name = "rullst-security"
version = "13.1.0"

[[package]]
name = "serde"
version = "1.0.228"
"#;
        assert_eq!(
            collect_lockfile_versions(lock),
            vec!["rullst 13.1.0", "rullst-security 13.1.0"]
        );

        let manifest = r#"
[package]
name = "secret-customer-app"
version = "0.1.0"

[dependencies]
rullst = { version = "=13.1.0", features = ["strict-postgres", "auth"] }
rullst-security = { version = "13.1.0", path = "../private-local-checkout" }
secret_sdk = { git = "https://token@example.com/private.git", version = "1.0" }
"#;
        let crates = collect_manifest_crates(manifest);
        assert_eq!(
            crates,
            vec![
                "rullst = { version = \"=13.1.0\", features = [\"auth\", \"strict-postgres\"] }",
                "rullst-security = \"13.1.0\"",
            ]
        );
        let joined = crates.join("\n");
        assert!(!joined.contains("private-local-checkout"));
        assert!(!joined.contains("secret_sdk"));
        assert!(!joined.contains("example.com"));
        assert!(!joined.contains("secret-customer-app"));
    }

    #[test]
    fn issue_url_percent_encodes_and_truncates_safely_within_budget() {
        assert_eq!(percent_encode("a-b_c.d~1"), "a-b_c.d~1");
        assert_eq!(percent_encode("a b&c=d\n"), "a%20b%26c%3Dd%0A");

        let many_features = format!(
            "rullst = {{ version = \"=13.1.0\", features = [{}] }}",
            (0..200)
                .map(|i| format!("\"feature_{i}\""))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let url = build_issue_url("rullst 13.1.0", &many_features, "linux x86_64");
        assert!(
            url.starts_with("https://github.com/Rullst/Rullst/issues/new?template=bug_report.yml&")
        );
        assert!(url.contains("version=rullst%2013.1.0"));
        assert!(url.contains("platform=linux%20x86_64"));
        assert!(url.len() <= MAX_URL_BYTES);
        assert!(url.ends_with(&percent_encode(TRUNCATED_SUFFIX)));
    }

    #[test]
    fn json_report_schema_and_browser_command_are_safe() {
        let report = BugReport::from_sources(
            Some("rustc 1.100.1".to_string()),
            Some("[dependencies]\nrullst = \"13.1.0\"\n"),
            Some("[[package]]\nname = \"rullst\"\nversion = \"13.1.0\"\n"),
        );
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["schema_version"], SCHEMA_VERSION);
        assert_eq!(json["rustc"], "rustc 1.100.1");
        assert_eq!(json["rullst_versions"][0], "rullst 13.1.0");
        assert_eq!(json["crates_and_features"][0], "rullst = \"13.1.0\"");

        let cmd = browser_command("https://example.com/?a=1&b=2").unwrap();
        #[cfg(target_os = "windows")]
        assert_eq!(cmd.get_program(), "rundll32");
        #[cfg(target_os = "macos")]
        assert_eq!(cmd.get_program(), "open");
        #[cfg(all(unix, not(target_os = "macos")))]
        assert_eq!(cmd.get_program(), "xdg-open");
    }
}
