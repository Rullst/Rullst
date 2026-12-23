//! DSN inspection shared by the `Orm::init*` entrypoints.

/// Classifies the connected backend by the DSN scheme, case-insensitively
/// as URL schemes are. `postgresql` is an alias of `postgres`, and SQLx
/// registers `mariadb` as an alias of its MySQL driver. Any other scheme
/// (or a bare SQLite path under `strict-sqlite`) keeps the SQLite dialect;
/// under SQLx `Any` an unknown scheme already fails to connect.
pub(super) fn driver_for_url(database_url: &str) -> &'static str {
    let scheme = database_url
        .split_once(':')
        .map_or("", |(scheme, _)| scheme);
    if scheme.eq_ignore_ascii_case("postgres") || scheme.eq_ignore_ascii_case("postgresql") {
        "postgres"
    } else if scheme.eq_ignore_ascii_case("mysql") || scheme.eq_ignore_ascii_case("mariadb") {
        "mysql"
    } else {
        "sqlite"
    }
}

/// The SQLx error of an `Any` connection whose URL scheme has no compiled
/// driver: `no driver found for URL scheme "..."`.
const MISSING_DRIVER: &str = "no driver found for URL scheme";

/// Explains a connection failure caused by a driver this build lacks. Neither
/// `rullst` nor `rullst-orm` selects a database driver by default, so an
/// application names one; any other error is returned unchanged.
pub(super) fn connect_error(database_url: &str, error: sqlx::Error) -> crate::Error {
    let missing_driver = matches!(
        &error,
        sqlx::Error::Configuration(source) if source.to_string().starts_with(MISSING_DRIVER)
    );
    let scheme = database_url
        .split_once(':')
        .map_or(database_url, |(scheme, _)| scheme);
    let feature =
        if scheme.eq_ignore_ascii_case("postgres") || scheme.eq_ignore_ascii_case("postgresql") {
            "strict-postgres"
        } else if scheme.eq_ignore_ascii_case("mysql") || scheme.eq_ignore_ascii_case("mariadb") {
            "strict-mysql"
        } else if scheme.eq_ignore_ascii_case("sqlite") {
            "strict-sqlite"
        } else {
            return crate::Error::from(error);
        };
    if !missing_driver {
        return crate::Error::from(error);
    }
    crate::Error::Validation(format!(
        "this build has no database driver for `{scheme}:` URLs; enable the `{feature}` feature \
         (or `drivers-all` for SQLite, PostgreSQL and MySQL/MariaDB) of `rullst` or `rullst-orm`, \
         whose default features include no database driver"
    ))
}

/// Reports a DSN that still contains a template placeholder such as
/// `[your-database-id]` or `[YOUR-PASSWORD]`. A bracketed IPv6 literal
/// host (RFC 3986, optionally with an RFC 6874 `%25` zone identifier) is
/// not a placeholder.
pub(super) fn has_placeholder_brackets(database_url: &str) -> bool {
    let mut rest = database_url;
    while let Some(open) = rest.find('[') {
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find(']') else {
            return false;
        };
        let literal = &after_open[..close];
        let address = literal
            .split_once('%')
            .map_or(literal, |(address, _)| address);
        if address.parse::<std::net::Ipv6Addr>().is_err() {
            return true;
        }
        // The `]` that closes this literal cannot open the next one.
        rest = &after_open[close..];
    }
    false
}

/// Rejects unconfigured placeholder URLs before they reach the driver
/// (e.g. the Turso template `libsql://[your-database-id].turso.io`, whose
/// brackets URL parsers read as an IPv6 literal).
pub(super) fn ensure_configured_dsn(database_url: &str) -> Result<(), crate::Error> {
    if has_placeholder_brackets(database_url) {
        return Err(crate::Error::Internal(
            "DATABASE_URL contains placeholder brackets like [your-database-id]. \
            Update your .env file with a real connection string."
                .to_string(),
        ));
    }
    Ok(())
}

/// Path and query string of a `sqlite:` DSN, or `None` for another scheme.
/// Only the scheme's own `//` is dropped, as SQLx does, so the absolute path
/// of `sqlite:////srv/app.db` stays absolute.
fn sqlite_parts(database_url: &str) -> Option<(&str, &str)> {
    if !database_url.starts_with("sqlite") {
        return None;
    }
    let rest = database_url
        .trim_start_matches("sqlite://")
        .trim_start_matches("sqlite:")
        .trim_start_matches("file:");
    Some(rest.split_once('?').unwrap_or((rest, "")))
}

/// The `mode` query parameter of a SQLite DSN, if any.
fn sqlite_mode(query: &str) -> Option<&str> {
    query.split('&').find_map(|parameter| {
        parameter
            .split_once('=')
            .filter(|(key, _)| key.eq_ignore_ascii_case("mode"))
            .map(|(_, mode)| mode)
    })
}

/// Reports a SQLite DSN naming an in-memory database (`:memory:` or
/// `mode=memory`), which exists only while one of its connections is open.
pub(super) fn is_sqlite_memory(database_url: &str) -> bool {
    sqlite_parts(database_url).is_some_and(|(path, query)| {
        path == ":memory:"
            || sqlite_mode(query).is_some_and(|mode| mode.eq_ignore_ascii_case("memory"))
    })
}

/// Touch-creates a missing SQLite database file and its directory, so drivers
/// without implicit `mode=rwc` support never hit `SQLITE_CANTOPEN`.
///
/// This happens only when the DSN permits creation: without a `mode`
/// parameter or with `mode=rwc`. An explicit `mode=ro`/`mode=rw` asks SQLite
/// to open an existing database, so a wrong or unmounted path stays an open
/// error instead of silently becoming a new empty database.
pub(super) fn prepare_sqlite_file(database_url: &str) {
    let Some((path_part, query)) = sqlite_parts(database_url) else {
        return;
    };
    if path_part.is_empty()
        || is_sqlite_memory(database_url)
        || sqlite_mode(query).is_some_and(|mode| !mode.eq_ignore_ascii_case("rwc"))
    {
        return;
    }
    // SQLx percent-decodes the path before opening it (sqlx-sqlite
    // `SqliteConnectOptions::from_db_and_params`), so the file prepared here
    // must be the decoded one; a path SQLx rejects is left to its error.
    let Some(decoded) = percent_decode_utf8(path_part) else {
        return;
    };
    let path = std::path::Path::new(&decoded);
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        let _ = std::fs::create_dir_all(parent);
    }
    if !path.exists() {
        let _ = std::fs::File::create(path);
    }
}

/// Percent-decodes a DSN path like `percent_encoding::percent_decode_str`
/// followed by a strict UTF-8 conversion: each `%` followed by two hex digits
/// becomes that byte and any other `%` stays literal. Returns `None` when the
/// decoded bytes are not UTF-8.
fn percent_decode_utf8(encoded: &str) -> Option<String> {
    fn hex_value(digit: u8) -> Option<u8> {
        char::from(digit)
            .to_digit(16)
            .and_then(|value| u8::try_from(value).ok())
    }
    let bytes = encoded.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while let Some(&byte) = bytes.get(index) {
        let escaped = (byte == b'%')
            .then(|| {
                let high = hex_value(*bytes.get(index + 1)?)?;
                let low = hex_value(*bytes.get(index + 2)?)?;
                Some((high << 4) | low)
            })
            .flatten();
        match escaped {
            Some(value) => {
                decoded.push(value);
                index += 3;
            }
            None => {
                decoded.push(byte);
                index += 1;
            }
        }
    }
    String::from_utf8(decoded).ok()
}

#[cfg(test)]
mod tests {
    use super::{
        connect_error, driver_for_url, ensure_configured_dsn, percent_decode_utf8,
        prepare_sqlite_file, sqlite_parts,
    };

    fn no_driver(scheme: &str) -> sqlx::Error {
        sqlx::Error::Configuration(format!("no driver found for URL scheme {scheme:?}").into())
    }

    #[test]
    fn a_missing_driver_names_the_feature_that_adds_it() {
        for (url, scheme, feature) in [
            ("postgres://app@db/app", "postgres", "strict-postgres"),
            ("PostgreSQL://app@db/app", "PostgreSQL", "strict-postgres"),
            ("mysql://app@db/app", "mysql", "strict-mysql"),
            ("mariadb://app@db/app", "mariadb", "strict-mysql"),
            ("sqlite::memory:", "sqlite", "strict-sqlite"),
            ("SQLite://data/app.db", "SQLite", "strict-sqlite"),
        ] {
            let error = connect_error(url, no_driver(&scheme.to_ascii_lowercase()));
            assert_eq!(
                error.to_string(),
                format!(
                    "Validation error: this build has no database driver for `{scheme}:` URLs; enable the `{feature}` feature (or `drivers-all` for SQLite, PostgreSQL and MySQL/MariaDB) of `rullst` or `rullst-orm`, whose default features include no database driver"
                ),
                "{url}"
            );
        }
    }

    #[test]
    fn other_connection_errors_are_unchanged() {
        // An unknown scheme has no feature to name.
        let unknown = connect_error("mssql://db/app", no_driver("mssql"));
        assert!(matches!(
            unknown,
            crate::Error::DatabaseError(ref message)
                if message.contains("no driver found for URL scheme \"mssql\"")
        ));
        let configuration = connect_error(
            "postgres://db/app",
            sqlx::Error::Configuration("invalid sslmode".into()),
        );
        assert!(matches!(
            configuration,
            crate::Error::DatabaseError(ref message) if message.contains("invalid sslmode")
        ));
        assert!(matches!(
            connect_error("sqlite::memory:", sqlx::Error::PoolTimedOut),
            crate::Error::DatabaseError(_)
        ));
        assert!(matches!(
            connect_error("postgres://db/app", sqlx::Error::RowNotFound),
            crate::Error::RecordNotFound
        ));
    }

    #[test]
    fn dsn_paths_decode_like_sqlx() {
        for (encoded, decoded) in [
            ("data/app.db", Some("data/app.db")),
            (
                "C:/Users/John%20Doe/app/data.db",
                Some("C:/Users/John Doe/app/data.db"),
            ),
            ("data%3Fdir/a%23b.db", Some("data?dir/a#b.db")),
            ("caf%C3%A9.db", Some("café.db")),
            ("100%.db", Some("100%.db")),
            ("bad%zz.db", Some("bad%zz.db")),
            ("tail%2", Some("tail%2")),
            ("%25", Some("%")),
            ("invalid%FF.db", None),
        ] {
            assert_eq!(
                percent_decode_utf8(encoded).as_deref(),
                decoded,
                "{encoded}"
            );
        }
    }

    #[test]
    fn dsn_paths_keep_the_slashes_sqlx_keeps() {
        for (url, path) in [
            ("sqlite:app.db", "app.db"),
            ("sqlite:/srv/app.db", "/srv/app.db"),
            ("sqlite://app.db", "app.db"),
            ("sqlite:///srv/app.db", "/srv/app.db"),
            ("sqlite:////srv/app.db", "//srv/app.db"),
            ("sqlite::memory:", ":memory:"),
            ("sqlite://:memory:", ":memory:"),
            ("sqlite:file:app.db", "app.db"),
        ] {
            assert_eq!(sqlite_parts(url), Some((path, "")), "{url}");
        }
        assert_eq!(
            sqlite_parts("sqlite:////srv/app.db?mode=rwc"),
            Some(("//srv/app.db", "mode=rwc"))
        );
        assert_eq!(sqlite_parts("postgres://db/app"), None);
    }

    #[test]
    fn driver_follows_the_dsn_scheme_and_its_aliases() {
        for (dsn, driver) in [
            ("postgres://app:pw@db/app", "postgres"),
            ("postgresql://app:pw@db/app", "postgres"),
            ("POSTGRES://app:pw@db/app", "postgres"),
            ("mysql://app:pw@db/app", "mysql"),
            ("mariadb://app:pw@db/app", "mysql"),
            ("MariaDB://app:pw@db/app", "mysql"),
            ("sqlite::memory:", "sqlite"),
            ("sqlite://data/app.db", "sqlite"),
            ("data/app.db", "sqlite"),
        ] {
            assert_eq!(driver_for_url(dsn), driver, "{dsn}");
        }
    }

    #[test]
    fn ipv6_literal_hosts_are_not_template_placeholders() {
        for dsn in [
            "postgres://app:pw@[2001:db8::10]:5432/app",
            "mysql://app:pw@[::1]/app",
            "postgres://app@[fe80::1%25eth0]:5432/app",
        ] {
            assert!(ensure_configured_dsn(dsn).is_ok(), "{dsn}");
        }
        for dsn in [
            "libsql://[your-database-id].turso.io",
            "postgres://app:[YOUR-PASSWORD]@db.example.com/app",
            "postgres://app@[::1]:5432/[database]",
        ] {
            assert!(
                matches!(ensure_configured_dsn(dsn), Err(crate::Error::Internal(_))),
                "{dsn}"
            );
        }
    }

    #[test]
    fn in_memory_dsns_never_create_a_file_named_after_them() {
        let marker = std::path::Path::new(":memory:");
        prepare_sqlite_file("sqlite::memory:");
        let created = marker.exists();
        if created {
            // Leave no file behind for the next run.
            let _ = std::fs::remove_file(marker);
        }
        assert!(!created, "sqlite::memory: created a `:memory:` file");
    }
}
