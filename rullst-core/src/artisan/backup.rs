use super::ArtisanError;
use crate::db::backup::{
    SqliteBackupManager, SqliteBackupRecord, SqliteRestoreOptions, SqliteRestoreReport,
    sqlite_path_from_url,
};
use crate::server::ServerError;
use crate::server::console::stdout_line;
use crate::server::database_url::resolve_project_database;
use std::path::Path;

pub(crate) async fn run_db_backup(
    project_dir: &Path,
    explicit_db_url: Option<&str>,
    environment: impl Fn(&str) -> Result<Option<String>, ServerError>,
) -> Result<(), ArtisanError> {
    let manager = SqliteBackupManager::from_project_dir(project_dir)
        .map_err(|error| ArtisanError::Command(error.to_string()))?;

    let record = if let (Ok(pool), Ok(driver)) =
        (rullst_orm::Orm::try_pool(), rullst_orm::Orm::try_driver())
    {
        manager
            .backup_pool(pool, driver)
            .await
            .map_err(|error| ArtisanError::Command(error.to_string()))?
    } else {
        let (database_url, _orm_config) =
            resolve_project_database(project_dir, explicit_db_url, environment).await?;
        let Some(url) = database_url else {
            return Err(ArtisanError::DatabaseNotConfigured("db:backup".to_string()));
        };
        let sqlite_path =
            sqlite_path_from_url(&url).map_err(|error| ArtisanError::Command(error.to_string()))?;

        #[cfg(any(
            feature = "drivers-all",
            feature = "strict-sqlite",
            feature = "queue-sqlite"
        ))]
        {
            manager
                .backup_sqlite_file(&sqlite_path)
                .await
                .map_err(|error| ArtisanError::Command(error.to_string()))?
        }
        #[cfg(not(any(
            feature = "drivers-all",
            feature = "strict-sqlite",
            feature = "queue-sqlite"
        )))]
        {
            let _ = sqlite_path;
            return Err(ArtisanError::Command(
                "sqlite driver is not enabled in this build".to_string(),
            ));
        }
    };

    stdout_line(format_args!("{}", backup_summary(&manager, &record)));
    Ok(())
}

/// What `db:backup` prints. The offline cloud mock (development without
/// credentials, or `mock_*` ones) lives in this process and keeps nothing
/// after it exits, so a backup written to it is never reported as stored.
pub(super) fn backup_summary(manager: &SqliteBackupManager, record: &SqliteBackupRecord) -> String {
    #[cfg(feature = "storage-s3")]
    if manager.storage().is_cloud_mock() {
        return format!(
            "SQLite backup NOT stored: the cloud destination has no credentials (or mock_ ones), \
             so the snapshot (key={} size={}) went to the in-process offline mock and nothing was \
             stored; it is gone when this command exits. Set the RULLST_BACKUP_* credentials of \
             the driver to store backups.",
            record.object_key, record.size_bytes
        );
    }
    let _ = manager;
    format!(
        "SQLite backup complete: key={} size={} sha256={}",
        record.object_key, record.size_bytes, record.sha256
    )
}

pub(crate) async fn run_db_restore(
    translated_args: &[String],
    project_dir: &Path,
    explicit_db_url: Option<&str>,
    environment: impl Fn(&str) -> Result<Option<String>, ServerError>,
) -> Result<(), ArtisanError> {
    let (database_url, _orm_config) =
        resolve_project_database(project_dir, explicit_db_url, environment).await?;
    let Some(url) = database_url else {
        return Err(ArtisanError::DatabaseNotConfigured(
            "db:restore".to_string(),
        ));
    };
    let target_path =
        sqlite_path_from_url(&url).map_err(|error| ArtisanError::Command(error.to_string()))?;
    let manager = SqliteBackupManager::from_project_dir(project_dir)
        .map_err(|error| ArtisanError::Command(error.to_string()))?;

    let (target, options) = parse_restore_args(translated_args.get(2..).unwrap_or(&[]))?;
    let report = match target {
        RestoreTarget::Latest => manager
            .restore_latest(&target_path, &options)
            .await
            .map_err(|error| ArtisanError::Command(error.to_string()))?,
        RestoreTarget::Key(key) => manager
            .restore_key(&key, &target_path, &options)
            .await
            .map_err(|error| ArtisanError::Command(error.to_string()))?,
    };

    stdout_line(format_args!("{}", restore_summary(&report)));
    Ok(())
}

/// What `db:restore` prints, including where the replaced database was kept.
pub(super) fn restore_summary(report: &SqliteRestoreReport) -> String {
    let done = format!(
        "SQLite restore complete: key={} -> {} size={} sha256={}",
        report.object_key,
        report.target_path.display(),
        report.size_bytes,
        report.sha256
    );
    match &report.previous_backup_path {
        Some(kept) if report.previous_backup_is_raw => format!(
            "{done}\nThe replaced files were not a readable SQLite database; they were kept \
             unchanged at {} (with any -wal, -shm and -journal files beside it under the same name)",
            kept.display()
        ),
        Some(kept) => format!(
            "{done}\nThe replaced database was kept at {}",
            kept.display()
        ),
        None => done,
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum RestoreTarget {
    Latest,
    Key(String),
}

pub(super) fn parse_restore_args(
    args: &[String],
) -> Result<(RestoreTarget, SqliteRestoreOptions), ArtisanError> {
    let mut latest = false;
    let mut key: Option<String> = None;
    let mut options = SqliteRestoreOptions::new();

    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--latest" => latest = true,
            "--force" => options.overwrite_existing = true,
            "--no-previous-backup" => options.keep_previous_backup = false,
            "--app-stopped" => options.application_stopped = true,
            "--sha256" => {
                let Some(hex) = iter.next() else {
                    return Err(ArtisanError::Command(
                        "--sha256 requires a 64-character hex digest argument".to_string(),
                    ));
                };
                options.expected_sha256 = Some(hex.clone());
            }
            flag if flag.starts_with("--") => {
                return Err(ArtisanError::Command(format!(
                    "unknown db:restore flag `{flag}`"
                )));
            }
            positional => {
                if key.is_some() {
                    return Err(ArtisanError::Command(
                        "db:restore accepts at most one backup object key".to_string(),
                    ));
                }
                key = Some(positional.to_string());
            }
        }
    }

    let target = match (latest, key) {
        (true, Some(_)) => {
            return Err(ArtisanError::Command(
                "pass either --latest or an explicit object key, not both".to_string(),
            ));
        }
        (true, None) => RestoreTarget::Latest,
        (false, Some(key)) => RestoreTarget::Key(key),
        (false, None) => {
            return Err(ArtisanError::Command(
                "db:restore requires --latest or an explicit backup object key".to_string(),
            ));
        }
    };
    Ok((target, options))
}
