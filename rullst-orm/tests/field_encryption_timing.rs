//! Timing of configured field encryption with the key in the process
//! environment or in `./.env`. Ignored by default; run it with
//! `cargo test -p rullst-orm --release --test field_encryption_timing -- --ignored --nocapture`.
#![allow(clippy::expect_used, clippy::unwrap_used)]

use rullst_orm::privacy::{decrypt_model_field, encrypt_model_field};
use std::time::{Duration, Instant};

const KEYS: [&str; 3] = [
    "RULLST_ENCRYPTION_KEY",
    "RULLST_ENCRYPTION_KEY_ID",
    "RULLST_ENCRYPTION_KEYRING",
];
const KEY: &str = "0123456789abcdef0123456789abcdef";
const ROUNDS: u32 = 2_000;

/// A 40-line `.env` like an application's, plus `extra` lines.
fn dotenv(extra: &str) -> String {
    let mut content = String::new();
    for line in 0..40 {
        content.push_str(&format!(
            "APP_SETTING_{line}=\"value number {line} of the file\"\n"
        ));
    }
    content.push_str(extra);
    content
}

fn per_call(rounds: u32, mut call: impl FnMut()) -> Duration {
    let started = Instant::now();
    for _ in 0..rounds {
        call();
    }
    started.elapsed() / rounds
}

/// Waits until a just-written `.env` is older than the margin under which
/// the settings cache re-reads it, as an application's `.env` is.
fn settle() {
    std::thread::sleep(Duration::from_millis(2_100));
}

fn measure(label: &str) {
    let encrypted = encrypt_model_field("secret", "accounts", "token").unwrap();
    let encrypt = per_call(ROUNDS, || {
        encrypt_model_field("secret", "accounts", "token").unwrap();
    });
    let decrypt = per_call(ROUNDS, || {
        assert_eq!(
            decrypt_model_field(&encrypted, "accounts", "token").unwrap(),
            "secret"
        );
    });
    println!("{label}: encrypt {encrypt:?}/value, decrypt {decrypt:?}/value");
}

#[test]
#[ignore = "timing report; run on demand"]
fn configured_field_encryption_timing() {
    let project = std::env::temp_dir().join(format!(
        "rullst-orm-timing-{}-{}",
        std::process::id(),
        rand::random::<u64>()
    ));
    std::fs::create_dir_all(&project).unwrap();
    let original_dir = std::env::current_dir().unwrap();
    // The only test in its process: changing the working directory and the
    // key variables races with nothing.
    std::env::set_current_dir(&project).unwrap();
    for key in KEYS {
        unsafe { std::env::remove_var(key) };
    }

    unsafe { std::env::set_var("RULLST_ENCRYPTION_KEY", KEY) };
    measure("key in the process environment, no .env");
    std::fs::write(project.join(".env"), dotenv("")).unwrap();
    settle();
    measure("key in the process environment, 40-line .env");
    unsafe { std::env::remove_var("RULLST_ENCRYPTION_KEY") };
    std::fs::write(
        project.join(".env"),
        dotenv(&format!("RULLST_ENCRYPTION_KEY={KEY}\n")),
    )
    .unwrap();
    settle();
    measure("key only in a 41-line .env");

    std::env::set_current_dir(original_dir).unwrap();
    std::fs::remove_dir_all(&project).unwrap();
}
