//! The end of a response stream that has a longest lifetime
//! ([`crate::realtime::RealtimeSseConfig::with_max_lifetime`]), also while
//! its client reads nothing.
//!
//! Such a stream ends itself when the server asks it for its next bytes. The
//! server stops asking while the socket's send buffer is full, so a client
//! that stops reading would keep the stream, its place among the open streams
//! and the connection for as long as it stays connected. The connection
//! therefore knows the stream's end too: the stream marks its response with
//! [`StreamEnd`], and a write still waiting at that time fails, which closes
//! the connection and drops the stream. A connection that is not waiting to
//! write is never closed here: its stream ends itself.
//!
//! `Server` wraps every accepted connection this way, with and without
//! limits. It applies to HTTP/1.1, where a connection carries one response at
//! a time; over HTTP/2 one stream's end must not close the others.

use axum::extract::{ConnectInfo, Request};
use axum::http::Version;
use axum::response::Response;
use std::convert::Infallible;
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::time::{Instant, Sleep};
use tower::Service;

/// Response extension: the body is a stream that ends at this time.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StreamEnd(pub(crate) Instant);

/// When the response a connection is sending ends, if it has an end.
#[derive(Debug)]
pub(super) struct ConnectionEnd {
    accepted: Instant,
    /// Nanoseconds after `accepted`; 0 without an end.
    after: AtomicU64,
}

impl ConnectionEnd {
    fn new() -> Self {
        Self {
            accepted: Instant::now(),
            after: AtomicU64::new(0),
        }
    }

    // The connection's own task writes and reads it, so no ordering between
    // threads is needed.
    fn set(&self, end: Option<StreamEnd>) {
        let after = end.map_or(0, |StreamEnd(at)| {
            let after = at.saturating_duration_since(self.accepted).as_nanos();
            u64::try_from(after).unwrap_or(u64::MAX).max(1)
        });
        self.after.store(after, Ordering::Relaxed);
    }

    fn get(&self) -> Option<Instant> {
        match self.after.load(Ordering::Relaxed) {
            0 => None,
            after => self
                .accepted
                .checked_add(std::time::Duration::from_nanos(after)),
        }
    }
}

/// `app` for one connection: gives each request the peer's address, as
/// `into_make_service_with_connect_info` does, and records when each
/// response's stream ends.
pub(super) fn connection_service(
    mut app: axum::Router,
    peer: SocketAddr,
    end: Arc<ConnectionEnd>,
) -> impl Service<
    Request,
    Response = Response,
    Error = Infallible,
    Future = impl Future<Output = Result<Response, Infallible>> + Send,
> + Clone
+ Send
+ 'static {
    tower::service_fn(move |mut request: Request| {
        request.extensions_mut().insert(ConnectInfo(peer));
        // One HTTP/2 connection sends several responses at once.
        let end = (request.version() < Version::HTTP_2).then(|| Arc::clone(&end));
        let response = app.call(request);
        async move {
            let response = response.await?;
            if let Some(end) = end {
                end.set(response.extensions().get::<StreamEnd>().copied());
            }
            Ok(response)
        }
    })
}

/// An accepted stream whose waiting writes fail once the response being sent
/// has reached its end.
pub(super) struct Ending<S = TcpStream> {
    stream: S,
    end: Arc<ConnectionEnd>,
    /// Running while a write of a response with an end waits.
    timer: Option<Pin<Box<Sleep>>>,
}

impl<S> Ending<S> {
    pub(super) fn new(stream: S) -> Self {
        Self {
            stream,
            end: Arc::new(ConnectionEnd::new()),
            timer: None,
        }
    }

    /// The end that [`connection_service`] records for this connection.
    pub(super) fn end(&self) -> Arc<ConnectionEnd> {
        Arc::clone(&self.end)
    }

    /// `write` is the stream's own result; a waiting one fails at the end.
    fn check(
        &mut self,
        cx: &mut Context<'_>,
        write: Poll<io::Result<usize>>,
    ) -> Poll<io::Result<usize>> {
        let end = if write.is_ready() {
            None
        } else {
            self.end.get()
        };
        let Some(end) = end else {
            self.timer = None;
            return write;
        };
        let timer = self
            .timer
            .get_or_insert_with(|| Box::pin(tokio::time::sleep_until(end)));
        if timer.deadline() != end {
            timer.as_mut().reset(end);
        }
        match timer.as_mut().poll(cx) {
            Poll::Ready(()) => {
                tracing::debug!(
                    "closing a connection whose client was not reading its event stream \
                     when the stream's longest lifetime ended"
                );
                Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the peer was not reading when the response stream ended",
                )))
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Ending<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Ending<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let write = Pin::new(&mut self.stream).poll_write(cx, buf);
        self.check(cx, write)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let write = Pin::new(&mut self.stream).poll_write_vectored(cx, bufs);
        self.check(cx, write)
    }

    fn is_write_vectored(&self) -> bool {
        self.stream.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

/// The TCP listener of a server without limits: `axum::serve` accepts and
/// serves as on the plain listener, with each stream wrapped in [`Ending`].
pub(super) struct EndingListener(pub(super) TcpListener);

impl axum::serve::Listener for EndingListener {
    type Io = Ending;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        let (stream, peer) = axum::serve::Listener::accept(&mut self.0).await;
        (Ending::new(stream), peer)
    }

    // `axum::serve` does not ask for it.
    #[cfg_attr(mutants, mutants::skip)]
    fn local_addr(&self) -> io::Result<Self::Addr> {
        self.0.local_addr()
    }
}

#[cfg(test)]
#[path = "stream_end_tests.rs"]
mod tests;
