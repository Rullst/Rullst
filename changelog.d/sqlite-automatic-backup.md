### Added
- Added `Storage::bunny_storage` and `CloudCredentials::access_key` in `rullst-core` (`storage-s3`) for Bunny Edge Storage zones, tested with offline mocks and loopback HTTP protocol fixtures.
- Added `rullst::db::backup::SqliteBackupManager` (`VACUUM INTO` online SQLite snapshots, SHA-256 verification, configurable retention pruning, `Scheduler` integration, and fail-closed `from_project_dir` settings resolution) and `PRAGMA integrity_check` safe restore.
- Added Artisan `db:backup` and `db:restore` commands (`--latest`, `--force`, `--sha256`) to the runtime binary.
