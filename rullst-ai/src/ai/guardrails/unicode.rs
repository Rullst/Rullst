//! Invisible characters that can hide or split prompt text.
//!
//! `rullst-security/src/ai_firewall/unicode.rs` and
//! `rullst-ai/src/ai/guardrails/unicode.rs` are the same file: change both
//! together. The prompt filter of each crate uses it in two steps.
//!
//! 1. [`classify`] refuses invisible controls that ordinary text does not
//!    need. Unicode tag characters mirror ASCII, so a model can read text
//!    written with them that a person cannot see; they are refused except
//!    inside the three emoji flag sequences listed in [`TAG_FLAGS`], whose
//!    content is fixed. Bidirectional embeddings, overrides and isolates,
//!    zero-width spaces, fillers and the other controls in
//!    [`is_invisible_control`] are always refused.
//! 2. [`is_ignorable_format`] names the invisible characters ordinary text
//!    does use. They pass, and they are removed before phrase and token
//!    matching, so placing one inside a trigger phrase does not hide it.
//!
//! What passes can still carry data a person does not see: any number of
//! ignorable characters is accepted, so a run of them can encode bits. The
//! filter does not claim to detect encoded instructions.

/// Waving black flag, the base of every emoji tag sequence that is in use.
const BLACK_FLAG: char = '\u{1F3F4}';

/// The emoji tag sequences recommended for general interchange: the flags of
/// England (`gbeng`), Scotland (`gbsct`) and Wales (`gbwls`). Each is the
/// black flag, the subdivision code in tag letters and the cancel tag.
///
/// Only these exact sequences pass. A rule that accepted any well-formed tag
/// sequence would let each flag carry tag letters of the sender's choice,
/// which is the hidden channel the tag block is refused for.
const TAG_FLAGS: [&str; 3] = [
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0065}\u{E006E}\u{E0067}\u{E007F}",
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0073}\u{E0063}\u{E0074}\u{E007F}",
    "\u{1F3F4}\u{E0067}\u{E0062}\u{E0077}\u{E006C}\u{E0073}\u{E007F}",
];

/// Invisible default-ignorable code points with no ordinary use in prompts.
///
/// Covers the zero-width space, bidirectional embeddings, overrides and
/// isolates, the word joiner, invisible operators and deprecated format
/// controls, the combining grapheme joiner, Hangul fillers, the zero-width
/// no-break space, reserved default-ignorable code points, shorthand and
/// musical format controls, and plane 14: the tag characters and the
/// variation selectors supplement (which includes the ideographic variation
/// selectors of Japanese name variants).
///
/// The zero-width non-joiner and joiner (U+200C, U+200D) are not in this
/// set: Persian, Indic scripts and emoji sequences need them.
const fn is_invisible_control(c: char) -> bool {
    matches!(
        c,
        '\u{034F}'
            | '\u{115F}'..='\u{1160}'
            | '\u{200B}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{3164}'
            | '\u{FEFF}'
            | '\u{FFA0}'
            | '\u{FFF0}'..='\u{FFF8}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0000}'..='\u{E0FFF}'
    )
}

/// Invisible code points that ordinary text uses: the soft hyphen, Arabic
/// letter mark, Khmer inherent vowels, Mongolian selectors and vowel
/// separator, zero-width non-joiner and joiner, left-to-right and
/// right-to-left marks and the variation selectors used by emoji. They are
/// removed before phrase matching instead of being refused.
///
/// The tag characters of an accepted flag are not in this set. They always
/// follow a black flag, which is visible and stays in the matched text, so
/// removing them would not join anything the flag separates.
pub(super) const fn is_ignorable_format(c: char) -> bool {
    matches!(
        c,
        '\u{00AD}'
            | '\u{061C}'
            | '\u{17B4}'..='\u{17B5}'
            | '\u{180B}'..='\u{180F}'
            | '\u{200C}'..='\u{200F}'
            | '\u{FE00}'..='\u{FE0F}'
    )
}

/// Yields every character of `text` with whether the filter refuses it.
///
/// One pass: the tag characters of an accepted flag sequence are skipped as
/// a unit, and every other character is judged on its own.
pub(super) fn classify(text: &str) -> impl Iterator<Item = (char, bool)> + '_ {
    let mut flag_end = 0;
    text.char_indices().map(move |(index, c)| {
        if index < flag_end {
            return (c, false);
        }
        if c == BLACK_FLAG {
            let rest = &text[index..];
            if let Some(flag) = TAG_FLAGS.iter().find(|flag| rest.starts_with(**flag)) {
                flag_end = index + flag.len();
            }
            return (c, false);
        }
        (c, is_invisible_control(c))
    })
}

/// Whether `text` holds an invisible control the filter refuses.
pub(super) fn contains_refused_invisible(text: &str) -> bool {
    classify(text).any(|(_, refused)| refused)
}
