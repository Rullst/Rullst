//! The calls of the second sign-in step that `cargo rullst make:mfa` puts in
//! the password sign-in and in the provider sign-in, and how a project that
//! already has a second factor is recognized.

use super::edits::insert_before;
use super::writes;
use std::error::Error;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// The second step in the password sign-in of `cargo rullst auth`.
const LOGIN_HOOK: [&str; 10] = [
    "// Two-step verification (cargo rullst make:mfa): an account with a",
    "// second factor gets a five-minute challenge at /login/mfa instead.",
    "match crate::controllers::mfa::second_step_at(user.id, user.session_epoch, \"/dashboard\").await {",
    "    Ok(Some(second_step)) => return second_step,",
    "    Ok(None) => {}",
    "    Err(error) => {",
    "        return auth::login_page(&token, Some(error.message()), None, nonce).into_response();",
    "    }",
    "}",
    "",
];

/// `login_submit` of `src/controllers/auth_controller.rs` with the second
/// step before its session; `None` when it is not recognized.
pub(crate) fn login_hook(source: &str) -> Result<Option<String>> {
    insert_before(
        source,
        "login_submit",
        // `match login_cookie(&user, &headers).await {` since the session
        // registry; `match login_cookie(&user) {` in earlier starters.
        "match login_cookie(&user",
        &["auth::login_page(&token", "nonce"],
        "mfa::second_step",
        &LOGIN_HOOK,
    )
}

/// The call of [`LOGIN_HOOK`] and of [`OAUTH_HOOK`] for `User` accounts: the
/// second step belongs to the session epoch of the row that passed the
/// first one.
const BY_EPOCH: &str = "mfa::second_step_at(user.id, user.session_epoch, ";
/// The call that a second factor of an earlier `make:mfa` offers, and the
/// one for the authentication contract, whose accounts have no epoch.
const BY_ID: &str = "mfa::second_step(user.id, ";

/// `login_submit` as `make:mfa` leaves it: wired by this CLI, and by an
/// earlier one.
pub(crate) fn wired_logins(source: &str) -> Result<Vec<String>> {
    Ok(login_hook(source)?.map_or_else(Vec::new, |wired| {
        vec![wired.replace(BY_EPOCH, BY_ID), wired]
    }))
}

/// The second step after a provider sign-in of `make:oauth`, which also
/// clears the provider's challenge cookie.
const OAUTH_HOOK: [&str; 21] = [
    "// Two-step verification (cargo rullst make:mfa): an account with a",
    "// second factor finishes signing in at /login/mfa.",
    "let next = return_to",
    "    .as_ref()",
    "    .map_or(DEFAULT_RETURN_PATH, ReturnPath::as_str);",
    "match crate::controllers::mfa::second_step_at(user.id, user.session_epoch, next).await {",
    "    Ok(Some(mut second_step)) => {",
    "        if let Ok(value) = challenge_cookie(provider_name).and_then(|cookie| {",
    "            HeaderValue::from_str(&cookie.clear())",
    "                .map_err(|_| ChallengeError::Invalid(\"cookie\"))",
    "        }) {",
    "            second_step.headers_mut().append(header::SET_COOKIE, value);",
    "        }",
    "        return second_step;",
    "    }",
    "    Ok(None) => {}",
    "    Err(error) => {",
    "        return refused(page, provider_name, StatusCode::FORBIDDEN, error.message());",
    "    }",
    "}",
    "",
];

/// `complete` of `src/controllers/oauth/mod.rs` with the second step before
/// its session; `None` when it is not recognized.
pub(super) fn oauth_hook(source: &str) -> Result<Option<String>> {
    // `User` rows carry a session epoch; the contract's accounts do not.
    let step = if source.contains("models::user::User") {
        SecondStep::ByEpoch
    } else {
        SecondStep::ById
    };
    let hook = oauth_hook_lines(step, "");
    let hook: Vec<&str> = hook.lines().collect();
    insert_before(
        source,
        "complete",
        // `session_cookie(&user, headers)` since the session registry.
        "let session = match session_cookie(&user",
        &[
            "return_to",
            "DEFAULT_RETURN_PATH",
            "refused(page, provider_name",
        ],
        "mfa::second_step",
        &hook,
    )
}

/// The second step as `make:oauth` writes it into a new shared flow, for a
/// project that already has it: `indent` precedes each line.
pub(crate) fn oauth_hook_lines(step: SecondStep, indent: &str) -> String {
    match step {
        SecondStep::Absent => String::new(),
        SecondStep::ById => indented(&OAUTH_HOOK, indent).replace(BY_EPOCH, BY_ID),
        SecondStep::ByEpoch => indented(&OAUTH_HOOK, indent),
    }
}

/// `lines` with `indent` before each one that is not empty.
pub(super) fn indented(lines: &[&str], indent: &str) -> String {
    lines
        .iter()
        .map(|line| {
            if line.is_empty() {
                "\n".to_owned()
            } else {
                format!("{indent}{line}\n")
            }
        })
        .collect()
}

/// The hook of `make:mfa` that a sign-in of the project can call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SecondStep {
    /// The project has no second factor.
    Absent,
    /// `second_step(id, target)`: a second factor made before 13.1.0-rc.2.
    ById,
    /// `second_step_at(id, epoch, target)`.
    ByEpoch,
}

/// The hook that the second factor of the project exports.
pub(crate) fn second_step_of(root: &Path) -> SecondStep {
    writes::read(&root.join("src/controllers/mfa.rs"))
        .map_or(SecondStep::Absent, |source| exported_hook(&source))
}

/// The hook the controller exports, alone or in a list.
pub(super) fn exported_hook(source: &str) -> SecondStep {
    let exports = |hook: &str| {
        source
            .lines()
            .filter_map(|line| line.trim().strip_prefix("pub use challenge::"))
            .flat_map(|names| {
                names.split(|character: char| !(character.is_alphanumeric() || character == '_'))
            })
            .any(|name| name == hook)
    };
    if exports("second_step_at") {
        SecondStep::ByEpoch
    } else if exports("second_step") {
        SecondStep::ById
    } else {
        SecondStep::Absent
    }
}
