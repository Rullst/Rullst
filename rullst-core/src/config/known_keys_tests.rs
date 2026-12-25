#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::super::{ServerConfig, server_limits::KNOWN_KEYS as SERVER_KEYS};
use super::*;
use serde::de::value::Error;
use serde::de::{Deserialize, Deserializer, Error as _, Visitor};

/// Answers a derived `Deserialize` with an error that lists the fields it
/// asked for: the settings the struct reads.
struct FieldNames;

impl<'de> Deserializer<'de> for FieldNames {
    type Error = Error;

    fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Error> {
        Err(Error::custom("not a struct"))
    }

    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        fields: &'static [&'static str],
        _: V,
    ) -> Result<V::Value, Error> {
        Err(Error::custom(fields.join(" ")))
    }

    serde::forward_to_deserialize_any! {
        bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 char str string bytes
        byte_buf option unit unit_struct newtype_struct seq tuple tuple_struct
        map enum identifier ignored_any
    }
}

fn settings<T: for<'de> Deserialize<'de>>() -> Vec<String> {
    let listed = T::deserialize(FieldNames).err().expect("the field names");
    let mut names: Vec<String> = listed.to_string().split(' ').map(str::to_string).collect();
    names.sort_unstable();
    names
}

fn sorted(keys: &[&str]) -> Vec<String> {
    let mut keys: Vec<String> = keys.iter().map(ToString::to_string).collect();
    keys.sort_unstable();
    keys
}

/// A setting added to a struct but not to its list would be reported as
/// unknown although it works.
#[test]
fn the_lists_hold_exactly_the_settings_the_structs_read() {
    let mut database = settings::<DatabaseConfig>();
    if cfg!(not(feature = "orm")) {
        database.push("sqlite_journal_mode".to_string());
        database.sort_unstable();
    }
    assert_eq!(database, sorted(DATABASE_KEYS));
    assert_eq!(settings::<SecurityConfig>(), sorted(SECURITY_KEYS));
    assert_eq!(settings::<ServerConfig>(), sorted(&SERVER_KEYS));
}

#[test]
fn unknown_keys_are_named_with_their_table() {
    let content = "\
[app]\nenvironment = \"production\"\n\
[server]\nmax_connection = 10\nmax_connections = 10\n\
[database]\nurl = \"sqlite://db.sqlite\"\nquery_timeout_secs = 5\n\
[security]\ncsp_policy = \"default-src 'self'\"\n\
waf_body_exempt_fields = { \"/profile\" = [\"bio\"] }\n\
[security.waf_body_exempt_field]\n\"/profile\" = [\"bio\"]\n";
    assert_eq!(
        DatabaseConfig::unknown_keys(content),
        ["query_timeout_secs"]
    );
    assert_eq!(
        SecurityConfig::unknown_keys(content),
        ["csp_policy", "waf_body_exempt_field"]
    );
    let named = |table: &'static str, key: &str| (table, key.to_string());
    assert_eq!(
        unknown_keys(content),
        [
            named("database", "query_timeout_secs"),
            named("security", "csp_policy"),
            named("security", "waf_body_exempt_field"),
            named("server", "max_connection"),
        ]
    );
    // A file with stray keys is still read.
    let config = super::super::RullstConfig::from_toml(content).unwrap();
    assert_eq!(config.database.query_timeout_seconds, None);
    assert_eq!(config.server.max_connections, Some(10));
}

#[test]
fn a_text_without_the_tables_has_no_unknown_keys() {
    for content in [
        "",
        "[app]\nport = 1\n",
        "database = 1\nsecurity = 2\n",
        "not toml [",
    ] {
        assert!(unknown_keys(content).is_empty(), "{content}");
    }
}
