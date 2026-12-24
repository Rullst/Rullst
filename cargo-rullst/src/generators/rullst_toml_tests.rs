#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use super::*;

/// The error start-up gives for a bad journal mode: Core built with its ORM
/// (as in an all-features workspace build) refuses it as a parse error, and
/// the CLI's own build, without the ORM, with [`JOURNAL_MODE_ERROR`].
pub(crate) fn journal_mode_error(text: &str) -> String {
    match RullstConfig::from_toml(text) {
        Err(error) => error.to_string(),
        Ok(_) => JOURNAL_MODE_ERROR.to_string(),
    }
}

fn refused(text: &str) -> String {
    match startup_check(text) {
        StartupCheck::Refused(message) => message,
        StartupCheck::Accepted { .. } => panic!("accepted: {text}"),
    }
}

/// A file that sets a valid value in every table start-up checks.
const VALID: &str = r#"[app]
env = "production"
port = 3000
behavior = "13.1"
access_log_paths = "route"

[database]
url = "sqlite://app.db"
sqlite_journal_mode = "wal"
max_connections = 20
query_timeout_seconds = 0
single_statement_save = true

[security]
rate_limit_ipv6_48_per_minute = 600
waf_body_exempt_fields = { "/posts/{id}/edit" = ["body"] }

[server]
request_head_timeout_seconds = 10
max_connections = 1024
"#;

#[test]
fn a_valid_file_is_accepted_with_its_values() {
    let StartupCheck::Accepted {
        config,
        unknown_keys,
    } = startup_check(VALID)
    else {
        panic!("refused");
    };
    assert_eq!(config.database.max_connections, Some(20));
    assert_eq!(config.server.max_connections, Some(1024));
    assert_eq!(unknown_keys, UnknownKeys::default());
    assert!(matches!(startup_check(""), StartupCheck::Accepted { .. }));
}

/// One invalid value per table: the error is Core's, and names the setting.
#[test]
fn one_invalid_value_per_table_is_refused_with_the_setting_named() {
    let cases = [
        // Parse errors name the line, never the value.
        (
            "[app]\nbehavior = \"13.2\"\n",
            "invalid configuration at line 2",
        ),
        ("[app]\nport = 70000\n", "invalid configuration at line 2"),
        (
            "[database]\nsingle_statement_save = \"yes\"\n",
            "invalid configuration at line 2",
        ),
        (
            "[database]\nmax_connections = 0\n",
            "invalid database configuration: [database] max_connections must be at least 1",
        ),
        (
            "[database]\nquery_timeout_seconds = 86401\n",
            "invalid database configuration: [database] query_timeout_seconds must be 0 (off) to 86400",
        ),
        (
            "[security]\nrate_limit_ipv6_48_per_minute = 10\n",
            "invalid security configuration: rate_limit_ipv6_48_per_minute = 10 must be between 120",
        ),
        (
            "[security]\nwaf_body_exempt_fields = { \"profile\" = [\"bio\"] }\n",
            "invalid security configuration: waf_body_exempt_fields route `profile` must be an absolute path",
        ),
        (
            "[server]\nrequest_head_timeout_seconds = 0\n",
            "invalid server configuration: [server] request_head_timeout_seconds must be from 1 to 86400 seconds, got 0",
        ),
        (
            "[server]\nmax_connections = 1048577\n",
            "invalid server configuration: [server] max_connections must be from 1 to 1048576, got 1048577",
        ),
    ];
    for (text, expected) in cases {
        let message = refused(text);
        assert!(message.contains(expected), "{text}: {message}");
    }
    let journal = "[database]\nsqlite_journal_mode = \"truncate\"\n";
    assert_eq!(refused(journal), journal_mode_error(journal));
    // Start-up's order: `[database]` and `[security]` before `[server]`.
    assert!(
        refused("[server]\nmax_connections = 0\n[database]\nmax_connections = 0\n")
            .contains("[database] max_connections")
    );
}

#[test]
fn unknown_keys_are_listed_by_table_for_an_accepted_file() {
    let StartupCheck::Accepted { unknown_keys, .. } = startup_check(
        "[server]\nmax_connection = 10\nmax_connections = 10\n\
         [database]\nquery_timeout_secs = 5\nurl = \"sqlite://db.sqlite\"\n\
         [security]\nwaf_body_exempt_field = {}\ncoep = \"require-corp\"\n",
    ) else {
        panic!("refused");
    };
    assert_eq!(unknown_keys.server, ["max_connection"]);
    assert_eq!(unknown_keys.database, ["query_timeout_secs"]);
    assert_eq!(unknown_keys.security, ["waf_body_exempt_field"]);
}

/// The journal-mode rule accepts exactly the values the ORM parses, the
/// parser Core uses for this key when it is built with its ORM.
#[test]
fn the_journal_mode_rule_matches_the_orm_parser() {
    #[derive(serde::Deserialize)]
    struct Database {
        #[allow(dead_code)]
        sqlite_journal_mode: Option<rullst_orm::SqliteJournalMode>,
    }
    #[derive(serde::Deserialize)]
    struct Document {
        #[allow(dead_code)]
        database: Option<Database>,
    }
    for value in [
        "\"wal\"",
        "\"delete\"",
        "\"WAL\"",
        "\"Delete\"",
        "\"truncate\"",
        "\"memory\"",
        "\"off\"",
        "\"persist\"",
        "\"\"",
        "1",
        "true",
    ] {
        let text = format!("[database]\nsqlite_journal_mode = {value}\n");
        let orm = toml::from_str::<Document>(&text).is_ok();
        let document: toml::Table = text.parse().unwrap();
        assert_eq!(journal_mode_is_valid(&document), orm, "{value}");
    }
    assert!(journal_mode_is_valid(
        &"[app]\nport = 3000\n".parse().unwrap()
    ));
}
