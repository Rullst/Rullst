//! Invisible characters that can hide or split prompt text.
//!
//! `rullst-security/src/ai_firewall/unicode.rs` and
//! `rullst-ai/src/ai/guardrails/unicode.rs` are the same file: change both
//! together. The prompt filter of each crate uses it in two steps.
//!
//! 1. [`classify`] refuses invisible controls that ordinary text does not
//!    need. Unicode tag characters mirror ASCII, so a model can read text
//!    written with them that a person cannot see; they are refused except
//!    inside a flag emoji tag sequence that spells a listed subdivision code
//!    (see [`flag_sequence_len`]). The ideographic variation selectors are
//!    refused except one directly after a CJK unified ideograph (see
//!    [`is_ideograph`]). Bidirectional embeddings, overrides and isolates,
//!    zero-width spaces, fillers and the other controls in
//!    [`is_invisible_control`] are always refused.
//! 2. [`is_ignorable_format`] names the invisible characters ordinary text
//!    does use. They pass, and they are removed before phrase and token
//!    matching, so placing one inside a trigger phrase does not hide it.
//!
//! What passes can still carry data a person does not see: any number of
//! ignorable characters is accepted, so a run of them can encode bits, and
//! each accepted flag or ideographic variation sequence carries a choice
//! among the listed codes or the 240 selectors. The filter does not claim to
//! detect encoded instructions.

#[path = "unicode_subdivisions.rs"]
mod subdivisions;

/// Waving black flag, the base of every emoji tag sequence that is in use.
const BLACK_FLAG: char = '\u{1F3F4}';

/// The cancel tag that ends an emoji tag sequence.
const CANCEL_TAG: char = '\u{E007F}';

/// Most tag characters between a black flag and its cancel tag: a region of
/// two letters and a suffix of up to three letters or digits.
const MAX_FLAG_TAGS: usize = 5;

/// Invisible default-ignorable code points with no ordinary use in prompts.
///
/// Covers the zero-width space, bidirectional embeddings, overrides and
/// isolates, the word joiner, invisible operators and deprecated format
/// controls, the combining grapheme joiner, Hangul fillers, the zero-width
/// no-break space, reserved default-ignorable code points, shorthand and
/// musical format controls, and plane 14: the tag characters and the
/// variation selectors supplement. [`classify`] makes the two exceptions:
/// the tags of a listed flag and one ideographic variation selector after an
/// ideograph.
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

/// Whether `c` is a CJK unified ideograph, the base an ideographic
/// variation sequence (a Japanese name variant, for example) is written on:
/// the unified blocks and their extensions A to J, and the twelve unified
/// ideographs of the compatibility block.
const fn is_ideograph(c: char) -> bool {
    matches!(
        c,
        '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{FA0E}'
            | '\u{FA0F}'
            | '\u{FA11}'
            | '\u{FA13}'
            | '\u{FA14}'
            | '\u{FA1F}'
            | '\u{FA21}'
            | '\u{FA23}'
            | '\u{FA24}'
            | '\u{FA27}'..='\u{FA29}'
            | '\u{20000}'..='\u{2A6DF}'
            | '\u{2A700}'..='\u{2EE5F}'
            | '\u{30000}'..='\u{3347F}'
    )
}

/// The ideographic variation selectors, VS17 to VS256.
const fn is_ideographic_selector(c: char) -> bool {
    matches!(c, '\u{E0100}'..='\u{E01EF}')
}

/// The byte length of the tag characters and cancel tag after a black flag,
/// when they spell a listed subdivision code (`gbeng`, `ustx`): two tag
/// letters, one to three tag letters or digits, then the cancel tag. Lowercase
/// only, as Unicode defines these sequences.
///
/// Any other tag run is not a flag, and its tag characters are refused one by
/// one. A rule that accepted any well-formed tag run would let a flag carry
/// tag letters of the sender's choice; the table limits them to real codes.
fn flag_sequence_len(after_flag: &str) -> Option<usize> {
    let mut code = String::with_capacity(MAX_FLAG_TAGS);
    for (index, c) in after_flag.char_indices().take(MAX_FLAG_TAGS + 1) {
        if c == CANCEL_TAG {
            return subdivisions::is_subdivision(&code).then_some(index + c.len_utf8());
        }
        let ascii = u32::from(c)
            .checked_sub(0xE0000)
            .and_then(char::from_u32)
            .filter(|ascii| ascii.is_ascii_lowercase() || ascii.is_ascii_digit())?;
        code.push(ascii);
    }
    None
}

/// Yields every character of `text` with whether the filter refuses it.
///
/// One pass: the tag characters of an accepted flag sequence are skipped as
/// a unit, an ideographic variation selector is accepted only right after an
/// ideograph, and every other character is judged on its own.
pub(super) fn classify(text: &str) -> impl Iterator<Item = (char, bool)> + '_ {
    let mut flag_end = 0;
    let mut previous = None;
    text.char_indices().map(move |(index, c)| {
        let after = previous.replace(c);
        if index < flag_end {
            return (c, false);
        }
        if c == BLACK_FLAG {
            let tags = &text[index + c.len_utf8()..];
            if let Some(length) = flag_sequence_len(tags) {
                flag_end = index + c.len_utf8() + length;
            }
            return (c, false);
        }
        if is_ideographic_selector(c) {
            return (c, !after.is_some_and(is_ideograph));
        }
        (c, is_invisible_control(c))
    })
}

/// Whether `text` holds an invisible control the filter refuses.
pub(super) fn contains_refused_invisible(text: &str) -> bool {
    classify(text).any(|(_, refused)| refused)
}
