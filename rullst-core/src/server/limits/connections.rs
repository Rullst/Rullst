//! The connection loop of a [`crate::Server`] with limits: HTTP/1.1 with
//! upgrades, an optional request-head deadline, an optional cap on open
//! connections, an optional response write-stall limit and an optional
//! drain deadline at shutdown.
//!
//! It follows `axum::serve`: accepted connections are served on their own
//! tasks, an accept error other than a reset connection is logged and
//! retried after a second, and the shutdown future stops accepting, asks
//! every connection to finish its current request and waits for them.

use super::Limits;
use super::stream_end::{Ending, connection_service};
use axum::body::Body;
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use tokio::task::JoinSet;
use tokio::time::Sleep;
use tower::ServiceExt;

pub(super) async fn serve<F>(
    listener: TcpListener,
    app: axum::Router,
    limits: Limits,
    shutdown: F,
) -> io::Result<()>
where
    F: Future<Output = ()> + Send + 'static,
{
    let places = limits
        .max_connections
        .map(|limit| Arc::new(Semaphore::new(limit)));
    let (draining, drain_signal) = watch::channel(false);
    let http2_reported = Arc::new(AtomicBool::new(false));
    let mut connections = JoinSet::new();
    let mut shutdown = pin!(shutdown);
    loop {
        tokio::select! {
            () = &mut shutdown => break,
            // Finished connections are collected as they end; with none
            // left `join_next` gives `None` and the branch waits for the next
            // iteration.
            Some(_) = connections.join_next() => {}
            accepted = accept(&listener, places.as_ref()) => {
                let (stream, peer, place) = accepted?;
                let stream = Ending::new(stream);
                let service = connection_service(app.clone(), peer, stream.end());
                let service = TowerToHyperService::new(
                    service.map_request(|request: hyper::Request<Incoming>| request.map(Body::new)),
                );
                let io = TokioIo::new(Counted {
                    stream,
                    _place: place,
                    write_stall: limits.write_timeout.map(WriteStall::new),
                });
                let head_timeout = limits.head_timeout;
                let mut drain_signal = drain_signal.clone();
                let http2_reported = Arc::clone(&http2_reported);
                connections.spawn(async move {
                    let mut builder = http1::Builder::new();
                    if let Some(timeout) = head_timeout {
                        builder.timer(TokioTimer::new()).header_read_timeout(timeout);
                    }
                    let mut connection = pin!(builder.serve_connection(io, service).with_upgrades());
                    let ended = tokio::select! {
                        result = connection.as_mut() => Some(result),
                        _ = drain_signal.wait_for(|draining| *draining) => None,
                    };
                    let result = match ended {
                        Some(result) => result,
                        None => {
                            // Ends an idle connection at once and a busy one
                            // after its current response.
                            connection.as_mut().graceful_shutdown();
                            connection.await
                        }
                    };
                    if let Err(error) = result {
                        // Once: any client can send the preface.
                        if error.is_parse_version_h2()
                            && !http2_reported.swap(true, Ordering::Relaxed)
                        {
                            tracing::warn!(
                                "closed a connection that opened with HTTP/2 over cleartext: with [server] limits the server speaks HTTP/1.1 only. If the proxy or platform in front of the application sent it, set that to HTTP/1.1. Later ones are not logged"
                            );
                        }
                        tracing::trace!("failed to serve connection: {error:#}");
                    }
                });
            }
        }
    }
    drop(listener);
    let _ = draining.send(true);
    drain(connections, limits.drain_timeout).await;
    Ok(())
}

/// Waits for every connection to end, or at most `limit`, after which the
/// remaining ones are closed, which drops their handlers.
async fn drain(mut connections: JoinSet<()>, limit: Option<Duration>) {
    match limit {
        None => while connections.join_next().await.is_some() {},
        Some(limit) => {
            let ended = tokio::time::timeout(limit, async {
                while connections.join_next().await.is_some() {}
            })
            .await;
            if ended.is_err() {
                tracing::warn!(
                    connections = connections.len(),
                    "the shutdown drain deadline of {limit:?} passed; closing the connections still open"
                );
                connections.shutdown().await;
            }
        }
    }
}

/// Takes a place (when the number of connections is limited), then accepts
/// the next connection.
async fn accept(
    listener: &TcpListener,
    places: Option<&Arc<Semaphore>>,
) -> io::Result<(TcpStream, SocketAddr, Option<OwnedSemaphorePermit>)> {
    let place = match places {
        Some(places) => Some(
            Arc::clone(places)
                .acquire_owned()
                .await
                .map_err(io::Error::other)?,
        ),
        None => None,
    };
    loop {
        match listener.accept().await {
            Ok((stream, peer)) => return Ok((stream, peer, place)),
            Err(error) => accept_error(error).await,
        }
    }
}

/// As `axum::serve`: a connection reset before it was accepted is skipped;
/// any other error (such as running out of file descriptors) is logged and
/// the next accept waits a second.
// An accept error cannot be caused on demand in a test.
#[cfg_attr(mutants, mutants::skip)]
async fn accept_error(error: io::Error) {
    if matches!(
        error.kind(),
        io::ErrorKind::ConnectionRefused
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::ConnectionReset
    ) {
        return;
    }
    tracing::error!("accept error: {error}");
    tokio::time::sleep(Duration::from_secs(1)).await;
}

/// An accepted stream holding its place among the open connections until it
/// is dropped, which happens when the socket closes, also after an upgrade
/// (the upgraded connection owns the stream). With a write-stall limit, a
/// write that makes no progress for that long fails, which ends the
/// connection.
struct Counted<S = Ending> {
    stream: S,
    _place: Option<OwnedSemaphorePermit>,
    write_stall: Option<WriteStall>,
}

/// How long a write may wait for the peer to take bytes
/// ([`crate::Server::response_write_timeout`]). The clock starts when a
/// write first finds the socket full and restarts whenever a write
/// completes, so it measures a stall, not the length of a response; a
/// connection with nothing to send is never timed.
struct WriteStall {
    limit: Duration,
    /// Running while a write waits; `None` once one completes.
    timer: Option<Pin<Box<Sleep>>>,
}

impl WriteStall {
    fn new(limit: Duration) -> Self {
        Self { limit, timer: None }
    }

    /// `write` is the stream's own result: a completed write (or error)
    /// stops the clock; a waiting one starts it, or fails once it ran out.
    fn check(
        &mut self,
        cx: &mut Context<'_>,
        write: Poll<io::Result<usize>>,
    ) -> Poll<io::Result<usize>> {
        if write.is_ready() {
            self.timer = None;
            return write;
        }
        let limit = self.limit;
        let timer = self
            .timer
            .get_or_insert_with(|| Box::pin(tokio::time::sleep(limit)));
        match timer.as_mut().poll(cx) {
            Poll::Ready(()) => {
                // Names the limit only, so operators can tell how often it
                // cuts connections without logging anything of the client.
                tracing::debug!(
                    "closing a connection whose client took no response bytes \
                     within the write-stall limit of {limit:?}"
                );
                Poll::Ready(Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "the peer took no response bytes within the write-stall limit",
                )))
            }
            Poll::Pending => Poll::Pending,
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Counted<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

/// The most bytes one write hands to the system. Windows takes the whole of
/// a non-blocking send, whatever its size, while the socket's send buffer
/// is not full, so without this cap a large response body passed in one
/// write would be taken at once: the write would never wait, the
/// write-stall limit would never start, and the connection would end, its
/// place freed, while the system still held the response for a client that
/// never reads it. Elsewhere the system takes only what fits, so the cap
/// adds a system call per chunk at most.
const WRITE_CHUNK: usize = 256 * 1024;

/// The first [`WRITE_CHUNK`] bytes of `buf`.
fn chunk(buf: &[u8]) -> &[u8] {
    &buf[..buf.len().min(WRITE_CHUNK)]
}

/// The leading buffers of a vectored write that fit in [`WRITE_CHUNK`]
/// bytes, or the start of the first non-empty one when even that is larger.
enum Capped<'a, 'b> {
    Vectored(&'a [io::IoSlice<'b>]),
    Single(&'a [u8]),
}

fn capped<'a, 'b>(bufs: &'a [io::IoSlice<'b>]) -> Capped<'a, 'b> {
    let mut total = 0;
    for (index, buf) in bufs.iter().enumerate() {
        if total + buf.len() > WRITE_CHUNK {
            return if total == 0 {
                Capped::Single(chunk(buf))
            } else {
                Capped::Vectored(&bufs[..index])
            };
        }
        total += buf.len();
    }
    Capped::Vectored(bufs)
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Counted<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = &mut *self;
        let write = Pin::new(&mut this.stream).poll_write(cx, chunk(buf));
        match this.write_stall.as_mut() {
            Some(stall) => stall.check(cx, write),
            None => write,
        }
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        let this = &mut *self;
        let stream = Pin::new(&mut this.stream);
        let write = match capped(bufs) {
            Capped::Vectored(bufs) => stream.poll_write_vectored(cx, bufs),
            Capped::Single(buf) => stream.poll_write(cx, buf),
        };
        match this.write_stall.as_mut() {
            Some(stall) => stall.check(cx, write),
            None => write,
        }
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

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]

    use super::*;

    #[tokio::test]
    async fn a_counted_stream_keeps_vectored_writes() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (client, accepted) = tokio::join!(TcpStream::connect(address), listener.accept());
        let _client = client.unwrap();
        let (stream, _) = accepted.unwrap();
        assert!(stream.is_write_vectored());
        let counted = Counted {
            stream,
            _place: None,
            write_stall: None,
        };
        assert!(counted.is_write_vectored());
    }

    /// Refuses every call by name and does not write vectored. A TCP stream
    /// flushes nothing and always writes vectored, so only another stream
    /// shows that its answers are passed on.
    struct Refusing;

    impl AsyncWrite for Refusing {
        fn poll_write(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
            _: &[u8],
        ) -> Poll<io::Result<usize>> {
            Poll::Ready(Err(io::Error::other("write")))
        }

        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Err(io::Error::other("flush")))
        }

        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Err(io::Error::other("shutdown")))
        }
    }

    #[tokio::test]
    async fn a_counted_stream_answers_as_its_stream_does() {
        use tokio::io::AsyncWriteExt;
        let mut counted = Counted {
            stream: Refusing,
            _place: None,
            write_stall: None,
        };
        assert!(!counted.is_write_vectored());
        let flushed = counted.flush().await.unwrap_err();
        assert_eq!(flushed.to_string(), "flush");
        let shut_down = counted.shutdown().await.unwrap_err();
        assert_eq!(shut_down.to_string(), "shutdown");
    }

    fn lengths(bufs: &[io::IoSlice<'_>]) -> Vec<usize> {
        match capped(bufs) {
            Capped::Vectored(bufs) => bufs.iter().map(|buf| buf.len()).collect(),
            Capped::Single(buf) => vec![buf.len(), usize::MAX],
        }
    }

    #[test]
    fn writes_hand_the_system_at_most_one_chunk() {
        // The cap the documentation states.
        assert_eq!(WRITE_CHUNK, 262_144);
        let big = vec![0_u8; 3 * WRITE_CHUNK];
        assert_eq!(chunk(&big).len(), WRITE_CHUNK);
        assert_eq!(chunk(&big[..WRITE_CHUNK + 1]).len(), WRITE_CHUNK);
        assert_eq!(chunk(&big[..WRITE_CHUNK]).len(), WRITE_CHUNK);
        assert_eq!(chunk(&big[..10]).len(), 10);
        assert!(chunk(&[]).is_empty());

        let slice = |length: usize| io::IoSlice::new(&big[..length]);
        // Buffers that fit together go in one vectored write.
        assert_eq!(lengths(&[slice(100), slice(200)]), [100, 200]);
        assert_eq!(
            lengths(&[slice(100), slice(WRITE_CHUNK - 100)]),
            [100, WRITE_CHUNK - 100]
        );
        // A buffer that would pass the cap waits for the next write.
        assert_eq!(
            lengths(&[slice(100), slice(WRITE_CHUNK - 99), slice(5)]),
            [100]
        );
        assert_eq!(lengths(&[slice(100), slice(3 * WRITE_CHUNK)]), [100]);
        // A first buffer larger than the cap is cut, also behind empty ones.
        assert_eq!(
            lengths(&[slice(3 * WRITE_CHUNK), slice(5)]),
            [WRITE_CHUNK, usize::MAX]
        );
        assert_eq!(
            lengths(&[slice(0), slice(WRITE_CHUNK + 1)]),
            [WRITE_CHUNK, usize::MAX]
        );
        assert!(lengths(&[]).is_empty());
    }
}
