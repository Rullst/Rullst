//! Numeric HTML character references (`&#106;`, `&#x6a;`), decoded so that
//! entity-obfuscated signatures stay visible to the 13.1 rules.

/// What [`decode_ascii_html_entities`] does with the references to tab, line
/// feed, vertical tab, form feed and carriage return: `&#9;`, `&tab;`,
/// `&newline;`. The rules of 13.1.0-rc.1 left them as they are, and a strict
/// reader leaves the named ones, whose names have a capital (`&Tab;`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Whitespace {
    Keep,
    Decode,
}

/// Decodes the numeric character references of printable ASCII characters
/// into their lowercase bytes, and those to whitespace if `whitespace` says
/// so; everything else is copied unchanged.
pub(super) fn decode_ascii_html_entities(bytes: &[u8], whitespace: Whitespace) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let [byte, tail @ ..] = rest {
        if *byte == b'&'
            && let Some((decoded, consumed)) =
                named_space(rest).or_else(|| parse_ascii_entity(rest))
            && (whitespace == Whitespace::Decode || decoded >= b' ')
        {
            out.push(decoded);
            rest = rest.get(consumed..).unwrap_or_default();
        } else {
            out.push(*byte);
            rest = tail;
        }
    }
    out
}

/// Whether `bytes` may hold a reference that
/// [`decode_ascii_html_entities`] decodes.
pub(super) fn has_reference(bytes: &[u8]) -> bool {
    bytes
        .iter()
        .enumerate()
        .filter(|(_, byte)| **byte == b'&')
        .filter_map(|(at, _)| bytes.get(at..))
        .any(|rest| rest.starts_with(b"&#") || named_space(rest).is_some())
}

/// `&tab;` and `&newline;`, which spell whitespace by name.
fn named_space(rest: &[u8]) -> Option<(u8, usize)> {
    [(b'\t', b"&tab;".as_slice()), (b'\n', b"&newline;")]
        .into_iter()
        .find(|(_, name)| rest.starts_with(name))
        .map(|(byte, name)| (byte, name.len()))
}

/// The lowercased printable ASCII character or the whitespace that the
/// reference at the start of `rest` names, and the reference's length.
///
/// As a browser reads it: any number of leading zeros (`&#0000000106;`),
/// then every following digit, and a `;` that is consumed when present but
/// not required (`&#60script>` is `<script>`). A printable ASCII character
/// needs at most three decimal or two hexadecimal digits after the zeros, so
/// a longer run names another character and is left alone.
fn parse_ascii_entity(rest: &[u8]) -> Option<(u8, usize)> {
    let after_prefix = rest.strip_prefix(b"&#")?;
    let (radix, digits, most_digits) = match after_prefix.strip_prefix(b"x") {
        Some(hexadecimal) => (16_u32, hexadecimal, 2_usize),
        None => (10_u32, after_prefix, 3_usize),
    };
    let zeros = digits.iter().take_while(|byte| **byte == b'0').count();
    let significant = digits.get(zeros..)?;
    let mut code_point = 0_u32;
    let mut length = 0_usize;
    // One digit beyond the most a printable character has shows a longer run.
    for digit in significant
        .iter()
        .take(most_digits + 1)
        .map_while(|byte| char::from(*byte).to_digit(radix))
    {
        code_point = code_point * radix + digit;
        length += 1;
    }
    if length > most_digits || !matches!(code_point, 0x09..=0x0d | 0x20..=0x7e) {
        return None;
    }
    let digits_end = rest.len() - digits.len() + zeros + length;
    let consumed = digits_end + usize::from(rest.get(digits_end) == Some(&b';'));
    Some((
        u8::try_from(code_point).ok()?.to_ascii_lowercase(),
        consumed,
    ))
}

#[cfg(test)]
#[path = "entities_tests.rs"]
mod tests;
