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
//! Each file is recognized by its SQL, also when it is wrapped over lines;
//! the one of 13.1.0-rc.2 also by the limit it binds. Comments, doc comments
//! included, never count.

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

/// The line of a statement of the second sign-in step of 13.1.0-rc.2 in
/// `package` that a later CLI corrected: the count of a step-up code without
/// its own limit, the new sign-in that does not write the expiry, or the
/// attempt given back to whatever challenge the account has by then.
pub(super) fn mfa_step_up_without_share(package: &Path) -> Option<usize> {
    mfa_step_up_line(&read_small(&package.join(MFA_CHALLENGE))?)
}

pub(in super::super) fn mfa_step_up_line(text: &str) -> Option<usize> {
    let count = "SET attempts = attempts + 1 WHERE user_id = ? AND attempts < ?";
    let sign_in = "session_epoch = ? WHERE user_id = ? AND attempts < ?";
    // With the end of the literal: the corrected one goes on.
    let refund = "SET attempts = attempts - 1 WHERE user_id = ? AND attempts > 0\"";
    literal_line(text, count)
        .filter(|_| {
            text.parse()
                .is_ok_and(|code| !binds(code, "STEP_UP_ATTEMPTS"))
        })
        .or_else(|| literal_line(text, sign_in))
        .or_else(|| literal_line(text, refund))
}

/// Whether `stream` calls `bind(name)`.
fn binds(stream: TokenStream, name: &str) -> bool {
    let mut after_bind = false;
    stream.into_iter().any(|tree| {
        let argument = std::mem::replace(
            &mut after_bind,
            matches!(&tree, TokenTree::Ident(ident) if ident == "bind"),
        );
        match tree {
            TokenTree::Group(group) => {
                argument && group.stream().to_string() == name || binds(group.stream(), name)
            }
            _ => false,
        }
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

/// The line of the first string literal of `text` that contains `sql`, its
/// line breaks and indentation read as one space. A doc comment is no
/// statement, although the parser reads it as `#[doc = "..."]`.
fn literal_line(text: &str, sql: &str) -> Option<usize> {
    fn find(stream: TokenStream, sql: &str) -> Option<usize> {
        let documents = matches!(
            stream.clone().into_iter().next(),
            Some(TokenTree::Ident(ident)) if ident == "doc"
        );
        if documents {
            return None;
        }
        stream.into_iter().find_map(|tree| match tree {
            TokenTree::Literal(literal) => one_line(&literal.to_string())
                .contains(sql)
                .then(|| literal.span().start().line),
            TokenTree::Group(group) => find(group.stream(), sql),
            _ => None,
        })
    }
    find(text.parse().ok()?, sql)
}

/// `literal` without its line breaks, also those written after a `\`.
fn one_line(literal: &str) -> String {
    let joined = literal.replace("\\\r\n", " ").replace("\\\n", " ");
    joined.split_whitespace().collect::<Vec<_>>().join(" ")
}
