//! Submitted values that were read from a masked page.

use super::{MAX_CARD_DIGITS, card_mask_count, mask_pii, scan::has_email_domain};
use std::collections::HashSet;

/// Digits the masker leaves visible at the end of a card number.
const VISIBLE_DIGITS: usize = 4;
/// Asterisks of the shortest masked card number (13 digits).
const MIN_MASKED_DIGITS: usize = 13 - VISIBLE_DIGITS;
const _: () = assert!(matches!(card_mask_count(13), Some(MIN_MASKED_DIGITS)));
const _: () = assert!(card_mask_count(12).is_none());
const _: () = assert!(matches!(
    card_mask_count(MAX_CARD_DIGITS),
    Some(count) if count + VISIBLE_DIGITS == MAX_CARD_DIGITS
));

/// Request extension that [`super::pii_masking_middleware`] adds: this
/// request's response is masked, and so was the page or JSON document its
/// values may have been read from.
///
/// Masking also changes the values of an edit form. A handler that saves
/// what comes back would store the asterisks over the real e-mail address or
/// number, so it checks each text or number it accepts with
/// [`PiiMasking::review`]:
///
/// ```
/// # extern crate rullst_core as rullst;
/// use rullst::extract::Extension;
/// use rullst::security::{MaskedInput, PiiMasking};
///
/// /// The e-mail to store, or `None` when the form still holds masked text.
/// fn email_to_store(
///     masking: Option<Extension<PiiMasking>>, // a handler argument
///     stored: String,
///     submitted: String,
/// ) -> Option<String> {
///     let review = masking.map_or(MaskedInput::Store, |Extension(masking)| {
///         masking.review(&stored, &submitted)
///     });
///     match review {
///         MaskedInput::Store => Some(submitted),
///         MaskedInput::KeepStored => Some(stored),
///         MaskedInput::Refuse => None, // ask for the full value
///     }
/// }
/// # assert_eq!(
/// #     email_to_store(None, "ana@example.com".into(), "a**@example.com".into()).as_deref(),
/// #     Some("a**@example.com"),
/// # );
/// ```
///
/// Review a value before validating it, because masked text may not be a
/// valid number. Without the extension the response is not masked, and
/// asterisks are what the user typed. Rullst Nexus does this for its own
/// forms. Added in 13.1.0-rc.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct PiiMasking;

/// What to do with a submitted value; see [`PiiMasking::review`].
///
/// The enum is exhaustive on purpose: a caller that ignored one of the three
/// outcomes would lose data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskedInput {
    /// The value holds no masked text that the stored one lacks: store it.
    Store,
    /// The value is the stored one as the masked page showed it, so the user
    /// did not change it: keep the stored value.
    KeepStored,
    /// The value was edited but still holds masked text. Storing it would
    /// lose the characters behind the asterisks: refuse it.
    Refuse,
}

impl PiiMasking {
    /// Compares `submitted` with the `stored` text of the same field, as the
    /// page showed it before masking (a number as its decimal digits).
    ///
    /// Line breaks compare equal however the browser sends them. Masked text
    /// is what [`mask_pii`] writes: asterisks directly before the `@` of an
    /// e-mail address, or at least nine asterisks followed by four digits,
    /// with at most two spaces or hyphens between them. Text that looks like
    /// this and is not in `stored` is refused even when the user typed it on
    /// purpose, since the two cannot be told apart.
    pub fn review(&self, stored: &str, submitted: &str) -> MaskedInput {
        if !submitted.contains('*') {
            return MaskedInput::Store;
        }
        let (stored, submitted) = (unix_lines(stored), unix_lines(submitted));
        if submitted == stored {
            return MaskedInput::Store;
        }
        if submitted == mask_pii(&stored) {
            return MaskedInput::KeepStored;
        }
        if masked_fragments(&submitted).is_subset(&masked_fragments(&stored)) {
            MaskedInput::Store
        } else {
            MaskedInput::Refuse
        }
    }
}

/// `text` with LF line breaks; a form submission sends CRLF.
fn unix_lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// The masked e-mail addresses (from their asterisks on) and card numbers in
/// `text`, in time linear in its length.
fn masked_fragments(text: &str) -> HashSet<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = masked_addresses(&chars);
    found.extend(masked_cards(&chars));
    found
}

fn masked_addresses(chars: &[char]) -> HashSet<String> {
    let mut found = HashSet::new();
    for (at, _) in chars.iter().enumerate().filter(|(_, c)| **c == '@') {
        let (before, after) = chars.split_at(at);
        let stars = before.iter().rev().take_while(|c| **c == '*').count();
        let domain: Vec<char> = after
            .iter()
            .skip(1)
            .take_while(|c| c.is_alphanumeric() || matches!(c, '-' | '.'))
            .copied()
            .collect();
        if stars > 0 && has_email_domain(&domain) {
            let domain: String = domain.into_iter().collect();
            let domain = domain.trim_end_matches('.');
            found.insert(format!("{}@{domain}", "*".repeat(stars)));
        }
    }
    found
}

fn masked_cards(chars: &[char]) -> HashSet<String> {
    let mut found = HashSet::new();
    let mut fragment = String::new();
    let (mut stars, mut digits, mut separators) = (0, 0, 0);
    for &c in chars {
        match c {
            '*' if digits == 0 => {
                stars += 1;
                separators = 0;
            }
            '0'..='9' if stars >= MIN_MASKED_DIGITS => {
                digits += 1;
                separators = 0;
            }
            ' ' | '-' if stars > 0 && separators < 2 => separators += 1,
            // Ends the run; an asterisk also starts the next one.
            _ => {
                fragment.clear();
                (stars, digits, separators) = (usize::from(c == '*'), 0, 0);
            }
        }
        if stars > 0 {
            fragment.push(c);
        }
        if digits == VISIBLE_DIGITS {
            found.insert(std::mem::take(&mut fragment));
            (stars, digits, separators) = (0, 0, 0);
        }
    }
    found
}

#[cfg(test)]
#[path = "pii_input_tests.rs"]
mod tests;
