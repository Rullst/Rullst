//! Argon2id password hashing and verification helpers.

use super::MAX_PASSWORD_BYTES;
use crate::error::AuthError;
use argon2::{
    Argon2,
    password_hash::{PasswordHasher, PasswordVerifier, phc::PasswordHash},
};
use rullst_core::work_queue::WorkQueue;
use std::sync::LazyLock;

/// How many hashes and verifications [`hash_password_async`] and
/// [`verify_password_async`] run at once in this process: each holds about
/// 19 MiB and one CPU.
static PASSWORD_WORK: LazyLock<WorkQueue> =
    LazyLock::new(|| WorkQueue::new("rullst-auth-password", password_work_limit()));

/// One per available CPU, at least four.
fn password_work_limit() -> usize {
    std::thread::available_parallelism()
        .map_or(4, std::num::NonZeroUsize::get)
        .clamp(4, 1024)
}

/// Runs `work` on a thread of [`PASSWORD_WORK`], all of it in arrival order.
/// Work that has started counts towards the limit until it ends, also when
/// its caller was dropped. `None` when it did not finish.
async fn bounded<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    PASSWORD_WORK.run(0, |_| work()).await
}

/// Hashes a plain-text password using Argon2id with a cryptographically secure random salt.
pub fn hash_password(password: &str) -> Result<String, AuthError> {
    if password.len() > MAX_PASSWORD_BYTES {
        return Err(AuthError::PasswordHashError(
            "Password exceeds maximum length of 72 bytes".to_string(),
        ));
    }
    let argon2 = Argon2::default();
    argon2
        .hash_password(password.as_bytes())
        .map(|h| h.to_string())
        .map_err(|e| AuthError::PasswordHashError(e.to_string()))
}

/// Asynchronously hashes a plain-text password using Argon2id on a thread of its own (Tokio's blocking pool before 13.1.0).
/// This ensures the Tokio async runtime worker threads are not blocked by CPU-intensive password hashing.
///
/// Since 13.1.0 this function and [`verify_password_async`] together run at most
/// one hash per available CPU at once in a process (at least four), about 19 MiB each; further calls
/// wait in arrival order. A burst of calls therefore delays the ones after it in proportion to its
/// length, and the wait has no limit of its own: bound how many requests reach it with a rate limit,
/// and drop the future (a timeout) to give up waiting. The synchronous functions do not count
/// towards the limit.
///
/// In a test with a paused Tokio clock, call `tokio::time::resume()` first: the clock runs ahead
/// while this function is awaited, and every pending timer of the runtime can fire.
pub async fn hash_password_async(password: impl Into<String>) -> Result<String, AuthError> {
    let password = password.into();
    bounded(move || hash_password(&password))
        .await
        .ok_or_else(|| AuthError::PasswordHashError("the hash did not finish".to_string()))?
}

/// Verifies a plain-text password against a hashed Argon2 password.
pub fn verify_password(password: &str, hash: &str) -> bool {
    let parsed_hash_result = PasswordHash::new(hash);

    if password.len() > MAX_PASSWORD_BYTES {
        dummy_verify(Some(hash));
        return false;
    }

    if let Ok(parsed_hash) = parsed_hash_result {
        Argon2::default()
            .verify_password(password.as_bytes(), &parsed_hash)
            .is_ok()
    } else {
        false
    }
}

/// Asynchronously verifies a plain-text password against a hashed Argon2 password, on a thread of its own.
/// This prevents CPU-bound verification from stalling concurrent async HTTP request handling.
/// It waits for its turn as [`hash_password_async`] does, and in a test with a paused Tokio clock
/// it needs `tokio::time::resume()` first for the same reason.
pub async fn verify_password_async(password: impl Into<String>, hash: impl Into<String>) -> bool {
    let password = password.into();
    let hash = hash.into();
    bounded(move || verify_password(&password, &hash))
        .await
        .unwrap_or(false)
}

/// The hash [`dummy_verify`] checks when given none: Argon2id with the
/// current default parameters, so it costs what a real verification costs.
pub(super) const DUMMY_PASSWORD_HASH: &str =
    "$argon2id$v=19$m=19456,t=2,p=1$VE9CZ2d5dHVyWldOajNXZA$M0zU6o5hE/R6B+nJ9hX8+A";

/// Performs a dummy hash verification to equalize execution time and prevent timing attacks.
/// If a valid hash is provided, it uses it; otherwise, it falls back to a hardcoded dummy hash.
pub fn dummy_verify(hash: Option<&str>) {
    let hash_to_use = hash.unwrap_or(DUMMY_PASSWORD_HASH);
    if let Ok(parsed_hash) = PasswordHash::new(hash_to_use) {
        let _ = Argon2::default().verify_password("dummy_password".as_bytes(), &parsed_hash);
    }
}

/// Checks if an existing Argon2 password hash needs to be rehashed (e.g. because it was generated with older or weaker parameters).
pub fn needs_rehash(hash: &str) -> bool {
    let Ok(parsed_hash) = PasswordHash::new(hash) else {
        return true;
    };

    parsed_hash.algorithm.as_str() != "argon2id"
        || parsed_hash.version != Some(0x13)
        || parsed_hash.params.get_decimal("m") != Some(argon2::Params::DEFAULT_M_COST)
        || parsed_hash.params.get_decimal("t") != Some(argon2::Params::DEFAULT_T_COST)
        || parsed_hash.params.get_decimal("p") != Some(argon2::Params::DEFAULT_P_COST)
}

#[cfg(test)]
#[path = "password_tests.rs"]
mod tests;
