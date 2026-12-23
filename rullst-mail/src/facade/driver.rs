//! The driver the `Mail` facade builds from its settings, reused across
//! messages while those settings stay the same.
//!
//! Rebuilding the driver for every message discarded per-driver state such
//! as the native SES SDK client and HTTP connection pools. The facade still
//! reads its settings on every call, so a changed setting takes effect on the
//! next message.

use super::settings::MailSettings;
use crate::drivers::*;
use sha2::{Digest, Sha256};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex};

/// A built driver and the SHA-256 digest of the settings it was built from,
/// so the key holds no copy of a credential.
type CachedDriver = ([u8; 32], Arc<dyn MailDriver>);

/// The last driver built from the facade settings.
static CONFIGURED_DRIVER: Mutex<Option<CachedDriver>> = Mutex::new(None);

/// Every value one configured driver is built from. It is never formatted.
#[derive(Hash)]
pub(super) enum DriverSpec {
    Log,
    Memory,
    #[cfg(feature = "mail-smtp")]
    Smtp {
        host: String,
        port: u16,
        username: Option<String>,
        password: Option<String>,
        reuse: Option<SmtpReuse>,
    },
    #[cfg(not(feature = "mail-smtp"))]
    Smtp,
    Resend(String),
    SendPulse(String),
    Ses {
        region: String,
        endpoint: Option<String>,
        credentials: SesCredentials,
    },
}

#[derive(Hash)]
pub(super) enum SesCredentials {
    #[cfg(feature = "aws-ses")]
    Native {
        access_key_id: String,
        secret_access_key: String,
        session_token: Option<String>,
    },
    Proxy(String),
}

/// Feeds a derived `Hash` into SHA-256. Strings hash with a `0xff`
/// terminator and enums with their discriminant, so the encoding is
/// unambiguous.
struct DigestHasher(Sha256);

impl Hasher for DigestHasher {
    fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    fn finish(&self) -> u64 {
        0
    }
}

impl DriverSpec {
    /// Reads the settings of the selected driver, failing closed on invalid ones.
    pub(super) fn from_settings(settings: &MailSettings) -> Result<Self, MailError> {
        let driver_name = settings.driver_name()?;
        if let Some(error) = removed_driver_error(&driver_name) {
            return Err(error);
        }
        let value = |name: &str| settings.value(name);
        let required = |name: &str| -> Result<String, MailError> {
            let credential = settings.value(name)?.unwrap_or_default();
            require_credential(settings, &credential, name)?;
            Ok(credential)
        };
        Ok(match driver_name.as_str() {
            "log" => Self::Log,
            "memory" => Self::Memory,
            #[cfg(feature = "mail-smtp")]
            "smtp" => {
                let host = value("MAIL_HOST")?.unwrap_or_else(|| "127.0.0.1".to_string());
                require_credential(settings, &host, "MAIL_HOST")?;
                Self::Smtp {
                    host,
                    port: smtp_port(value("MAIL_PORT")?)?,
                    username: value("MAIL_USERNAME")?,
                    password: value("MAIL_PASSWORD")?,
                    reuse: smtp_reuse(settings)?,
                }
            }
            #[cfg(not(feature = "mail-smtp"))]
            "smtp" => Self::Smtp,
            "resend" => Self::Resend(required("RESEND_API_KEY")?),
            "sendpulse" => Self::SendPulse(required("SENDPULSE_API_KEY")?),
            "ses" | "aws_ses" => Self::Ses {
                region: value("AWS_REGION")?.unwrap_or_else(|| "us-east-1".to_string()),
                endpoint: value("AWS_SES_ENDPOINT")?,
                credentials: ses_credentials(settings)?,
            },
            other => {
                return Err(MailError::ConfigError(format!(
                    "Unknown mail driver: {}",
                    other
                )));
            }
        })
    }

    /// Builds the driver; constructors validate credentials and endpoints.
    #[cfg_attr(mutants, mutants::skip)]
    pub(super) fn build(self) -> Result<Box<dyn MailDriver>, MailError> {
        Ok(match self {
            Self::Log => Box::new(LogDriver),
            Self::Memory => Box::new(MemoryDriver::new()),
            #[cfg(feature = "mail-smtp")]
            Self::Smtp {
                host,
                port,
                username,
                password,
                reuse,
            } => {
                let driver = SmtpDriver::try_new(host, port, username, password)?;
                Box::new(match reuse {
                    Some(limits) => driver.with_connection_reuse(limits),
                    None => driver,
                })
            }
            #[cfg(not(feature = "mail-smtp"))]
            Self::Smtp => Box::new(SmtpDriver),
            Self::Resend(api_key) => Box::new(ResendDriver::try_new(api_key)?),
            Self::SendPulse(api_key) => Box::new(SendPulseDriver::try_new(api_key)?),
            Self::Ses {
                region,
                endpoint,
                credentials,
            } => {
                let mut driver = match credentials {
                    #[cfg(feature = "aws-ses")]
                    SesCredentials::Native {
                        access_key_id,
                        secret_access_key,
                        session_token,
                    } => AwsSesDriver::try_native(
                        region,
                        access_key_id,
                        secret_access_key,
                        session_token,
                    )?,
                    SesCredentials::Proxy(token) => AwsSesDriver::try_new(region, token)?,
                };
                if let Some(endpoint) = endpoint {
                    driver = driver.try_with_endpoint(endpoint)?;
                }
                Box::new(driver)
            }
        })
    }

    fn digest(&self) -> [u8; 32] {
        let mut hasher = DigestHasher(Sha256::new());
        self.hash(&mut hasher);
        hasher.0.finalize().into()
    }
}

/// `MAIL_DRIVER` values of the providers removed in v13, with their names.
const REMOVED_DRIVERS: [(&str, &str); 7] = [
    ("sendgrid", "SendGrid"),
    ("postmark", "Postmark"),
    ("mailjet", "Mailjet"),
    ("mailjet-sandbox", "Mailjet"),
    ("mailtrap", "Mailtrap"),
    ("mailtrap-sandbox", "Mailtrap"),
    ("azure-acs", "Azure Communication Services"),
];

/// A configuration error for a driver that v13 removed. It never falls back
/// to another driver: a worker fails the job instead of dropping its mail.
fn removed_driver_error(driver_name: &str) -> Option<MailError> {
    let name = driver_name.trim();
    let (value, provider) = REMOVED_DRIVERS
        .into_iter()
        .find(|(value, _)| value.eq_ignore_ascii_case(name))?;
    Some(MailError::ConfigError(format!(
        "mail driver `{value}` ({provider}) was removed in Rullst 13; set MAIL_DRIVER or \
         [mail] driver to resend, ses, sendpulse or smtp, or install your own transport with \
         Mail::set_driver. See \"Mail providers removed\" in the v13 migration guide: \
         https://rullst.github.io/Rullst/book/migration-v13.html#changes-from-the-published-1210-source"
    )))
}

/// Refuses an empty `setting` in staging and production.
///
/// An empty provider credential (or SMTP host) selects the offline mock,
/// which reports success for mail it never sends. That is a development
/// convenience; in staging or production it means a secret was not set, so
/// the facade fails closed. An explicit `mock_*` value is deliberate and
/// stays allowed in every environment.
fn require_credential(
    settings: &MailSettings,
    value: &str,
    setting: &str,
) -> Result<(), MailError> {
    if !value.trim().is_empty() {
        return Ok(());
    }
    let environment = settings.environment()?;
    if environment.requires_secure_defaults() {
        return Err(MailError::ConfigError(format!(
            "{setting} is empty or unset in the {environment} environment, so mail would be \
             captured by the offline mock instead of delivered; set it, or set a `mock_` value \
             to keep the offline mock on purpose"
        )));
    }
    Ok(())
}

/// Port 25 only when `MAIL_PORT` is absent or empty; a malformed or
/// out-of-range value fails closed.
#[cfg(feature = "mail-smtp")]
fn smtp_port(setting: Option<String>) -> Result<u16, MailError> {
    match setting {
        Some(port) if !port.trim().is_empty() => port
            .trim()
            .parse::<u16>()
            .ok()
            .filter(|port| *port != 0)
            .ok_or_else(|| {
                MailError::ConfigError("MAIL_PORT must be an integer from 1 to 65535".to_string())
            }),
        _ => Ok(25),
    }
}

/// The `MAIL_SMTP_*` reuse settings. The limits are validated even while reuse
/// is off, so a bad value does not wait for the switch to be noticed.
#[cfg(feature = "mail-smtp")]
fn smtp_reuse(settings: &MailSettings) -> Result<Option<SmtpReuse>, MailError> {
    let value = |name: &str| -> Result<Option<String>, MailError> {
        let value = settings.value(name)?;
        Ok(value
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty()))
    };
    let number = |name: &str, maximum: u32| -> Result<Option<u32>, MailError> {
        value(name)?
            .map(|text| {
                text.parse::<u32>()
                    .ok()
                    .filter(|number| (1..=maximum).contains(number))
                    .ok_or_else(|| {
                        MailError::ConfigError(format!(
                            "{name} must be an integer from 1 to {maximum}"
                        ))
                    })
            })
            .transpose()
    };
    let mut limits = SmtpReuse::new();
    if let Some(connections) = number("MAIL_SMTP_MAX_CONNECTIONS", 100)? {
        limits = limits.max_connections(connections)?;
    }
    if let Some(seconds) = number("MAIL_SMTP_IDLE_SECONDS", 600)? {
        limits = limits.idle_timeout(std::time::Duration::from_secs(seconds.into()))?;
    }
    if let Some(messages) = number("MAIL_SMTP_MESSAGES_PER_CONNECTION", 10_000)? {
        limits = limits.messages_per_connection(messages)?;
    }
    match value("MAIL_SMTP_REUSE_CONNECTIONS")?.as_deref() {
        None | Some("false") => Ok(None),
        Some("true") => Ok(Some(limits)),
        Some(_) => Err(MailError::ConfigError(
            "MAIL_SMTP_REUSE_CONNECTIONS must be true or false".to_string(),
        )),
    }
}

fn ses_credentials(settings: &MailSettings) -> Result<SesCredentials, MailError> {
    match (
        settings.value("AWS_ACCESS_KEY_ID")?,
        settings.value("AWS_SECRET_ACCESS_KEY")?,
    ) {
        #[cfg(feature = "aws-ses")]
        (Some(access_key_id), Some(secret_access_key)) => Ok(SesCredentials::Native {
            access_key_id,
            secret_access_key,
            session_token: settings.value("AWS_SESSION_TOKEN")?,
        }),
        #[cfg(not(feature = "aws-ses"))]
        (Some(_), Some(_)) => Err(MailError::ConfigError(
            "native AWS SES credentials require the `aws-ses` feature".to_string(),
        )),
        (None, None) => {
            let token = match settings.value("AWS_SES_TOKEN")? {
                Some(token) => token,
                None => settings.value("AWS_SES_BEARER_TOKEN")?.unwrap_or_default(),
            };
            require_credential(
                settings,
                &token,
                "AWS_SES_BEARER_TOKEN (or AWS_SES_TOKEN, or AWS_ACCESS_KEY_ID and \
                 AWS_SECRET_ACCESS_KEY for native SES)",
            )?;
            Ok(SesCredentials::Proxy(token))
        }
        _ => Err(MailError::ConfigError(
            "native AWS SES requires both AWS_ACCESS_KEY_ID and AWS_SECRET_ACCESS_KEY".to_string(),
        )),
    }
}

/// The warning for a staging or production SMTP driver without `MAIL_HOST`,
/// logged each time such a driver is built. A relay on the same host is a valid
/// deployment, so it is not refused, but a dropped `MAIL_HOST` line looks the
/// same and makes every send fail. An environment that cannot be resolved is
/// warned about too, not refused: a worker without `Server` sends without it.
fn assumed_host_warning(
    spec: &DriverSpec,
    settings: &MailSettings,
) -> Result<Option<String>, MailError> {
    if !matches!(spec, DriverSpec::Smtp { .. }) || settings.value("MAIL_HOST")?.is_some() {
        return Ok(None);
    }
    let place = match settings.environment() {
        Ok(environment) if environment.requires_secure_defaults() => {
            format!("in the {environment} environment")
        }
        Ok(_) => return Ok(None),
        Err(error) => format!("and without a valid environment ({error})"),
    };
    Ok(Some(format!(
        "MAIL_DRIVER=smtp without MAIL_HOST {place}: mail goes to a relay on 127.0.0.1. Set \
         MAIL_HOST to the SMTP server, or to 127.0.0.1 to keep the local relay without this \
         warning."
    )))
}

/// The facade's driver for `settings`: the previously built one while the
/// settings are unchanged, otherwise a new one that replaces it. A `memory`
/// driver is built per call, as before; it delivers into the process-wide
/// `MailTrap` store, which keeps every message until `MailTrap::clear()`. A
/// poisoned cache only disables reuse.
pub(super) fn configured_driver(settings: &MailSettings) -> Result<Arc<dyn MailDriver>, MailError> {
    let spec = DriverSpec::from_settings(settings)?;
    if matches!(spec, DriverSpec::Memory) {
        return spec.build().map(Arc::from);
    }
    let key = spec.digest();
    if let Ok(cached) = CONFIGURED_DRIVER.lock()
        && let Some((cached_key, driver)) = cached.as_ref()
        && *cached_key == key
    {
        return Ok(Arc::clone(driver));
    }
    if let Some(warning) = assumed_host_warning(&spec, settings)? {
        tracing::warn!("{warning}");
    }
    let driver: Arc<dyn MailDriver> = Arc::from(spec.build()?);
    if let Ok(mut cached) = CONFIGURED_DRIVER.lock() {
        *cached = Some((key, Arc::clone(&driver)));
    }
    Ok(driver)
}

/// Drops the reused driver, so the next facade call builds a fresh one.
pub(super) fn forget_configured_driver() {
    if let Ok(mut cached) = CONFIGURED_DRIVER.lock() {
        *cached = None;
    }
}

#[cfg(test)]
#[path = "driver_tests.rs"]
mod tests;
