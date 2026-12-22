//! Unit tests for error console parsing and source context extraction.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

#[test]
fn test_find_source_location_linux() {
    let bt = "   0: rullst::error_console::tests::test_panic\n             at /home/user/project/src/error_console.rs:42";
    let res = find_source_location(bt);
    assert_eq!(
        res,
        Some(("/home/user/project/src/error_console.rs".to_string(), 42))
    );
}

#[test]
fn test_find_source_location_windows() {
    let bt = "   0: rullst::error_console::tests::test_panic\n             at C:\\Users\\user\\project\\src\\error_console.rs:55";
    let res = find_source_location(bt);
    assert_eq!(
        res,
        Some((
            "C:\\Users\\user\\project\\src\\error_console.rs".to_string(),
            55
        ))
    );
}

#[test]
fn test_find_source_location_none() {
    let bt = "   0: rust_panic\n             at /home/user/project/main.rs:100";
    let res = find_source_location(bt);
    assert_eq!(res, None);
}

#[test]
fn test_extract_source_context_bounds() {
    use std::io::Write;
    let cwd = std::env::current_dir().unwrap();
    let test_file = cwd.join("test_extract_source_context.rs");
    let mut file = std::fs::File::create(&test_file).unwrap();
    writeln!(file, "line 1").unwrap();
    writeln!(file, "line 2").unwrap();
    writeln!(file, "line 3").unwrap();
    file.sync_all().unwrap();

    let path_str = test_file.to_str().unwrap();

    // Testing line 1 (boundary)
    let ctx = extract_source_context(path_str, 1, 1).unwrap();
    assert_eq!(ctx.len(), 2);
    assert_eq!(ctx[0].1, "line 1");
    assert!(ctx[0].2); // is_target

    // Testing end of file
    let ctx = extract_source_context(path_str, 3, 1).unwrap();
    assert_eq!(ctx.len(), 2);
    assert_eq!(ctx[1].1, "line 3");
    assert!(ctx[1].2);

    let _ = std::fs::remove_file(test_file);
}

async fn panic_console_response(peer: Option<std::net::SocketAddr>) -> (u16, String) {
    panic_console_response_for_host(peer, "127.0.0.1:4000").await
}

async fn panic_console_response_for_host(
    peer: Option<std::net::SocketAddr>,
    host: &str,
) -> (u16, String) {
    use tower::ServiceExt;

    async fn panics() {
        panic!("secret panic payload");
    }

    let mut router = axum::Router::new()
        .route("/panic", axum::routing::get(panics))
        .layer(axum::middleware::from_fn(catch_panic_middleware));
    if let Some(peer) = peer {
        router = router.layer(axum::extract::connect_info::MockConnectInfo(peer));
    }
    let response = router
        .oneshot(
            axum::http::Request::get("/panic")
                .header("host", host)
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status().as_u16();
    let body = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    (status, String::from_utf8_lossy(&body).into_owned())
}

#[tokio::test]
async fn panic_console_hides_details_from_non_loopback_peers() {
    let (status, body) =
        panic_console_response(Some(std::net::SocketAddr::from(([192, 168, 1, 7], 4000)))).await;
    assert_eq!(status, 500);
    assert!(!body.contains("secret panic payload"), "{body}");

    let mapped: std::net::SocketAddr = "[::ffff:10.0.0.1]:4000".parse().unwrap();
    let (status, body) = panic_console_response(Some(mapped)).await;
    assert_eq!(status, 500);
    assert!(!body.contains("secret panic payload"), "{body}");

    for peer in ["127.0.0.1:4000", "[::1]:4000", "[::ffff:127.0.0.1]:4000"] {
        let (status, body) = panic_console_response(Some(peer.parse().unwrap())).await;
        assert_eq!(status, 500);
        assert!(body.contains("secret panic payload"), "{peer}: {body}");
    }

    // A loopback peer that names another host (a custom local name, a
    // rebinding page) is not local either.
    for host in ["myapp.test", "evil.example:4000"] {
        let (status, body) =
            panic_console_response_for_host(Some("127.0.0.1:4000".parse().unwrap()), host).await;
        assert_eq!(status, 500);
        assert!(!body.contains("secret panic payload"), "{host}: {body}");
    }

    let (_, body) = panic_console_response(None).await;
    assert!(body.contains("secret panic payload"), "{body}");
}

#[test]
fn source_location_accepts_columns_and_skips_std_frames() {
    let bt = "   0: std::panicking::begin_panic\n             at /rustc/0123abcd/library/std/src/panicking.rs:689:12\n   1: tokio::runtime::task::harness::poll\n             at /home/user/.cargo/registry/src/index.crates.io-1/tokio-1.52.3/src/runtime/task/harness.rs:473:19\n   2: app::controllers::users::show\n             at /home/user/project/src/controllers/users.rs:42:9";
    assert_eq!(
        find_source_location(bt),
        Some((
            "/home/user/project/src/controllers/users.rs".to_string(),
            42
        ))
    );
    let windows = "   0: app::main\n             at C:\\Users\\dev\\app\\src\\main.rs:7:5";
    assert_eq!(
        find_source_location(windows),
        Some(("C:\\Users\\dev\\app\\src\\main.rs".to_string(), 7))
    );
}

const LOCATED_PANIC_LINE: u32 = line!() + 3;

async fn located_panic() {
    panic!("located panic");
}

#[tokio::test]
async fn panic_console_reports_the_panic_site_not_the_middleware() {
    use tower::ServiceExt;

    let router = axum::Router::new()
        .route("/panic", axum::routing::get(located_panic))
        .layer(axum::middleware::from_fn(catch_panic_middleware));
    let response = router
        .oneshot(
            axum::http::Request::get("/panic")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let body = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let body = String::from_utf8_lossy(&body);
    // The panic location, or with RUST_BACKTRACE the same frame read from
    // the backtrace (then relative to the working directory).
    let expected = format!("src/error_console/tests.rs</span> (Line {LOCATED_PANIC_LINE})");
    assert!(
        body.contains(&expected),
        "{expected} missing from the console"
    );
    assert!(!body.contains("Could not pinpoint"));
}

#[tokio::test]
async fn panic_console_matches_the_default_nonce_csp() {
    use tower::ServiceExt;

    let router = axum::Router::new()
        .route("/panic", axum::routing::get(located_panic))
        .layer(axum::middleware::from_fn(catch_panic_middleware))
        .layer(axum::Extension(middleware::ErrorContextServed))
        .layer(axum::middleware::from_fn(
            crate::security::headers_middleware,
        ))
        .layer(axum::Extension(crate::config::SecurityConfig::default()));
    let response = router
        .oneshot(
            axum::http::Request::get("/panic")
                .body(axum::body::Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let csp = response.headers()["content-security-policy"]
        .to_str()
        .unwrap()
        .to_string();
    let nonce = csp
        .split("'nonce-")
        .nth(1)
        .and_then(|rest| rest.split('\'').next())
        .expect("nonce in the CSP")
        .to_string();
    let body = axum::body::to_bytes(response.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let body = String::from_utf8_lossy(&body);

    assert!(body.contains(&format!("<style nonce=\"{nonce}\">")));
    assert!(body.contains(&format!("<script nonce=\"{nonce}\">")));
    assert!(!body.contains("<style>") && !body.contains("<script>"));
    assert!(!body.contains("fonts.googleapis.com"));
    assert!(
        !body.contains(" style="),
        "inline style attributes need unsafe-inline"
    );

    // The assistant panel holds a selectable prompt; the copy button stays
    // hidden until the nonce-carrying script reveals it. No request is made.
    let id = body
        .split("<code class=\"context-url\">/_rullst/errors/")
        .nth(1)
        .map(|rest| {
            rest.chars()
                .take_while(char::is_ascii_hexdigit)
                .collect::<String>()
        })
        .expect("recorded-context path on the page");
    assert!(super::store::valid_id(&id), "{id}");
    assert!(body.contains("<textarea id=\"ai-prompt\" class=\"ai-prompt\" readonly"));
    assert!(body.contains("<button id=\"btn-copy\" type=\"button\" class=\"btn-copy\" hidden>"));
    assert!(
        !body.contains("cargo rullst ai"),
        "the removed CLI must not be named"
    );
    for request in [
        "fetch(",
        "XMLHttpRequest",
        "/_rullst/autofix",
        "/_rullst/explain",
    ] {
        assert!(!body.contains(request), "the page must not call {request}");
    }
    let context = super::store::lookup(&id).expect("recorded context");
    assert_eq!(context.method, "GET");
    assert_eq!(context.path, "/panic");
    assert_eq!(context.message, "located panic");
}

/// Windows reports panic locations as `src\error_console\tests.rs`; the page
/// shows the same `/` path on every OS.
#[tokio::test]
async fn backslash_panic_locations_display_with_forward_slashes() {
    let capture = capture::PanicCapture {
        location: Some(("rullst-core\\src\\error_console\\tests.rs".to_string(), 7)),
        backtrace: None,
    };
    let body = renderer::render_console_html("boom", &capture, None, None, None).await;
    assert!(
        body.contains("File: <span>rullst-core/src/error_console/tests.rs</span> (Line 7)"),
        "the location must use forward slashes"
    );
}
