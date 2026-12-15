//! Which failed commands discard the shared connection, against a RESP
//! server whose first connection fails in one way and whose later
//! connections answer normally, like a Redis host that came back or a
//! failover that completed.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::tests::{read_command, reply};
use super::{SharedRedisConnection, breaks_connection, is_read_only};
use redis::{ErrorKind, RedisError, RedisResult, ServerErrorKind};
use std::io;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::io::{AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};

/// How the first connection answers the commands sent after the handshake.
#[derive(Clone, Copy)]
enum FirstConnection {
    /// Never answers, like a host lost without a reset.
    Silent,
    /// Refuses every command as a primary demoted to replica refuses writes.
    ReadOnly,
    /// Refuses every command with an ordinary command error.
    CommandError,
}

struct FailingRedis {
    address: SocketAddr,
    accepted: Arc<AtomicUsize>,
    server: tokio::task::JoinHandle<()>,
}

impl FailingRedis {
    async fn start(first: FirstConnection) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let accepted = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&accepted);
        let server = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let failing = (counter.fetch_add(1, Ordering::SeqCst) == 0).then_some(first);
                tokio::spawn(serve(stream, failing));
            }
        });
        Self {
            address,
            accepted,
            server,
        }
    }

    fn client(&self) -> redis::Client {
        redis::Client::open(format!("redis://{}/", self.address)).unwrap()
    }

    fn url(&self) -> String {
        format!("redis://{}/", self.address)
    }

    fn accepted(&self) -> usize {
        self.accepted.load(Ordering::SeqCst)
    }
}

impl Drop for FailingRedis {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn serve(stream: TcpStream, failing: Option<FirstConnection>) {
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    while let Some(command) = read_command(&mut reader).await {
        // The client names itself (`CLIENT SETINFO`) before any command.
        let handshake = command
            .first()
            .is_some_and(|name| name.eq_ignore_ascii_case("CLIENT"));
        let answer: &[u8] = match failing {
            _ if handshake => b"+OK\r\n",
            None => reply(&command),
            Some(FirstConnection::Silent) => continue,
            Some(FirstConnection::ReadOnly) => {
                b"-READONLY You can't write against a read only replica.\r\n"
            }
            Some(FirstConnection::CommandError) => b"-ERR unknown command\r\n",
        };
        if writer.write_all(answer).await.is_err() {
            return;
        }
    }
}

async fn get(shared: &SharedRedisConnection) -> RedisResult<Option<String>> {
    let mut connection = shared.connection().await?;
    redis::cmd("GET")
        .arg("key")
        .query_async(&mut connection)
        .await
}

#[test]
fn only_errors_that_leave_the_connection_unusable_break_it() {
    let breaking: [(&str, RedisError); 3] = [
        (
            "unparsable reply",
            (ErrorKind::Parse, "unexpected byte").into(),
        ),
        (
            "reset",
            io::Error::from(io::ErrorKind::ConnectionReset).into(),
        ),
        (
            "response timeout",
            io::Error::from(io::ErrorKind::TimedOut).into(),
        ),
    ];
    for (case, error) in breaking {
        assert!(breaks_connection(&error), "{case}: {error:?}");
    }

    let keeping: [(&str, RedisError); 3] = [
        (
            "command error",
            (ErrorKind::Server(ServerErrorKind::ResponseError), "unknown").into(),
        ),
        (
            "missing script",
            (ErrorKind::Server(ServerErrorKind::NoScript), "no script").into(),
        ),
        (
            "wrong reply type",
            (ErrorKind::UnexpectedReturnType, "not a string").into(),
        ),
    ];
    for (case, error) in keeping {
        assert!(!breaks_connection(&error), "{case}: {error:?}");
    }
}

#[test]
fn only_a_read_only_reply_means_a_demoted_server() {
    let reply = |bytes: &[u8]| redis::parse_redis_value(bytes).unwrap();
    assert!(is_read_only(&reply(
        b"-READONLY You can't write against a read only replica.\r\n"
    )));
    for other in [
        b"-ERR unknown command\r\n".as_slice(),
        b"-NOSCRIPT No matching script.\r\n",
        b"-LOADING Redis is loading the dataset in memory\r\n",
        b"+OK\r\n",
        b"$-1\r\n",
    ] {
        let other = reply(other);
        assert!(!is_read_only(&other), "{other:?}");
    }
}

#[tokio::test]
async fn a_reply_that_times_out_discards_the_connection() {
    let redis = FailingRedis::start(FirstConnection::Silent).await;
    let shared =
        SharedRedisConnection::with_response_timeout(redis.client(), Duration::from_millis(50));

    let error = get(&shared).await.unwrap_err();
    assert!(error.is_timeout(), "{error:?}");
    assert_eq!(
        get(&shared).await.unwrap(),
        None,
        "the next command reconnects"
    );
    assert_eq!(redis.accepted(), 2);
}

#[tokio::test]
async fn a_read_only_reply_discards_the_connection() {
    let redis = FailingRedis::start(FirstConnection::ReadOnly).await;
    let shared = SharedRedisConnection::new(redis.client());

    let error = get(&shared).await.unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Server(ServerErrorKind::ReadOnly));
    assert_eq!(
        get(&shared).await.unwrap(),
        None,
        "the next command reconnects"
    );
    assert_eq!(redis.accepted(), 2);
}

#[tokio::test]
async fn a_read_only_reply_in_a_pipeline_discards_the_connection() {
    let redis = FailingRedis::start(FirstConnection::ReadOnly).await;
    let shared = SharedRedisConnection::new(redis.client());

    let mut connection = shared.connection().await.unwrap();
    let error = redis::pipe()
        .cmd("SET")
        .arg("key")
        .arg("value")
        .query_async::<()>(&mut connection)
        .await
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Server(ServerErrorKind::ReadOnly));
    assert_eq!(
        get(&shared).await.unwrap(),
        None,
        "the next command reconnects"
    );
    assert_eq!(redis.accepted(), 2);
}

#[tokio::test]
async fn an_error_reply_keeps_the_connection() {
    let redis = FailingRedis::start(FirstConnection::CommandError).await;
    let shared = SharedRedisConnection::new(redis.client());

    for _ in 0..2 {
        let error = get(&shared).await.unwrap_err();
        assert_eq!(
            error.kind(),
            ErrorKind::Server(ServerErrorKind::ResponseError)
        );
    }
    assert_eq!(redis.accepted(), 1, "the connection still answers");
}

#[cfg(feature = "queue-redis")]
#[tokio::test]
async fn the_queue_claims_again_after_a_failover() {
    use crate::queue::QueueDriver;
    use crate::queue::RedisDriver;

    let redis = FailingRedis::start(FirstConnection::ReadOnly).await;
    let driver = RedisDriver::new(redis.url()).unwrap();

    let error = driver.pop().await.unwrap_err().to_string();
    assert!(error.contains("read only replica"), "{error}");
    assert!(driver.pop().await.unwrap().is_none());
    assert_eq!(redis.accepted(), 2);
}

#[cfg(feature = "cache-redis")]
#[tokio::test]
async fn the_cache_answers_again_after_its_host_went_silent() {
    use crate::cache::CacheDriver;
    use crate::cache::redis_driver::RedisDriver;

    let redis = FailingRedis::start(FirstConnection::Silent).await;
    let driver = RedisDriver::new(redis.url()).unwrap();

    // The cache waits for the redis-rs default of 500 ms.
    assert!(driver.get("key").await.is_err());
    assert_eq!(driver.get("key").await.unwrap(), None);
    assert_eq!(redis.accepted(), 2);
}
