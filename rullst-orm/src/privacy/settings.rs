//! Field-encryption settings: the process environment first, then `./.env`.
//!
//! This is the precedence of `rullst::config::project_setting` and the
//! server's own settings. `.env` never overrides the process environment and
//! is never loaded into it; it is read only when the process lacks the name.
//! The parsed file is cached per thread and checked on every lookup (see
//! `dotenv_cache`), so an edited or deleted `.env` takes effect on the next
//! call, as it did when the file was read every time.

use super::PrivacyError;
use std::path::Path;

mod dotenv_cache;

/// Reads `name` for the application in the current working directory.
pub(super) fn setting(name: &str) -> Result<Option<String>, PrivacyError> {
    setting_in(Path::new("."), name)
}

pub(super) fn setting_in(project_dir: &Path, name: &str) -> Result<Option<String>, PrivacyError> {
    match std::env::var(name) {
        Ok(value) => return Ok(Some(value)),
        Err(std::env::VarError::NotPresent) => {}
        // The value itself is never formatted: it may be a key.
        Err(std::env::VarError::NotUnicode(_)) => {
            return Err(PrivacyError::EnvError(format!(
                "{name} is not valid Unicode"
            )));
        }
    }
    dotenv_cache::value(&project_dir.join(".env"), name)
}

/// `name`, or an error naming where it was looked up.
pub(super) fn required_setting(name: &str) -> Result<String, PrivacyError> {
    setting(name)?.ok_or_else(|| {
        PrivacyError::EnvError(format!(
            "{name} is set neither in the process environment nor in ./.env"
        ))
    })
}

#[cfg(test)]
mod tests;
