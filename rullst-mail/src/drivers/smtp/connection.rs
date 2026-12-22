//! One SMTP connection of the reuse pool: opening it and sending over it.
//!
//! lettre's own pool is not used: it does not cap open connections, hands a
//! connection back after a cancelled send, and needs a Tokio runtime when it
//! is dropped.

use super::{SmtpDriver, SmtpTls, classify_smtp_error, present_credential};
use crate::error::MailError;
use lettre::address::Envelope;
use lettre::transport::smtp::Error as SmtpError;
use lettre::transport::smtp::authentication::{Credentials, DEFAULT_MECHANISMS};
use lettre::transport::smtp::client::{AsyncSmtpConnection, TlsParameters};
use lettre::transport::smtp::commands::{Data, Mail, Rcpt};
use lettre::transport::smtp::extension::{ClientId, Extension, MailBodyParameter, MailParameter};
use lettre::transport::smtp::response::{Response, Severity};
use std::task::{Context, Waker};
use std::time::Duration;

/// The limit for a connection to be ready to send: DNS, TCP, greeting, TLS
/// and `AUTH`.
const OPEN_TIMEOUT: Duration = Duration::from_secs(60);

/// The limit for the `NOOP` reply of a connection taken from the pool.
const NOOP_TIMEOUT: Duration = Duration::from_secs(5);

/// The limit for one message over an open connection. It keeps a relay that
/// stopped answering from holding one of the few connections for ever.
const DELIVERY_TIMEOUT: Duration = Duration::from_secs(600);

/// Where the connections of one pool go. Never formatted: it holds the
/// password.
pub(super) struct Endpoint {
    host: String,
    port: u16,
    username: Option<String>,
    password: Option<String>,
    implicit_tls: bool,
    tls: TlsParameters,
}

impl Endpoint {
    pub(super) fn of(driver: &SmtpDriver) -> Result<Self, MailError> {
        Ok(Self {
            host: driver.host.clone(),
            port: driver.port,
            username: driver.username.clone(),
            password: driver.password.clone(),
            implicit_tls: driver.tls() == SmtpTls::Implicit,
            tls: driver.tls_parameters()?,
        })
    }

    /// Whether the driver's public fields still name this endpoint and login.
    pub(super) fn serves(&self, driver: &SmtpDriver) -> bool {
        self.host == driver.host
            && self.port == driver.port
            && self.username == driver.username
            && self.password == driver.password
    }

    /// Opens an encrypted and, with credentials, authenticated connection. On
    /// any error the socket is closed and nothing is kept.
    pub(super) async fn open(&self) -> Result<AsyncSmtpConnection, MailError> {
        match tokio::time::timeout(OPEN_TIMEOUT, self.connect()).await {
            Ok(connection) => connection,
            Err(_) => Err(MailError::transport(
                "smtp",
                "SMTP connection was not ready in time",
            )),
        }
    }

    async fn connect(&self) -> Result<AsyncSmtpConnection, MailError> {
        let hello = ClientId::default();
        let mut connection = AsyncSmtpConnection::connect_tokio1(
            (self.host.as_str(), self.port),
            Some(OPEN_TIMEOUT),
            &hello,
            self.implicit_tls.then(|| self.tls.clone()),
            None,
        )
        .await
        .map_err(classify_smtp_error)?;
        if !self.implicit_tls {
            connection
                .starttls(self.tls.clone(), &hello)
                .await
                .map_err(classify_smtp_error)?;
        }
        if let (Some(username), Some(password)) = (
            present_credential(self.username.as_deref()),
            present_credential(self.password.as_deref()),
        ) {
            let credentials = Credentials::new(username.to_owned(), password.to_owned());
            let reply = connection
                .auth(DEFAULT_MECHANISMS, &credentials)
                .await
                .map_err(classify_smtp_error)?;
            if !completed(&reply) {
                return Err(unexpected_reply());
            }
        }
        Ok(connection)
    }
}

/// Whether the relay still answers on an idle connection.
pub(super) async fn answers(connection: &mut AsyncSmtpConnection) -> bool {
    tokio::time::timeout(NOOP_TIMEOUT, connection.test_connected())
        .await
        .unwrap_or(false)
}

/// Says `QUIT` and closes without waiting for the reply.
///
/// The future is polled once, which hands `QUIT` to the socket, and dropped.
/// Waiting would delay the result of a message the relay already answered
/// about. A task of its own would hold the connection's permit, and for ever
/// on a runtime that nothing drives again.
pub(super) fn close(mut connection: AsyncSmtpConnection) {
    let goodbye = std::pin::pin!(connection.abort());
    let _ = goodbye.poll(&mut Context::from_waker(Waker::noop()));
}

/// lettre returns any 2xx or 3xx reply as a success. Every reply except the
/// one to `DATA` must be 2xx, or the relay and this client are out of step.
fn completed(reply: &Response) -> bool {
    reply.code().severity == Severity::PositiveCompletion
}

fn unexpected_reply() -> MailError {
    MailError::transport("smtp", "SMTP server sent an unexpected reply")
}

/// Why a message was not reported as delivered.
#[derive(Debug)]
pub(super) enum Failure {
    /// The connection ended, the relay ended the session or its replies are
    /// out of step, before any message content was sent: the relay cannot have accepted the message.
    SessionEnded(MailError),
    /// The relay answered about this message, or it cannot be sent at all.
    Refused(MailError),
    /// The connection failed once content was being sent, or the reply to the
    /// content was neither an acceptance nor a refusal: the relay may have
    /// accepted the message.
    Uncertain(MailError),
}

impl From<Failure> for MailError {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::SessionEnded(error) | Failure::Refused(error) | Failure::Uncertain(error) => {
                error
            }
        }
    }
}

/// Sends one message over an open connection. After a failure the connection
/// must not be used for another message.
pub(super) async fn deliver(
    connection: &mut AsyncSmtpConnection,
    envelope: &Envelope,
    email: &[u8],
) -> Result<(), Failure> {
    deliver_within(DELIVERY_TIMEOUT, connection, envelope, email).await
}

pub(super) async fn deliver_within(
    limit: Duration,
    connection: &mut AsyncSmtpConnection,
    envelope: &Envelope,
    email: &[u8],
) -> Result<(), Failure> {
    tokio::time::timeout(limit, transaction(connection, envelope, email))
        .await
        .unwrap_or_else(|_| {
            Err(Failure::Uncertain(MailError::transport(
                "smtp",
                "SMTP delivery did not finish in time; the server may have accepted the message",
            )))
        })
}

async fn transaction(
    connection: &mut AsyncSmtpConnection,
    envelope: &Envelope,
    email: &[u8],
) -> Result<(), Failure> {
    let mail = Mail::new(
        envelope.from().cloned(),
        mail_parameters(connection, envelope, email)?,
    );
    let reply = connection.command(mail).await.map_err(|error| {
        // A relay that limits messages per session refuses the next `MAIL`.
        if error.is_transient() {
            Failure::SessionEnded(classify_smtp_error(error))
        } else {
            before_content(error)
        }
    })?;
    if !completed(&reply) {
        return Err(Failure::SessionEnded(unexpected_reply()));
    }
    for recipient in envelope.to() {
        let reply = connection
            .command(Rcpt::new(recipient.clone(), vec![]))
            .await
            .map_err(before_content)?;
        if !completed(&reply) {
            return Err(Failure::SessionEnded(unexpected_reply()));
        }
    }
    let ready = connection.command(Data).await.map_err(before_content)?;
    if ready.code().severity != Severity::PositiveIntermediate {
        return Err(Failure::SessionEnded(unexpected_reply()));
    }
    // From here on the relay may hold the message, whatever happens next.
    match connection.message(email).await {
        Ok(reply) if completed(&reply) => Ok(()),
        Ok(_) => Err(Failure::Uncertain(MailError::transport(
            "smtp",
            "SMTP server sent an unexpected reply to the message; it may have accepted it",
        ))),
        Err(error) if error.status().is_some() => Err(Failure::Refused(classify_smtp_error(error))),
        Err(_) => Err(Failure::Uncertain(uncertain())),
    }
}

/// A failure before any content: the relay's answer about this message, or
/// the end of the session (a network error, or 421 "closing").
fn before_content(error: SmtpError) -> Failure {
    match error.status().map(u16::from) {
        Some(code) if code != 421 => Failure::Refused(classify_smtp_error(error)),
        _ => Failure::SessionEnded(classify_smtp_error(error)),
    }
}

fn mail_parameters(
    connection: &AsyncSmtpConnection,
    envelope: &Envelope,
    email: &[u8],
) -> Result<Vec<MailParameter>, Failure> {
    let supports = |extension| connection.server_info().supports_feature(extension);
    let mut parameters = Vec::new();
    let ascii_envelope = envelope
        .from()
        .into_iter()
        .chain(envelope.to())
        .all(|address| AsRef::<str>::as_ref(address).is_ascii());
    if !ascii_envelope {
        if !supports(Extension::SmtpUtfEight) {
            return Err(unsupported("SMTPUTF8"));
        }
        parameters.push(MailParameter::SmtpUtfEight);
    }
    if !email.is_ascii() {
        if !supports(Extension::EightBitMime) {
            return Err(unsupported("8BITMIME"));
        }
        parameters.push(MailParameter::Body(MailBodyParameter::EightBitMime));
    }
    Ok(parameters)
}

fn unsupported(extension: &str) -> Failure {
    Failure::Refused(MailError::transport(
        "smtp",
        format!("SMTP server does not support {extension}, which this message needs"),
    ))
}

fn uncertain() -> MailError {
    MailError::transport(
        "smtp",
        "SMTP connection failed after the message was sent and before the reply; the server may have accepted it",
    )
}
