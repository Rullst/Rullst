//! `V13-MFA-ATTEMPT-LIMIT`, `V13-MFA-STEP-UP-SHARE` and
//! `V13-PASSWORD-RESET-COOLDOWN`: files an earlier CLI generated whose
//! limits for one account a later one corrected.
//!
//! - The second sign-in step of `make:mfa`
//!   (`src/controllers/mfa/challenge.rs`): before 13.1.0-rc.2 it read the
//!   attempts and then wrote them; the one of 13.1.0-rc.2 lets step-up
//!   checks use up the codes of the sign-in.
//! - The password-reset model of `cargo rullst auth` and the SaaS starter
//!   (`src/models/password_reset.rs`), which read the last token's time.
//!
//! Each file is recognized by its SQL, the one of 13.1.0-rc.2 also by the
//! missing constant. Only string literals and identifiers count, not
//! comments.

use super::read_small;
use proc_macro2::{TokenStream, TokenTree};
use std::path::Path;

/// The second sign-in step `make:mfa` writes.
pub(super) const MFA_CHALLENGE: &str = "src/controllers/mfa/challenge.rs";
/// The password-reset model `cargo rullst auth` and the SaaS starter write.
pub(super) const PASSWORD_RESET: &str = "src/models/password_reset.rs";

/// The line of the statement with which an earlier second sign-in step of
/// `package` read the attempts before it stored them again.
pub(super) fn mfa_attempts_read_first(package: &Path) -> Option<usize> {
    mfa_challenge_line(&read_small(&package.join(MFA_CHALLENGE))?)
}

pub(in super::super) fn mfa_challenge_line(text: &str) -> Option<usize> {
    literal_line(text, "SELECT attempts, expires_at FROM mfa_challenges")
}

/// The line of the statement with which the second sign-in step of
/// 13.1.0-rc.2 in `package` counts a step-up code, unless the file has the
/// constant that keeps a share of the codes for the sign-in.
pub(super) fn mfa_step_up_without_share(package: &Path) -> Option<usize> {
    mfa_step_up_line(&read_small(&package.join(MFA_CHALLENGE))?)
}

pub(in super::super) fn mfa_step_up_line(text: &str) -> Option<usize> {
    let line = literal_line(
        text,
        "SET attempts = attempts + 1 WHERE user_id = ? AND attempts < ?",
    )?;
    (!names(text.parse().ok()?, "STEP_UP_ATTEMPTS")).then_some(line)
}

/// Whether `stream` contains the identifier `name`.
fn names(stream: TokenStream, name: &str) -> bool {
    stream.into_iter().any(|tree| match tree {
        TokenTree::Ident(ident) => ident == name,
        TokenTree::Group(group) => names(group.stream(), name),
        _ => false,
    })
}

/// The line of the statement with which an earlier reset model of `package`
/// read the time of the last token before it issued another.
pub(super) fn reset_cooldown_read_first(package: &Path) -> Option<usize> {
    password_reset_line(&read_small(&package.join(PASSWORD_RESET))?)
}

pub(in super::super) fn password_reset_line(text: &str) -> Option<usize> {
    literal_line(text, "SELECT created_at FROM password_reset_tokens")
}

/// The line of the first literal of `text` that contains `sql`.
fn literal_line(text: &str, sql: &str) -> Option<usize> {
    fn find(stream: TokenStream, sql: &str) -> Option<usize> {
        stream.into_iter().find_map(|tree| match tree {
            TokenTree::Literal(literal) => literal
                .to_string()
                .contains(sql)
                .then(|| literal.span().start().line),
            TokenTree::Group(group) => find(group.stream(), sql),
            _ => None,
        })
    }
    find(text.parse().ok()?, sql)
}
