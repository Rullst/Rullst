use super::*;
use crate::telemetry::SecurityStore;
use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::watch;

type Replies = Arc<Mutex<VecDeque<&'static [u8]>>>;
type RecordedCommands = Arc<Mutex<Vec<Vec<String>>>>;

use std::sync::Mutex;

struct FakeRedis {
    address: SocketAddr,
    accepted: Arc<AtomicUsize>,
    commands: RecordedCommands,
    disconnect: watch::Sender<u64>,
    server: tokio::task::JoinHandle<()>,
}

impl FakeRedis {
    async fn start_with(replies: &[&'static [u8]]) -> Self {
        let replies: Replies = Arc::new(Mutex::new(replies.iter().copied().collect()));
        let commands: RecordedCommands = Arc::new(Mutex::new(Vec::new()));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let accepted = Arc::new(AtomicUsize::new(0));
        let (disconnect, epochs) = watch::channel(0_u64);
        let counter = Arc::clone(&accepted);
        let recorded = Arc::clone(&commands);
        let server = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                counter.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(serve(
                    stream,
                    epochs.clone(),
                    Arc::clone(&replies),
                    Arc::clone(&recorded),
                ));
            }
        });
        Self {
            address,
            accepted,
            commands,
            disconnect,
            server,
        }
    }

    fn guard(&self) -> RedisLoginGuard {
        RedisLoginGuard::with_policy(
            format!("redis://{}/", self.address),
            "rullst:auth",
            3,
            Duration::from_secs(60),
            Duration::from_secs(120),
        )
        .unwrap()
    }

    fn accepted(&self) -> usize {
        self.accepted.load(Ordering::SeqCst)
    }

    fn drop_connections(&self) {
        self.disconnect.send_modify(|epoch| *epoch += 1);
    }
}

impl Drop for FakeRedis {
    fn drop(&mut self) {
        self.server.abort();
    }
}

async fn serve(
    stream: TcpStream,
    mut epochs: watch::Receiver<u64>,
    replies: Replies,
    commands: RecordedCommands,
) {
    epochs.borrow_and_update();
    let (reader, mut writer) = stream.into_split();
    let mut reader = BufReader::new(reader);
    loop {
        let command = tokio::select! {
            biased;
            _ = epochs.changed() => return,
            command = read_command(&mut reader) => command,
        };
        let Some(args) = command else {
            return;
        };
        let name = args.first().map(String::as_str).unwrap_or("");
        let reply: &[u8] = if name.eq_ignore_ascii_case("EVAL")
            || name.eq_ignore_ascii_case("PTTL")
            || name.eq_ignore_ascii_case("DEL")
        {
            commands.lock().unwrap().push(args);
            replies.lock().unwrap().pop_front().unwrap_or(b":-2\r\n")
        } else {
            b"+OK\r\n"
        };
        if writer.write_all(reply).await.is_err() {
            return;
        }
    }
}

async fn read_command(
    reader: &mut BufReader<tokio::net::tcp::OwnedReadHalf>,
) -> Option<Vec<String>> {
    let mut line = String::new();
    reader
        .read_line(&mut line)
        .await
        .ok()
        .filter(|read| *read > 0)?;
    let count: usize = line.trim_end().strip_prefix('*')?.parse().ok()?;
    let mut args = Vec::with_capacity(count);
    for _ in 0..count {
        line.clear();
        reader.read_line(&mut line).await.ok()?;
        let length: usize = line.trim_end().strip_prefix('$')?.parse().ok()?;
        let mut bytes = vec![0; length + 2];
        reader.read_exact(&mut bytes).await.ok()?;
        bytes.truncate(length);
        args.push(String::from_utf8(bytes).ok()?);
    }
    Some(args)
}

#[tokio::test]
async fn offline_mode_enforces_tarpit_jail_clones_and_success_reset() {
    let first = RedisLoginGuard::new("mock_login", "rullst:auth").expect("mock guard");
    let second = first.clone();
    assert_eq!(first.mode(), RedisLoginGuardMode::OfflineMock);
    assert_eq!(
        first.require_distributed().err(),
        Some(LoginGuardError::OfflineMockIsNotDistributed)
    );
    assert!(!first.is_jailed("alice@example.com").await.unwrap());
    assert_eq!(
        first
            .remaining_jail_time("alice@example.com")
            .await
            .unwrap(),
        None
    );

    let expected_delays = [
        Duration::ZERO,
        Duration::from_secs(1),
        Duration::from_secs(2),
        Duration::from_secs(4),
    ];
    for (idx, delay) in expected_delays.into_iter().enumerate() {
        let outcome = if idx % 2 == 0 {
            first.record_login_failure(" alice@example.com ").await
        } else {
            second.record_login_failure("alice@example.com").await
        }
        .unwrap();
        assert_eq!(outcome.delay, delay);
        assert!(!outcome.jailed);
        assert_eq!(outcome.remaining_jail, None);
    }

    let jailed = second
        .record_login_failure("alice@example.com")
        .await
        .unwrap();
    assert_eq!(jailed.delay, Duration::from_secs(5));
    assert!(jailed.jailed);
    assert!(jailed.remaining_jail.is_some());
    assert!(first.is_jailed("alice@example.com").await.unwrap());
    assert!(
        second
            .remaining_jail_time("alice@example.com")
            .await
            .unwrap()
            .is_some()
    );

    first
        .record_login_success("alice@example.com")
        .await
        .unwrap();
    assert!(!second.is_jailed("alice@example.com").await.unwrap());
    let restarted = second
        .record_login_failure("alice@example.com")
        .await
        .unwrap();
    assert_eq!(restarted.delay, Duration::ZERO);
    assert!(!restarted.jailed);
}

#[tokio::test]
async fn offline_with_policy_forwards_custom_thresholds() {
    let guard = RedisLoginGuard::with_policy(
        "mock_custom",
        "rullst:auth",
        2,
        Duration::from_secs(45),
        Duration::from_secs(30),
    )
    .expect("custom offline policy guard");
    let Backend::OfflineMock(local) = &guard.backend else {
        panic!("expected OfflineMock backend");
    };
    assert_eq!(local.max_failures, 2);
    assert_eq!(local.window_duration, Duration::from_secs(45));
    assert_eq!(local.jail_duration, Duration::from_secs(30));

    let first = guard.record_login_failure("custom-user").await.unwrap();
    assert_eq!(first.delay, Duration::ZERO);
    assert!(!first.jailed);

    let second = guard.record_login_failure("custom-user").await.unwrap();
    assert_eq!(second.delay, Duration::from_secs(5));
    assert!(second.jailed);
    assert!(
        second
            .remaining_jail
            .is_some_and(|ttl| ttl <= Duration::from_secs(30))
    );
}

#[tokio::test(start_paused = true)]
async fn async_failure_api_waits_for_progressive_delay() {
    let guard = RedisLoginGuard::new("", "rullst:auth").expect("empty URL selects offline mock");
    let first = guard
        .record_login_failure_and_wait("paused-user")
        .await
        .unwrap();
    assert_eq!(first.delay, Duration::ZERO);

    let started = tokio::time::Instant::now();
    let second = guard
        .record_login_failure_and_wait("paused-user")
        .await
        .unwrap();
    assert_eq!(second.delay, Duration::from_secs(1));
    assert!(started.elapsed() >= Duration::from_secs(1));
}

#[test]
fn configuration_and_key_derivation_fail_closed() {
    assert_eq!(
        RedisLoginGuard::with_policy(
            "mock_login",
            "rullst:auth",
            0,
            Duration::from_secs(60),
            Duration::from_secs(60),
        )
        .err(),
        Some(LoginGuardError::InvalidConfiguration("max_failures"))
    );
    assert!(
        RedisLoginGuard::with_policy(
            "mock_login",
            "rullst:auth",
            1,
            Duration::from_secs(60),
            Duration::from_secs(60),
        )
        .is_ok()
    );

    for bad_prefix in [
        String::new(),
        "p".repeat(MAX_KEY_PREFIX_BYTES + 1),
        "unsafe prefix".to_owned(),
        "bad/prefix".to_owned(),
    ] {
        assert_eq!(
            RedisLoginGuard::new("mock_login", bad_prefix).err(),
            Some(LoginGuardError::InvalidConfiguration("key_prefix"))
        );
    }
    assert!(RedisLoginGuard::new("mock_login", "p".repeat(MAX_KEY_PREFIX_BYTES)).is_ok());

    for url in ["mock_login", "redis://127.0.0.1:6379/"] {
        for bad_duration in [
            Duration::ZERO,
            Duration::from_micros(999),
            Duration::from_millis(86_400_001),
        ] {
            assert_eq!(
                RedisLoginGuard::with_policy(
                    url,
                    "rullst:auth",
                    5,
                    bad_duration,
                    Duration::from_secs(60),
                )
                .err(),
                Some(LoginGuardError::InvalidConfiguration("window_duration"))
            );
            assert_eq!(
                RedisLoginGuard::with_policy(
                    url,
                    "rullst:auth",
                    5,
                    Duration::from_secs(60),
                    bad_duration,
                )
                .err(),
                Some(LoginGuardError::InvalidConfiguration("jail_duration"))
            );
        }
        let truncated = RedisLoginGuard::with_policy(
            url,
            "rullst:auth",
            5,
            Duration::from_micros(1_500),
            Duration::from_secs(86_400),
        )
        .expect("1ms window and 1-day jail");
        assert_eq!(truncated.window_ms, 1);
        assert_eq!(truncated.jail_ms, 86_400_000);
        assert_eq!(truncated.jail_duration, Duration::from_secs(86_400));

        assert!(
            RedisLoginGuard::with_policy(
                url,
                "rullst:auth",
                5,
                Duration::from_secs(86_400),
                Duration::from_micros(1_500),
            )
            .is_ok()
        );
    }

    assert!(matches!(
        RedisLoginGuard::new("not a redis url", "rullst:auth"),
        Err(LoginGuardError::Backend(_))
    ));

    let distributed = RedisLoginGuard::new("redis://127.0.0.1:6379/", "rullst:auth").unwrap();
    assert_eq!(distributed.mode(), RedisLoginGuardMode::Distributed);
    assert!(distributed.require_distributed().is_ok());

    let (fail_key, jail_key) = distributed.redis_keys("sensitive@example.com");
    assert!(fail_key.starts_with("rullst:auth:fail:{"));
    assert!(jail_key.starts_with("rullst:auth:jail:{"));
    assert!(!fail_key.contains("sensitive@example.com"));
    assert!(!jail_key.contains("sensitive@example.com"));
    let fail_tag = fail_key.split(':').next_back().unwrap();
    let jail_tag = jail_key.split(':').next_back().unwrap();
    assert_eq!(fail_tag, jail_tag);
    assert!(fail_tag.starts_with('{') && fail_tag.ends_with('}'));

    assert!(REDIS_RECORD_FAILURE_SCRIPT.contains("redis.call('PTTL'"));
    assert!(REDIS_RECORD_FAILURE_SCRIPT.contains("redis.call('INCR'"));
    assert!(REDIS_RECORD_FAILURE_SCRIPT.contains("redis.call('PEXPIRE'"));
    assert!(REDIS_RECORD_FAILURE_SCRIPT.contains("redis.call('SET'"));
    assert!(REDIS_RECORD_FAILURE_SCRIPT.contains("redis.call('DEL'"));
}

#[tokio::test]
async fn identity_bounds_are_enforced_across_all_methods() {
    let guard = RedisLoginGuard::new("mock_login", "rullst:auth").unwrap();
    for bad in [
        String::new(),
        "   ".to_owned(),
        "x".repeat(MAX_IDENTITY_BYTES + 1),
    ] {
        assert_eq!(
            guard.record_login_failure(&bad).await.err(),
            Some(LoginGuardError::InvalidConfiguration("identity"))
        );
        assert_eq!(
            guard.is_jailed(&bad).await.err(),
            Some(LoginGuardError::InvalidConfiguration("identity"))
        );
        assert_eq!(
            guard.remaining_jail_time(&bad).await.err(),
            Some(LoginGuardError::InvalidConfiguration("identity"))
        );
        assert_eq!(
            guard.record_login_success(&bad).await.err(),
            Some(LoginGuardError::InvalidConfiguration("identity"))
        );
    }

    for good in ["k".to_owned(), "k".repeat(MAX_IDENTITY_BYTES)] {
        assert!(!guard.is_jailed(&good).await.unwrap());
        assert!(!guard.record_login_failure(&good).await.unwrap().jailed);
        guard.record_login_success(&good).await.unwrap();
    }
}

#[test]
fn backend_reply_parsers_reject_invalid_values() {
    assert_eq!(
        parse_pttl_reply(1_500),
        Ok(Some(Duration::from_millis(1_500)))
    );
    assert_eq!(parse_pttl_reply(0), Ok(None));
    assert_eq!(parse_pttl_reply(-2), Ok(None));
    assert_eq!(
        parse_pttl_reply(-1),
        Err(LoginGuardError::InvalidBackendResponse)
    );
    assert_eq!(
        parse_pttl_reply(-3),
        Err(LoginGuardError::InvalidBackendResponse)
    );

    let jail = Duration::from_secs(120);
    assert_eq!(
        parse_failure_reply(0, 1, 0, "user-1", jail),
        Ok(LoginGuardFailure {
            delay: Duration::ZERO,
            jailed: false,
            remaining_jail: None,
        })
    );
    assert_eq!(
        parse_failure_reply(0, 2, 0, "user-1", jail),
        Ok(LoginGuardFailure {
            delay: Duration::from_secs(1),
            jailed: false,
            remaining_jail: None,
        })
    );
    for (status, count, ttl_ms) in [
        (0, 0, 0),
        (0, -1, 0),
        (0, i64::MAX, 0),
        (0, 1, 1),
        (0, 1, -1),
        (1, 0, 500),
        (1, -1, 500),
        (1, i64::MAX, 500),
        (1, 3, 0),
        (1, 3, -1),
        (2, 0, 0),
        (2, 0, -1),
        (3, 1, 0),
        (-1, 1, 0),
    ] {
        assert_eq!(
            parse_failure_reply(status, count, ttl_ms, "user-1", jail),
            Err(LoginGuardError::InvalidBackendResponse),
            "expected InvalidBackendResponse for ({status}, {count}, {ttl_ms})"
        );
    }

    let bans_before = SecurityStore::global().snapshot().login_jail_bans;
    assert_eq!(
        parse_failure_reply(1, 3, 15_000, "jailed-user", jail),
        Ok(LoginGuardFailure {
            delay: JAILED_DELAY,
            jailed: true,
            remaining_jail: Some(Duration::from_millis(15_000)),
        })
    );
    assert!(SecurityStore::global().snapshot().login_jail_bans > bans_before);

    assert_eq!(
        parse_failure_reply(2, 0, 7_500, "jailed-user", jail),
        Ok(LoginGuardFailure {
            delay: JAILED_DELAY,
            jailed: true,
            remaining_jail: Some(Duration::from_millis(7_500)),
        })
    );
}

#[tokio::test]
async fn distributed_guard_reuses_connection_sends_hashed_keys_and_reconnects() {
    let redis = FakeRedis::start_with(&[
        // 1. EVAL -> attempt 1
        b"*3\r\n:0\r\n:1\r\n:0\r\n",
        // 2. EVAL -> attempt 3 triggers jail (120000 ms)
        b"*3\r\n:1\r\n:3\r\n:120000\r\n",
        // 3. PTTL -> 90000 ms left
        b":90000\r\n",
        // 4. PTTL -> still jailed for is_jailed()
        b":89000\r\n",
        // 5. DEL -> cleared 2 keys
        b":2\r\n",
        // 6. PTTL -> missing (-2)
        b":-2\r\n",
        // 7. Malformed reply forces connection discard on next call
        b"?\r\n",
        // 8. Next EVAL after reconnect -> attempt 1
        b"*3\r\n:0\r\n:1\r\n:0\r\n",
    ])
    .await;

    let guard = redis.guard();
    let clone = guard.clone();
    assert_eq!(redis.accepted(), 0, "construction must stay lazy");

    let first = guard
        .record_login_failure(" alice@example.com ")
        .await
        .unwrap();
    assert_eq!(first.delay, Duration::ZERO);
    assert!(!first.jailed);

    let jailed = clone
        .record_login_failure("alice@example.com")
        .await
        .unwrap();
    assert_eq!(jailed.delay, Duration::from_secs(5));
    assert!(jailed.jailed);
    assert_eq!(jailed.remaining_jail, Some(Duration::from_secs(120)));

    assert_eq!(
        guard
            .remaining_jail_time("alice@example.com")
            .await
            .unwrap(),
        Some(Duration::from_secs(90))
    );
    assert!(clone.is_jailed("alice@example.com").await.unwrap());

    guard
        .record_login_success("alice@example.com")
        .await
        .unwrap();
    assert!(!clone.is_jailed("alice@example.com").await.unwrap());
    assert_eq!(redis.accepted(), 1);

    // Unparsable reply marks the cached connection broken and triggers reconnect.
    assert!(matches!(
        guard.record_login_failure("alice@example.com").await,
        Err(LoginGuardError::Backend(_))
    ));
    let after_reconnect = guard
        .record_login_failure("alice@example.com")
        .await
        .unwrap();
    assert!(!after_reconnect.jailed);
    assert_eq!(redis.accepted(), 2);

    // Dropped TCP connection also recovers automatically.
    redis.drop_connections();
    tokio::task::yield_now().await;
    let mut recovered = false;
    for _ in 0..5 {
        if guard.is_jailed("alice@example.com").await.is_ok() {
            recovered = true;
            break;
        }
    }
    assert!(recovered, "guard must reconnect after dropped connection");
    assert_eq!(redis.accepted(), 3);

    let recorded = redis.commands.lock().unwrap();
    let (expected_fail_key, expected_jail_key) = guard.redis_keys("alice@example.com");
    let eval_cmd = &recorded[0];
    assert_eq!(eval_cmd[0], "EVAL");
    assert_eq!(eval_cmd[2], "2");
    assert_eq!(eval_cmd[3], expected_fail_key);
    assert_eq!(eval_cmd[4], expected_jail_key);
    assert_eq!(eval_cmd[5], "3");
    assert_eq!(eval_cmd[6], "60000");
    assert_eq!(eval_cmd[7], "120000");

    let pttl_cmd = &recorded[2];
    assert_eq!(pttl_cmd[0], "PTTL");
    assert_eq!(pttl_cmd[1], expected_jail_key);

    let del_cmd = &recorded[4];
    assert_eq!(del_cmd[0], "DEL");
    assert_eq!(del_cmd[1], expected_fail_key);
    assert_eq!(del_cmd[2], expected_jail_key);
}
