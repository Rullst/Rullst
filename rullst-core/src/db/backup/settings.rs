use super::{SqliteBackupConfig, SqliteBackupError, SqliteBackupManager};
use crate::config::{ConfigError, Environment, project_environment_in, project_setting_in};
use crate::storage::Storage;
#[cfg(feature = "storage-s3")]
use crate::storage::cloud::{CloudCredentials, CloudStorageConfig};
use std::path::{Path, PathBuf};

/// Extracts the filesystem path from a SQLite `DATABASE_URL`.
///
/// Rejects non-SQLite URLs and in-memory databases (`:memory:` or `mode=memory`).
pub fn sqlite_path_from_url(database_url: &str) -> Result<PathBuf, SqliteBackupError> {
    let trimmed = database_url.trim();
    if trimmed.is_empty() {
        return Err(SqliteBackupError::InvalidConfiguration(
            "DATABASE_URL is empty".to_string(),
        ));
    }
    let Some(scheme_sep) = trimmed.find(':') else {
        return Err(SqliteBackupError::UnsupportedDriver(
            "unknown (expected sqlite: URL)".to_string(),
        ));
    };
    let scheme = &trimmed[..scheme_sep];
    if !scheme.eq_ignore_ascii_case("sqlite") {
        return Err(SqliteBackupError::UnsupportedDriver(scheme.to_string()));
    }

    let rest = trimmed[scheme_sep + 1..]
        .trim_start_matches("//")
        .trim_start_matches("file:");
    let (raw_path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let is_memory = raw_path == ":memory:"
        || query.split('&').any(|pair| {
            pair.split_once('=').is_some_and(|(k, v)| {
                k.eq_ignore_ascii_case("mode") && v.eq_ignore_ascii_case("memory")
            })
        });
    if raw_path.is_empty() || is_memory {
        return Err(SqliteBackupError::UnsupportedDriver(
            "sqlite-in-memory".to_string(),
        ));
    }

    let decoded = percent_decode(raw_path)?;
    Ok(PathBuf::from(decoded))
}

fn percent_decode(raw: &str) -> Result<String, SqliteBackupError> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while let Some(&byte) = bytes.get(i) {
        if byte == b'%' {
            let Some(hex_bytes) = bytes.get(i + 1..i + 3) else {
                return Err(SqliteBackupError::InvalidConfiguration(
                    "invalid percent-encoding in SQLite URL".to_string(),
                ));
            };
            let hex = std::str::from_utf8(hex_bytes).map_err(|_| {
                SqliteBackupError::InvalidConfiguration("invalid SQLite URL bytes".to_string())
            })?;
            let val = u8::from_str_radix(hex, 16).map_err(|_| {
                SqliteBackupError::InvalidConfiguration(
                    "invalid hexadecimal escape in SQLite URL".to_string(),
                )
            })?;
            out.push(val);
            i += 3;
        } else {
            out.push(byte);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| {
        SqliteBackupError::InvalidConfiguration("SQLite URL path is not valid UTF-8".to_string())
    })
}

pub(super) fn from_project_dir(
    project_dir: &Path,
) -> Result<SqliteBackupManager, SqliteBackupError> {
    let env = project_environment_in(project_dir)
        .map_err(|error| SqliteBackupError::InvalidConfiguration(error.to_string()))?;
    manager_from_settings(env, |name| project_setting_in(project_dir, name))
}

pub(crate) fn manager_from_settings(
    env: Environment,
    get: impl Fn(&str) -> Result<Option<String>, ConfigError>,
) -> Result<SqliteBackupManager, SqliteBackupError> {
    let setting = |name: &str| -> Result<Option<String>, SqliteBackupError> {
        get(name)
            .map(|opt| opt.map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
            .map_err(|error| SqliteBackupError::InvalidConfiguration(error.to_string()))
    };

    let secure = env.requires_secure_defaults();
    let driver = match setting("RULLST_BACKUP_DRIVER")? {
        Some(driver) => driver.to_ascii_lowercase(),
        None if secure => {
            return Err(SqliteBackupError::InvalidConfiguration(
                "RULLST_BACKUP_DRIVER must be set in staging and production (for example `local`, `s3`, `r2`, or `bunny`)"
                    .to_string(),
            ));
        }
        None => "local".to_string(),
    };

    let mut config = SqliteBackupConfig::new();
    if let Some(prefix) = setting("RULLST_BACKUP_PREFIX")? {
        config = config.with_prefix(prefix);
    }
    if let Some(max_mb_raw) = setting("RULLST_BACKUP_MAX_MIB")? {
        let max_mb: usize = max_mb_raw.parse().map_err(|_| {
            SqliteBackupError::InvalidConfiguration(
                "RULLST_BACKUP_MAX_MIB must be a positive integer".to_string(),
            )
        })?;
        let max_bytes = max_mb.checked_mul(1024 * 1024).ok_or_else(|| {
            SqliteBackupError::InvalidConfiguration("RULLST_BACKUP_MAX_MIB overflows".to_string())
        })?;
        config = config.with_max_backup_bytes(max_bytes);
    }
    if let Some(retention_raw) = setting("RULLST_BACKUP_RETENTION")? {
        let count: usize = retention_raw.parse().map_err(|_| {
            SqliteBackupError::InvalidConfiguration(
                "RULLST_BACKUP_RETENTION must be a positive integer".to_string(),
            )
        })?;
        config = config.with_retention_count(Some(count));
    }

    // The cloud destination's limits come from this configuration.
    config.validate()?;
    let storage = match driver.as_str() {
        "local" => {
            let dir = match setting("RULLST_BACKUP_LOCAL_DIR")? {
                Some(dir) => dir,
                None if secure => {
                    return Err(SqliteBackupError::InvalidConfiguration(
                        "RULLST_BACKUP_LOCAL_DIR must be configured in staging and production"
                            .to_string(),
                    ));
                }
                None => "storage/backups".to_string(),
            };
            Storage::local(dir)
        }
        "s3" | "r2" | "bunny" => cloud_storage_from_settings(&driver, env, &config, &setting)?,
        other => {
            return Err(SqliteBackupError::InvalidConfiguration(format!(
                "unsupported RULLST_BACKUP_DRIVER `{other}` (expected `local`, `s3`, `r2`, or `bunny`)"
            )));
        }
    };

    SqliteBackupManager::new(storage, config)
}

/// Deadline of one request to a cloud backup destination built from settings:
/// at least 120 seconds, and one second per MiB of the backup limit, so a
/// snapshot of the full size still uploads at 1 MiB/s (8 Mbit/s).
#[cfg(feature = "storage-s3")]
pub(super) fn cloud_deadline(max_backup_bytes: usize) -> std::time::Duration {
    let mib = u64::try_from(max_backup_bytes.div_ceil(1024 * 1024)).unwrap_or(u64::MAX);
    std::time::Duration::from_secs(mib.max(120))
}

#[cfg(feature = "storage-s3")]
fn cloud_storage_from_settings(
    driver: &str,
    env: Environment,
    config: &SqliteBackupConfig,
    setting: &impl Fn(&str) -> Result<Option<String>, SqliteBackupError>,
) -> Result<Storage, SqliteBackupError> {
    // A missing credential selects the in-process offline mock only outside
    // staging and production (AGENTS.md section 3.5).
    let require_or_dev = |name: &str| -> Result<String, SqliteBackupError> {
        match setting(name)? {
            Some(val) => Ok(val),
            None if env.requires_secure_defaults() => {
                Err(SqliteBackupError::InvalidConfiguration(format!(
                    "{name} must be configured in staging and production"
                )))
            }
            None => Ok(String::new()),
        }
    };

    let (storage, creds) = match driver {
        "s3" => {
            let bucket = setting("RULLST_BACKUP_BUCKET")?.ok_or_else(|| {
                SqliteBackupError::InvalidConfiguration(
                    "RULLST_BACKUP_BUCKET is required for S3 backups".to_string(),
                )
            })?;
            let region = setting("RULLST_BACKUP_REGION")?.unwrap_or_else(|| "us-east-1".into());
            let access = require_or_dev("RULLST_BACKUP_ACCESS_KEY_ID")?;
            let secret = require_or_dev("RULLST_BACKUP_SECRET_ACCESS_KEY")?;
            let creds = CloudCredentials::new(access, secret).map_err(|_| {
                SqliteBackupError::InvalidConfiguration("invalid S3 backup credentials".into())
            })?;
            (Storage::s3(bucket, region), creds)
        }
        "r2" => {
            let bucket = setting("RULLST_BACKUP_BUCKET")?.ok_or_else(|| {
                SqliteBackupError::InvalidConfiguration(
                    "RULLST_BACKUP_BUCKET is required for R2 backups".to_string(),
                )
            })?;
            let account_id = setting("RULLST_BACKUP_ACCOUNT_ID")?.ok_or_else(|| {
                SqliteBackupError::InvalidConfiguration(
                    "RULLST_BACKUP_ACCOUNT_ID is required for R2 backups".to_string(),
                )
            })?;
            let access = require_or_dev("RULLST_BACKUP_ACCESS_KEY_ID")?;
            let secret = require_or_dev("RULLST_BACKUP_SECRET_ACCESS_KEY")?;
            let creds = CloudCredentials::new(access, secret).map_err(|_| {
                SqliteBackupError::InvalidConfiguration("invalid R2 backup credentials".into())
            })?;
            (Storage::r2(bucket, account_id), creds)
        }
        "bunny" => {
            let zone = setting("RULLST_BACKUP_BUNNY_ZONE")?.ok_or_else(|| {
                SqliteBackupError::InvalidConfiguration(
                    "RULLST_BACKUP_BUNNY_ZONE is required for Bunny Storage backups".to_string(),
                )
            })?;
            let region = setting("RULLST_BACKUP_BUNNY_REGION")?;
            let access_key = require_or_dev("RULLST_BACKUP_BUNNY_ACCESS_KEY")?;
            let creds = CloudCredentials::access_key(access_key).map_err(|_| {
                SqliteBackupError::InvalidConfiguration("invalid Bunny Storage access key".into())
            })?;
            let storage = match region {
                Some(region) => Storage::bunny_storage_in(zone, region),
                None => Storage::bunny_storage(zone),
            };
            (storage, creds)
        }
        _ => {
            return Err(SqliteBackupError::InvalidConfiguration(format!(
                "unsupported RULLST_BACKUP_DRIVER `{driver}`"
            )));
        }
    };

    let max_bytes = config.max_backup_bytes();
    let mut cfg =
        CloudStorageConfig::new(creds).with_backup_limits(max_bytes, cloud_deadline(max_bytes));
    if env.requires_secure_defaults() {
        cfg = cfg.require_production().map_err(|_| {
            SqliteBackupError::InvalidConfiguration(
                "mock cloud backup credentials are not allowed in staging or production"
                    .to_string(),
            )
        })?;
    }
    storage
        .with_cloud_config(cfg)
        .map_err(SqliteBackupError::Storage)
}

#[cfg(not(feature = "storage-s3"))]
#[cfg_attr(mutants, mutants::skip)]
fn cloud_storage_from_settings(
    driver: &str,
    _env: Environment,
    _config: &SqliteBackupConfig,
    _setting: &impl Fn(&str) -> Result<Option<String>, SqliteBackupError>,
) -> Result<Storage, SqliteBackupError> {
    Err(SqliteBackupError::InvalidConfiguration(format!(
        "RULLST_BACKUP_DRIVER={driver} requires enabling the `storage-s3` feature"
    )))
}
