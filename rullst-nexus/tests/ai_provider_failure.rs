//! A configured provider that fails, or a configuration that cannot be read,
//! is reported as such; the offline schema helper answers only when no
//! provider is configured. The process environment is global, so this binary
//! holds a single test that sets it first.
#![cfg(feature = "ai")]
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;
use support::{authenticated_test_router, local_request};

use axum::body::Body;
use axum::http::StatusCode;
use rullst_nexus::Nexus;
use tower::ServiceExt;

async fn ask(message: &str) -> String {
    let csrf = "nexus_provider_failure_csrf";
    let response = authenticated_test_router(Nexus::new())
        .oneshot(
            local_request()
                .method("POST")
                .uri("/chat/query")
                .header("Content-Type", "application/x-www-form-urlencoded")
                .header("Cookie", format!("rullst_csrf={csrf}"))
                .header("X-CSRF-Token", csrf)
                .body(Body::from(format!("message={message}")))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    String::from_utf8(body.to_vec()).unwrap()
}

#[tokio::test]
async fn a_failing_provider_is_reported_instead_of_the_offline_helper() {
    // SAFETY: this binary runs no other test, so nothing reads the
    // environment concurrently. Port 9 (discard) on loopback is closed on
    // test machines, so the provider fails without leaving the host.
    unsafe {
        std::env::set_var("OLLAMA_HOST", "http://127.0.0.1:9");
        std::env::set_var("OLLAMA_MODEL", "nexus-test");
    }
    let answer = ask("how+many+users").await;
    assert!(
        answer.contains("The configured AI provider did not answer (no response)."),
        "{answer}"
    );
    assert!(!answer.contains("SELECT COUNT"), "{answer}");
    assert!(!answer.contains("Offline Schema Assistant"), "{answer}");

    // An unreadable configuration is reported too.
    unsafe {
        std::env::remove_var("OLLAMA_HOST");
        std::env::set_var("OPENAI_BASE_URL", "https://llm.example.com/v1");
    }
    let answer = ask("how+many+users").await;
    assert!(
        answer.contains("The AI provider configuration is incomplete or invalid;"),
        "{answer}"
    );
    assert!(!answer.contains("SELECT COUNT"), "{answer}");

    // With no provider at all, the offline helper still answers.
    unsafe { std::env::remove_var("OPENAI_BASE_URL") };
    let answer = ask("show+tables").await;
    assert!(answer.contains("Registered Database Models"), "{answer}");
    assert!(!answer.contains("did not answer"), "{answer}");
    assert!(!answer.contains("incomplete or invalid"), "{answer}");
}
