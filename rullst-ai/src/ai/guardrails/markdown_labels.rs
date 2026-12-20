//! Which reference labels could name the same link reference definition.
//!
//! Renderers compare labels differently: CommonMark folds case and collapses
//! white space, others lowercase, uppercase, trim, or decode escapes and
//! character references first. [`label_key`] keeps only what none of them
//! can change in an ASCII label, its letters (lowercased) and digits, so two
//! labels that any renderer could match share a key. A renderer that
//! compared labels as rendered text would also drop raw HTML tags, so a
//! label with a `<…>` span has a second key without it. A label it cannot
//! reduce that way matches every definition.

use std::collections::HashSet;

/// Longest label compared; a longer one matches every definition.
const MAX_LABEL_BYTES: usize = 1_000;

/// A label as the comparison sees it.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Key {
    /// Could match any label.
    Any,
    /// The ASCII letters (lowercased) and digits of the label, in order, as
    /// written and, when it holds a `<…>` span, without the span.
    Ascii(Vec<String>),
}

/// The key of a label as written in the lowercased text.
///
/// A label is reduced only when it is ASCII, at most [`MAX_LABEL_BYTES`]
/// long and holds no backslash (an escape), `&` (a character reference), `%`
/// or bracket. Case folding can turn some non-ASCII letters into ASCII ones
/// (`ß` into `ss`, the Kelvin sign into `k`), so a non-ASCII label is not
/// reduced.
pub(super) fn label_key(label: &str) -> Key {
    if label.len() > MAX_LABEL_BYTES
        || label
            .bytes()
            .any(|byte| !byte.is_ascii() || matches!(byte, b'\\' | b'&' | b'%' | b'[' | b']'))
    {
        return Key::Any;
    }
    let written = alphanumerics(label);
    let rendered = label
        .contains('<')
        .then(|| alphanumerics(&without_tags(label)))
        .filter(|rendered| *rendered != written);
    Key::Ascii(std::iter::once(written).chain(rendered).collect())
}

fn alphanumerics(label: &str) -> String {
    label
        .bytes()
        .filter(u8::is_ascii_alphanumeric)
        .map(|byte| char::from(byte.to_ascii_lowercase()))
        .collect()
}

/// `label` without each `<` and what follows it up to the next `>`.
fn without_tags(label: &str) -> String {
    let mut kept = String::with_capacity(label.len());
    let mut rest = label;
    while let Some(open) = rest.find('<') {
        let Some(close) = rest[open..].find('>') else {
            break;
        };
        kept.push_str(&rest[..open]);
        rest = &rest[open + close + 1..];
    }
    kept.push_str(rest);
    kept
}

/// The keys of the definitions in a text whose destination is not certainly
/// local.
#[derive(Default)]
pub(super) struct RemoteDefinitions {
    /// A definition whose label could match any image.
    any: bool,
    keys: HashSet<String>,
}

impl RemoteDefinitions {
    pub(super) fn add(&mut self, key: Key) {
        match key {
            Key::Any => self.any = true,
            Key::Ascii(keys) => self.keys.extend(keys),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        !self.any && self.keys.is_empty()
    }

    /// Whether an image whose label has `key` could use one of them.
    pub(super) fn could_match(&self, key: &Key) -> bool {
        match key {
            Key::Any => !self.is_empty(),
            Key::Ascii(keys) => self.any || keys.iter().any(|key| self.keys.contains(key)),
        }
    }
}

/// The key of the definition whose label ends right before `before` ends,
/// at the `]` of its `]:`.
///
/// The label runs back to the nearest `[`. It is reduced only when that `[`
/// opens its line, after nothing but white space and container markers (see
/// `is_line_prefix`), where every renderer reads a definition; anything else
/// before it, a `]` or a backslash before the `[`, or no `[` within
/// [`MAX_LABEL_BYTES`], makes it match every image.
pub(super) fn definition_key(before: &str, is_line_prefix: fn(char) -> bool) -> Key {
    let start = before.len().saturating_sub(MAX_LABEL_BYTES + 1);
    let Some(window) = (start..=before.len()).find_map(|index| before.get(index..)) else {
        return Key::Any;
    };
    let Some(open) = window.rfind(['[', ']']) else {
        return Key::Any;
    };
    if !window[open..].starts_with('[') {
        return Key::Any;
    }
    let open = before.len() - window.len() + open;
    // The walk back stops at the first character that is not a prefix, so
    // it never passes an earlier `[` and the walks of a text stay linear.
    if !before[..open]
        .chars()
        .rev()
        .take_while(|character| *character != '\n')
        .all(is_line_prefix)
    {
        return Key::Any;
    }
    label_key(&before[open + 1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn prefix(character: char) -> bool {
        character.is_whitespace() || matches!(character, '>' | '-')
    }

    fn ascii(key: &str) -> Key {
        Key::Ascii(vec![key.to_string()])
    }

    #[test]
    fn ascii_labels_keep_only_letters_and_digits() {
        assert_eq!(label_key("1"), ascii("1"));
        assert_eq!(label_key("a, b"), ascii("ab"));
        assert_eq!(label_key(" Foo\n> Bar "), ascii("foobar"));
        assert_eq!(label_key("^1"), ascii("1"));
        assert_eq!(label_key(""), ascii(""));
        assert_eq!(label_key(&"l".repeat(1_000)), ascii(&"l".repeat(1_000)));
    }

    #[test]
    fn a_label_with_a_tag_also_has_a_key_without_it() {
        let both = |a: &str, b: &str| Key::Ascii(vec![a.to_string(), b.to_string()]);
        assert_eq!(label_key("a<b>c"), both("abc", "ac"));
        assert_eq!(label_key("vec::<u8>::new()"), both("vecu8new", "vecnew"));
        assert_eq!(label_key("a <b c"), ascii("abc"));
        assert_eq!(label_key("a<>b"), ascii("ab"));
        let mut definitions = RemoteDefinitions::default();
        definitions.add(label_key("ac"));
        assert!(definitions.could_match(&label_key("a<b>c")));
        assert!(!definitions.could_match(&label_key("a<b>d")));
    }

    #[test]
    fn labels_a_renderer_could_rewrite_match_everything() {
        for label in [
            "\u{df}",
            "caf\u{e9}",
            "\u{212a}",
            "a\\b",
            "&#49;",
            "%31",
            "a[b",
            "a]b",
        ] {
            assert_eq!(label_key(label), Key::Any, "{label:?}");
        }
        assert_eq!(label_key(&"l".repeat(1_001)), Key::Any);
    }

    #[test]
    fn a_definition_label_must_open_its_line() {
        assert_eq!(definition_key("[1", prefix), ascii("1"));
        assert_eq!(definition_key("text\n> - [a b", prefix), ascii("ab"));
        assert_eq!(definition_key("[a\n> b", prefix), ascii("ab"));
        for before in [
            "see [q",
            "| [q",
            "x [a] [b",
            "a]b",
            "no bracket",
            "\\[a",
            "[a\\",
        ] {
            assert_eq!(definition_key(before, prefix), Key::Any, "{before:?}");
        }
        let longest = format!("[{}", "a".repeat(1_000));
        assert_eq!(definition_key(&longest, prefix), ascii(&"a".repeat(1_000)));
        let far = format!("[{}", "a".repeat(1_001));
        assert_eq!(definition_key(&far, prefix), Key::Any);
    }

    #[test]
    fn remote_definitions_match_by_key() {
        let mut definitions = RemoteDefinitions::default();
        assert!(definitions.is_empty());
        assert!(!definitions.could_match(&Key::Any));
        definitions.add(ascii("1"));
        assert!(definitions.could_match(&ascii("1")));
        assert!(definitions.could_match(&Key::Ascii(vec!["x".into(), "1".into()])));
        assert!(!definitions.could_match(&ascii("12")));
        assert!(definitions.could_match(&Key::Any));
        definitions.add(Key::Any);
        assert!(definitions.could_match(&ascii("12")));
    }
}
