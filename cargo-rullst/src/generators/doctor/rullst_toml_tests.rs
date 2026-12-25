#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use super::super::report::Status;
use super::*;
use std::fs;

fn write(path: &Path, text: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn package(directory: &Path) {
    write(
        &directory.join("Cargo.toml"),
        "[package]\nname = \"app\"\nversion = \"0.1.0\"\n",
    );
}

fn summary(checks: &[Check]) -> Vec<(&'static str, Status, String)> {
    checks
        .iter()
        .map(|check| (check.id, check.status, check.detail.clone()))
        .collect()
}

#[test]
fn a_valid_file_passes_and_a_missing_one_adds_no_check() {
    let root = tempfile::tempdir().unwrap();
    package(root.path());
    assert!(checks(root.path()).is_empty());
    write(
        &root.path().join(FILE),
        "[app]\nbehavior = \"13.1\"\n[server]\nmax_connections = 64\n",
    );
    assert_eq!(
        summary(&checks(root.path())),
        [(ID, Status::Pass, "Rullst.toml: valid".to_string())]
    );
}

/// One invalid value per table fails with Core's message, which names the
/// setting; the fix says start-up refuses it.
#[test]
fn an_invalid_value_fails_with_the_setting_named() {
    for (text, expected) in [
        (
            "[app]\nbehavior = \"12\"\n",
            "Rullst.toml: failed to parse Rullst configuration: invalid configuration at line 2, column 12",
        ),
        (
            "[database]\nmax_connections = 0\n",
            "Rullst.toml: invalid database configuration: [database] max_connections must be at least 1",
        ),
        (
            "[security]\nrate_limit_ipv6_48_per_minute = 5000\n",
            "Rullst.toml: invalid security configuration: rate_limit_ipv6_48_per_minute = 5000 must be between 120 (the per-client limit of rullst_security::rate_limit_middleware) and 4096",
        ),
        (
            "[security]\nwaf_max_body_bytes_in_flight = 65536\n",
            "Rullst.toml: invalid security configuration: waf_max_body_bytes_in_flight = 65536 must be between 1048576 (1 MiB) and 1099511627776 (1 TiB)",
        ),
        (
            "[server]\nshutdown_drain_timeout_seconds = 86401\n",
            "Rullst.toml: invalid server configuration: [server] shutdown_drain_timeout_seconds must be from 1 to 86400 seconds, got 86401",
        ),
    ] {
        let found = file_checks(FILE, ConfigText::Text(text.to_string()));
        assert_eq!(
            summary(&found),
            [(ID, Status::Fail, expected.to_string())],
            "{text}"
        );
        assert!(
            found[0]
                .fix
                .as_deref()
                .unwrap()
                .starts_with("Server refuses to start")
        );
    }
    let journal = "[database]\nsqlite_journal_mode = \"memory\"\n";
    assert_eq!(
        summary(&file_checks(FILE, ConfigText::Text(journal.to_string()))),
        [(
            ID,
            Status::Fail,
            format!(
                "Rullst.toml: {}",
                crate::generators::rullst_toml::tests::journal_mode_error(journal)
            )
        )]
    );
}

#[test]
fn unknown_server_keys_and_an_ineffective_single_statement_save_warn() {
    let found = file_checks(
        "app/Rullst.toml",
        ConfigText::Text(
            "[server]\nmax_connection = 10\nport = 80\n[database]\nsingle_statement_save = true\n"
                .to_string(),
        ),
    );
    assert_eq!(
        summary(&found),
        [
            (ID, Status::Pass, "app/Rullst.toml: valid".to_string()),
            (
                "config.server_keys",
                Status::Warn,
                "app/Rullst.toml: `max_connection`, `port` are not settings Rullst knows; Server ignores them with a warning"
                    .to_string()
            ),
            (
                "config.single_statement_save",
                Status::Warn,
                "app/Rullst.toml: single_statement_save = true has no effect while the query timeout is on (query_timeout_seconds is not set, so 30 seconds): every save() keeps its transaction"
                    .to_string()
            ),
        ]
    );
    let one = file_checks(FILE, ConfigText::Text("[server]\nport = 80\n".to_string()));
    assert_eq!(
        one[1].detail,
        "Rullst.toml: `port` is not a setting Rullst knows; Server ignores it with a warning"
    );
    assert_eq!(one.len(), 2);
}

#[test]
fn unknown_database_and_security_keys_warn_for_their_table() {
    let found = file_checks(
        FILE,
        ConfigText::Text(
            "[database]\nquery_timeout_secs = 5\n[security]\ncsp_policy = \"\"\nhsts = true\n"
                .to_string(),
        ),
    );
    assert_eq!(
        summary(&found),
        [
            (ID, Status::Pass, "Rullst.toml: valid".to_string()),
            (
                "config.database_keys",
                Status::Warn,
                "Rullst.toml: `query_timeout_secs` is not a setting Rullst knows; Server ignores it with a warning"
                    .to_string()
            ),
            (
                "config.security_keys",
                Status::Warn,
                "Rullst.toml: `csp_policy`, `hsts` are not settings Rullst knows; Server ignores them with a warning"
                    .to_string()
            ),
        ]
    );
    for (check, table) in found[1..].iter().zip(["[database]", "[security]"]) {
        assert!(check.fix.as_deref().unwrap().contains(table));
    }
}

#[test]
fn the_single_statement_save_advice_follows_the_query_timeout() {
    let database = |text: &str| {
        rullst_core::config::RullstConfig::from_toml(text)
            .unwrap()
            .database
    };
    let unset =
        single_statement_save_advice(&database("[database]\nsingle_statement_save = true\n"))
            .unwrap();
    assert!(
        unset.1.contains("in code with Orm::set_query_timeout(0)"),
        "{}",
        unset.1
    );
    let set = single_statement_save_advice(&database(
        "[database]\nsingle_statement_save = true\nquery_timeout_seconds = 5\n",
    ))
    .unwrap();
    assert!(set.0.contains("(query_timeout_seconds = 5)"), "{}", set.0);
    assert!(set.1.contains("after the pool starts"), "{}", set.1);
    assert!(
        set.1
            .starts_with("Set query_timeout_seconds = 0 under [database]")
    );
    for quiet in [
        "[database]\nsingle_statement_save = true\nquery_timeout_seconds = 0\n",
        "[database]\nsingle_statement_save = false\nquery_timeout_seconds = 5\n",
        "[database]\nquery_timeout_seconds = 5\n",
    ] {
        assert_eq!(
            single_statement_save_advice(&database(quiet)),
            None,
            "{quiet}"
        );
    }
}

#[test]
fn a_file_the_doctor_cannot_read_is_named() {
    let root = tempfile::tempdir().unwrap();
    package(root.path());
    fs::create_dir(root.path().join(FILE)).unwrap();
    assert_eq!(
        summary(&checks(root.path())),
        [(ID, Status::Fail, "Rullst.toml: is not a file".to_string())]
    );
    fs::remove_dir(root.path().join(FILE)).unwrap();
    fs::write(root.path().join(FILE), [0xff, 0xfe, b'\n']).unwrap();
    assert_eq!(
        read(root.path()),
        ConfigText::Unreadable("is not UTF-8 text")
    );
    // A file without read permission, and one in a directory that may not
    // be searched, which `Server` takes for no file.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = root.path().join(FILE);
        fs::write(&path, "[app]\n").unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
        // A superuser reads it anyway.
        if fs::read(&path).is_err() {
            assert_eq!(
                read(root.path()),
                ConfigText::Unreadable("could not be read")
            );
        }
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        let closed = root.path().join("closed");
        fs::create_dir(&closed).unwrap();
        fs::write(closed.join(FILE), "[app]\n").unwrap();
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::metadata(closed.join(FILE)).is_err() {
            assert!(!closed.join(FILE).exists());
            assert_eq!(read(&closed), ConfigText::Inaccessible);
            assert_eq!(
                summary(&file_checks("closed/Rullst.toml", read(&closed))),
                [(
                    ID,
                    Status::Warn,
                    "closed/Rullst.toml: could not be looked up; Server starts as if there were none"
                        .to_string()
                )]
            );
        }
        fs::set_permissions(&closed, fs::Permissions::from_mode(0o755)).unwrap();
    }
    // Through a file: no such file on Windows, an error on Unix; `Server`
    // sees no file either way.
    let through = read(&root.path().join("Cargo.toml"));
    assert!(
        matches!(through, ConfigText::Missing | ConfigText::Inaccessible),
        "{through:?}"
    );
    let mut large = "[app]\n#".to_string();
    large.push_str(&"x".repeat(usize::try_from(MAX_BYTES).unwrap() - large.len()));
    fs::write(root.path().join(FILE), &large).unwrap();
    assert!(matches!(read(root.path()), ConfigText::Text(_)));
    large.push('x');
    fs::write(root.path().join(FILE), &large).unwrap();
    let found = checks(root.path());
    assert_eq!(
        summary(&found),
        [(
            ID,
            Status::Warn,
            "Rullst.toml: larger than 1 MiB; not checked".to_string()
        )]
    );
}

/// In a workspace the root's file and every member's are checked, each
/// named from the workspace root; `dir/*` members are expanded and
/// `exclude`d ones left out.
#[test]
fn every_rullst_toml_of_a_workspace_is_checked() {
    let root = tempfile::tempdir().unwrap();
    write(
        &root.path().join("Cargo.toml"),
        "[workspace]\nmembers = [\"app\", \"crates/*\", \"odd/?\"]\nexclude = [\"crates/skip\"]\n",
    );
    for member in ["app", "crates/worker", "crates/skip", "odd/x"] {
        package(&root.path().join(member));
        write(
            &root.path().join(member).join(FILE),
            "[server]\nmax_connections = 0\n",
        );
    }
    write(&root.path().join("crates/notes/README"), "not a package");
    write(
        &root.path().join("app").join(FILE),
        "[app]\nenv = \"production\"\n",
    );
    write(&root.path().join(FILE), "[database]\nmax_connections = 0\n");

    let (base, found) = directories(&root.path().join("app"));
    assert_eq!(base, root.path());
    assert_eq!(
        found,
        [
            root.path().to_path_buf(),
            root.path().join("app"),
            root.path().join("crates/worker"),
        ]
    );
    let statuses: Vec<_> = checks(&root.path().join("app"))
        .into_iter()
        .map(|check| (check.status, check.detail))
        .collect();
    assert_eq!(
        statuses,
        [
            (
                Status::Fail,
                "Rullst.toml: invalid database configuration: [database] max_connections must be at least 1"
                    .to_string()
            ),
            (Status::Pass, "app/Rullst.toml: valid".to_string()),
            (
                Status::Fail,
                "crates/worker/Rullst.toml: invalid server configuration: [server] max_connections must be from 1 to 1048576, got 0"
                    .to_string()
            ),
        ]
    );
    // From the virtual root itself, the same files.
    assert_eq!(checks(root.path()).len(), 3);
    // A package outside any workspace checks its own file only.
    let alone = tempfile::tempdir().unwrap();
    package(alone.path());
    assert_eq!(
        directories(alone.path()),
        (alone.path().to_path_buf(), vec![alone.path().to_path_buf()])
    );
}

#[test]
fn a_waf_body_bound_without_a_body_deadline_warns() {
    let bound = "[security]\nwaf_max_body_bytes_in_flight = 268435456\n";
    let found = file_checks(FILE, ConfigText::Text(bound.to_string()));
    assert_eq!(
        summary(&found),
        [
            (ID, Status::Pass, "Rullst.toml: valid".to_string()),
            (
                "config.waf_body_bytes",
                Status::Warn,
                "Rullst.toml: waf_max_body_bytes_in_flight is set without [server] request_body_timeout_seconds: a body that stops arriving keeps its bytes counted until its connection closes"
                    .to_string()
            ),
        ]
    );
    let with_deadline = format!("{bound}[server]\nrequest_body_timeout_seconds = 30\n");
    assert_eq!(file_checks(FILE, ConfigText::Text(with_deadline)).len(), 1);
    let deadline_only = "[server]\nrequest_body_timeout_seconds = 30\n";
    assert_eq!(
        file_checks(FILE, ConfigText::Text(deadline_only.to_string())).len(),
        1
    );
}
