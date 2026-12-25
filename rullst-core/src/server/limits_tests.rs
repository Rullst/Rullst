#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::config::{Environment, RullstConfig, SecurityConfig};
use crate::resilience::{RateLimitConfig, RateLimiter};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

const SECOND: Duration = Duration::from_secs(1);

fn file(toml: &str) -> ServerConfig {
    RullstConfig::from_toml(toml).unwrap().server
}

fn message(result: Result<Limits, ServerError>) -> String {
    match result {
        Err(ServerError::Configuration(message)) => message,
        other => panic!("expected a configuration error, got {other:?}"),
    }
}

#[test]
fn nothing_set_keeps_every_limit_off() {
    let limits = Limits::default().resolve(&ServerConfig::default()).unwrap();
    assert_eq!(limits, Limits::default());
    assert!(!limits.any());
    assert_eq!(file(""), ServerConfig::default());
}

#[test]
fn any_single_limit_selects_the_limited_loop() {
    let one = [
        Limits {
            head_timeout: Some(SECOND),
            ..Limits::default()
        },
        Limits {
            body_timeout: Some(SECOND),
            ..Limits::default()
        },
        Limits {
            max_connections: Some(1),
            ..Limits::default()
        },
        Limits {
            drain_timeout: Some(SECOND),
            ..Limits::default()
        },
        Limits {
            write_timeout: Some(SECOND),
            ..Limits::default()
        },
    ];
    for limits in one {
        assert!(limits.any(), "{limits:?}");
    }
}

#[test]
fn the_server_table_sets_the_limits() {
    let config = file(
        "[server]\nrequest_head_timeout_seconds = 10\nrequest_body_timeout_seconds = 30\n\
         max_connections = 1024\nshutdown_drain_timeout_seconds = 20\n\
         response_write_timeout_seconds = 40\n",
    );
    assert_eq!(
        Limits::default().resolve(&config).unwrap(),
        Limits {
            head_timeout: Some(Duration::from_secs(10)),
            body_timeout: Some(Duration::from_secs(30)),
            max_connections: Some(1024),
            drain_timeout: Some(Duration::from_secs(20)),
            write_timeout: Some(Duration::from_secs(40)),
        }
    );
}

#[test]
fn the_builder_replaces_the_server_table() {
    let config = file(
        "[server]\nrequest_head_timeout_seconds = 10\nrequest_body_timeout_seconds = 30\n\
         max_connections = 1024\nshutdown_drain_timeout_seconds = 20\n\
         response_write_timeout_seconds = 40\n",
    );
    let server = Server::new(crate::Router::new())
        .request_head_timeout(Duration::from_millis(1500))
        .request_body_timeout(Duration::from_secs(5))
        .max_connections(7)
        .shutdown_drain_timeout(Duration::from_secs(3))
        .response_write_timeout(Duration::from_secs(4));
    assert_eq!(
        server.limits.resolve(&config).unwrap(),
        Limits {
            head_timeout: Some(Duration::from_millis(1500)),
            body_timeout: Some(Duration::from_secs(5)),
            max_connections: Some(7),
            drain_timeout: Some(Duration::from_secs(3)),
            write_timeout: Some(Duration::from_secs(4)),
        }
    );
}

#[test]
fn timeouts_outside_one_second_to_a_day_name_their_setting() {
    for (key, method) in [
        ("request_head_timeout_seconds", "request_head_timeout"),
        ("request_body_timeout_seconds", "request_body_timeout"),
        ("shutdown_drain_timeout_seconds", "shutdown_drain_timeout"),
        ("response_write_timeout_seconds", "response_write_timeout"),
    ] {
        for valid in [1, 86_400] {
            let limits = Limits::default()
                .resolve(&file(&format!("[server]\n{key} = {valid}\n")))
                .unwrap();
            assert!(limits.any(), "{key} = {valid}");
        }
        for invalid in [0, 86_401] {
            assert_eq!(
                message(
                    Limits::default().resolve(&file(&format!("[server]\n{key} = {invalid}\n")))
                ),
                format!("[server] {key} must be from 1 to 86400 seconds, got {invalid}")
            );
        }
        let set = |value: Duration| {
            let server = Server::new(crate::Router::new());
            match method {
                "request_head_timeout" => server.request_head_timeout(value),
                "request_body_timeout" => server.request_body_timeout(value),
                "shutdown_drain_timeout" => server.shutdown_drain_timeout(value),
                _ => server.response_write_timeout(value),
            }
            .limits
            .resolve(&ServerConfig::default())
        };
        for valid in [Duration::from_nanos(1), MAX_TIMEOUT] {
            assert!(set(valid).unwrap().any(), "{method}({valid:?})");
        }
        for invalid in [Duration::ZERO, MAX_TIMEOUT + Duration::from_nanos(1)] {
            assert_eq!(
                message(set(invalid)),
                format!(
                    "Server::{method} must be more than zero and at most 24 hours, got {invalid:?}"
                )
            );
        }
    }
}

#[test]
fn a_connection_limit_outside_one_to_a_million_names_its_setting() {
    let resolve = |limit: usize| {
        Server::new(crate::Router::new())
            .max_connections(limit)
            .limits
            .resolve(&ServerConfig::default())
    };
    for valid in [1, MAX_CONNECTIONS] {
        assert_eq!(resolve(valid).unwrap().max_connections, Some(valid));
        let from_file = Limits::default()
            .resolve(&file(&format!("[server]\nmax_connections = {valid}\n")))
            .unwrap();
        assert_eq!(from_file.max_connections, Some(valid));
    }
    for invalid in [0, MAX_CONNECTIONS + 1] {
        assert_eq!(
            message(resolve(invalid)),
            format!("Server::max_connections must be from 1 to 1048576, got {invalid}")
        );
        assert_eq!(
            message(
                Limits::default()
                    .resolve(&file(&format!("[server]\nmax_connections = {invalid}\n")))
            ),
            format!("[server] max_connections must be from 1 to 1048576, got {invalid}")
        );
    }
}

#[tokio::test]
async fn a_body_that_stops_arriving_is_refused_as_a_body_timeout() {
    let app = apply_body_deadline(
        axum::Router::new().route(
            "/",
            axum::routing::post(|body: axum::body::Bytes| async move { body.len().to_string() }),
        ),
        Duration::from_millis(50),
    );
    let stalled = Body::from_stream(futures_util::stream::pending::<
        Result<axum::body::Bytes, std::io::Error>,
    >());
    let response = app
        .oneshot(
            Request::post("/")
                .header("content-length", "10")
                .body(stalled)
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::REQUEST_TIMEOUT);
    assert_eq!(
        response.extensions().get::<crate::server::Refusal>(),
        Some(&crate::server::Refusal::BODY_TIMEOUT)
    );
    assert_eq!(crate::server::Refusal::BODY_TIMEOUT.layer(), "body-timeout");
}

#[tokio::test]
async fn bare_health_probes_stay_exempt_from_the_rate_limit_with_a_body_deadline() {
    let mut server =
        Server::new(crate::Router::new().route("/health", axum::routing::get(|| async { "ok" })))
            .rate_limit(RateLimiter::new(RateLimitConfig::new(1.0, 0.001)))
            .request_body_timeout(SECOND);
    server.limits = server.limits.resolve(&ServerConfig::default()).unwrap();
    let app = server
        .into_static_app(SecurityConfig::default(), Environment::Production)
        .unwrap();
    for _ in 0..3 {
        let mut request = Request::get("/health").body(Body::empty()).unwrap();
        request
            .extensions_mut()
            .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
                [203, 0, 113, 9],
                4000,
            ))));
        assert_eq!(
            app.clone().oneshot(request).await.unwrap().status(),
            StatusCode::OK
        );
    }
}

#[tokio::test]
async fn the_configuration_file_reports_its_unknown_keys() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("Rullst.toml");
    let (config, unknown) = crate::server::database_url::load_config_file_and_unknown_keys(&path)
        .await
        .unwrap();
    assert_eq!(config.server, ServerConfig::default());
    assert!(unknown.is_empty());

    std::fs::write(
        &path,
        "[server]\nmax_connections = 5\nmax_connection = 10\n\
         [database]\nquery_timeout_secs = 5\n[security]\nwaf_body_exempt_field = {}\n",
    )
    .unwrap();
    let (config, unknown) = crate::server::database_url::load_config_file_and_unknown_keys(&path)
        .await
        .unwrap();
    assert_eq!(config.server.max_connections, Some(5));
    let named = |table: &'static str, key: &str| (table, key.to_string());
    assert_eq!(
        unknown,
        [
            named("database", "query_timeout_secs"),
            named("security", "waf_body_exempt_field"),
            named("server", "max_connection"),
        ]
    );
    #[cfg(feature = "orm")]
    assert_eq!(
        crate::server::database_url::load_config_file(&path)
            .await
            .unwrap()
            .server
            .max_connections,
        Some(5)
    );
}

/// `ServerConfig::validate`, which `cargo rullst doctor` runs, accepts and
/// refuses exactly the `[server]` values that start-up does, with the same
/// message.
#[test]
fn the_file_check_and_start_up_agree() {
    for toml in [
        "[server]\n",
        "[server]\nrequest_head_timeout_seconds = 1\nmax_connections = 1048576\n",
        "[server]\nrequest_head_timeout_seconds = 0\n",
        "[server]\nrequest_body_timeout_seconds = 86401\n",
        "[server]\nmax_connections = 0\n",
        "[server]\nmax_connections = 1048577\nrequest_head_timeout_seconds = 0\n",
        "[server]\nshutdown_drain_timeout_seconds = 0\nresponse_write_timeout_seconds = 0\n",
        "[server]\nresponse_write_timeout_seconds = 86401\n",
    ] {
        let config = file(toml);
        let start_up = Limits::default().resolve(&config).map(|_| ());
        let checked = config.validate();
        match (start_up, checked) {
            (Ok(()), Ok(())) => {}
            (Err(ServerError::Configuration(message)), Err(error)) => assert_eq!(
                error,
                crate::config::ConfigError::InvalidServerConfiguration(message),
                "{toml}"
            ),
            (start_up, checked) => panic!("{toml}: start-up {start_up:?}, check {checked:?}"),
        }
    }
}
