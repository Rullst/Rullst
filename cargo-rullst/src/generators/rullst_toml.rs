//! What `Server` start-up says about a `Rullst.toml` text, for
//! `cargo rullst doctor` and `deploy:doctor`. The checks are Core's own:
//! [`RullstConfig::from_toml`], [`RullstConfig::validate`] (`[database]` and
//! `[security]`), [`ServerConfig::validate`] (`[server]` limits) and
//! the `unknown_keys` of the three tables' types. Only `[database] sqlite_journal_mode` is
//! checked here: Core parses it with its ORM, which the CLI does not build,
//! and a test checks this rule against the ORM's own parser.

use rullst_core::config::{DatabaseConfig, RullstConfig, SecurityConfig, ServerConfig};

/// The error for a journal mode the ORM does not parse.
pub(crate) const JOURNAL_MODE_ERROR: &str =
    "[database] sqlite_journal_mode must be \"wal\" or \"delete\"";

/// Core (with its ORM) refuses to start on a `[database]
/// sqlite_journal_mode` other than `"wal"` or `"delete"`.
pub(crate) fn journal_mode_is_valid(document: &toml::Table) -> bool {
    document
        .get("database")
        .and_then(|database| database.get("sqlite_journal_mode"))
        .is_none_or(|mode| matches!(mode.as_str(), Some("wal" | "delete")))
}

/// What start-up says about one `Rullst.toml` text.
#[derive(Debug)]
pub(crate) enum StartupCheck {
    /// Start-up stops with this error, the first in the order `Server`
    /// checks: parsing (the journal mode included), `[database]`,
    /// `[security]`, then the `[server]` limits.
    Refused(String),
    /// Start-up accepts the file and ignores `unknown_keys` with a warning.
    Accepted {
        config: Box<RullstConfig>,
        unknown_keys: UnknownKeys,
    },
}

/// The keys of three tables of `Rullst.toml` that Rullst does not know.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct UnknownKeys {
    pub(crate) database: Vec<String>,
    pub(crate) security: Vec<String>,
    pub(crate) server: Vec<String>,
}

/// Runs the checks of `Server` start-up on the `Rullst.toml` text `text`.
pub(crate) fn startup_check(text: &str) -> StartupCheck {
    let config = match RullstConfig::from_toml(text) {
        Ok(config) => config,
        Err(error) => return StartupCheck::Refused(error.to_string()),
    };
    if !text
        .parse::<toml::Table>()
        .is_ok_and(|document| journal_mode_is_valid(&document))
    {
        return StartupCheck::Refused(JOURNAL_MODE_ERROR.to_string());
    }
    if let Err(error) = config.validate().and_then(|()| config.server.validate()) {
        return StartupCheck::Refused(error.to_string());
    }
    StartupCheck::Accepted {
        config: Box::new(config),
        unknown_keys: UnknownKeys {
            database: DatabaseConfig::unknown_keys(text),
            security: SecurityConfig::unknown_keys(text),
            server: ServerConfig::unknown_keys(text),
        },
    }
}

#[cfg(test)]
#[path = "rullst_toml_tests.rs"]
pub(crate) mod tests;
