//! Backslash escapes and character references, as CommonMark decodes them in
//! a destination.

/// Longest entity name looked up; longer names are not character references.
const MAX_ENTITY_NAME: usize = 32;

/// Named character references decoded in destinations. Names are lowercase
/// because the guardrail inspects lowercased text; any other name is treated
/// as unknown, so the destination is not trusted.
const NAMED_REFERENCES: &[(&str, char)] = &[
    ("amp", '&'),
    ("apos", '\''),
    ("ast", '*'),
    ("bsol", '\\'),
    ("colon", ':'),
    ("comma", ','),
    ("commat", '@'),
    ("dollar", '$'),
    ("equals", '='),
    ("excl", '!'),
    ("gt", '>'),
    ("lowbar", '_'),
    ("lpar", '('),
    ("lt", '<'),
    ("nbsp", '\u{a0}'),
    ("newline", '\n'),
    ("num", '#'),
    ("percnt", '%'),
    ("period", '.'),
    ("plus", '+'),
    ("quest", '?'),
    ("quot", '"'),
    ("rpar", ')'),
    ("semi", ';'),
    ("sol", '/'),
    ("tab", '\t'),
];

/// [`decode`] that leaves an unknown named reference as written.
pub(super) fn decode_lenient(text: &str) -> String {
    decode_with(text, true).unwrap_or_else(|| text.to_string())
}

/// Applies CommonMark backslash escapes and character references, or `None`
/// for a named reference outside [`NAMED_REFERENCES`].
pub(super) fn decode(text: &str) -> Option<String> {
    decode_with(text, false)
}

fn decode_with(text: &str, keep_unknown: bool) -> Option<String> {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(character) = rest.chars().next() {
        let mut consumed = character.len_utf8();
        let mut value = character;
        if character == '\\'
            && let Some(escaped) = rest[1..].chars().next()
            && escaped.is_ascii_punctuation()
        {
            value = escaped;
            consumed = 2;
        } else if character == '&' {
            match character_reference(rest) {
                Some(Some((reference, length))) => {
                    value = reference;
                    consumed = length;
                }
                Some(None) => {}
                None if keep_unknown => {}
                None => return None,
            }
        }
        decoded.push(value);
        rest = &rest[consumed..];
    }
    Some(decoded)
}

/// Decodes the character reference at the start of `text` (which begins with
/// `&`) as `(character, byte length)`. `Some(None)` means the ampersand is
/// literal; `None` means an unknown named reference.
fn character_reference(text: &str) -> Option<Option<(char, usize)>> {
    let body = &text[1..];
    let Some((end, _)) = body
        .char_indices()
        .take(MAX_ENTITY_NAME + 1)
        .find(|(_, character)| *character == ';')
    else {
        return Some(None);
    };
    let name = &body[..end];
    let length = end + 2;
    if let Some(number) = name.strip_prefix('#') {
        let (digits, radix, max_digits) = match number.strip_prefix(['x', 'X']) {
            Some(hex) => (hex, 16, 6),
            None => (number, 10, 7),
        };
        if digits.is_empty()
            || digits.len() > max_digits
            || !digits.chars().all(|digit| digit.is_digit(radix))
        {
            return Some(None);
        }
        let value = u32::from_str_radix(digits, radix)
            .ok()
            .filter(|value| *value != 0)
            .and_then(char::from_u32)
            .unwrap_or(char::REPLACEMENT_CHARACTER);
        return Some(Some((value, length)));
    }
    let mut characters = name.chars();
    if name.len() > MAX_ENTITY_NAME
        || !characters
            .next()
            .is_some_and(|first| first.is_ascii_alphabetic())
        || !characters.all(|character| character.is_ascii_alphanumeric())
    {
        return Some(None);
    }
    NAMED_REFERENCES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, value)| Some((*value, length)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_references_decode_within_their_digit_limits() {
        // Each reference is consumed whole, so the next one decodes too.
        assert_eq!(decode("&#47;&#x2F;x").as_deref(), Some("//x"));
        // Seven decimal and six hexadecimal digits are the most read.
        assert_eq!(decode("&#0000047;").as_deref(), Some("/"));
        assert_eq!(decode("&#x00002f;").as_deref(), Some("/"));
        assert_eq!(decode("&#00000047;").as_deref(), Some("&#00000047;"));
        assert_eq!(decode("&#x000002f;").as_deref(), Some("&#x000002f;"));
        // Digits outside the radix leave the ampersand literal.
        assert_eq!(decode("&#x2g;").as_deref(), Some("&#x2g;"));
        assert_eq!(decode("&#4a;").as_deref(), Some("&#4a;"));
        assert_eq!(decode("&#;").as_deref(), Some("&#;"));
        // Zero and values that are not characters become U+FFFD.
        assert_eq!(decode("&#0;").as_deref(), Some("\u{FFFD}"));
        assert_eq!(decode("&#xD800;").as_deref(), Some("\u{FFFD}"));
    }

    #[test]
    fn named_references_decode_when_known() {
        assert_eq!(decode("&sol;&sol;x").as_deref(), Some("//x"));
        assert_eq!(decode("a&colon;b").as_deref(), Some("a:b"));
        // An unknown name is not decoded and is not trusted.
        assert_eq!(decode("&unknown;"), None);
        assert_eq!(decode_lenient("&unknown;"), "&unknown;");
        // Not a name: a literal ampersand.
        assert_eq!(decode("&1a;").as_deref(), Some("&1a;"));
        assert_eq!(decode("&a-b;").as_deref(), Some("&a-b;"));
        assert_eq!(decode("& no semicolon").as_deref(), Some("& no semicolon"));
        // Backslash escapes apply to punctuation only.
        assert_eq!(decode("\\/\\a").as_deref(), Some("/\\a"));
    }
}
