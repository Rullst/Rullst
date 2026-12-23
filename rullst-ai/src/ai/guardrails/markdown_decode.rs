//! Backslash escapes and character references, as CommonMark decodes them in
//! a destination, and character references as HTML decodes them in an
//! attribute value.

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

/// Applies character references as HTML does in an attribute value:
/// numeric references with any number of digits, with or without the `;`,
/// and the named references of [`NAMED_REFERENCES`] with it. Backslashes are
/// literal. `None` for another named reference with a `;`: it is not trusted.
pub(super) fn decode_html(text: &str) -> Option<String> {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(character) = rest.chars().next() {
        let mut consumed = character.len_utf8();
        let mut value = character;
        if character == '&' {
            if let Some(number) = rest[1..].strip_prefix('#') {
                if let Some((reference, length)) = html_numeric_reference(number) {
                    value = reference;
                    consumed = length + 2;
                }
            } else {
                match character_reference(rest) {
                    Some(Some((reference, length))) => {
                        value = reference;
                        consumed = length;
                    }
                    Some(None) => {}
                    None => return None,
                }
            }
        }
        decoded.push(value);
        rest = &rest[consumed..];
    }
    Some(decoded)
}

/// `text` as one renderer writes it when it leaves raw HTML in place: a
/// backslash before any character of its line is dropped, and then every
/// decimal reference with a `;` becomes its character, also where that makes
/// a tag. The value is taken modulo 65,536. Other references stay as
/// written there. `None` when nothing changes.
pub(super) fn decoded_output(text: &str) -> Option<String> {
    decoded_output_with(text, |character| character)
}

/// [`decoded_output`] with each character it decodes, or that a backslash
/// stands before, changed by `write`.
pub(super) fn decoded_output_with(text: &str, write: impl Fn(char) -> char) -> Option<String> {
    let mut decoded = String::new();
    let mut copied = 0;
    let mut at = 0;
    while let Some(found) = text[at..].find(['\\', '&']) {
        let start = at + found;
        let rest = &text[start + 1..];
        let next = rest.chars().next();
        at = start + 1;
        if text[start..].starts_with('\\') {
            if let Some(next) =
                next.filter(|next| !matches!(next, '\n' | '\r' | '\u{2028}' | '\u{2029}'))
            {
                decoded.push_str(&text[copied..start]);
                decoded.push(write(next));
                at += next.len_utf8();
                copied = at;
            }
        } else if let Some((character, length)) = decimal_reference(rest) {
            decoded.push_str(&text[copied..start]);
            decoded.push(write(character));
            at += length;
            copied = at;
        }
    }
    if copied == 0 && decoded.is_empty() {
        return None;
    }
    decoded.push_str(&text[copied..]);
    Some(decoded)
}

/// The character of a decimal reference after its `&` (`#60;`), and its
/// length.
fn decimal_reference(rest: &str) -> Option<(char, usize)> {
    let digits = rest.strip_prefix('#')?;
    let count = digits.bytes().take_while(u8::is_ascii_digit).count();
    if count == 0 || !digits[count..].starts_with(';') {
        return None;
    }
    let unit = digits[..count].bytes().fold(0_u32, |value, digit| {
        (value * 10 + u32::from(digit - b'0')) % 65_536
    });
    let character = char::from_u32(unit).unwrap_or(char::REPLACEMENT_CHARACTER);
    Some((character, count + 2))
}

/// Decodes the digits after `&#` (`2f;`, `x2F`, `0047`) as `(character, byte
/// length)`, the `;` included when present. A value that is zero, too large
/// or not a character becomes U+FFFD. `None` without digits.
fn html_numeric_reference(text: &str) -> Option<(char, usize)> {
    let (digits, radix, prefix) = match text.strip_prefix(['x', 'X']) {
        Some(hex) => (hex, 16, 1),
        None => (text, 10, 0),
    };
    let count = digits
        .bytes()
        .take_while(|byte| char::from(*byte).is_digit(radix))
        .count();
    if count == 0 {
        return None;
    }
    let value = digits[..count]
        .chars()
        .try_fold(0_u32, |value, digit| {
            value
                .checked_mul(radix)?
                .checked_add(digit.to_digit(radix)?)
        })
        .filter(|value| *value != 0)
        .and_then(char::from_u32)
        .unwrap_or(char::REPLACEMENT_CHARACTER);
    let semicolon = usize::from(digits[count..].starts_with(';'));
    Some((value, prefix + count + semicolon))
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
    fn html_references_need_no_semicolon_and_have_no_digit_limit() {
        assert_eq!(decode_html("&#47&#x2f;x").as_deref(), Some("//x"));
        assert_eq!(decode_html("&#0000000000047;").as_deref(), Some("/"));
        assert_eq!(decode_html("&#X3A").as_deref(), Some(":"));
        assert_eq!(decode_html("&#99999999999;").as_deref(), Some("\u{FFFD}"));
        assert_eq!(
            decode_html("&#0;&#xD800;").as_deref(),
            Some("\u{FFFD}\u{FFFD}")
        );
        // Without digits the ampersand is literal.
        assert_eq!(decode_html("&#;&#x;&#").as_deref(), Some("&#;&#x;&#"));
        // Named references need their `;`, and an unknown one is not trusted.
        assert_eq!(decode_html("&colon;&sol").as_deref(), Some(":&sol"));
        assert_eq!(decode_html("&unknown;"), None);
        // Backslashes are not escapes in HTML.
        assert_eq!(decode_html("\\/").as_deref(), Some("\\/"));
    }

    #[test]
    fn output_decodes_decimal_references_and_drops_backslashes() {
        let decoded = |text| decoded_output(text);
        assert_eq!(decoded("a &#60;b&#062;").as_deref(), Some("a <b>"));
        assert_eq!(decoded("&#65596;x").as_deref(), Some("<x"));
        assert_eq!(decoded("&#55296;").as_deref(), Some("\u{FFFD}"));
        assert_eq!(decoded("\\<im\\g \\\\ \\é").as_deref(), Some("<img \\ é"));
        // What a reference or a backslash gives is not read again.
        assert_eq!(decoded("&#38;#60;").as_deref(), Some("&#60;"));
        assert_eq!(decoded("\\&#60;").as_deref(), Some("&#60;"));
        assert_eq!(decoded("&&#60;").as_deref(), Some("&<"));
        // Nothing the renderer decodes.
        for text in ["", "a", "&lt;", "&#x3c;", "&#60", "&#;", "a\\\nb", "a\\"] {
            assert_eq!(decoded(text), None, "{text:?}");
        }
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
