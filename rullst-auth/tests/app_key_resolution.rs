use base64::{Engine as _, engine::general_purpose};
use rullst_auth::{
    AuthError, get_app_key, make_login_cookie, make_logout_cookie, parse_app_key_from_toml,
    validate_app_key,
};
use std::{
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    process::{Command, Output},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

const CHILD_CASE: &str = "RULLST_APP_KEY_TEST_CASE";
const STATE_ROOT: &str = "RULLST_APP_KEY_TEST_STATE";
const VALID_KEY: &str = "0123456789abcdefghijklmnopqrstuv";
const DOTENV_CANARY: &str = "sk_live_dotenv_redaction_canary_7Qx2";

/// `project/` is the child's current directory and `state/` its per-user
/// state directory, so no case reads or writes the real user state.
struct IsolatedDirectory(PathBuf);

impl IsolatedDirectory {
    fn new(case: &str) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after the Unix epoch")
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "rullst-auth-app-key-{}-{case}-{nonce}",
            std::process::id()
        ));
        fs::create_dir_all(path.join("project"))
            .expect("isolated test directory should be created");
        Self(path)
    }

    fn path(&self) -> PathBuf {
        self.0.join("project")
    }

    fn state(&self) -> PathBuf {
        self.0.join("state")
    }
}

impl Drop for IsolatedDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn run_isolated_case(case: &str, setup: impl FnOnce(&Path)) {
    let directory = IsolatedDirectory::new(case);
    setup(&directory.path());
    run_child(case, &directory, false);
}

/// Runs `case` in a child process. With `application`, the child is a copy
/// of this test binary outside the directory where Cargo writes it, which
/// `rullst-auth` treats as an application rather than a test harness.
fn run_child(case: &str, directory: &IsolatedDirectory, application: bool) -> Output {
    let mut executable = std::env::current_exe().expect("test executable should exist");
    if application {
        let copy = directory
            .0
            .join("bin")
            .join(executable.file_name().unwrap());
        if !copy.exists() {
            fs::create_dir_all(copy.parent().unwrap()).unwrap();
            fs::copy(&executable, &copy).expect("test executable should be copied");
        }
        executable = copy;
    }
    let mut command = Command::new(executable);
    command
        .arg("--exact")
        .arg("app_key_resolution_child")
        .arg("--nocapture")
        .env(CHILD_CASE, case)
        .env(STATE_ROOT, directory.state())
        .env("XDG_STATE_HOME", directory.state())
        .env("LOCALAPPDATA", directory.state())
        .env_remove("APP_KEY")
        .env_remove("APP_ENV")
        .env_remove("RULLST_ENV")
        .current_dir(directory.path());

    match case {
        "process_environment_precedes_dotenv"
        | "secure_cookie_in_production"
        | "process_environment_skips_malformed_dotenv" => {
            command.env("APP_KEY", VALID_KEY);
        }
        _ => {}
    }
    if matches!(
        case,
        "secure_cookie_in_production" | "process_environment_skips_malformed_dotenv"
    ) {
        command.env("RULLST_ENV", "production");
    }
    #[cfg(unix)]
    if case == "non_unicode_environment_is_rejected" {
        use std::{ffi::OsString, os::unix::ffi::OsStringExt};
        command.env("APP_ENV", OsString::from_vec(vec![0xff]));
    }

    #[cfg(target_os = "linux")]
    if case == "development_key_with_a_failing_stderr" {
        // Every write to `/dev/full` fails.
        let full = fs::OpenOptions::new().write(true).open("/dev/full");
        command.stderr(full.expect("/dev/full should open"));
    }

    let output = output_retrying_busy_executable(&mut command);

    assert!(
        output.status.success(),
        "case {case} failed\nstdout:\n{}\nstderr:\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

/// Runs `command`, retrying while Linux reports the executable as busy.
///
/// `run_child` copies the test binary and runs the copy. Another test thread
/// that forks while the copy is still open for writing holds that descriptor
/// until its child execs, and the kernel refuses to run a file open for writing
/// (`ETXTBSY`). The window is a few milliseconds, so a short retry is enough.
fn output_retrying_busy_executable(command: &mut Command) -> Output {
    let mut attempts = 0;
    loop {
        match command.output() {
            Err(error) if error.kind() == ErrorKind::ExecutableFileBusy && attempts < 50 => {
                attempts += 1;
                thread::sleep(Duration::from_millis(20));
            }
            result => return result.expect("isolated app-key test should start"),
        }
    }
}

#[test]
// TM-AUTH-02: secure environments reject missing/invalid application keys.
fn app_key_resolution_is_fail_closed_and_durable() {
    run_isolated_case("production_requires_key", |_| {});
    run_isolated_case("dotenv_precedes_production_failure", |directory| {
        fs::write(
            directory.join(".env"),
            format!("APP_KEY={VALID_KEY}\nRULLST_ENV=production\n"),
        )
        .expect("dotenv fixture should be written");
    });
    run_isolated_case("toml_key_is_accepted", |directory| {
        fs::write(
            directory.join("Rullst.toml"),
            format!("app_key = \"{VALID_KEY}\"\n[app]\nenv = \"production\"\n"),
        )
        .expect("Rullst.toml fixture should be written");
    });
    run_isolated_case("process_environment_precedes_dotenv", |directory| {
        fs::write(
            directory.join(".env"),
            "APP_KEY=abcdefghijklmnopqrstuvwxyz012345\nRULLST_ENV=production\n",
        )
        .expect("dotenv fixture should be written");
    });
    run_isolated_case("toml_environment_requires_key", |directory| {
        fs::write(
            directory.join("Rullst.toml"),
            "[app]\nenv = \"production\"\n",
        )
        .expect("Rullst.toml fixture should be written");
    });
    // A `key` of another table is not the application key.
    run_isolated_case("key_of_another_table_requires_key", |directory| {
        fs::write(
            directory.join("Rullst.toml"),
            format!("[app]\nenv = \"production\"\n[search]\nkey = \"{VALID_KEY}\"\n"),
        )
        .expect("Rullst.toml fixture should be written");
    });
    run_isolated_case("unreadable_toml_is_reported", |directory| {
        fs::create_dir(directory.join("Rullst.toml")).expect("directory fixture should be created");
    });
    #[cfg(unix)]
    run_isolated_case("non_unicode_environment_is_rejected", |_| {});
    run_isolated_case("secure_cookie_in_production", |_| {});
    run_isolated_case("persisted_development_key_is_reused", |directory| {
        let key: Vec<u8> = (0_u8..32).collect();
        fs::write(
            directory.join(".rullst_dev_key"),
            general_purpose::STANDARD.encode(key),
        )
        .expect("development key fixture should be written");
    });
    run_isolated_case("test_harness_keeps_the_key_in_memory", |_| {});
}

#[test]
// The development key never enters the source tree (13.0.0-alpha.5).
fn an_application_keeps_its_development_key_in_the_user_state_directory() {
    let directory = IsolatedDirectory::new("state");
    let created = run_child("development_key_is_created_privately", &directory, true);
    let warning = String::from_utf8_lossy(&created.stderr);
    let start = "⚠️  Rullst Security Warning: generated a development APP_KEY in ";
    let end = ".key (outside the project). Set APP_KEY in staging and production.\n";
    assert!(
        warning.starts_with(start) && warning.ends_with(end),
        "{warning}"
    );
    run_child("state_key_survives_restarts", &directory, true);
    let concurrent = IsolatedDirectory::new("concurrent");
    run_child("concurrent_first_calls_agree_on_one_key", &concurrent, true);
}

#[cfg(target_os = "linux")]
#[test]
fn a_development_key_is_created_when_stderr_fails() {
    let directory = IsolatedDirectory::new("failing-stderr");
    run_child("development_key_with_a_failing_stderr", &directory, true);
}

fn write_malformed_dotenv(directory: &Path) {
    // An unclosed quote makes dotenvy's parse error carry the rest of the file.
    fs::write(
        directory.join(".env"),
        format!(
            "RULLST_ENV=development
DATABASE_URL=\"postgres://unterminated\nSTRIPE_SECRET={DOTENV_CANARY}\n"
        ),
    )
    .expect("malformed dotenv fixture should be written");
}

#[test]
// TM-AUTH-02: configuration errors never echo `Rullst.toml` content.
fn malformed_rullst_toml_errors_are_redacted() {
    run_isolated_case("malformed_toml_is_redacted", |directory| {
        fs::write(
            directory.join("Rullst.toml"),
            format!("[app]\nenv = \"production\"\n[database]\nurl = \"postgres://owner:{DOTENV_CANARY}@db.example/app\n"),
        )
        .expect("malformed Rullst.toml fixture should be written");
    });
}

#[test]
// TM-AUTH-02: configuration errors never echo `.env` content.
fn malformed_dotenv_errors_are_redacted_and_skipped_when_selected_by_process() {
    run_isolated_case("malformed_dotenv_is_redacted", write_malformed_dotenv);
    run_isolated_case(
        "process_environment_skips_malformed_dotenv",
        write_malformed_dotenv,
    );
}

#[test]
fn documented_placeholder_app_keys_are_rejected() {
    assert!(matches!(
        validate_app_key(b"mock_0123456789abcdefghijklmnopq"),
        Err(AuthError::MissingAppKey(_))
    ));
}

#[test]
fn toml_app_key_parser_ignores_prefix_collisions() {
    let configured = parse_app_key_from_toml(
        "key_id = \"public-identifier-that-is-not-a-secret\"\n\
         app_key = \"actual-application-secret\"\n",
    );
    assert_eq!(
        configured.as_deref(),
        Some(b"actual-application-secret".as_slice())
    );

    let configured = parse_app_key_from_toml(
        "app_key_backup = \"stale-application-secret\"\n\
         key = \"active-application-secret\"\n",
    );
    assert_eq!(
        configured.as_deref(),
        Some(b"active-application-secret".as_slice())
    );
}

#[test]
fn legacy_toml_values_keep_existing_sessions_readable() {
    let existing_session = rullst_auth::encrypt_session(42, VALID_KEY.as_bytes())
        .expect("legacy effective key should encrypt the session");

    for name in ["app_key", "key"] {
        for suffix in ["=", "==", "=legacy-suffix"] {
            // 12.1.0 used only the value before the next '='. Changing this
            // extraction would silently rotate existing applications' keys.
            let configured =
                parse_app_key_from_toml(&format!("{name} = \"{VALID_KEY}{suffix}\"\n"))
                    .expect("legacy key field should be found");
            assert_eq!(configured, VALID_KEY.as_bytes());
            assert_eq!(
                rullst_auth::decrypt_session(&existing_session, &configured)
                    .expect("an existing session must remain readable"),
                42
            );
        }
    }
}

fn state_root() -> PathBuf {
    PathBuf::from(std::env::var_os(STATE_ROOT).expect("state root")).join("rullst")
}

/// The only key file in the state directory.
fn state_key_file() -> PathBuf {
    let files: Vec<PathBuf> = fs::read_dir(state_root().join("dev-keys"))
        .expect("development key directory")
        .map(|entry| entry.expect("directory entry").path())
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
    files.into_iter().next().unwrap()
}

fn state_key(file: &Path) -> Vec<u8> {
    general_purpose::STANDARD
        .decode(fs::read_to_string(file).expect("development key file"))
        .expect("development key should be base64")
}

#[test]
fn app_key_resolution_child() {
    let Ok(case) = std::env::var(CHILD_CASE) else {
        return;
    };

    match case.as_str() {
        "production_requires_key" => {
            // The parent removes all environment selectors; this case supplies
            // production through dotenv to exercise the same fallback parser.
            fs::write(".env", "RULLST_ENV=production\n")
                .expect("production dotenv fixture should be written");
            assert!(matches!(get_app_key(), Err(AuthError::MissingAppKey(_))));
        }
        "dotenv_precedes_production_failure"
        | "toml_key_is_accepted"
        | "process_environment_precedes_dotenv" => {
            assert_eq!(
                get_app_key().expect("configured key should resolve"),
                VALID_KEY.as_bytes()
            );
            assert_eq!(
                get_app_key().expect("configured key should be cached"),
                VALID_KEY.as_bytes()
            );
        }
        "toml_environment_requires_key" | "key_of_another_table_requires_key" => {
            assert!(matches!(get_app_key(), Err(AuthError::MissingAppKey(_))));
        }
        "unreadable_toml_is_reported" => {
            assert!(matches!(get_app_key(), Err(AuthError::General(_))));
        }
        #[cfg(unix)]
        "non_unicode_environment_is_rejected" => {
            assert!(matches!(get_app_key(), Err(AuthError::General(_))));
        }
        "secure_cookie_in_production" => {
            let cookie = make_login_cookie(42).expect("production cookie should be created");
            assert!(cookie.contains("; Secure"));
            assert!(make_logout_cookie().contains("; Secure"));
        }
        "persisted_development_key_is_reused" => {
            // The key file of earlier versions is still read, never moved.
            assert_eq!(
                get_app_key().expect("persisted development key should resolve"),
                (0_u8..32).collect::<Vec<_>>()
            );
            assert!(!state_root().exists());
        }
        "test_harness_keeps_the_key_in_memory" => {
            let generated = get_app_key().expect("development key should be generated");
            assert_eq!(generated.len(), 32);
            assert!(get_app_key().expect("cached key") == generated);
            assert!(!Path::new(".rullst_dev_key").exists());
            assert!(!state_root().exists());
        }
        "development_key_is_created_privately" => {
            let generated = get_app_key().expect("development key should be generated");
            assert_eq!(generated.len(), 32);
            assert!(!Path::new(".rullst_dev_key").exists());
            let file = state_key_file();
            let name = file.file_name().unwrap().to_str().unwrap();
            assert!(name.ends_with(".key") && name.len() == 36, "{name}");
            assert!(state_key(&file) == generated);

            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let mode = |path: &Path| {
                    fs::metadata(path)
                        .expect("development key metadata should exist")
                        .permissions()
                        .mode()
                        & 0o777
                };
                assert_eq!(mode(&file), 0o600);
                assert_eq!(mode(file.parent().unwrap()), 0o700);
            }
        }
        #[cfg(target_os = "linux")]
        "development_key_with_a_failing_stderr" => {
            use std::io::Write;
            assert!(writeln!(std::io::stderr(), "probe").is_err());
            let generated = get_app_key().expect("development key should be generated");
            assert!(state_key(&state_key_file()) == generated);
        }
        "state_key_survives_restarts" => {
            let file = state_key_file();
            assert!(get_app_key().expect("state key should resolve") == state_key(&file));
            assert_eq!(state_key_file(), file);
        }
        "concurrent_first_calls_agree_on_one_key" => {
            let start = std::sync::Arc::new(std::sync::Barrier::new(16));
            let callers: Vec<_> = (0..16)
                .map(|_| {
                    let start = std::sync::Arc::clone(&start);
                    std::thread::spawn(move || {
                        start.wait();
                        get_app_key().expect("development key should resolve")
                    })
                })
                .collect();
            let keys: Vec<Vec<u8>> = callers
                .into_iter()
                .map(|caller| caller.join().expect("caller thread"))
                .collect();
            let persisted = state_key(&state_key_file());
            // Compare without formatting key material into assertion output.
            assert!(keys.iter().all(|key| *key == persisted));
            assert!(get_app_key().expect("cached key") == persisted);
        }
        "malformed_dotenv_is_redacted" => {
            let error = get_app_key().expect_err("malformed dotenv must fail closed");
            for rendered in [error.to_string(), format!("{error:?}")] {
                assert!(!rendered.contains(DOTENV_CANARY), "{rendered}");
                assert!(!rendered.contains("postgres://"), "{rendered}");
            }
            assert!(matches!(error, AuthError::General(message) if message.contains(".env")));
            assert!(make_logout_cookie().contains("; Secure"));
        }
        "malformed_toml_is_redacted" => {
            let key_error = get_app_key().expect_err("malformed Rullst.toml must fail closed");
            let cookie_error =
                make_login_cookie(42).expect_err("malformed Rullst.toml must fail closed");
            for error in [key_error, cookie_error] {
                for rendered in [error.to_string(), format!("{error:?}")] {
                    assert!(!rendered.contains(DOTENV_CANARY), "{rendered}");
                    assert!(!rendered.contains("postgres://"), "{rendered}");
                    assert!(rendered.contains("line 4"), "{rendered}");
                }
            }
        }
        "process_environment_skips_malformed_dotenv" => {
            // Both selectors come from the process, so `.env` is not needed.
            let cookie = make_login_cookie(42).expect("process configuration should suffice");
            assert!(cookie.contains("; Secure"));
            assert!(make_logout_cookie().contains("; Secure"));
        }
        unexpected => panic!("unexpected isolated app-key case: {unexpected}"),
    }
}
