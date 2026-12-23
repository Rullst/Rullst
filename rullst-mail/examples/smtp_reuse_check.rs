//! Sends a few messages to your own address through a real SMTP server, first
//! with one connection per message and then with connection reuse, and prints
//! the connection counts and times.
//!
//! Everything comes from environment variables and none of it is printed:
//!
//! - `SMTP_CHECK_HOST`, `SMTP_CHECK_USERNAME`, `SMTP_CHECK_PASSWORD`;
//! - `SMTP_CHECK_TO`: the address that receives the messages, yours;
//! - `SMTP_CHECK_FROM`: the sender, `SMTP_CHECK_TO` when unset;
//! - `SMTP_CHECK_PORT`: 587 when unset (465 is implicit TLS);
//! - `SMTP_CHECK_MESSAGES`: messages per run, 1 to 20, 5 when unset;
//! - `SMTP_CHECK_PAUSE_SECONDS`: an idle pause before one more message over
//!   the reused connection, 0 to 25, 20 when unset.
//!
//! ```text
//! cargo run -p rullst-mail --release --features mail-smtp --example smtp_reuse_check
//! ```

use rullst_mail::{MailDriver, Message, SmtpDriver, SmtpReuse};
use std::error::Error;
use std::time::{Duration, Instant};

type Outcome<T> = Result<T, Box<dyn Error>>;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Outcome<()> {
    let host = required("SMTP_CHECK_HOST")?;
    let username = required("SMTP_CHECK_USERNAME")?;
    let password = required("SMTP_CHECK_PASSWORD")?;
    let to = required("SMTP_CHECK_TO")?;
    let from = optional("SMTP_CHECK_FROM").unwrap_or_else(|| to.clone());
    let port = number("SMTP_CHECK_PORT", 587, 1..=65_535)?;
    let messages = number("SMTP_CHECK_MESSAGES", 5, 1..=20)?;
    let pause = number("SMTP_CHECK_PAUSE_SECONDS", 20, 0..=25)?;

    let driver = || {
        SmtpDriver::try_new(
            host.as_str(),
            u16::try_from(port)?,
            Some(username.clone()),
            Some(password.clone()),
        )
        .map_err(Box::<dyn Error>::from)
    };
    let message = |label: &str| {
        Message::new()
            .from(from.as_str())
            .to(to.as_str())
            .subject(format!("Rullst SMTP check: {label}"))
            .text("Sent by the smtp_reuse_check example of rullst-mail.")
    };

    let single = driver()?;
    run("one connection per message", &single, messages, &message).await?;

    let reused = driver()?.with_connection_reuse(SmtpReuse::new());
    run("connection reuse", &reused, messages, &message).await?;

    println!("waiting {pause} s with the connection idle");
    tokio::time::sleep(Duration::from_secs(pause.into())).await;
    run("connection reuse, after the pause", &reused, 1, &message).await?;
    println!("Check that every message arrived exactly once.");
    Ok(())
}

async fn run(
    label: &str,
    driver: &SmtpDriver,
    messages: u32,
    message: &impl Fn(&str) -> Message,
) -> Outcome<()> {
    println!("{label}:");
    let opened = driver.connections_opened();
    let started = Instant::now();
    for number in 1..=messages {
        let before = Instant::now();
        driver.send(&message(&format!("{label}, {number}"))).await?;
        println!("  message {number}: {} ms", before.elapsed().as_millis());
    }
    println!(
        "  {messages} messages, {} new connections, {} ms",
        driver.connections_opened() - opened,
        started.elapsed().as_millis()
    );
    Ok(())
}

fn optional(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|value| !value.is_empty())
}

fn required(name: &str) -> Outcome<String> {
    optional(name).ok_or_else(|| format!("set {name}").into())
}

fn number(name: &str, default: u32, range: std::ops::RangeInclusive<u32>) -> Outcome<u32> {
    let Some(text) = optional(name) else {
        return Ok(default);
    };
    text.parse()
        .ok()
        .filter(|number| range.contains(number))
        .ok_or_else(|| format!("{name} must be from {} to {}", range.start(), range.end()).into())
}
