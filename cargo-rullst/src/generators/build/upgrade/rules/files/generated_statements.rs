//! `V13-MFA-ATTEMPT-LIMIT` and `V13-PASSWORD-RESET-COOLDOWN`: files the CLI
//! generated before 13.1.0 that read a row and then wrote what they decided
//! from it, so parallel requests of one account could pass a limit.
//!
//! - The second sign-in step of `make:mfa`
//!   (`src/controllers/mfa/challenge.rs`).
//! - The password-reset model of `cargo rullst auth` and the SaaS starter
//!   (`src/models/password_reset.rs`).
//!
//! Each file is recognized by the SQL of that read, which the 13.1 CLI no
//! longer writes. Only string literals count, not comments.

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
