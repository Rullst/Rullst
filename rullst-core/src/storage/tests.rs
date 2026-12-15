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
