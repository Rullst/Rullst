use super::connection::{Endpoint, Failure, deliver_within};
use super::relay_fixture::{Relay, Script};
use super::{SmtpDriver, SmtpReuse};
use crate::drivers::MailDriver;
use crate::error::MailError;
use crate::message::Message;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use std::time::{Duration, Instant};

pub(super) fn message(subject: &str) -> Message {
    Message::new()
        .from("team@example.com")
        .to("ada@example.com")
        .subject(subject)
        .text("body")
}

pub(super) fn reusing(relay: &Relay) -> SmtpDriver {
    relay.driver("ada").with_connection_reuse(SmtpReuse::new())
}

pub(super) async fn send_all(driver: &SmtpDriver, subjects: &[&str]) {
    for subject in subjects {
        driver.send(&message(subject)).await.unwrap();
    }
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

#[tokio::test]
async fn without_reuse_every_message_opens_and_closes_its_own_connection() {
    let relay = Relay::start(Script::default());
    let driver = relay.driver("ada");
    send_all(&driver, &["1", "2", "3"]).await;

    assert_eq!(relay.accepted(), 3);
    assert_eq!(driver.connections_opened(), 3);
    assert_eq!(relay.counters.authenticated.load(SeqCst), 3);
    // Closed while the driver is still alive.
    relay.wait_open(0).await;
    assert_eq!(relay.counters.quits.load(SeqCst), 3);
    assert_eq!(relay.counters.most_open.load(SeqCst), 1);
    assert_eq!(relay.subjects(), ["1", "2", "3"]);
}

#[tokio::test]
async fn with_reuse_messages_share_one_connection_until_the_driver_is_dropped() {
    let relay = Relay::start(Script::default());
    let driver = reusing(&relay);
    send_all(&driver, &["1", "2", "3", "4", "5"]).await;

    assert_eq!(relay.accepted(), 1);
    assert_eq!(driver.connections_opened(), 1);
    assert_eq!(relay.counters.authenticated.load(SeqCst), 1);
    assert_eq!(relay.subjects(), ["1", "2", "3", "4", "5"]);
    relay.wait_open(1).await;
    drop(driver);
    relay.wait_open(0).await;
}

#[tokio::test]
async fn a_connection_closed_or_refused_before_the_content_is_replaced_once() {
    let closing = Script {
        close_after: Some(1),
        ..Script::default()
    };
    let ended = Script {
        second_mail: Some("421 too many messages"),
        ..Script::default()
    };
    let limited = Script {
        second_mail: Some("451 session limit"),
        ..Script::default()
    };
    let dropped = Script {
        second_rcpt: Some(""),
        ..Script::default()
    };
    let ended_late = Script {
        second_rcpt: Some("421 shutting down"),
        ..Script::default()
    };
    // Success replies of the wrong kind: the relay is out of step.
    let misplaced_mail = Script {
        second_mail: Some("354 go"),
        ..Script::default()
    };
    let misplaced_rcpt = Script {
        second_rcpt: Some("354 go"),
        ..Script::default()
    };
    for script in [
        closing,
        ended,
        limited,
        dropped,
        ended_late,
        misplaced_mail,
        misplaced_rcpt,
    ] {
        let relay = Relay::start(script);
        let driver = reusing(&relay);
        send_all(&driver, &["1", "2", "3"]).await;
        assert_eq!(relay.accepted(), 3);
        assert_eq!(relay.subjects(), ["1", "2", "3"]);
        assert_eq!(relay.counters.contents.load(SeqCst), 3);
    }
}

#[tokio::test]
async fn a_session_the_relay_ended_closes_the_other_idle_connections_too() {
    let relay = Relay::start(Script {
        second_mail: Some("421 shutting down"),
        hold: Some(Duration::from_millis(100)),
        ..Script::default()
    });
    let driver = reusing(&relay);
    let (one, two) = (message("1"), message("2"));
    let (first, second) = tokio::join!(driver.send(&one), driver.send(&two));
    first.unwrap();
    second.unwrap();
    relay.wait_open(2).await;
    driver.send(&message("3")).await.unwrap();
    assert_eq!(relay.accepted(), 3);
    // Only the connection opened for the third message is left.
    relay.wait_open(1).await;
}

#[tokio::test]
async fn an_idle_connection_that_no_longer_answers_is_replaced() {
    let relay = Relay::start(Script {
        silent_noop: true,
        ..Script::default()
    });
    let driver = reusing(&relay);
    driver.send(&message("1")).await.unwrap();
    let started = Instant::now();
    driver.send(&message("2")).await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(20));
    assert_eq!(relay.accepted(), 2);
    assert_eq!(relay.subjects(), ["1", "2"]);
}

#[tokio::test]
async fn a_connection_lost_with_the_content_is_an_error_and_never_a_second_copy() {
    // The first message uses a new connection, the second a reused one.
    for number in [1, 2] {
        for whole in [true, false] {
            let relay = Relay::start(Script {
                drop_content: whole.then_some(number),
                drop_mid_content: (!whole).then_some(number),
                ..Script::default()
            });
            let driver = reusing(&relay);
            for earlier in 1..number {
                driver.send(&message(&earlier.to_string())).await.unwrap();
            }
            let error = driver.send(&message("lost")).await.unwrap_err();
            assert!(
                error.to_string().contains("may have accepted"),
                "unexpected error: {error}"
            );
            assert_eq!(relay.counters.contents.load(SeqCst), number);
            assert_eq!(relay.accepted(), 1);

            // The lost connection is not used again.
            driver.send(&message("next")).await.unwrap();
            assert_eq!(relay.accepted(), 2);
            assert!(!relay.subjects().contains(&"lost".to_string()));
        }
    }
}

#[tokio::test]
async fn a_refused_recipient_is_not_retried_and_does_not_disturb_the_next_message() {
    let relay = Relay::start(Script::default());
    let driver = reusing(&relay);
    driver.send(&message("1")).await.unwrap();
    let refused = message("2").to("refused@example.com");
    let error = driver.send(&refused).await.unwrap_err();
    assert!(matches!(error, MailError::SendError(_)), "{error}");
    assert_eq!(relay.accepted(), 1);
    // It said goodbye while the driver is still alive.
    relay.wait_open(0).await;
    assert_eq!(relay.counters.quits.load(SeqCst), 1);
    driver.send(&message("3")).await.unwrap();
    assert_eq!(relay.accepted(), 2);
    assert_eq!(relay.subjects(), ["1", "3"]);
}

#[tokio::test]
async fn refused_content_is_an_answer_and_not_an_uncertain_delivery() {
    let relay = Relay::start(Script {
        refuse_content: Some("554 spam"),
        ..Script::default()
    });
    let error = reusing(&relay).send(&message("1")).await.unwrap_err();
    assert!(matches!(error, MailError::SendError(_)), "{error}");
    assert_eq!(relay.counters.contents.load(SeqCst), 1);
}

#[tokio::test]
async fn an_international_message_announces_the_extensions_it_needs() {
    let relay = Relay::start(Script {
        international: true,
        ..Script::default()
    });
    let driver = reusing(&relay);
    let envelope = lettre::address::Envelope::new(
        Some("team@example.com".parse().unwrap()),
        vec!["adé@example.com".parse().unwrap()],
    )
    .unwrap();
    let mut connection = Endpoint::of(&driver).unwrap().open().await.unwrap();
    let email = "Subject: é\r\n\r\nbody".as_bytes();
    deliver_within(Duration::from_secs(30), &mut connection, &envelope, email)
        .await
        .unwrap();
    let mails = relay.counters.mails.lock().unwrap().clone();
    assert_eq!(
        mails,
        ["MAIL FROM:<team@example.com> SMTPUTF8 BODY=8BITMIME"]
    );
}

#[tokio::test]
async fn a_message_the_relay_cannot_carry_is_refused_before_it_is_sent() {
    let relay = Relay::start(Script::default());
    let driver = reusing(&relay);
    let eight_bit = lettre::address::Envelope::new(
        Some("team@example.com".parse().unwrap()),
        vec!["ada@example.com".parse().unwrap()],
    )
    .unwrap();
    let mut connection = Endpoint::of(&driver).unwrap().open().await.unwrap();
    let limit = Duration::from_secs(30);
    let error = deliver_within(limit, &mut connection, &eight_bit, "é".as_bytes())
        .await
        .unwrap_err();
    assert!(matches!(&error, Failure::Refused(error) if error.to_string().contains("8BITMIME")));

    let international = lettre::address::Envelope::new(
        Some("team@example.com".parse().unwrap()),
        vec!["adé@example.com".parse().unwrap()],
    )
    .unwrap();
    let error = deliver_within(limit, &mut connection, &international, b"plain")
        .await
        .unwrap_err();
    assert!(matches!(&error, Failure::Refused(error) if error.to_string().contains("SMTPUTF8")));
    assert_eq!(relay.counters.contents.load(SeqCst), 0);
}

#[tokio::test]
async fn a_relay_that_stops_answering_ends_the_delivery_as_uncertain() {
    let relay = Relay::start(Script {
        hold: Some(Duration::from_secs(60)),
        ..Script::default()
    });
    let driver = reusing(&relay);
    let envelope = lettre::address::Envelope::new(
        Some("team@example.com".parse().unwrap()),
        vec!["ada@example.com".parse().unwrap()],
    )
    .unwrap();
    let mut connection = Endpoint::of(&driver).unwrap().open().await.unwrap();
    let limit = Duration::from_millis(200);
    let error = deliver_within(
        limit,
        &mut connection,
        &envelope,
        b"Subject: slow\r\n\r\nbody",
    )
    .await
    .unwrap_err();
    assert!(matches!(error, Failure::Uncertain(_)));
}

#[tokio::test]
async fn a_failed_login_or_certificate_leaves_no_connection_behind() {
    let relay = Relay::start(Script::default());
    let refused = relay
        .driver("refused")
        .with_connection_reuse(SmtpReuse::new());
    let untrusting = relay
        .untrusting_driver("ada")
        .with_connection_reuse(SmtpReuse::new());
    for driver in [refused, untrusting] {
        let before = relay.accepted();
        for _ in 0..2 {
            let error = driver.send(&message("never")).await.unwrap_err();
            let text = format!("{error} {error:?}");
            assert!(!text.contains("correct horse"), "{text}");
        }
        assert_eq!(relay.accepted(), before + 2);
        relay.wait_open(0).await;
    }
    assert!(relay.subjects().is_empty());
}

#[tokio::test]
async fn a_cancelled_send_closes_its_connection() {
    let relay = Relay::start(Script {
        hold: Some(Duration::from_millis(300)),
        ..Script::default()
    });
    let one = SmtpReuse::new().max_connections(1).unwrap();
    let driver = relay.driver("ada").with_connection_reuse(one);
    driver.send(&message("1")).await.unwrap();
    let second = message("2");
    let send = tokio::time::timeout(Duration::from_millis(100), driver.send(&second));
    assert!(send.await.is_err());
    // The only permit is free again, and the next message gets its own reply.
    driver.send(&message("3")).await.unwrap();
    assert_eq!(relay.accepted(), 2);
    assert_eq!(relay.subjects().last().unwrap(), "3");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_sends_never_open_more_than_the_maximum() {
    let relay = Relay::start(Script {
        hold: Some(Duration::from_millis(20)),
        ..Script::default()
    });
    let two = SmtpReuse::new().max_connections(2).unwrap();
    let driver = Arc::new(relay.driver("ada").with_connection_reuse(two));
    let sends: Vec<_> = (0..24)
        .map(|number| {
            let driver = Arc::clone(&driver);
            tokio::spawn(async move { driver.send(&message(&number.to_string())).await })
        })
        .collect();
    for send in sends {
        send.await.unwrap().unwrap();
    }
    assert_eq!(relay.counters.most_open.load(SeqCst), 2);
    assert_eq!(relay.accepted(), 2);
    let mut subjects: Vec<u32> = relay
        .subjects()
        .iter()
        .map(|subject| subject.parse().unwrap())
        .collect();
    subjects.sort_unstable();
    assert_eq!(subjects, (0..24).collect::<Vec<_>>());
}

#[test]
fn a_connection_is_reused_only_on_the_runtime_that_opened_it() {
    let relay = Relay::start(Script::default());
    let one = SmtpReuse::new().max_connections(1).unwrap();
    let driver = relay.driver("ada").with_connection_reuse(one);

    let first = runtime();
    first.block_on(send_all(&driver, &["1", "2"]));
    assert_eq!(relay.accepted(), 1);

    // The first runtime is alive but idle: its connection makes room.
    let second = runtime();
    second.block_on(async {
        driver.send(&message("3")).await.unwrap();
        relay.wait_open(1).await;
    });
    assert_eq!(relay.accepted(), 2);

    // The runtime of the idle connection is gone.
    drop(second);
    first.block_on(send_all(&driver, &["4", "5"]));
    assert_eq!(relay.accepted(), 3);
    assert_eq!(relay.subjects(), ["1", "2", "3", "4", "5"]);

    // Dropping the driver outside every runtime closes the connection.
    drop(first);
    drop(driver);
    runtime().block_on(relay.wait_open(0));
}

#[test]
fn another_runtime_takes_only_the_room_it_needs() {
    let relay = Relay::start(Script {
        hold: Some(Duration::from_millis(100)),
        ..Script::default()
    });
    let limits = SmtpReuse::new()
        .max_connections(2)
        .and_then(|limits| limits.idle_timeout(Duration::from_secs(3)))
        .unwrap();
    let driver = relay.driver("ada").with_connection_reuse(limits);
    let first = runtime();
    first.block_on(async {
        let (one, two) = (message("1"), message("2"));
        let (one, two) = tokio::join!(driver.send(&one), driver.send(&two));
        one.unwrap();
        two.unwrap();
    });
    assert_eq!(relay.accepted(), 2);

    let second = runtime();
    second.block_on(async {
        driver.send(&message("3")).await.unwrap();
        // One of the first runtime's connections and the new one.
        relay.wait_open(2).await;
    });
    assert_eq!(relay.accepted(), 3);

    // The connection that stayed still says goodbye when its time is over.
    first.block_on(relay.wait_open(1));
    assert_eq!(relay.counters.quits.load(SeqCst), 1);
}

#[tokio::test]
async fn changed_settings_close_the_idle_connections() {
    let relay = Relay::start(Script::default());
    let other = Relay::start(Script::default());
    let mut driver = reusing(&relay);
    driver.send(&message("1")).await.unwrap();

    driver.username = Some("grace".to_string());
    driver.send(&message("2")).await.unwrap();
    relay.wait_open(1).await;
    driver.password = Some("new password".to_string());
    driver.send(&message("3")).await.unwrap();
    relay.wait_open(1).await;
    assert_eq!(relay.accepted(), 3);
    {
        let delivered = relay.counters.delivered.lock().unwrap();
        let logins: Vec<_> = delivered.iter().map(|(login, _)| login.as_str()).collect();
        assert_eq!(logins, ["ada", "grace", "grace"]);
    }

    driver.port = other.port;
    driver.fixture = other.driver("grace").fixture;
    driver.send(&message("4")).await.unwrap();
    assert_eq!(other.subjects(), ["4"]);
    relay.wait_open(0).await;

    driver.host = "localhost".to_string();
    // The fixture's certificate names 127.0.0.1 only.
    driver.send(&message("5")).await.unwrap_err();
    other.wait_open(0).await;
}

#[tokio::test]
async fn an_unused_connection_says_goodbye_after_the_idle_time() {
    let relay = Relay::start(Script::default());
    let limits = SmtpReuse::new()
        .idle_timeout(Duration::from_secs(1))
        .unwrap();
    let driver = relay.driver("ada").with_connection_reuse(limits);
    driver.send(&message("1")).await.unwrap();
    relay.wait_open(0).await;
    assert_eq!(relay.counters.quits.load(SeqCst), 1);
    driver.send(&message("2")).await.unwrap();
    assert_eq!(relay.accepted(), 2);
}

#[test]
fn an_expired_connection_is_not_reused_when_its_timer_did_not_run() {
    let relay = Relay::start(Script::default());
    let limits = SmtpReuse::new()
        .idle_timeout(Duration::from_secs(1))
        .unwrap();
    let driver = relay.driver("ada").with_connection_reuse(limits);
    let stalled = runtime();
    stalled.block_on(driver.send(&message("1"))).unwrap();
    // Nothing polls the runtime meanwhile.
    std::thread::sleep(Duration::from_millis(1_100));
    stalled.block_on(driver.send(&message("2"))).unwrap();
    assert_eq!(relay.accepted(), 2);
}

#[tokio::test]
async fn a_connection_carries_no_more_than_its_number_of_messages() {
    let relay = Relay::start(Script::default());
    let limits = SmtpReuse::new().messages_per_connection(2).unwrap();
    let driver = relay.driver("ada").with_connection_reuse(limits);
    send_all(&driver, &["1", "2", "3", "4", "5"]).await;
    assert_eq!(relay.accepted(), 3);
    relay.wait_open(1).await;
    assert_eq!(relay.counters.quits.load(SeqCst), 2);
}

#[test]
fn the_driver_keeps_the_auto_traits_it_had_before_reuse() {
    fn check<T: Send + Sync + Unpin + std::panic::UnwindSafe + std::panic::RefUnwindSafe>() {}
    check::<SmtpDriver>();
}

#[test]
fn limits_are_validated() {
    let seconds = |seconds| SmtpReuse::new().idle_timeout(Duration::from_secs(seconds));
    for accepted in [
        SmtpReuse::new().max_connections(1),
        SmtpReuse::new().max_connections(100),
        SmtpReuse::new().messages_per_connection(1),
        SmtpReuse::new().messages_per_connection(10_000),
        seconds(1),
        seconds(600),
    ] {
        accepted.unwrap();
    }
    for refused in [
        SmtpReuse::new().max_connections(0),
        SmtpReuse::new().max_connections(101),
        SmtpReuse::new().messages_per_connection(0),
        SmtpReuse::new().messages_per_connection(10_001),
        seconds(0),
        seconds(601),
        seconds(u64::MAX),
        SmtpReuse::new().idle_timeout(Duration::from_millis(1_500)),
    ] {
        assert!(matches!(refused, Err(MailError::ConfigError(_))));
    }
}

/// `cargo test -p rullst-mail --release --features mail-smtp -- --ignored --nocapture per_message_time`
#[tokio::test]
#[ignore = "a measurement, not a check"]
async fn per_message_time_with_and_without_reuse() {
    let relay = Relay::start(Script::default());
    let (single, reused) = (relay.driver("ada"), reusing(&relay));
    for round in 1..=3 {
        for (name, driver) in [("one per message", &single), ("reuse", &reused)] {
            let opened = driver.connections_opened();
            let mut times = Vec::new();
            let started = Instant::now();
            while started.elapsed() < Duration::from_secs(10) {
                let before = Instant::now();
                driver.send(&message("timed")).await.unwrap();
                times.push(before.elapsed());
            }
            times.sort_unstable();
            println!(
                "round {round}, {name}: {} messages, {} connections, median {:?}, p95 {:?}",
                times.len(),
                driver.connections_opened() - opened,
                times[times.len() / 2],
                times[times.len() * 95 / 100],
            );
        }
    }
}
