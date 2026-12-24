//! The keys of a `Rullst.toml` table that Rullst does not know. Reading the
//! file ignores them, `Server` names each in a start-up warning and
//! `cargo rullst doctor` reports them.

use super::{DatabaseConfig, SecurityConfig, ServerConfig};

/// The keys of `[database]`. `sqlite_journal_mode` is known without the
/// `orm` feature too, which only leaves it without effect.
const DATABASE_KEYS: &[&str] = &[
    "url",
    "sqlite_journal_mode",
    "max_connections",
    "query_timeout_seconds",
    "single_statement_save",
];

/// The keys of `[security]`.
const SECURITY_KEYS: &[&str] = &[
    "csrf_same_site",
    "cors_allow_origins",
    "cors_allow_credentials",
    "csp",
    "coep",
    "user_agent_blocklist",
    "enable_pii_masking",
    "csrf_signed_webhook_paths",
    "csrf_static_prefixes",
    "csrf_static_paths",
    "waf_body_exempt_paths",
    "waf_body_exempt_fields",
    "trusted_proxies",
    "trusted_proxy_header",
    "trust_forwarded_proto",
    "hsts_max_age_seconds",
    "hsts_include_subdomains",
    "hsts_preload",
    "rate_limit_ipv6_48_per_minute",
    "waf_max_body_bytes_in_flight",
];

/// The keys of the table `table` of the `Rullst.toml` text `content` that
/// are not in `known`; none when the text is not TOML or has no such table.
pub(super) fn unknown_table_keys(content: &str, table: &str, known: &[&str]) -> Vec<String> {
    let Ok(document) = content.parse::<toml::Table>() else {
        return Vec::new();
    };
    match document.get(table).and_then(toml::Value::as_table) {
        Some(table) => table
            .keys()
            .filter(|key| !known.contains(&key.as_str()))
            .cloned()
            .collect(),
        None => Vec::new(),
    }
}

impl DatabaseConfig {
    /// The keys of the `[database]` table of the `Rullst.toml` text
    /// `content` that [`DatabaseConfig`] does not have: reading the file
    /// ignores them, and `Server` logs a warning naming each at start-up.
    /// Text that is not TOML has none. Added in 13.1.0.
    pub fn unknown_keys(content: &str) -> Vec<String> {
        unknown_table_keys(content, "database", DATABASE_KEYS)
    }
}

impl SecurityConfig {
    /// The keys of the `[security]` table of the `Rullst.toml` text
    /// `content` that [`SecurityConfig`] does not have: reading the file
    /// ignores them, and `Server` logs a warning naming each at start-up.
    /// Text that is not TOML has none. Added in 13.1.0.
    pub fn unknown_keys(content: &str) -> Vec<String> {
        unknown_table_keys(content, "security", SECURITY_KEYS)
    }
}

/// Every key of `[database]`, `[security]` and `[server]` that Rullst does
/// not know, with its table.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn unknown_keys(content: &str) -> Vec<(&'static str, String)> {
    [
        ("database", DatabaseConfig::unknown_keys(content)),
        ("security", SecurityConfig::unknown_keys(content)),
        ("server", ServerConfig::unknown_keys(content)),
    ]
    .into_iter()
    .flat_map(|(table, keys)| keys.into_iter().map(move |key| (table, key)))
    .collect()
}

#[cfg(test)]
#[path = "known_keys_tests.rs"]
mod tests;
