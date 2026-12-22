//! A loopback SMTP relay with STARTTLS and `AUTH PLAIN`. It runs on its own
//! thread and runtime, so tests can drop the runtimes they send from.

use super::{Fixture, SmtpDriver, SmtpTls};
use lettre::transport::smtp::client::Certificate;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufStream};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::{TlsAcceptor, rustls};

/// What the relay does besides accepting every message.
#[derive(Clone, Copy, Default)]
pub(super) struct Script {
    /// Closes the connection this many accepted messages into a session.
    pub(super) close_after: Option<usize>,
    /// Answers `MAIL` with this line once a session carried a message.
    pub(super) second_mail: Option<&'static str>,
    /// Answers `RCPT` with this line once a session carried a message; an
    /// empty one closes the connection instead.
    pub(super) second_rcpt: Option<&'static str>,
    /// Speaks TLS from the first byte, as a relay on port 465 does.
    pub(super) implicit_tls: bool,
    /// Answers `AUTH` with this line.
    pub(super) auth: Option<&'static str>,
    /// Answers `DATA` with this line, or lines, and reads the content.
    pub(super) data: Option<&'static str>,
    /// Never answers `QUIT`, and keeps the connection until the client closes.
    pub(super) silent_quit: bool,
    /// Answers the whole content of every message with this line.
    pub(super) refuse_content: Option<&'static str>,
    /// Offers `SMTPUTF8` and `8BITMIME`.
    pub(super) international: bool,
    /// Closes without a reply after the whole content of this message
    /// (counted over all sessions, from 1).
    pub(super) drop_content: Option<usize>,
    /// Closes after the first line of the content of this message.
    pub(super) drop_mid_content: Option<usize>,
    /// Never answers `NOOP`.
    pub(super) silent_noop: bool,
    /// Waits before accepting a message.
    pub(super) hold: Option<Duration>,
}

#[derive(Default)]
pub(super) struct Counters {
    pub(super) accepted: AtomicUsize,
    pub(super) authenticated: AtomicUsize,
    pub(super) open: AtomicUsize,
    pub(super) most_open: AtomicUsize,
    pub(super) quits: AtomicUsize,
    pub(super) contents: AtomicUsize,
    /// Each `MAIL` command.
    pub(super) mails: Mutex<Vec<String>>,
    /// The login and the subject of each accepted message.
    pub(super) delivered: Mutex<Vec<(String, String)>>,
}

pub(super) struct Relay {
    pub(super) port: u16,
    pub(super) counters: Arc<Counters>,
    fixture: Fixture,
    stop: Option<tokio::sync::oneshot::Sender<()>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Relay {
    pub(super) fn start(script: Script) -> Self {
        let signed = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_string()]).unwrap();
        let root = Certificate::from_der(signed.cert.der().to_vec()).unwrap();
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let tls = rustls::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![signed.cert.der().clone()],
                rustls::pki_types::PrivateKeyDer::Pkcs8(signed.signing_key.serialize_der().into()),
            )
            .unwrap();
        let acceptor = TlsAcceptor::from(Arc::new(tls));
        let counters = Arc::new(Counters::default());
        let shared = Arc::clone(&counters);
        let (stop, stopped) = tokio::sync::oneshot::channel();
        let (ready, port) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            runtime.block_on(async move {
                let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
                ready.send(listener.local_addr().unwrap().port()).unwrap();
                tokio::select! {
                    () = accept(listener, acceptor, script, shared) => {}
                    _ = stopped => {}
                }
            });
        });
        Self {
            port: port.recv().unwrap(),
            counters,
            fixture: Fixture {
                root,
                tls: if script.implicit_tls {
                    SmtpTls::Implicit
                } else {
                    SmtpTls::StartTls
                },
            },
            stop: Some(stop),
            thread: Some(thread),
        }
    }

    /// A driver for this relay that trusts its certificate.
    pub(super) fn driver(&self, username: &str) -> SmtpDriver {
        let mut driver = self.untrusting_driver(username);
        driver.fixture = Some(self.fixture.clone());
        driver
    }

    pub(super) fn untrusting_driver(&self, username: &str) -> SmtpDriver {
        SmtpDriver::try_new(
            "127.0.0.1",
            self.port,
            Some(username.to_string()),
            Some("correct horse".to_string()),
        )
        .unwrap()
    }

    pub(super) fn accepted(&self) -> usize {
        self.counters.accepted.load(SeqCst)
    }

    pub(super) fn subjects(&self) -> Vec<String> {
        let delivered = self.counters.delivered.lock().unwrap();
        delivered
            .iter()
            .map(|(_, subject)| subject.clone())
            .collect()
    }

    /// Waits until the relay sees `count` open connections.
    pub(super) async fn wait_open(&self, count: usize) {
        for _ in 0..500 {
            if self.counters.open.load(SeqCst) == count {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!(
            "expected {count} open connections, found {}",
            self.counters.open.load(SeqCst)
        );
    }
}

impl Drop for Relay {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

async fn accept(
    listener: TcpListener,
    acceptor: TlsAcceptor,
    script: Script,
    counters: Arc<Counters>,
) {
    loop {
        let (stream, _) = listener.accept().await.unwrap();
        stream.set_nodelay(true).unwrap();
        counters.accepted.fetch_add(1, SeqCst);
        let open = counters.open.fetch_add(1, SeqCst) + 1;
        counters.most_open.fetch_max(open, SeqCst);
        let (acceptor, counters) = (acceptor.clone(), Arc::clone(&counters));
        tokio::spawn(async move {
            session(stream, acceptor, script, &counters).await;
            counters.open.fetch_sub(1, SeqCst);
        });
    }
}

type Lines<S> = BufStream<S>;

async fn line<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut Lines<S>) -> Option<String> {
    let mut line = String::new();
    match stream.read_line(&mut line).await {
        Ok(read) if read > 0 => Some(line.trim_end().to_string()),
        _ => None,
    }
}

async fn reply<S: AsyncRead + AsyncWrite + Unpin>(stream: &mut Lines<S>, text: &str) -> Option<()> {
    stream
        .write_all(format!("{text}\r\n").as_bytes())
        .await
        .ok()?;
    stream.flush().await.ok()
}

async fn session(
    stream: TcpStream,
    acceptor: TlsAcceptor,
    script: Script,
    counters: &Counters,
) -> Option<()> {
    let mut plain = BufStream::new(stream);
    if !script.implicit_tls {
        reply(&mut plain, "220 fixture").await?;
        line(&mut plain).await?;
        reply(&mut plain, "250-fixture\r\n250 STARTTLS").await?;
        line(&mut plain).await?;
        reply(&mut plain, "220 go ahead").await?;
    }
    let mut stream = BufStream::new(acceptor.accept(plain.into_inner()).await.ok()?);
    if script.implicit_tls {
        reply(&mut stream, "220 fixture").await?;
    }
    let mut login = String::new();
    let mut carried = 0;
    loop {
        let command = line(&mut stream).await?;
        if command.starts_with("MAIL") {
            counters.mails.lock().unwrap().push(command.clone());
        }
        let verb = command.split([' ', ':']).next().unwrap_or_default();
        match verb {
            "EHLO" if script.international => {
                let text = "250-fixture\r\n250-SMTPUTF8\r\n250-8BITMIME\r\n250 AUTH PLAIN";
                reply(&mut stream, text).await?;
            }
            "EHLO" => reply(&mut stream, "250-fixture\r\n250 AUTH PLAIN").await?,
            "AUTH" => {
                login = login_name(&command);
                if let Some(text) = script.auth {
                    reply(&mut stream, text).await?;
                } else if login == "refused" {
                    reply(&mut stream, "535 no").await?;
                } else {
                    counters.authenticated.fetch_add(1, SeqCst);
                    reply(&mut stream, "235 ok").await?;
                }
            }
            "NOOP" if script.silent_noop => {}
            "MAIL" if carried > 0 && script.second_mail.is_some() => {
                reply(&mut stream, script.second_mail?).await?;
            }
            "RCPT" if carried > 0 && script.second_rcpt.is_some() => {
                let text = script.second_rcpt.filter(|text| !text.is_empty())?;
                reply(&mut stream, text).await?;
            }
            "RCPT" if command.contains("refused@") => reply(&mut stream, "550 unknown").await?,
            "DATA" => {
                reply(&mut stream, script.data.unwrap_or("354 go")).await?;
                let subject = content(&mut stream, script, counters).await?;
                if let Some(text) = script.refuse_content {
                    reply(&mut stream, text).await?;
                    continue;
                }
                // Even an empty sleep takes a timer tick of about 1 ms.
                if let Some(hold) = script.hold {
                    tokio::time::sleep(hold).await;
                }
                counters
                    .delivered
                    .lock()
                    .unwrap()
                    .push((login.clone(), subject));
                carried += 1;
                reply(&mut stream, "250 accepted").await?;
                if script.close_after == Some(carried) {
                    return None;
                }
            }
            "QUIT" => {
                counters.quits.fetch_add(1, SeqCst);
                if script.silent_quit {
                    while line(&mut stream).await.is_some() {}
                    return None;
                }
                return reply(&mut stream, "221 bye").await;
            }
            _ => reply(&mut stream, "250 ok").await?,
        }
    }
}

/// Reads one message and returns its subject.
async fn content<S: AsyncRead + AsyncWrite + Unpin>(
    stream: &mut Lines<S>,
    script: Script,
    counters: &Counters,
) -> Option<String> {
    let number = counters.contents.fetch_add(1, SeqCst) + 1;
    let mut subject = String::new();
    loop {
        let text = line(stream).await?;
        if script.drop_mid_content == Some(number) {
            return None;
        }
        if let Some(value) = text.strip_prefix("Subject: ") {
            subject = value.to_string();
        }
        if text == "." {
            break;
        }
    }
    (script.drop_content != Some(number)).then_some(subject)
}

/// The user name of `AUTH PLAIN <base64 of NUL user NUL password>`.
fn login_name(command: &str) -> String {
    use base64::Engine as _;
    let encoded = command.rsplit(' ').next().unwrap_or_default();
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .unwrap();
    let mut parts = decoded.split(|byte| *byte == 0).skip(1);
    String::from_utf8(parts.next().unwrap().to_vec()).unwrap()
}
