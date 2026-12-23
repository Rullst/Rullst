//! Project settings with the `Server` precedence, for first-party crates.
//!
//! A setting comes from the process environment first and then from the
//! project's `.env`, which never overrides the environment, as `Server`
//! resolves `DATABASE_URL`, `PORT` and the runtime environment. These are
//! hidden support APIs for first-party crates such as `rullst-mail`, not a
//! stable extension point; application code uses the public
//! [`crate::config::project_setting`].

use super::ServerError;
use super::builder::read_optional_environment_variable;
use super::database_url::load_dotenv_file;
use crate::config::{ConfigError, Environment};
use std::collections::HashMap;
use std::path::Path;

/// The `.env` values of one project directory, read without changing the
/// process environment. `Debug` never shows them.
// Used by `rullst-mail`.
#[doc(hidden)]
#[derive(Clone, Default)]
pub struct ProjectSettings {
    dotenv: HashMap<String, String>,
}

impl std::fmt::Debug for ProjectSettings {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ProjectSettings")
            .field("dotenv_entries", &self.dotenv.len())
            .finish()
    }
}

impl ProjectSettings {
    /// Reads `project_dir/.env`; a missing file yields no values. Errors name
    /// at most the failing entry number, never file content.
    pub async fn load(project_dir: &Path) -> Result<Self, ServerError> {
        Ok(Self {
            dotenv: load_dotenv_file(&project_dir.join(".env")).await?,
        })
    }

    /// Returns `name` from the process environment, else from `.env`.
    pub fn get(&self, name: &str) -> Result<Option<String>, ServerError> {
        Ok(read_optional_environment_variable(name)?.or_else(|| self.dotenv.get(name).cloned()))
    }

    /// Resolves the runtime environment exactly as `Server` does: the process
    /// `RULLST_ENV`, then the process `APP_ENV`, then `RULLST_ENV` or `APP_ENV`
    /// from `.env`, then `configured` (`[app].env` from `Rullst.toml`).
    pub fn environment(&self, configured: Option<&str>) -> Result<Environment, ServerError> {
        resolve_environment(&self.dotenv, configured)
    }
}

/// Reads one setting for the project in the working directory: the process
/// environment first, then `./.env`, which is read only when needed.
// Used by `rullst-mail`.
#[doc(hidden)]
pub async fn read_project_setting(name: &str) -> Result<Option<String>, ServerError> {
    if let Some(value) = read_optional_environment_variable(name)? {
        return Ok(Some(value));
    }
    ProjectSettings::load(Path::new(".")).await?.get(name)
}

struct EnvironmentSources<'a> {
    rullst_env: Option<String>,
    app_env: Option<String>,
    fallback: Option<&'a str>,
}

fn environment_sources<'a>(
    dotenv: &'a HashMap<String, String>,
    configured: Option<&'a str>,
) -> Result<EnvironmentSources<'a>, ServerError> {
    let rullst_env = read_optional_environment_variable("RULLST_ENV")?;
    let app_env = read_optional_environment_variable("APP_ENV")?;
    let fallback = dotenv
        .get("RULLST_ENV")
        .or_else(|| dotenv.get("APP_ENV"))
        .map(String::as_str)
        .or(configured);
    Ok(EnvironmentSources {
        rullst_env,
        app_env,
        fallback,
    })
}

fn resolve_environment_values(
    rullst_env: Option<&str>,
    app_env: Option<&str>,
    fallback: Option<&str>,
) -> Result<Environment, ServerError> {
    Environment::resolve(rullst_env, app_env, fallback).map_err(|error| {
        ServerError::Configuration(match error {
            ConfigError::InvalidEnvironment(_) => {
                "RULLST_ENV, APP_ENV or [app].env is not a valid Rullst environment".to_string()
            }
            other => other.to_string(),
        })
    })
}

/// The `Server` environment precedence over an already loaded `.env`. An
/// invalid name is reported without echoing it, since it may come from `.env`.
pub(super) fn resolve_environment(
    dotenv: &HashMap<String, String>,
    configured: Option<&str>,
) -> Result<Environment, ServerError> {
    let sources = environment_sources(dotenv, configured)?;
    resolve_environment_values(
        sources.rullst_env.as_deref(),
        sources.app_env.as_deref(),
        sources.fallback,
    )
}

/// Resolves the runtime environment for `Server` start-up, refusing an unset
/// environment in release builds when `[app] behavior` opts into 13.1 defaults.
pub(super) fn resolve_environment_for_startup(
    dotenv: &HashMap<String, String>,
    configured: Option<&str>,
    behavior: crate::config::BehaviorVersion,
    debug_build: bool,
) -> Result<Environment, ServerError> {
    let sources = environment_sources(dotenv, configured)?;
    let has_explicit =
        sources.rullst_env.is_some() || sources.app_env.is_some() || sources.fallback.is_some();
    if !debug_build && behavior.requires_explicit_env_in_release() && !has_explicit {
        return Err(ServerError::Configuration(
            "release build requires RULLST_ENV (or APP_ENV / [app].env) when [app] behavior = \"13.1\"; set RULLST_ENV=production (or staging, development, or test)"
                .to_string(),
        ));
    }
    resolve_environment_values(
        sources.rullst_env.as_deref(),
        sources.app_env.as_deref(),
        sources.fallback,
    )
}

/// Which setting [`resolve_environment`] took the environment from. Only the
/// setting is named, never its value.
fn environment_source(
    process: impl Fn(&str) -> bool,
    dotenv: &HashMap<String, String>,
    configured: Option<&str>,
) -> &'static str {
    if process("RULLST_ENV") {
        "RULLST_ENV in the process environment"
    } else if process("APP_ENV") {
        "APP_ENV in the process environment"
    } else if dotenv.contains_key("RULLST_ENV") {
        "RULLST_ENV in .env"
    } else if dotenv.contains_key("APP_ENV") {
        "APP_ENV in .env"
    } else if configured.is_some() {
        "[app] env in Rullst.toml"
    } else {
        "the default: RULLST_ENV, APP_ENV and [app] env are not set"
    }
}

/// The start-up line that names the resolved environment and its source.
pub(super) fn environment_notice(
    environment: Environment,
    dotenv: &HashMap<String, String>,
    configured: Option<&str>,
) -> String {
    let source = environment_source(|name| std::env::var_os(name).is_some(), dotenv, configured);
    format!("Rullst environment: {environment} (from {source})")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    /// Restores the listed process variables when dropped.
    struct VariableGuard(Vec<(&'static str, Option<std::ffi::OsString>)>);

    impl VariableGuard {
        fn clear(keys: &[&'static str]) -> Self {
            let saved = keys
                .iter()
                .map(|key| (*key, std::env::var_os(key)))
                .collect();
            for key in keys {
                unsafe { std::env::remove_var(key) };
            }
            Self(saved)
        }

        fn set(&self, key: &'static str, value: &str) {
            unsafe { std::env::set_var(key, value) };
        }

        fn remove(&self, key: &'static str) {
            unsafe { std::env::remove_var(key) };
        }
    }

    impl Drop for VariableGuard {
        fn drop(&mut self) {
            for (key, value) in &self.0 {
                unsafe {
                    match value {
                        Some(value) => std::env::set_var(key, value),
                        None => std::env::remove_var(key),
                    }
                }
            }
        }
    }

    /// The named source is the one resolution uses, for every combination.
    #[test]
    fn the_notice_names_the_setting_that_decided() {
        let names = ["test", "staging", "production", "test", "staging"];
        for present in 0_u8..32 {
            let set = |index: usize| (present & (1 << index) != 0).then_some(names[index]);
            let mut dotenv = HashMap::new();
            for (index, key) in [(2, "RULLST_ENV"), (3, "APP_ENV")] {
                if let Some(value) = set(index) {
                    dotenv.insert(key.to_string(), value.to_string());
                }
            }
            let configured = set(4);
            let source = environment_source(
                |name| match name {
                    "RULLST_ENV" => set(0).is_some(),
                    _ => set(1).is_some(),
                },
                &dotenv,
                configured,
            );
            let fallback = dotenv
                .get("RULLST_ENV")
                .or_else(|| dotenv.get("APP_ENV"))
                .map(String::as_str)
                .or(configured);
            let resolved = resolve_environment_values(set(0), set(1), fallback).unwrap();
            let (expected, value) = [
                "RULLST_ENV in the process environment",
                "APP_ENV in the process environment",
                "RULLST_ENV in .env",
                "APP_ENV in .env",
                "[app] env in Rullst.toml",
            ]
            .into_iter()
            .zip(names)
            .enumerate()
            .find(|(index, _)| set(*index).is_some())
            .map_or(
                (
                    "the default: RULLST_ENV, APP_ENV and [app] env are not set",
                    "development",
                ),
                |(_, found)| found,
            );
            assert_eq!(source, expected, "{present:05b}");
            assert_eq!(resolved.to_string(), value, "{present:05b}");
        }
    }

    #[tokio::test]
    async fn the_notice_reads_the_process_environment_and_never_echoes_a_value() {
        let _lock = crate::server::TEST_ENV_LOCK.lock().await;
        let variables = VariableGuard::clear(&["RULLST_ENV", "APP_ENV"]);
        let dotenv = HashMap::from([("APP_ENV".to_string(), "PROD".to_string())]);
        assert_eq!(
            environment_notice(Environment::Production, &dotenv, None),
            "Rullst environment: production (from APP_ENV in .env)"
        );
        variables.set("RULLST_ENV", "stage");
        assert_eq!(
            environment_notice(Environment::Staging, &dotenv, None),
            "Rullst environment: staging (from RULLST_ENV in the process environment)"
        );
    }

    fn project(dotenv: &str) -> tempfile::TempDir {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join(".env"), dotenv).unwrap();
        directory
    }

    #[tokio::test]
    async fn dotenv_values_fill_in_but_never_override_the_process_environment() {
        let _lock = crate::server::TEST_ENV_LOCK.lock().await;
        let variables =
            VariableGuard::clear(&["RULLST_PROJECT_SETTING_A", "RULLST_PROJECT_SETTING_B"]);
        let directory = project(
            "RULLST_PROJECT_SETTING_A=from-dotenv\nRULLST_PROJECT_SETTING_B=\"quoted value\"\n",
        );
        let settings = ProjectSettings::load(directory.path()).await.unwrap();

        assert_eq!(
            settings.get("RULLST_PROJECT_SETTING_A").unwrap().as_deref(),
            Some("from-dotenv")
        );
        assert_eq!(
            settings.get("RULLST_PROJECT_SETTING_B").unwrap().as_deref(),
            Some("quoted value")
        );
        assert_eq!(
            settings.get("RULLST_PROJECT_SETTING_MISSING").unwrap(),
            None
        );
        variables.set("RULLST_PROJECT_SETTING_A", "from-process");
        assert_eq!(
            settings.get("RULLST_PROJECT_SETTING_A").unwrap().as_deref(),
            Some("from-process")
        );
        let debug = format!("{settings:?}");
        assert!(!debug.contains("from-dotenv") && !debug.contains("quoted value"));
        assert_eq!(debug, "ProjectSettings { dotenv_entries: 2 }");

        let missing = tempfile::tempdir().unwrap();
        let empty = ProjectSettings::load(missing.path()).await.unwrap();
        assert_eq!(empty.get("RULLST_PROJECT_SETTING_B").unwrap(), None);

        // The working-directory helper prefers the process environment and
        // never needs `.env` for a variable that is set.
        assert_eq!(
            read_project_setting("RULLST_PROJECT_SETTING_A")
                .await
                .unwrap()
                .as_deref(),
            Some("from-process")
        );
    }

    #[tokio::test]
    async fn malformed_dotenv_fails_without_echoing_its_content() {
        let directory = project("SAFE=1\nSECRET_MARKER_KEY='unterminated-secret-marker\n");
        let error = ProjectSettings::load(directory.path()).await.unwrap_err();
        let message = error.to_string();
        assert!(message.contains(".env"));
        assert!(!message.contains("SECRET_MARKER"));
        assert!(!message.contains("secret-marker"));
    }

    #[tokio::test]
    async fn environment_follows_the_server_precedence_without_echoing_values() {
        let _lock = crate::server::TEST_ENV_LOCK.lock().await;
        let variables = VariableGuard::clear(&["RULLST_ENV", "APP_ENV"]);
        let directory = project("APP_ENV=production\n");
        let settings = ProjectSettings::load(directory.path()).await.unwrap();

        assert_eq!(
            settings.environment(Some("test")).unwrap(),
            Environment::Production
        );
        assert_eq!(
            ProjectSettings::default()
                .environment(Some("test"))
                .unwrap(),
            Environment::Test
        );
        assert_eq!(
            ProjectSettings::default().environment(None).unwrap(),
            Environment::Development
        );
        variables.set("APP_ENV", "staging");
        assert_eq!(settings.environment(None).unwrap(), Environment::Staging);
        variables.set("RULLST_ENV", "development");
        assert_eq!(
            settings.environment(None).unwrap(),
            Environment::Development
        );

        variables.remove("RULLST_ENV");
        variables.remove("APP_ENV");
        let invalid = project("RULLST_ENV=private-marker\n");
        let invalid = ProjectSettings::load(invalid.path()).await.unwrap();
        let error = invalid.environment(None).unwrap_err().to_string();
        assert!(error.contains("not a valid Rullst environment"));
        assert!(!error.contains("private-marker"));
    }

    #[tokio::test]
    async fn behavior_13_1_requires_an_explicit_environment_only_in_release_builds() {
        use crate::config::BehaviorVersion;

        let _lock = crate::server::TEST_ENV_LOCK.lock().await;
        let variables = VariableGuard::clear(&["RULLST_ENV", "APP_ENV"]);
        let empty = HashMap::new();

        // In release builds (`debug_build = false`), `13.1` refuses an unset environment.
        let error = resolve_environment_for_startup(&empty, None, BehaviorVersion::V13_1, false)
            .unwrap_err()
            .to_string();
        assert!(error.contains("RULLST_ENV"));
        assert!(error.contains("13.1"));

        // `13.0` and debug builds still fall back to Development.
        assert_eq!(
            resolve_environment_for_startup(&empty, None, BehaviorVersion::V13_0, false).unwrap(),
            Environment::Development
        );
        assert_eq!(
            resolve_environment_for_startup(&empty, None, BehaviorVersion::V13_1, true).unwrap(),
            Environment::Development
        );

        // Any explicit source satisfies `13.1` in release builds.
        assert_eq!(
            resolve_environment_for_startup(&empty, Some("staging"), BehaviorVersion::V13_1, false)
                .unwrap(),
            Environment::Staging
        );
        let dotenv_app = HashMap::from([("APP_ENV".to_string(), "test".to_string())]);
        assert_eq!(
            resolve_environment_for_startup(&dotenv_app, None, BehaviorVersion::V13_1, false)
                .unwrap(),
            Environment::Test
        );
        let dotenv_rullst = HashMap::from([("RULLST_ENV".to_string(), "production".to_string())]);
        assert_eq!(
            resolve_environment_for_startup(&dotenv_rullst, None, BehaviorVersion::V13_1, false)
                .unwrap(),
            Environment::Production
        );
        variables.set("APP_ENV", "staging");
        assert_eq!(
            resolve_environment_for_startup(&empty, None, BehaviorVersion::V13_1, false).unwrap(),
            Environment::Staging
        );
        variables.remove("APP_ENV");
        variables.set("RULLST_ENV", "production");
        assert_eq!(
            resolve_environment_for_startup(&empty, None, BehaviorVersion::V13_1, false).unwrap(),
            Environment::Production
        );
    }
}
