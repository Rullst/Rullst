//! Unified Object Storage & Media Pipeline for Rullst applications.

use std::path::{Component, Path, PathBuf};

mod local_write;
mod tenant;
pub use tenant::TenantStorage;
#[cfg(feature = "storage-s3")]
pub mod cloud;
#[cfg(test)]
mod local_object_tests;
mod local_paths;
use local_paths::{missing_object, reject_symlink_components};
mod operations;
pub use operations::ObjectMetadata;
mod public_url;

/// Strongly-typed error domain for Rullst Storage operations.
#[derive(Debug, thiserror::Error, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum StorageError {
    /// File or directory I/O failure.
    #[error("Storage I/O error: {0}")]
    Io(String),

    /// The requested object does not exist.
    #[error("Storage object not found: {0}")]
    NotFound(String),

    /// Path traversal attack attempt intercepted.
    #[error("Invalid path traversal attempt: {0}")]
    PathTraversal(String),

    /// Storage driver error.
    #[error("Storage driver error: {0}")]
    Driver(String),

    /// The selected backend or operation is not implemented by this build.
    #[error("Unsupported storage operation: {0}")]
    Unsupported(String),

    /// A bounded cloud storage operation failed without exposing its request.
    #[cfg(feature = "storage-s3")]
    #[error(transparent)]
    Cloud(cloud::CloudError),
}

#[cfg(feature = "storage-s3")]
impl From<cloud::CloudError> for StorageError {
    fn from(error: cloud::CloudError) -> Self {
        if error == cloud::CloudError::NotFound {
            Self::NotFound("cloud object".to_string())
        } else {
            Self::Cloud(error)
        }
    }
}

impl From<std::io::Error> for StorageError {
    fn from(err: std::io::Error) -> Self {
        if err.kind() == std::io::ErrorKind::NotFound {
            StorageError::NotFound(err.to_string())
        } else {
            StorageError::Io(err.to_string())
        }
    }
}

/// Storage Driver Target Adapter
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum StorageDriver {
    /// Local file system storage
    Local {
        /// Base directory path on local disk
        base_path: String,
    },
    /// Amazon Web Services (AWS) S3 Storage
    S3 {
        /// S3 Bucket name
        bucket: String,
        /// AWS Region
        region: String,
    },
    /// Cloudflare R2 Object Storage
    R2 {
        /// R2 Bucket name
        bucket: String,
        /// Cloudflare Account ID
        account_id: String,
    },
    /// Bunny Edge Storage zone
    BunnyStorage {
        /// Storage zone name
        zone: String,
        /// Optional primary region code (for example `de`, `ny`, `la`, `sg`, `syd`)
        region: Option<String>,
    },
}

/// Unified Storage Engine Client
#[derive(Debug, Clone)]
pub struct Storage {
    driver: StorageDriver,
    #[cfg(feature = "storage-s3")]
    cloud: Option<std::sync::Arc<cloud::CloudClient>>,
}

impl Storage {
    /// Initialize local disk storage provider
    pub fn local<S: Into<String>>(base_path: S) -> Self {
        Self {
            driver: StorageDriver::Local {
                base_path: base_path.into(),
            },
            #[cfg(feature = "storage-s3")]
            cloud: None,
        }
    }

    /// Initialize AWS S3 storage provider
    pub fn s3(bucket: impl Into<String>, region: impl Into<String>) -> Self {
        Self {
            driver: StorageDriver::S3 {
                bucket: bucket.into(),
                region: region.into(),
            },
            #[cfg(feature = "storage-s3")]
            cloud: None,
        }
    }

    /// Initialize Cloudflare R2 storage provider
    pub fn r2(bucket: impl Into<String>, account_id: impl Into<String>) -> Self {
        Self {
            driver: StorageDriver::R2 {
                bucket: bucket.into(),
                account_id: account_id.into(),
            },
            #[cfg(feature = "storage-s3")]
            cloud: None,
        }
    }

    /// Initialize Bunny Edge Storage provider
    pub fn bunny_storage(zone: impl Into<String>, region: Option<impl Into<String>>) -> Self {
        Self {
            driver: StorageDriver::BunnyStorage {
                zone: zone.into(),
                region: region.map(Into::into),
            },
            #[cfg(feature = "storage-s3")]
            cloud: None,
        }
    }

    /// Put binary payload to target path
    pub async fn put(&self, relative_path: &str, bytes: &[u8]) -> Result<(), StorageError> {
        #[cfg(feature = "storage-s3")]
        if let Some(cloud) = &self.cloud {
            return cloud
                .put(relative_path, bytes)
                .await
                .map_err(StorageError::from);
        }
        match &self.driver {
            StorageDriver::Local { base_path } => {
                LocalDriver::new(base_path).put(relative_path, bytes).await
            }
            StorageDriver::S3 { .. } => Err(StorageError::Unsupported(
                "AWS S3 uploads require an installed S3 backend".to_string(),
            )),
            StorageDriver::R2 { .. } => Err(StorageError::Unsupported(
                "Cloudflare R2 uploads require an installed R2 backend".to_string(),
            )),
            StorageDriver::BunnyStorage { .. } => Err(StorageError::Unsupported(
                "Bunny Storage uploads require an installed cloud backend".to_string(),
            )),
        }
    }

    /// Retrieve binary payload from target path
    pub async fn get(&self, relative_path: &str) -> Result<Vec<u8>, StorageError> {
        #[cfg(feature = "storage-s3")]
        if let Some(cloud) = &self.cloud {
            return cloud.get(relative_path).await.map_err(StorageError::from);
        }
        match &self.driver {
            StorageDriver::Local { base_path } => {
                LocalDriver::new(base_path).get(relative_path).await
            }
            StorageDriver::S3 { .. } => Err(StorageError::Unsupported(
                "AWS S3 downloads require an installed S3 backend".to_string(),
            )),
            StorageDriver::R2 { .. } => Err(StorageError::Unsupported(
                "Cloudflare R2 downloads require an installed R2 backend".to_string(),
            )),
            StorageDriver::BunnyStorage { .. } => Err(StorageError::Unsupported(
                "Bunny Storage downloads require an installed cloud backend".to_string(),
            )),
        }
    }

    /// Public URL resolution helper for uploaded asset.
    ///
    /// Each key segment is percent-encoded (every byte except the unreserved
    /// `A-Z a-z 0-9 - . _ ~`), so `#`, `?`, `%`, spaces and non-ASCII names
    /// stay part of the object key. Local storage returns the root-relative
    /// `/storage/<key>` path, exactly like [`LocalDriver::url`]; the
    /// application serves its base directory at `/storage`. The filesystem
    /// base path never appears in the URL. S3 uses the `amazonaws.com.cn`
    /// partition for `cn-*` regions and path-style URLs for bucket names that
    /// contain `.`, as the signed cloud client does.
    ///
    /// R2 returns [`StorageError::Unsupported`]: its S3 API endpoint
    /// (`<account>.r2.cloudflarestorage.com`) authenticates every request, and
    /// public objects are served only from an `r2.dev` subdomain or a custom
    /// domain that the application configures with Cloudflare. Build that URL
    /// in the application, or use a signed download with `storage-s3`.
    pub fn url(&self, relative_path: &str) -> Result<String, StorageError> {
        #[cfg(feature = "storage-s3")]
        if self.cloud.is_some() {
            return Err(StorageError::Unsupported(
                "private cloud storage requires an explicit signed download".to_string(),
            ));
        }
        let path = public_url::encode_key_path(&normalized_object_key(relative_path)?);
        match &self.driver {
            StorageDriver::Local { .. } => Ok(format!("/storage/{path}")),
            StorageDriver::S3 { bucket, region } => {
                Ok(public_url::s3_object_url(bucket, region, &path))
            }
            StorageDriver::R2 { .. } => Err(StorageError::Unsupported(
                "Cloudflare R2 serves public objects only from an r2.dev or custom domain; \
                 build that URL in the application or use a signed download"
                    .to_string(),
            )),
            StorageDriver::BunnyStorage { .. } => Err(StorageError::Unsupported(
                "Bunny Storage zones serve public files only through a Pull Zone; \
                 build that URL in the application or use Storage::get"
                    .to_string(),
            )),
        }
    }

    /// Resize media buffer pipeline helper
    pub fn resize_webp(
        &self,
        bytes: &[u8],
        _width: u32,
        _height: u32,
    ) -> Result<Vec<u8>, StorageError> {
        let _ = bytes;
        Err(StorageError::Unsupported(
            "WebP resizing is not enabled in this build".to_string(),
        ))
    }
}

/// Local disk storage driver supporting path traversal protection
#[derive(Debug, Clone)]
pub struct LocalDriver {
    base_dir: PathBuf,
}

impl LocalDriver {
    /// Create new LocalDriver
    pub fn new<P: Into<PathBuf>>(base_dir: P) -> Self {
        Self {
            base_dir: base_dir.into(),
        }
    }

    async fn canonical_base(&self) -> Result<PathBuf, StorageError> {
        tokio::fs::create_dir_all(&self.base_dir).await?;
        tokio::fs::canonicalize(&self.base_dir)
            .await
            .map_err(StorageError::from)
    }

    /// Resolves an existing object. Like the cloud backends, a key naming a
    /// directory, or passing through a regular file, is `NotFound`.
    async fn resolve_existing_path(&self, relative_path: &str) -> Result<PathBuf, StorageError> {
        let validated_path = validate_relative_path(relative_path)?;
        let lexical_path = self.base_dir.join(&validated_path);
        let canonical_base = self.canonical_base().await?;
        reject_symlink_components(&canonical_base, &validated_path).await?;
        let canonical_path = tokio::fs::canonicalize(&lexical_path)
            .await
            .map_err(missing_object)?;

        if !canonical_path.starts_with(&canonical_base) {
            return Err(StorageError::PathTraversal(relative_path.to_string()));
        }
        if !tokio::fs::metadata(&canonical_path)
            .await
            .map_err(missing_object)?
            .is_file()
        {
            return Err(StorageError::NotFound("key names a directory".to_string()));
        }

        Ok(canonical_path)
    }

    async fn resolve_write_path(&self, relative_path: &str) -> Result<PathBuf, StorageError> {
        let validated_path = validate_relative_path(relative_path)?;
        let lexical_path = self.base_dir.join(&validated_path);
        let canonical_base = self.canonical_base().await?;
        reject_symlink_components(&canonical_base, &validated_path).await?;
        let parent = lexical_path
            .parent()
            .ok_or_else(|| StorageError::PathTraversal("storage path has no parent".to_string()))?;

        tokio::fs::create_dir_all(parent).await?;
        let canonical_parent = tokio::fs::canonicalize(parent).await?;
        if !canonical_parent.starts_with(&canonical_base) {
            return Err(StorageError::PathTraversal(relative_path.to_string()));
        }

        if let Ok(metadata) = tokio::fs::symlink_metadata(&lexical_path).await
            && metadata.file_type().is_symlink()
        {
            return Err(StorageError::PathTraversal(relative_path.to_string()));
        }

        let file_name = lexical_path.file_name().ok_or_else(|| {
            StorageError::PathTraversal("storage path must identify a file".to_string())
        })?;
        Ok(canonical_parent.join(file_name))
    }

    /// Put binary payload to target path.
    ///
    /// The bytes are written to a unique temporary file in the destination
    /// directory, flushed to disk and renamed over the destination. Readers and
    /// concurrent writers observe one complete version; a failed write leaves
    /// the previous object untouched.
    pub async fn put(&self, path: &str, bytes: &[u8]) -> Result<(), StorageError> {
        let full_path = self.resolve_write_path(path).await?;
        local_write::replace_file(full_path, bytes.to_vec()).await
    }

    /// Check if target path exists
    pub async fn exists(&self, path: &str) -> Result<bool, StorageError> {
        match self.resolve_existing_path(path).await {
            Ok(_) => Ok(true),
            Err(StorageError::NotFound(_)) => Ok(false),
            Err(error) => Err(error),
        }
    }

    /// Retrieve binary payload from target path
    pub async fn get(&self, path: &str) -> Result<Vec<u8>, StorageError> {
        let full_path = self.resolve_existing_path(path).await?;
        tokio::fs::read(full_path)
            .await
            .map_err(|e| StorageError::Io(e.to_string()))
    }

    /// Resolve the root-relative public URL path `/storage/<key>`.
    ///
    /// Each key segment is percent-encoded; serve the base directory at
    /// `/storage` for the URL to resolve.
    pub async fn url(&self, path: &str) -> Result<String, StorageError> {
        let path = public_url::encode_key_path(&normalized_object_key(path)?);
        Ok(format!("/storage/{path}"))
    }

    /// Delete file from target path
    pub async fn delete(&self, path: &str) -> Result<(), StorageError> {
        let full_path = self.resolve_existing_path(path).await?;
        tokio::fs::remove_file(full_path)
            .await
            .map_err(|e| StorageError::Io(e.to_string()))
    }
}

fn validate_relative_path(relative_path: &str) -> Result<PathBuf, StorageError> {
    if relative_path.is_empty() || relative_path.contains('\\') {
        return Err(StorageError::PathTraversal(relative_path.to_string()));
    }

    let path = Path::new(relative_path);
    let mut validated = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(segment) => validated.push(segment),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(StorageError::PathTraversal(relative_path.to_string()));
            }
        }
    }

    if validated.as_os_str().is_empty() {
        return Err(StorageError::PathTraversal(relative_path.to_string()));
    }

    Ok(validated)
}

fn normalized_object_key(relative_path: &str) -> Result<String, StorageError> {
    let validated = validate_relative_path(relative_path)?;
    let mut key = String::new();
    for segment in validated.iter() {
        let segment = segment.to_str().ok_or_else(|| {
            StorageError::PathTraversal("storage path is not valid UTF-8".to_string())
        })?;
        if !key.is_empty() {
            key.push('/');
        }
        key.push_str(segment);
    }
    Ok(key)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn relative_path_validation_rejects_escape_attempts() {
        for path in [
            "",
            "../secret",
            "a/../../secret",
            "/etc/passwd",
            r"..\\secret",
        ] {
            assert!(matches!(
                validate_relative_path(path),
                Err(StorageError::PathTraversal(_))
            ));
        }
    }

    #[test]
    fn object_urls_use_portable_forward_slash_keys() {
        let local = Storage::local("storage");
        let s3 = Storage::s3("bucket", "sa-east-1");
        let r2 = Storage::r2("bucket", "account");
        let bunny = Storage::bunny_storage("zone", None::<&str>);

        assert_eq!(
            local.url("courses/1/lesson.txt").unwrap(),
            "/storage/courses/1/lesson.txt"
        );
        assert_eq!(
            s3.url("courses/1/lesson.txt").unwrap(),
            "https://bucket.s3.sa-east-1.amazonaws.com/courses/1/lesson.txt"
        );
        // R2's S3 API endpoint and Bunny Storage never serve anonymous reads directly.
        assert!(matches!(
            r2.url("courses/1/lesson.txt"),
            Err(StorageError::Unsupported(_))
        ));
        assert!(matches!(
            bunny.url("courses/1/lesson.txt"),
            Err(StorageError::Unsupported(_))
        ));
    }

    #[tokio::test]
    async fn cloud_backends_never_report_false_success() {
        let s3 = Storage::s3("bucket", "sa-east-1");
        let r2 = Storage::r2("bucket", "account");
        let bunny = Storage::bunny_storage("zone", Some("ny"));

        assert!(matches!(
            s3.put("file.txt", b"payload").await,
            Err(StorageError::Unsupported(_))
        ));
        assert!(matches!(
            r2.get("file.txt").await,
            Err(StorageError::Unsupported(_))
        ));
        assert!(matches!(
            bunny.put("file.txt", b"payload").await,
            Err(StorageError::Unsupported(_))
        ));
        assert!(matches!(
            bunny.get("file.txt").await,
            Err(StorageError::Unsupported(_))
        ));
    }

    #[test]
    fn resize_never_returns_unmodified_bytes_as_success() {
        let storage = Storage::local("storage");
        assert!(matches!(
            storage.resize_webp(b"not-an-image", 100, 100),
            Err(StorageError::Unsupported(_))
        ));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn local_storage_rejects_symlink_escape() {
        use std::os::unix::fs::symlink;

        let suffix = uuid::Uuid::new_v4();
        let root = std::env::temp_dir().join(format!("rullst-storage-root-{suffix}"));
        let outside = std::env::temp_dir().join(format!("rullst-storage-outside-{suffix}"));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("secret.txt"), b"secret").unwrap();
        symlink(&outside, root.join("escape")).unwrap();

        let storage = Storage::local(root.to_string_lossy());
        assert!(matches!(
            storage.get("escape/secret.txt").await,
            Err(StorageError::PathTraversal(_))
        ));
        assert!(matches!(
            storage.put("escape/created.txt", b"payload").await,
            Err(StorageError::PathTraversal(_))
        ));

        let _ = std::fs::remove_dir_all(root);
        let _ = std::fs::remove_dir_all(outside);
    }
}
