//! `V13-SIGNED-WEBHOOK-WAF-BODY`: since 13.1.0 a route registered with
//! `MachineEndpoint::signed_webhook` is authenticated in the WAF step and its
//! verified body is not inspected. A path listed only in `[security]
//! csrf_signed_webhook_paths` (what the 13.0 SaaS starter wrote for
//! `/billing/webhook`) skips CSRF but keeps its body inspected, so a payload
//! carrying text the WAF refuses, such as a customer name `ACME; cat food`,
//! is refused on every delivery.

use super::read_small;
use std::path::Path;
use walkdir::WalkDir;

/// At most this many entries are visited looking for registrations.
const MAX_ENTRIES: usize = 5_000;
/// The constructor a registered signed webhook calls.
const REGISTRATION: &str = "signed_webhook";

/// The 1-based `Rullst.toml` line of each `csrf_signed_webhook_paths` entry
/// that is neither in `waf_body_exempt_paths` nor named in a Rust file of
/// the project that calls `signed_webhook`. A file `Server` cannot read
/// reports nothing.
pub(super) fn unregistered_paths(root: &Path) -> Vec<usize> {
    let Some(text) = read_small(&root.join("Rullst.toml")) else {
        return Vec::new();
    };
    let Ok(config) = rullst_core::config::RullstConfig::from_toml(&text) else {
        return Vec::new();
    };
    let security = config.security;
    let pending: Vec<&String> = security
        .csrf_signed_webhook_paths
        .iter()
        .filter(|path| !security.waf_body_exempt_paths.contains(path))
        .collect();
    if pending.is_empty() {
        return Vec::new();
    }
    let sources = registering_sources(root);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.trim_start().starts_with("csrf_signed_webhook_paths"))
        .unwrap_or(0);
    let mut found: Vec<usize> = pending
        .into_iter()
        .filter(|path| !sources.iter().any(|source| names(source, path)))
        .filter_map(|path| {
            lines
                .iter()
                .skip(start)
                .position(|line| names(line, path))
                .map(|index| start + index + 1)
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Whether `text` holds `path` as a TOML or Rust string literal.
fn names(text: &str, path: &str) -> bool {
    text.contains(&format!("\"{path}\"")) || text.contains(&format!("'{path}'"))
}

/// The Rust files under `root` (outside build output) that call
/// `signed_webhook`.
fn registering_sources(root: &Path) -> Vec<String> {
    WalkDir::new(root)
        .max_depth(8)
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
        .take(MAX_ENTRIES)
        .filter(|entry| entry.path().extension().and_then(|value| value.to_str()) == Some("rs"))
        .filter_map(|entry| read_small(entry.path()))
        .filter(|text| text.contains(REGISTRATION))
        .collect()
}
