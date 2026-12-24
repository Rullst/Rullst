use crate::telemetry::SecurityStore;
use base64::Engine;
use sha2::{Digest, Sha384};
use std::path::{Path, PathBuf};

/// Maximum asset size accepted by file-backed SRI helpers (64 MiB).
pub const MAX_SRI_ASSET_BYTES: u64 = 64 * 1024 * 1024;

/// File-backed SRI generation failure.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SriError {
    #[error("failed to inspect SRI asset `{path}`: {source}")]
    Inspect {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("SRI asset `{path}` exceeds the {MAX_SRI_ASSET_BYTES}-byte limit")]
    TooLarge { path: PathBuf },
    /// The path names a directory, a device, a pipe or a socket.
    #[error("SRI asset `{path}` is not a regular file")]
    NotRegularFile { path: PathBuf },
    #[error("failed to read SRI asset `{path}`: {source}")]
    Read {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
}

/// Computes the SHA-384 Subresource Integrity (SRI) hash for a byte slice.
///
/// Each call hashes the whole content and counts one signed asset in the
/// security telemetry, so compute the hash of an asset once, at start-up or on
/// first use, and not on every page render.
pub fn compute_sri_hash(content: &[u8]) -> String {
    let mut hasher = Sha384::new();
    hasher.update(content);
    let digest = hasher.finalize();
    let b64 = base64::engine::general_purpose::STANDARD.encode(digest);
    SecurityStore::global().inc_sri_signed_assets();
    format!("sha384-{}", b64)
}

/// Generates an HTML `<script>` tag with Subresource Integrity (SRI) attributes.
///
/// Call it once per asset and keep the tag: each call hashes the content, and
/// the `_from_file` variants also read the file, with blocking I/O.
///
/// ```rust
/// use std::sync::LazyLock;
///
/// const APP_JS: &[u8] = b"console.log('ready')";
/// static APP_TAG: LazyLock<String> =
///     LazyLock::new(|| rullst_security::sri::sri_script_tag("/static/app.js", APP_JS));
///
/// // Each render reuses the same tag.
/// assert!(APP_TAG.contains("integrity=\"sha384-"));
/// ```
pub fn sri_script_tag(url: &str, content: &[u8]) -> String {
    let hash = compute_sri_hash(content);
    let escaped_url = rullst_core::html::escape_str(url);
    format!(
        "<script src=\"{}\" integrity=\"{}\" crossorigin=\"anonymous\"></script>",
        escaped_url, hash
    )
}

/// Generates an HTML `<link rel="stylesheet">` tag with Subresource Integrity attributes.
///
/// Call it once per asset and keep the tag, as with [`sri_script_tag`].
pub fn sri_link_tag(url: &str, content: &[u8]) -> String {
    let hash = compute_sri_hash(content);
    let escaped_url = rullst_core::html::escape_str(url);
    format!(
        "<link rel=\"stylesheet\" href=\"{}\" integrity=\"{}\" crossorigin=\"anonymous\" />",
        escaped_url, hash
    )
}

/// Reads a bounded local JavaScript asset and emits its SRI-protected tag.
///
/// It reads and hashes the file on every call, with blocking I/O: call it once
/// at start-up and keep the tag, as with [`sri_script_tag`].
pub fn sri_script_tag_from_file(url: &str, path: impl AsRef<Path>) -> Result<String, SriError> {
    read_bounded_asset(path.as_ref()).map(|content| sri_script_tag(url, &content))
}

/// Reads a bounded local stylesheet and emits its SRI-protected tag.
///
/// It reads and hashes the file on every call, with blocking I/O: call it once
/// at start-up and keep the tag, as with [`sri_script_tag`].
pub fn sri_link_tag_from_file(url: &str, path: impl AsRef<Path>) -> Result<String, SriError> {
    read_bounded_asset(path.as_ref()).map(|content| sri_link_tag(url, &content))
}

/// Opens the asset once, requires a regular file and reads at most
/// [`MAX_SRI_ASSET_BYTES`] from that handle, so neither a file that grows
/// while it is read nor a device or pipe can exceed the bound.
fn read_bounded_asset(path: &Path) -> Result<Vec<u8>, SriError> {
    let inspect = |source| SriError::Inspect {
        path: path.to_path_buf(),
        source,
    };
    let file = open_asset(path).map_err(inspect)?;
    let metadata = file.metadata().map_err(inspect)?;
    if !metadata.is_file() {
        return Err(SriError::NotRegularFile {
            path: path.to_path_buf(),
        });
    }
    if !is_sri_asset_size_allowed(metadata.len()) {
        return Err(SriError::TooLarge {
            path: path.to_path_buf(),
        });
    }
    read_at_most(file, MAX_SRI_ASSET_BYTES)
        .map_err(|source| SriError::Read {
            path: path.to_path_buf(),
            source,
        })?
        .ok_or_else(|| SriError::TooLarge {
            path: path.to_path_buf(),
        })
}

/// Opens `path` for reading. On Unix the open does not wait for the other
/// end of a pipe, so a path that is not a file is refused instead of
/// blocking the caller.
fn open_asset(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;

        options.custom_flags(libc::O_NONBLOCK);
    }
    options.open(path)
}

/// Reads `reader` to its end, or returns `None` once it yields more than
/// `limit` bytes.
fn read_at_most(reader: impl std::io::Read, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
    use std::io::Read as _;

    let mut content = Vec::new();
    reader
        .take(limit.saturating_add(1))
        .read_to_end(&mut content)?;
    Ok((content.len() as u64 <= limit).then_some(content))
}

const fn is_sri_asset_size_allowed(size: u64) -> bool {
    size <= MAX_SRI_ASSET_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_device_is_not_read_as_an_asset() {
        // `/dev/null` reports a length of zero and reads as an empty file;
        // `/dev/zero` reports a length of zero and never ends.
        for device in ["/dev/null", "/dev/zero"] {
            assert!(matches!(
                sri_script_tag_from_file("/x.js", device),
                Err(SriError::NotRegularFile { path }) if path == Path::new(device)
            ));
            assert!(matches!(
                sri_link_tag_from_file("/x.css", device),
                Err(SriError::NotRegularFile { .. })
            ));
        }
        assert!(matches!(
            sri_script_tag_from_file("/x.js", std::env::temp_dir()),
            Err(SriError::NotRegularFile { .. })
        ));
        assert_eq!(
            SriError::NotRegularFile {
                path: PathBuf::from("/dev/zero")
            }
            .to_string(),
            "SRI asset `/dev/zero` is not a regular file"
        );
    }

    #[test]
    fn the_read_stops_one_byte_past_the_limit() {
        // An endless reader is cut off instead of filling memory.
        assert_eq!(read_at_most(std::io::repeat(7), 1_024).unwrap(), None);
        assert_eq!(read_at_most(&[7_u8; 9][..], 8).unwrap(), None);
        assert_eq!(
            read_at_most(&[7_u8; 8][..], 8).unwrap(),
            Some(vec![7_u8; 8])
        );
        assert_eq!(
            read_at_most(&[7_u8; 3][..], 8).unwrap(),
            Some(vec![7_u8; 3])
        );
        assert_eq!(read_at_most(std::io::empty(), 0).unwrap(), Some(Vec::new()));
    }

    #[test]
    fn test_sri_hash_computation() {
        let content = b"console.log('Hello Rullst Security!');";
        let hash = compute_sri_hash(content);
        assert!(hash.starts_with("sha384-"));
        assert!(hash.len() > 20);
    }

    #[test]
    fn test_sri_script_tag() {
        let content = b"alert(1);";
        let tag = sri_script_tag("/assets/app.js", content);
        assert!(tag.contains("src=\"/assets/app.js\""));
        assert!(tag.contains("integrity=\"sha384-"));
        assert!(tag.contains("crossorigin=\"anonymous\""));
    }

    #[test]
    fn asset_size_policy_accepts_the_exact_ceiling_only() {
        assert!(is_sri_asset_size_allowed(MAX_SRI_ASSET_BYTES));
        assert!(!is_sri_asset_size_allowed(MAX_SRI_ASSET_BYTES + 1));
    }

    #[test]
    fn file_backed_helpers_hash_real_assets_and_escape_urls() {
        let path = std::env::temp_dir().join(format!("rullst-sri-{}.js", rand::random::<u64>()));
        std::fs::write(&path, b"console.log('safe');").expect("temporary asset");
        let tag =
            sri_script_tag_from_file("/asset.js?x=\"unsafe", &path).expect("file-backed SRI tag");
        assert!(tag.contains("integrity=\"sha384-"));
        assert!(tag.contains("src=\"/asset.js?x=&quot;unsafe\""));
        std::fs::remove_file(path).expect("temporary asset cleanup");
    }

    #[test]
    fn file_backed_tags_hash_the_file_contents_up_to_the_size_limit() {
        let path = std::env::temp_dir().join(format!("rullst-sri-{}.css", rand::random::<u64>()));
        // A sparse two-mebibyte file: larger than every mistyped limit.
        let file = std::fs::File::create(&path).expect("temporary asset");
        file.set_len(2 * 1024 * 1024).expect("sparse asset length");
        drop(file);
        let content = vec![0_u8; 2 * 1024 * 1024];
        assert_eq!(
            sri_link_tag_from_file("/app.css", &path).expect("stylesheet tag"),
            sri_link_tag("/app.css", &content)
        );
        assert_eq!(
            sri_script_tag_from_file("/app.js", &path).expect("script tag"),
            sri_script_tag("/app.js", &content)
        );

        let file = std::fs::OpenOptions::new()
            .write(true)
            .open(&path)
            .expect("reopen asset");
        file.set_len(64 * 1024 * 1024 + 1)
            .expect("sparse oversized asset");
        drop(file);
        assert!(matches!(
            sri_link_tag_from_file("/app.css", &path),
            Err(SriError::TooLarge { .. })
        ));
        std::fs::remove_file(&path).expect("temporary asset cleanup");
        assert!(matches!(
            sri_link_tag_from_file("/app.css", &path),
            Err(SriError::Inspect { .. })
        ));
    }
}

#[cfg(kani)]
#[cfg_attr(mutants, mutants::skip)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    fn proof_sri_asset_size_boundary() {
        let size: u64 = kani::any();
        let allowed = is_sri_asset_size_allowed(size);

        assert_eq!(allowed, size <= MAX_SRI_ASSET_BYTES);
    }
}
