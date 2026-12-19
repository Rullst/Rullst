//! [`NexusBuildError`], the typed failures of [`crate::nexus::Nexus::try_build`].

use std::fmt;

/// Errors returned while securely constructing a Nexus router.
#[non_exhaustive]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NexusBuildError {
    /// No access policy was selected. Nexus never mounts an open admin router.
    MissingAuthenticationPolicy,
    /// The Basic Auth username is empty or only contains whitespace.
    EmptyUsername,
    /// The Basic Auth username is padded, oversized, or contains control characters.
    InvalidUsername,
    /// Basic Auth usernames cannot contain the `:` credential separator.
    UsernameContainsSeparator,
    /// A public/example placeholder was supplied as the username.
    PlaceholderUsername,
    /// The configured password is shorter than the required minimum.
    WeakPassword { minimum: usize },
    /// A public/example placeholder was supplied as the password.
    PlaceholderPassword,
    /// A required Nexus credential was not provided by the process or `.env` file.
    MissingCredential { variable: &'static str },
    /// A required Nexus credential contains invalid Unicode.
    InvalidCredentialEncoding { variable: &'static str },
    /// A required Nexus credential is absent from the process environment and
    /// the project's `.env` file is unreadable or malformed. Added in v13.
    InvalidDotenv { variable: &'static str },
    /// Unauthenticated local access is never available in release builds.
    LocalAccessRequiresDebugBuild,
    /// Registered model metadata is ambiguous, oversized, or unsafe for dynamic CRUD.
    InvalidModelMetadata { reason: &'static str },
    /// The login page of [`NexusApplicationAuth::with_login_path`] is not a
    /// local path. Added in v13.
    ///
    /// [`NexusApplicationAuth::with_login_path`]: super::NexusApplicationAuth::with_login_path
    InvalidLoginPath,
    /// A stylesheet of [`Nexus::with_stylesheet`] is not a same-origin path,
    /// or more than eight were added. Added in 13.0.0-alpha.5.
    ///
    /// [`Nexus::with_stylesheet`]: crate::nexus::Nexus::with_stylesheet
    InvalidStylesheet,
    /// Unauthenticated local access is unavailable in a debug build whose
    /// environment, resolved as `Server` resolves it (process variables,
    /// `.env`, `[app] env`), is staging, production or invalid, or whose
    /// `.env` or `Rullst.toml` cannot be read when the resolution needs it.
    /// Added in 13.1.0; earlier releases returned
    /// [`Self::LocalAccessRequiresDebugBuild`] for this case too.
    LocalAccessRequiresDevelopmentEnvironment,
    /// A webhook outbox registered with `Nexus::with_webhook_outbox` or
    /// `Nexus::with_tenant_webhook_outbox` has an invalid or duplicate name or
    /// an invalid tenant identifier, or more than 16 outboxes were
    /// registered. Added in 13.1.0.
    InvalidWebhookOutbox,
}

impl fmt::Display for NexusBuildError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingAuthenticationPolicy => formatter.write_str(
                "Nexus requires an explicit authentication policy before it can be mounted",
            ),
            Self::EmptyUsername => {
                formatter.write_str("Nexus Basic Auth requires a non-empty username")
            }
            Self::InvalidUsername => formatter.write_str(
                "Nexus Basic Auth usernames must not have surrounding whitespace, must contain at most 255 bytes, and must not contain control characters",
            ),
            Self::UsernameContainsSeparator => formatter.write_str(
                "Nexus Basic Auth usernames cannot contain the ':' credential separator",
            ),
            Self::PlaceholderUsername => formatter.write_str(
                "Nexus Basic Auth rejected a public placeholder username; configure a real value",
            ),
            Self::WeakPassword { minimum } => write!(
                formatter,
                "Nexus Basic Auth passwords must contain at least {minimum} characters"
            ),
            Self::PlaceholderPassword => formatter.write_str(
                "Nexus Basic Auth rejected a public placeholder password; configure a unique secret",
            ),
            Self::MissingCredential { variable } => write!(
                formatter,
                "Nexus requires the {variable} environment variable; no default credential is used"
            ),
            Self::InvalidCredentialEncoding { variable } => write!(
                formatter,
                "Nexus requires {variable} to contain valid Unicode"
            ),
            Self::InvalidDotenv { variable } => write!(
                formatter,
                "Nexus could not read {variable}: the project .env file is unreadable or malformed"
            ),
            Self::LocalAccessRequiresDebugBuild => formatter.write_str(
                "Nexus loopback-only access is refused in a release build: it runs only in a debug build whose environment is development or test; configure an authenticated policy for release builds and shared environments",
            ),
            Self::InvalidModelMetadata { reason } => {
                write!(formatter, "Nexus rejected registered model metadata: {reason}")
            }
            Self::InvalidLoginPath => formatter.write_str(
                "the Nexus login path must be a local path starting with a single '/', of at most 512 visible ASCII characters without '\\'",
            ),
            Self::InvalidStylesheet => formatter.write_str(
                "a Nexus stylesheet must be a same-origin path starting with a single '/', of at most 512 visible ASCII characters without quotes, '<', '>', '`' or '\\', and at most 8 may be added",
            ),
            Self::LocalAccessRequiresDevelopmentEnvironment => formatter.write_str(
                "Nexus loopback-only access is refused: the environment (RULLST_ENV, APP_ENV, .env or [app] env in Rullst.toml) is staging, production or invalid, or a file it is read from is unreadable; it runs only in development or test, so configure an authenticated policy for shared environments",
            ),
            Self::InvalidWebhookOutbox => formatter.write_str(
                "a Nexus webhook outbox name must be 1 to 64 lowercase ASCII letters, digits, '-' or '_', starting with a letter or digit, unique across registered outboxes; a tenant ID given with `with_tenant_webhook_outbox` must be 1 to 128 ASCII letters, digits, '-', '_', '.' or ':', not only dots; and at most 16 outboxes may be registered",
            ),
        }
    }
}

impl std::error::Error for NexusBuildError {}
