#![cfg(feature = "aws-ses")]
//! Native SES sends have a deadline and are never resent by the SDK (13.1).

use rullst_mail::{AwsSesDriver, MailDriver, MailError, Message};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

const ACCESS_KEY_ID: &str = "AKIAIOSFODNN7EXAMPLE";
const SECRET_ACCESS_KEY: &str = "wJalrXUtnFEMI/K7MDENG+bPxRfiCYEXAMPLEKEY";

/// How the fixture treats each request it reads.
#[derive(Clone, Copy)]
enum Reply {
    /// Answers `503 Service Unavailable`, which the SDK's standard retry
    /// policy classifies as transient.
    Unavailable,
    /// Reads the request and never answers.
    Silent,
}

struct Fixture {
    endpoint: String,
    requests: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn fixture(reply: Reply) -> Fixture {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind SES fixture");
    listener.set_nonblocking(true).expect("non-blocking accept");
    let endpoint = format!("http://{}", listener.local_addr().expect("fixture address"));
    let requests = Arc::new(AtomicUsize::new(0));
    let stop = Arc::new(AtomicBool::new(false));
    let (counted, stopped) = (Arc::clone(&requests), Arc::clone(&stop));
    let thread = std::thread::spawn(move || {
        // Accepted connections stay open until the test ends.
        let mut held = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(150);
        while !stopped.load(Ordering::SeqCst) && Instant::now() < deadline {
            match listener.accept() {
                Ok((mut socket, _)) => {
                    socket.set_nonblocking(false).expect("blocking socket");
                    socket
                        .set_read_timeout(Some(Duration::from_secs(5)))
                        .expect("read timeout");
                    read_request(&mut socket);
                    counted.fetch_add(1, Ordering::SeqCst);
                    if let Reply::Unavailable = reply {
                        let _ = socket.write_all(
                            b"HTTP/1.1 503 Service Unavailable\r\nContent-Type: application/json\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{}",
                        );
                    }
                    held.push(socket);
                }
                Err(_) => std::thread::sleep(Duration::from_millis(10)),
            }
        }
    });
    Fixture {
        endpoint,
        requests,
        stop,
        thread: Some(thread),
    }
}

/// Reads one request: its headers, then `Content-Length` body bytes.
fn read_request(socket: &mut TcpStream) {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 4_096];
    while let Ok(read) = socket.read(&mut buffer) {
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&buffer[..read]);
        let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") else {
            continue;
        };
        let length = String::from_utf8_lossy(&bytes[..end])
            .lines()
            .find_map(|line| {
                let (name, value) = line.split_once(':')?;
                name.eq_ignore_ascii_case("content-length")
                    .then(|| value.trim().parse::<usize>().ok())
                    .flatten()
            })
            .unwrap_or(0);
        if bytes.len() >= end + 4 + length {
            break;
        }
    }
}

fn driver(endpoint: &str) -> AwsSesDriver {
    AwsSesDriver::try_native("us-east-1", ACCESS_KEY_ID, SECRET_ACCESS_KEY, None)
        .expect("valid native credentials")
        .try_with_endpoint(endpoint)
        .expect("loopback endpoint")
}

fn message() -> Message {
    Message::new()
        .to("recipient@example.com")
        .from("sender@example.com")
        .subject("Deadline")
        .text("body")
}

#[tokio::test]
async fn a_transient_ses_failure_is_returned_without_a_second_request() {
    let fixture = fixture(Reply::Unavailable);
    let error = tokio::time::timeout(
        Duration::from_secs(60),
        driver(&fixture.endpoint).send(&message()),
    )
    .await
    .expect("the send ends")
    .expect_err("the fixture answers 503");
    assert!(
        matches!(
            error,
            MailError::ProviderResponse {
                provider: "aws_ses",
                status: 503,
                ..
            }
        ),
        "{error:?}"
    );
    // A resent `SendEmail` can deliver twice; the caller's queue retries.
    assert_eq!(fixture.requests.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn a_send_on_a_silent_connection_ends_after_thirty_seconds() {
    let fixture = fixture(Reply::Silent);
    let started = Instant::now();
    let error = tokio::time::timeout(
        Duration::from_secs(120),
        driver(&fixture.endpoint).send(&message()),
    )
    .await
    .expect("the operation deadline ends the send")
    .expect_err("nothing answered");
    let elapsed = started.elapsed();
    assert!(
        matches!(
            error,
            MailError::TransportError {
                provider: "aws_ses",
                ..
            }
        ),
        "{error:?}"
    );
    assert!(
        elapsed >= Duration::from_secs(29) && elapsed < Duration::from_secs(60),
        "{elapsed:?}"
    );
    assert_eq!(fixture.requests.load(Ordering::SeqCst), 1);
}
