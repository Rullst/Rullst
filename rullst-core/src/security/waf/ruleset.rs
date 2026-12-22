//! Which WAF rules apply: the ones 13.0.0 shipped, or those plus the rules
//! added in 13.1.0, selected by `[app] behavior`.

use crate::config::BehaviorVersion;
use axum::extract::Request;

/// The signatures and decoding passes the WAF applies to a request.
///
/// [`Ruleset::V13_1`] only adds to [`Ruleset::V13_0`]: every check of
/// [`Ruleset::V13_0`] runs in both. Those are the checks of 13.0.0, except
/// that since 13.1.0 `javascript:` inside a sentence and `sleep(` before a
/// Rust `Duration` pass under either (the `context` module).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ruleset {
    /// The signatures and the single percent-decoding pass of 13.0.0.
    V13_0,
    /// 13.0.0's rules and the additions of 13.1.0: `<svg`, event-handler
    /// attributes with spaces before `=`, numeric HTML character references,
    /// a second percent-decoding pass, the content of MySQL executable
    /// comments, and the delay and `javascript:` spellings of the
    /// `additions` module.
    V13_1,
}

impl Ruleset {
    /// The rules of an application on `behavior`.
    pub(crate) const fn of(behavior: BehaviorVersion) -> Self {
        match behavior {
            BehaviorVersion::V13_0 => Self::V13_0,
            BehaviorVersion::V13_1 => Self::V13_1,
        }
    }

    /// Whether `byte` is whitespace: databases separate words with a vertical
    /// tab too, which 13.0.0 did not read as one.
    pub(super) const fn is_space(self, byte: u8) -> bool {
        byte.is_ascii_whitespace() || (byte == b'\x0b' && self.adds_13_1())
    }

    /// Whether the rules added in 13.1.0 apply.
    pub(super) const fn adds_13_1(self) -> bool {
        matches!(self, Self::V13_1)
    }

    /// The rules for a request that no [`crate::Server`] baseline chose them
    /// for: its [`BehaviorVersion`] extension, else the process-global
    /// `[app] behavior`, as [`super::security_config`] finds the
    /// configuration.
    pub(crate) fn of_request(req: &Request) -> Self {
        Self::of(
            req.extensions()
                .get::<BehaviorVersion>()
                .copied()
                .unwrap_or_else(|| crate::config::RullstConfig::global().app.behavior),
        )
    }
}
