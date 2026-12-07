//! `TursoOrm::init_from_env` preserves the development offline fallback on an empty URL.
#![cfg(feature = "turso")]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use rullst_orm::polyglot::TursoOrm;

#[tokio::test]
async fn init_from_env_allows_empty_url_when_secure_defaults_are_disabled() {
    let path = std::env::temp_dir().join(format!(
        "rullst-turso-env-dev-{}-{}.db",
        std::process::id(),
        rand::random::<u64>()
    ));
    let _ = std::fs::remove_file(&path);
    // This is the only test in its process, so no other thread reads these
    // variables while they change.
    unsafe {
        std::env::remove_var("TURSO_DATABASE_URL");
        std::env::set_var("TURSO_OFFLINE_PATH", &path);
        std::env::remove_var("TURSO_AUTH_TOKEN");
    }
    TursoOrm::init_from_env()
        .await
        .expect("development empty URL fallback");
    assert!(TursoOrm::store().unwrap().is_offline());
    assert!(
        path.exists(),
        "the offline database is a file at TURSO_OFFLINE_PATH"
    );
    let _ = std::fs::remove_file(path);
}
