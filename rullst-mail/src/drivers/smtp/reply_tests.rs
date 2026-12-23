//! What counts as a delivery, and what the caller waits for.

use super::SmtpReuse;
use super::relay_fixture::{Relay, Script};
use super::reuse_tests::{message, reusing, send_all};
use crate::drivers::MailDriver;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

#[tokio::test]
async fn only_a_completed_reply_to_the_content_counts_as_delivery() {
    // The client reads the second 354 as the reply to the content, and would
    // read the refusal as the reply to its next command.
    let doubled = Script {
        data: Some("354 go\r\n354 go"),
        refuse_content: Some("550 refused"),
        ..Script::default()
    };
    let misplaced = Script {
        refuse_content: Some("354 go"),
        ..Script::default()
    };
    for script in [doubled, misplaced] {
        let relay = Relay::start(script);
        let driver = reusing(&relay);
        for number in 1..=2 {
            let error = driver.send(&message("lost")).await.unwrap_err();
            assert!(error.to_string().contains("may have accepted"), "{error}");
            // One copy each, and the connection is not used again.
            relay.wait_open(0).await;
            assert_eq!(relay.counters.contents.load(SeqCst), number);
            assert_eq!(relay.accepted(), number);
        }
        // Without reuse, lettre reports the same messages as errors.
        assert!(relay.driver("ada").send(&message("lost")).await.is_err());
    }
}

#[tokio::test]
async fn a_success_reply_of_the_wrong_kind_ends_the_session_before_the_content() {
    let auth = Script {
        auth: Some("354 go"),
        ..Script::default()
    };
    let data = Script {
        data: Some("250 ok"),
        ..Script::default()
    };
    for script in [auth, data] {
        let relay = Relay::start(script);
        let error = reusing(&relay).send(&message("1")).await.unwrap_err();
        assert!(error.to_string().contains("unexpected reply"), "{error}");
        relay.wait_open(0).await;
        assert!(relay.subjects().is_empty());
    }
}

/// The relay reads `QUIT` and never answers it.
#[tokio::test]
async fn the_result_of_a_message_does_not_wait_for_the_goodbye() {
    let script = Script {
        silent_quit: true,
        ..Script::default()
    };
    let refused = message("1").to("refused@example.com");
    for (email, delivered) in [(message("1"), true), (refused, false)] {
        let relay = Relay::start(script);
        let last = SmtpReuse::new().messages_per_connection(1).unwrap();
        let driver = relay.driver("ada").with_connection_reuse(last);
        let started = Instant::now();
        assert_eq!(driver.send(&email).await.is_ok(), delivered);
        assert!(started.elapsed() < Duration::from_secs(4));
        relay.wait_open(0).await;
        assert_eq!(relay.counters.quits.load(SeqCst), 1);
    }
}

/// What a relay on port 465 speaks; the port itself is privileged.
#[tokio::test]
async fn implicit_tls_works_with_and_without_reuse() {
    let script = Script {
        implicit_tls: true,
        ..Script::default()
    };
    let relay = Relay::start(script);
    send_all(&reusing(&relay), &["1", "2", "3"]).await;
    assert_eq!(relay.accepted(), 1);
    assert_eq!(relay.counters.authenticated.load(SeqCst), 1);

    send_all(&relay.driver("ada"), &["4", "5"]).await;
    assert_eq!(relay.accepted(), 3);
    assert_eq!(relay.subjects(), ["1", "2", "3", "4", "5"]);
}
