//! The connection loop of a [`crate::Server`] with limits: HTTP/1.1 with
//! upgrades, an optional request-head deadline, an optional cap on open
//! connections and an optional drain deadline at shutdown.
//!
//! It follows `axum::serve`: accepted connections are served on their own
//! tasks, an accept error other than a reset connection is logged and
//! retried after a second, and the shutdown future stops accepting, asks
//! every connection to finish its current request and waits for them.

use super::Limits;
use axum::body::Body;
use axum::extract::connect_info::IntoMakeServiceWithConnectInfo;
use hyper::body::Incoming;
use hyper::server::conn::http1;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, watch};
use tokio::task::JoinSet;
use tower::{Service as _, ServiceExt};

type MakeService = IntoMakeServiceWithConnectInfo<axum::Router, SocketAddr>;

pub(super) async fn serve<F>(
    listener: TcpListener,
    mut make_service: MakeService,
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
                let service = match ServiceExt::<SocketAddr>::ready(&mut make_service).await {
                    Ok(make_service) => make_service.call(peer).await,
                    Err(never) => match never {},
                };
                let service = match service {
                    Ok(service) => service,
                    Err(never) => match never {},
                };
                let service = TowerToHyperService::new(
                    service.map_request(|request: hyper::Request<Incoming>| request.map(Body::new)),
                );
                let io = TokioIo::new(Counted { stream, _place: place });
                let head_timeout = limits.head_timeout;
                let mut drain_signal = drain_signal.clone();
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
/// (the upgraded connection owns the stream).
struct Counted {
    stream: TcpStream,
    _place: Option<OwnedSemaphorePermit>,
}

impl AsyncRead for Counted {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl AsyncWrite for Counted {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(cx, buf)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write_vectored(cx, bufs)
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
        };
        assert!(counted.is_write_vectored());
    }
}
