//! Opt-in anti-spam check for public HTML forms (since 13.1.0).
//!
//! CSRF, the WAF and rate limits let a well-formed contact, waitlist or
//! feedback message through, also when a program wrote it. [`FormGuard`] adds
//! two signals to such a form without a cookie, JavaScript, a database or
//! another service: how long the form was open, and whether a field that
//! people do not see was filled in.
//!
//! **Risk reduced:** simple automated submissions: programs that post without
//! loading the form, post at once, or fill in every field.
//!
//! **How:** [`FormGuard::issue`] returns the current time signed with
//! HMAC-SHA256 for a hidden field of one named form. [`FormGuard::check`]
//! compares the signature in constant time, then the age of the form (3
//! seconds to 2 hours unless configured) and the honeypot field's value.
//!
//! **Known limits:**
//! - Nothing is stored, so one token can be sent any number of times until it
//!   expires. Limit the rate of the route as well.
//! - A program that waits a few seconds and leaves the hidden field empty is
//!   accepted, and so is a person paid to send messages.
//! - People can look suspicious: a password manager or the browser's autofill
//!   may fill in the hidden field or let someone submit within seconds.
//!
//! **Operator duties:** the guard reports and the application decides.
//! Keep suspicious messages, marked as such, instead of discarding them;
//! after [`FormCheck::Expired`] or [`FormCheck::Invalid`] show the form again
//! with what the person typed and a new token. Do not let a shared cache keep
//! the page, since its visitors would get one old token. The
//! [crate guide](https://rullst.github.io/Rullst/book/crates/security.html#form-guard)
//! has a complete form and handler, with an accessible honeypot field.
//!
//! ```
//! use rullst_security::form_guard::{FormCheck, FormGuard};
//! # use std::time::{Duration, SystemTime};
//!
//! # fn main() -> Result<(), rullst_security::SecurityError> {
//! # let app_key = b"0123456789abcdef0123456789abcdef";
//! // `app_key`: at least 32 secret bytes, such as the application's APP_KEY.
//! let guard = FormGuard::try_new(app_key, "contact")?;
//!
//! // GET: the value of the form's hidden field.
//! let token = guard.issue();
//! # // The rest of this example is the submission of a form opened 20 seconds ago.
//! # let token = guard.issue_at(SystemTime::now() - Duration::from_secs(20));
//!
//! // POST: the token field and the honeypot field, as received.
//! let mark_as_spam = match guard.check(&token, "") {
//!     FormCheck::Accepted => false,
//!     FormCheck::Expired | FormCheck::Invalid => {
//!         return Ok(()); // Show the form again, with the text and a new token.
//!     }
//!     // `Suspicious` and any result added later: store the message, marked.
//!     _ => true,
//! };
//! assert!(!mark_as_spam);
//! # Ok(())
//! # }
//! ```

use crate::SecurityError;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

type HmacSha256 = Hmac<Sha256>;

/// Minimum size of the key given to [`FormGuard::try_new`].
pub const MIN_FORM_GUARD_KEY_BYTES: usize = 32;
const MAX_FORM_NAME_BYTES: usize = 128;
const DOMAIN: &[u8] = b"rullst.form-guard.v1";
const DEFAULT_MIN_TIME: Duration = Duration::from_secs(3);
const DEFAULT_MAX_AGE: Duration = Duration::from_secs(2 * 60 * 60);
/// A token is the Unix time in milliseconds as 16 letters, then the tag as 64.
/// Each letter is four bits, `a` (0) to `p` (15). There are no digits, so that
/// no filter takes a run of them for a card number, as Core's PII masking did
/// with some hexadecimal tokens before 13.1.0.
const STAMP_CHARS: usize = 16;
const TOKEN_CHARS: usize = STAMP_CHARS + 64;

/// What [`FormGuard::check`] found. The application decides what to do.
///
/// Match [`Accepted`](Self::Accepted), [`Expired`](Self::Expired) and
/// [`Invalid`](Self::Invalid) by name and let the wildcard arm, which
/// `#[non_exhaustive]` requires, store the message marked as suspicious: no
/// message is then lost, whatever a later version reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use = "the guard only reports: store, mark or ask again according to this result"]
#[non_exhaustive]
pub enum FormCheck {
    /// The token is authentic, its age is within the limits and the honeypot
    /// field is empty. This does not prove that a person sent the form.
    Accepted,
    /// The token is authentic, but the submission looks automated. People can
    /// cause this too, so store the message marked as suspicious rather than
    /// discarding it.
    Suspicious(FormSuspicion),
    /// The token is authentic, but older than the maximum age: the page was
    /// left open. Show the form again with the text and a new token.
    Expired,
    /// The token is missing, malformed or altered, or was issued for another
    /// form or with another key (also after the key changed). Show the form
    /// again with the text and a new token.
    Invalid,
}

/// Why a submission is [`FormCheck::Suspicious`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum FormSuspicion {
    /// The field that people do not see has a value.
    HoneypotFilled,
    /// The form came back before the minimum time.
    TooFast,
    /// The authentic time stamp is later than this server's clock, which
    /// stepped back or is behind the clock of the instance that issued it.
    /// How long the form was open is unknown.
    IssuedInFuture,
}

/// Signs and checks the hidden time stamp of one public form.
///
/// Build it once per form at start-up and share it (it is cheap to clone).
/// It keeps a key derived from the given one, never the given key itself.
#[derive(Clone)]
#[non_exhaustive]
pub struct FormGuard {
    mac: HmacSha256,
    form: String,
    min_time: Duration,
    max_age: Duration,
}

impl std::fmt::Debug for FormGuard {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("FormGuard")
            .field("form", &self.form)
            .field("min_time", &self.min_time)
            .field("max_age", &self.max_age)
            .finish_non_exhaustive()
    }
}

impl FormGuard {
    /// Creates the guard of the form called `form`, with a minimum time of 3
    /// seconds and a maximum age of 2 hours.
    ///
    /// `key` is a secret of at least [`MIN_FORM_GUARD_KEY_BYTES`] bytes. It
    /// may be the application key: tokens are signed with a key derived from
    /// it for this module only. `form` is signed too, so a token of one form
    /// is [`FormCheck::Invalid`] on another; it is 1 to 128 bytes without
    /// control characters.
    ///
    /// # Errors
    ///
    /// [`SecurityError::General`] for a shorter key or another name.
    pub fn try_new(key: impl AsRef<[u8]>, form: impl Into<String>) -> Result<Self, SecurityError> {
        let (key, form) = (key.as_ref(), form.into());
        if key.len() < MIN_FORM_GUARD_KEY_BYTES {
            return Err(SecurityError::General(format!(
                "form guard key must contain at least {MIN_FORM_GUARD_KEY_BYTES} bytes"
            )));
        }
        if form.is_empty() || form.len() > MAX_FORM_NAME_BYTES || form.chars().any(char::is_control)
        {
            return Err(SecurityError::General(format!(
                "form guard form name must contain 1 to {MAX_FORM_NAME_BYTES} bytes and no control characters"
            )));
        }
        let derived: Zeroizing<[u8; 32]> = Zeroizing::new(
            keyed(key)?
                .chain_update(DOMAIN)
                .finalize()
                .into_bytes()
                .into(),
        );
        // The name has no control characters, so the NUL ends it unambiguously.
        let mac = keyed(&derived[..])?.chain_update(&form).chain_update([0]);
        Ok(Self {
            mac,
            form,
            min_time: DEFAULT_MIN_TIME,
            max_age: DEFAULT_MAX_AGE,
        })
    }

    /// Replaces the minimum time and the maximum age. A submission exactly at
    /// either limit is within it; a minimum of zero turns that check off.
    ///
    /// # Errors
    ///
    /// [`SecurityError::General`] unless `min_time` is shorter than `max_age`.
    pub fn try_with_times(
        mut self,
        min_time: Duration,
        max_age: Duration,
    ) -> Result<Self, SecurityError> {
        if min_time >= max_age {
            return Err(SecurityError::General(
                "form guard minimum time must be shorter than its maximum age".to_string(),
            ));
        }
        self.min_time = min_time;
        self.max_age = max_age;
        Ok(self)
    }

    /// Returns a token for the form's hidden field: 80 letters from `a` to `p`.
    ///
    /// Issue it when the form is rendered. When the same person gets the form
    /// again because another field failed validation, send back the token that
    /// came in: with a new one, a quick correction would be
    /// [`FormSuspicion::TooFast`].
    pub fn issue(&self) -> String {
        self.issue_at(SystemTime::now())
    }

    /// Returns the token that [`issue`](Self::issue) would return at `now`,
    /// so that a test of a handler needs no waiting. A time before 1970
    /// counts as 1970.
    pub fn issue_at(&self, now: SystemTime) -> String {
        let stamp = letters(&unix_millis(now).to_be_bytes());
        let tag = self.tag(&stamp);
        stamp + &tag
    }

    /// Checks a submission: the token field and the honeypot field as they
    /// were received, each an empty string when the field is missing.
    ///
    /// The token is judged first, so a filled honeypot field with a bad token
    /// is still [`FormCheck::Expired`] or [`FormCheck::Invalid`]. Any
    /// character counts as filled, a space too.
    pub fn check(&self, token: &str, honeypot: &str) -> FormCheck {
        self.check_at(token, honeypot, SystemTime::now())
    }

    fn check_at(&self, token: &str, honeypot: &str, now: SystemTime) -> FormCheck {
        let Some(issued) = self.authentic_millis(token) else {
            return FormCheck::Invalid;
        };
        let age = unix_millis(now)
            .checked_sub(issued)
            .map(Duration::from_millis);
        match age {
            Some(age) if age > self.max_age => FormCheck::Expired,
            _ if !honeypot.is_empty() => FormCheck::Suspicious(FormSuspicion::HoneypotFilled),
            None => FormCheck::Suspicious(FormSuspicion::IssuedInFuture),
            Some(age) if age < self.min_time => FormCheck::Suspicious(FormSuspicion::TooFast),
            Some(_) => FormCheck::Accepted,
        }
    }

    /// The signed time, once the length and then the tag were checked.
    fn authentic_millis(&self, token: &str) -> Option<u64> {
        if token.len() != TOKEN_CHARS {
            return None;
        }
        let (stamp, tag) = token.split_at_checked(STAMP_CHARS)?;
        if !bool::from(self.tag(stamp).as_bytes().ct_eq(tag.as_bytes())) {
            return None;
        }
        stamp.bytes().try_fold(0_u64, |millis, letter| {
            let nibble = u64::from(letter.checked_sub(b'a')?);
            millis.checked_mul(16)?.checked_add(nibble)
        })
    }

    fn tag(&self, stamp: &str) -> String {
        let mac = self.mac.clone().chain_update(stamp);
        letters(&mac.finalize().into_bytes())
    }
}

fn keyed(key: &[u8]) -> Result<HmacSha256, SecurityError> {
    HmacSha256::new_from_slice(key)
        .map_err(|_| SecurityError::General("form guard HMAC key is invalid".to_string()))
}

/// Writes each four bits as one letter, `a` to `p`.
fn letters(bytes: &[u8]) -> String {
    bytes
        .iter()
        .flat_map(|byte| [byte >> 4, byte & 15])
        .map(|nibble| char::from(b'a' + nibble))
        .collect()
}

fn unix_millis(time: SystemTime) -> u64 {
    let since_epoch = time.duration_since(UNIX_EPOCH).unwrap_or_default();
    u64::try_from(since_epoch.as_millis()).unwrap_or(u64::MAX)
}

/// Tells whether plain text contains a link, for a form where links are not
/// expected. Opt-in: [`FormGuard`] never calls it.
///
/// It recognises, anywhere in the text:
/// - an address with any scheme: a letter or digit, `://`, then a letter or
///   digit (`https://example.com`, `ftp://…`);
/// - `www.` in any case at the start of a word, followed by a letter or digit;
/// - a domain without a scheme only when it ends in lowercase `.com`, `.net`,
///   `.org` or two letters other than `js` and `ts`, and a slash with a
///   letter, a digit, `@`, `+`, `?` or `#` follows: `example.com/offer`,
///   `bit.ly/abc`.
///
/// It does not report a domain on its own (`example.com`), because it cannot
/// be told from a missing space after a full stop; nor other endings without
/// a scheme (`example.shop/offer`), IP addresses without a scheme, e-mail
/// addresses, or links disguised with spaces or words ("example dot com").
/// Text such as `main.rs/lib.rs` or `Ex.mo/a` has the form of the third case
/// and is reported. A link is a reason to look at a message, not proof of
/// spam. What it recognises may change between versions. The time is linear
/// in the length of the text.
pub fn contains_link(text: &str) -> bool {
    let named = |rest: &str| rest.starts_with(char::is_alphanumeric);
    text.match_indices("://").any(|(at, _)| {
        text[..at].ends_with(|c: char| c.is_ascii_alphanumeric()) && named(&text[at + 3..])
    }) || text
        .match_indices('.')
        .any(|(at, _)| ends_with_www(&text[..at]) && named(&text[at + 1..]))
        || text.match_indices('/').any(|(at, _)| {
            ends_with_domain(&text[..at])
                && text[at + 1..].starts_with(|c: char| c.is_alphanumeric() || "@+?#".contains(c))
        })
}

fn ends_with_www(head: &str) -> bool {
    let before = head.trim_end_matches(char::is_alphanumeric);
    head[before.len()..].eq_ignore_ascii_case("www") && !before.ends_with('@')
}

fn ends_with_domain(head: &str) -> bool {
    let before = head.trim_end_matches(|c: char| c.is_alphanumeric() || c == '-' || c == '.');
    // An e-mail address, or a file name in a path.
    if before.ends_with(['@', '/', '\\', '_']) {
        return false;
    }
    head[before.len()..]
        .rsplit_once('.')
        .is_some_and(|(name, ending)| {
            name.split('.').all(|label| !label.is_empty())
                && ending.bytes().all(|byte| byte.is_ascii_lowercase())
                && (ending.len() == 2 || matches!(ending, "com" | "net" | "org"))
                && !matches!(ending, "js" | "ts")
        })
}

#[cfg(test)]
mod tests;
