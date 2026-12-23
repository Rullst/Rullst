//! `sqlite_path_from_url` names the file SQLx and SQLite open.

use super::*;
use sqlx::sqlite::SqliteConnectOptions;
use std::path::PathBuf;
use std::str::FromStr as _;

#[test]
fn path_matches_sqlx_for_unusual_urls() {
    for url in [
        "sqlite:////abs/x.db",
        "sqlite://x.db?mode=rwc",
        "sqlite:x%20y.db",
        "sqlite:data/app.db",
        "sqlite:///var/lib/app/rullst.db",
        "sqlite://data/my%20app.db?mode=rwc",
        "sqlite://sqlite:x.db",
        "sqlite:a%2520b.db",
        "sqlite:FILE:upper.db",
        "sqlite:x.db?mode=ro&cache=shared",
    ] {
        let sqlx = SqliteConnectOptions::from_str(url).unwrap();
        assert_eq!(
            sqlite_path_from_url(url).unwrap(),
            sqlx.get_filename(),
            "{url}"
        );
    }
    // The scheme is matched case-insensitively, as `sqlx::any` does.
    assert_eq!(
        sqlite_path_from_url("SQLite:data/app.db").unwrap(),
        PathBuf::from("data/app.db")
    );
}

#[test]
fn file_uri_names_are_resolved_as_sqlite_opens_them() {
    for (url, path) in [
        ("sqlite:file:x.db", "x.db"),
        // `ca` and `fe` are hexadecimal digits, but only `%` starts an escape.
        ("sqlite:file:cafe.db", "cafe.db"),
        ("sqlite://file:data/app.db?mode=rwc", "data/app.db"),
        ("sqlite:file:a%2520b.db", "a b.db"),
        ("sqlite:file:x.db%3Fcache=shared", "x.db"),
        ("sqlite:file:x.db%23part", "x.db"),
    ] {
        assert_eq!(
            sqlite_path_from_url(url).unwrap(),
            PathBuf::from(path),
            "{url}"
        );
    }
    #[cfg(unix)]
    for (url, path) in [
        ("sqlite:file:///srv/app.db", "/srv/app.db"),
        ("sqlite:file://localhost/srv/app.db", "/srv/app.db"),
    ] {
        assert_eq!(
            sqlite_path_from_url(url).unwrap(),
            PathBuf::from(path),
            "{url}"
        );
    }
    for url in [
        "sqlite:file://elsewhere/srv/app.db",
        "sqlite:file://LOCALHOST/srv/app.db",
    ] {
        assert!(
            matches!(
                sqlite_path_from_url(url),
                Err(SqliteBackupError::InvalidConfiguration(_))
            ),
            "{url}"
        );
    }
}

/// SQLite itself says which file it opened (`PRAGMA database_list`).
/// Unix only: Windows canonical paths (`\\?\C:\…`) do not fit in a URI.
#[cfg(unix)]
#[tokio::test]
async fn file_uri_names_match_the_file_sqlite_opens() {
    use sqlx::Connection as _;

    async fn opened(url: &str) -> PathBuf {
        let options = SqliteConnectOptions::from_str(url)
            .unwrap()
            .create_if_missing(true);
        let mut conn = sqlx::sqlite::SqliteConnection::connect_with(&options)
            .await
            .unwrap();
        let file: String =
            sqlx::query_scalar("SELECT file FROM pragma_database_list WHERE name = 'main'")
                .fetch_one(&mut conn)
                .await
                .unwrap();
        conn.close().await.unwrap();
        PathBuf::from(file)
    }

    let root = super::tests::temp_dir("url-opened");
    let root = std::fs::canonicalize(&root).unwrap();
    let base = root.to_string_lossy();
    for url in [
        format!("sqlite:file:{base}/plain.db"),
        format!("sqlite:file:{base}/two%2520words.db"),
        format!("sqlite://{base}/direct.db"),
    ] {
        let sqlite = opened(&url).await;
        let ours = sqlite_path_from_url(&url).unwrap();
        assert_eq!(
            std::fs::canonicalize(&ours).unwrap(),
            std::fs::canonicalize(&sqlite).unwrap(),
            "{url}"
        );
        assert!(ours.is_absolute(), "{url}");
    }

    let _ = std::fs::remove_dir_all(root);
}

/// The form the documentation gives for an absolute Windows path.
#[test]
fn a_windows_drive_letter_is_kept() {
    for (url, path) in [
        ("sqlite:C:/data/app.db", "C:/data/app.db"),
        ("sqlite:C:/data/app.db?mode=rwc", "C:/data/app.db"),
        (r"sqlite:C:\data\app.db?mode=rwc", r"C:\data\app.db"),
    ] {
        assert_eq!(sqlite_path_from_url(url).unwrap(), PathBuf::from(path));
    }
}

#[test]
fn in_memory_and_refused_urls_are_rejected() {
    for url in [
        "sqlite::memory:",
        "sqlite://:memory:",
        "sqlite://",
        "sqlite:",
        "sqlite://x.db?mode=memory",
        "sqlite://x.db?mo%64e=mem%6Fry",
        "sqlite://x.db?cache=shared&mode=memory",
        "sqlite:file:x.db?mode=memory",
        "sqlite:file:x.db%3Fmode=memory",
        "sqlite:file:?mode=rwc",
        "sqlite:file://localhost",
    ] {
        assert!(
            matches!(
                sqlite_path_from_url(url),
                Err(SqliteBackupError::UnsupportedDriver(ref kind)) if kind == "sqlite-in-memory"
            ),
            "{url}: {:?}",
            sqlite_path_from_url(url)
        );
    }
    for url in [
        "sqlite://x.db?unknown=1",
        "sqlite://x.db?mode=memory_extra",
        "sqlite:x%00.db",
        "sqlite:file:x%2500.db",
        "sqlite:x%FF.db",
    ] {
        assert!(
            matches!(
                sqlite_path_from_url(url),
                Err(SqliteBackupError::InvalidConfiguration(_))
            ),
            "{url}: {:?}",
            sqlite_path_from_url(url)
        );
    }
    assert!(matches!(
        sqlite_path_from_url("postgres://localhost/app"),
        Err(SqliteBackupError::UnsupportedDriver(ref scheme)) if scheme == "postgres"
    ));
}

#[test]
fn edge_urls_follow_sqlx() {
    assert!(sqlite_path_from_url("").is_err());
    assert!(sqlite_path_from_url("no-colon").is_err());
    assert!(sqlite_path_from_url("sqlite://?mode=rwc").is_err());
    assert!(sqlite_path_from_url("sqlite://app.db?MODE=MEMORY&cache=shared").is_err());
    assert_eq!(
        sqlite_path_from_url("SQLITE:file:a%20b%20c.db").unwrap(),
        PathBuf::from("a b c.db")
    );
    // SQLx refuses an unknown mode and keeps an escape that is not `%HH`.
    assert!(sqlite_path_from_url("SQLITE:file:a%20b%20c.db?mode=memory_extra").is_err());
    for kept in ["bad%2", "bad%ZZ"] {
        assert_eq!(
            sqlite_path_from_url(&format!("sqlite://{kept}")).unwrap(),
            PathBuf::from(kept)
        );
    }
    assert!(sqlite_path_from_url("sqlite://bad%FF").is_err());
}
