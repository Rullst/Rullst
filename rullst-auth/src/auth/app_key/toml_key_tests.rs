//! The location of the application key in `Rullst.toml`.
use super::*;

const SECRET: &str = "0123456789abcdefghijklmnopqrstuv";

fn key(content: &str) -> Option<String> {
    locate(content)
        .key
        .map(|key| String::from_utf8(key).unwrap())
}

/// Appends a line that is not TOML, so the line scanner reads the file.
fn unparsed(content: &str) -> String {
    let content = format!("{content}\nthis line is not toml\n");
    assert!(DeTable::parse(&content).is_err(), "{content}");
    content
}

#[test]
fn keys_of_other_tables_are_never_read_from_valid_toml() {
    for content in [
        format!("\u{feff}[search]\nkey = \"{SECRET}\"\n"),
        format!("[\"integração\"]\nkey = \"{SECRET}\"\n"),
        format!("[providers.\"https://x\"]\nkey = \"{SECRET}\"\n"),
        format!("[\"a]b\"]\nkey = \"{SECRET}\"\n"),
        format!("[app]\nsearch = {{\n  key = \"{SECRET}\"\n}}\n"),
        format!("[search]\nnote = \"\"\"\n[app]\n\"\"\"\nkey = \"{SECRET}\"\n"),
        format!("[[app]]\nkey = \"{SECRET}\"\n"),
        format!("[app.search]\nkey = \"{SECRET}\"\n"),
        "app = { key = 5 }\n".to_string(),
    ] {
        assert!(DeTable::parse(&content).is_ok(), "{content}");
        assert_eq!(key(&content), None, "{content}");
    }
}

#[test]
fn keys_at_the_top_level_or_in_app_are_read_from_valid_toml() {
    for content in [
        format!("[\"app\"]\nkey = \"{SECRET}\"\n"),
        format!("['app']\napp_key = \"{SECRET}\"\n"),
        format!("hosts = [\n  [\"a\"],\n  [\"c\"]\n]\nkey = \"{SECRET}\"\n"),
        format!("ports = [\n  [1],\n  [2]\n]\nkey = \"{SECRET}\"\n"),
        format!("app.key = \"{SECRET}\"\n"),
        format!("app = {{ key = \"{SECRET}\" }}\n"),
        format!("\u{feff}key = \"{SECRET}\"\n[search]\nkey = \"other\"\n"),
    ] {
        assert_eq!(key(&content).as_deref(), Some(SECRET), "{content}");
    }
}

#[test]
fn the_first_key_in_the_file_wins_and_keeps_the_legacy_value() {
    assert_eq!(
        key("key = \"first\"\napp_key = \"second\"\n").as_deref(),
        Some("first")
    );
    // 12.1 kept the text before the next `=`, also below a header.
    assert_eq!(key("[app]\nkey = \"abc=def\"\n").as_deref(), Some("abc"));
    assert_eq!(key("key = \"abc=def\"\n").as_deref(), Some("abc"));
}

#[test]
fn a_file_that_does_not_parse_leaves_app_at_any_other_header() {
    for content in [
        format!("[search]\nkey = \"{SECRET}\""),
        format!("[[app]]\nkey = \"{SECRET}\""),
        format!("\u{feff}[search]\nkey = \"{SECRET}\""),
        format!("hosts = [\n  [1, 2]\n]\nkey = \"{SECRET}\""),
    ] {
        assert_eq!(key(&unparsed(&content)), None, "{content}");
    }
    for content in [
        format!("key = \"{SECRET}\""),
        format!("[ app ] # application\nkey = \"{SECRET}\""),
        format!("[\"app\"]\nkey = \"{SECRET}\""),
        format!("['app']\nkey = \"{SECRET}\""),
        format!("[search]\nkey = \"other\"\n[app]\nkey = \"{SECRET}\""),
    ] {
        assert_eq!(
            key(&unparsed(&content)).as_deref(),
            Some(SECRET),
            "{content}"
        );
    }
}

#[test]
fn an_ignored_key_line_is_reported() {
    assert!(locate(&format!("[search]\nkey = \"{SECRET}\"\n")).ignored);
    assert!(!locate(&format!("key = \"{SECRET}\"\n")).ignored);
    assert!(!locate("[search]\nname = \"value\"\n").ignored);
}
