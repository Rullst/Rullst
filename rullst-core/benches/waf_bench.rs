//! What the Core WAF costs on a request body under the 13.0 rules and under
//! `[app] behavior = "13.1"` (issue #1002).
//!
//! Every request runs through `waf_middleware` on an Axum router, as a
//! request from a client does: the body is buffered, screened (on Tokio's
//! blocking pool above 64 KiB) and handed back to the route. The rules come
//! from a `BehaviorVersion` request extension, so each benchmark ID ends in
//! the rules it measured (`13.0` or `13.1`). Before timing, each router is
//! sent a body that only the 13.1 rules refuse, so a benchmark named `13.1`
//! cannot silently run the 13.0 rules (or the reverse).
//!
//! `.github/check-hot-path-benches.py` gates the bencher output of this file
//! and `security_baseline_bench` with ratios measured in the same job, against the limits
//! in `.github/hot-path-benches/budget.toml`. The `reference/*` workloads do
//! not call Rullst: they scale the gate's WAF ratios to the runner's CPU.

use axum::Router;
use axum::body::{Body, Bytes};
use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::routing::post;
use criterion::{BenchmarkId, Criterion, SamplingMode, criterion_group, criterion_main};
use rullst_core::config::{BehaviorVersion, SecurityConfig};
use rullst_core::security::waf_middleware;
use std::hint::black_box;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

/// The WAF's body inspection limit (1 MiB).
const MIB: usize = 1024 * 1024;
/// A body just past the 64 KiB above which the WAF screens off the worker.
const LARGE: usize = 96 * 1024;

const RULES: [(BehaviorVersion, &str); 2] = [
    (BehaviorVersion::V13_0, "13.0"),
    (BehaviorVersion::V13_1, "13.1"),
];

/// The prefix of the crafted bodies in the 13.1.0-rc.1 measurement
/// (`rullst-core/src/security/waf/scan_cost_tests.rs`, PR #984): it gives
/// the 13.1 decoding passes something to decode.
const CRAFTED_PREFIX: &str = "%25 /*x*/ &#65; \u{e9}";

/// Decodes to another text twice and holds an executable comment and both
/// kinds of character reference.
const EVERY_PASS_PREFIX: &str = "%2541 /*x*/ /*!x*/ &#65; &tab; \u{e9}";

/// [`EVERY_PASS_PREFIX`] and names that read one long number again, up to just
/// below the budget of the 13.1 rules.
fn nearly_spent() -> String {
    let (names, number) = ("sleep#".repeat(150), "1".repeat(68_000));
    format!("{EVERY_PASS_PREFIX}{names}\n{number}")
}

/// `prefix` followed by as many `unit`s as fit in `limit` bytes.
fn padded(prefix: &str, unit: &str, limit: usize) -> Bytes {
    let mut body = String::from(prefix);
    while body.len() + unit.len() <= limit {
        body.push_str(unit);
    }
    Bytes::from(body)
}

/// A JSON array of user records of at most `limit` bytes.
fn benign_json(limit: usize) -> Bytes {
    let mut body = String::from("[");
    let mut n = 0_u32;
    loop {
        let item = format!(
            r#"{{"id":{n},"name":"User {n}","email":"user{n}@example.com","active":true,"bio":"Lorem ipsum dolor sit amet, consectetur adipiscing elit; sed do eiusmod tempor (incididunt) ut labore et dolore magna aliqua.","tags":["alpha","beta"]}},"#
        );
        if body.len() + item.len() + 2 > limit {
            break;
        }
        body.push_str(&item);
        n += 1;
    }
    body.pop();
    body.push(']');
    Bytes::from(body)
}

/// One measured body: its benchmark name, media type and bytes.
struct Shape {
    name: &'static str,
    content_type: &'static str,
    body: Bytes,
}

fn small_shapes() -> Vec<Shape> {
    vec![Shape {
        name: "benign_form_small",
        content_type: "application/x-www-form-urlencoded",
        body: Bytes::from_static(
            b"title=Quarterly+report&body=Revenue+grew+4%25+over+the+last+quarter.&tags=finance%2Creport",
        ),
    }]
}

fn large_shapes() -> Vec<Shape> {
    vec![
        Shape {
            name: "benign_json_96kib",
            content_type: "application/json",
            body: benign_json(LARGE),
        },
        Shape {
            name: "crafted_text_96kib",
            content_type: "text/plain",
            body: padded(CRAFTED_PREFIX, ";", LARGE),
        },
        Shape {
            name: "benign_json_1mib",
            content_type: "application/json",
            body: benign_json(MIB),
        },
        // The two slowest crafted shapes of PR #984: about 80 and 95 ms
        // under 13.1, 24 and 31 ms under 13.0, on a laptop CPU.
        Shape {
            name: "crafted_text_1mib",
            content_type: "text/plain",
            body: padded(CRAFTED_PREFIX, ";", MIB),
        },
        Shape {
            name: "crafted_text_1mib_s",
            content_type: "text/plain",
            body: padded(CRAFTED_PREFIX, ";s", MIB),
        },
        // Every pass of the detector, and comments that the databases read
        // apart: it spends the budget of the 13.1 rules of 13.1.0-rc.2.
        Shape {
            name: "crafted_text_1mib_budget",
            content_type: "text/plain",
            body: padded(EVERY_PASS_PREFIX, "\nsl;union#;", MIB),
        },
        // The slowest shape found under the 13.1 rules, by searches over
        // their words, comments, quotes and signs: what takes the budget and
        // is accepted, then the slowest text for the detector's own scan.
        Shape {
            name: "crafted_text_1mib_worst",
            content_type: "text/plain",
            body: padded(&nearly_spent(), "&&'", MIB),
        },
    ]
}

/// A body that the 13.1 rules refuse (an event-handler attribute) and the
/// 13.0 rules accept (`behavior_tests.rs` in the WAF's tests).
const ONLY_13_1_REFUSES: &str = "window.onload = init";

/// A browser's `User-Agent`, so the WAF's blocklist check runs.
const USER_AGENT: &str = "Mozilla/5.0 (X11; Linux x86_64; rv:135.0) Gecko/20100101 Firefox/135.0";

/// What stands where the WAF would: nothing but `from_fn`'s plumbing.
async fn pass_through(req: Request, next: Next) -> axum::response::Response {
    next.run(req).await
}

/// A route that answers `204`, behind the WAF with `behavior`'s rules, or,
/// for `None`, behind a pass-through middleware: the same `from_fn` and
/// extension layers without the WAF, so a ratio isolates the WAF's work.
fn app(behavior: Option<BehaviorVersion>) -> Router {
    let routes = Router::new().route("/submit", post(|| async { StatusCode::NO_CONTENT }));
    let routes = match behavior {
        None => routes.layer(axum::middleware::from_fn(pass_through)),
        Some(_) => routes.layer(axum::middleware::from_fn(waf_middleware)),
    };
    routes
        .layer(axum::Extension(behavior.unwrap_or(BehaviorVersion::V13_0)))
        .layer(axum::Extension(Arc::new(SecurityConfig::default())))
}

fn request(shape: &Shape) -> Request {
    Request::post("/submit")
        .header(header::USER_AGENT, USER_AGENT)
        .header(header::CONTENT_TYPE, shape.content_type)
        .header(header::CONTENT_LENGTH, shape.body.len())
        .body(Body::from(shape.body.clone()))
        .expect("valid request")
}

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("Tokio runtime")
}

/// Sends `shape` once and checks that the WAF passed it: a refused body
/// would stop at its first signature and measure much less than a full
/// screening.
fn assert_passes(rt: &tokio::runtime::Runtime, app: &Router, shape: &Shape, rules: &str) {
    let status = rt
        .block_on(app.clone().oneshot(request(shape)))
        .expect("infallible router")
        .status();
    assert_eq!(
        status,
        StatusCode::NO_CONTENT,
        "{} under {rules}",
        shape.name
    );
}

/// Checks that `app` applies `behavior`'s rules: [`ONLY_13_1_REFUSES`] is
/// refused under 13.1 and passed under 13.0.
fn assert_rules(rt: &tokio::runtime::Runtime, app: &Router, behavior: BehaviorVersion) {
    let probe = Shape {
        name: "only_13_1_refuses",
        content_type: "text/plain",
        body: Bytes::from_static(ONLY_13_1_REFUSES.as_bytes()),
    };
    let status = rt
        .block_on(app.clone().oneshot(request(&probe)))
        .expect("infallible router")
        .status();
    let expected = if behavior == BehaviorVersion::V13_0 {
        StatusCode::NO_CONTENT
    } else {
        StatusCode::FORBIDDEN
    };
    assert_eq!(status, expected, "the rules applied under {behavior}");
}

fn bench_shapes(c: &mut Criterion, group_name: &str, shapes: &[Shape], heavy: bool) {
    let rt = runtime();
    let mut group = c.benchmark_group(group_name);
    if heavy {
        group
            .sampling_mode(SamplingMode::Flat)
            .sample_size(10)
            .warm_up_time(Duration::from_secs(1))
            .measurement_time(Duration::from_secs(4));
    }
    for shape in shapes {
        for (behavior, rules) in RULES {
            let app = app(Some(behavior));
            assert_rules(&rt, &app, behavior);
            assert_passes(&rt, &app, shape, rules);
            group.bench_function(BenchmarkId::new(shape.name, rules), |b| {
                b.to_async(&rt)
                    .iter(|| app.clone().oneshot(black_box(request(shape))));
            });
        }
    }
    group.finish();
}

/// Small bodies, screened on the worker, and the same request on the same
/// layers with a pass-through in place of the WAF (`no_waf`), the
/// denominator of their gate ratio.
fn bench_small_bodies(c: &mut Criterion) {
    let shapes = small_shapes();
    bench_shapes(c, "waf_body", &shapes, false);
    let rt = runtime();
    let bare = app(None);
    assert_passes(&rt, &bare, &shapes[0], "no_waf");
    let mut group = c.benchmark_group("waf_body");
    group.bench_function(BenchmarkId::new(shapes[0].name, "no_waf"), |b| {
        b.to_async(&rt)
            .iter(|| bare.clone().oneshot(black_box(request(&shapes[0]))));
    });
    group.finish();
}

/// Bodies over 64 KiB, screened on Tokio's blocking pool.
fn bench_large_bodies(c: &mut Criterion) {
    bench_shapes(c, "waf_body_large", &large_shapes(), true);
}

/// A 1 MiB pass that does not call Rullst: an FNV-1a hash of the crafted
/// body's bytes through a lookup table, a serial dependency of one multiply
/// per byte. The gate divides the WAF figures over 64 KiB by it, so a slower
/// or faster runner moves both. `ascii_lowercase_1mib` (vectorized by the
/// standard library) is reported only: its ratios varied as much between
/// CPU models.
fn fnv_table_hash(bytes: &[u8], table: &[u8; 256]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(table[usize::from(*byte)])).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn bench_reference(c: &mut Criterion) {
    let body = padded(CRAFTED_PREFIX, ";", MIB);
    let mut table = [0_u8; 256];
    for (slot, value) in table.iter_mut().zip(0_u8..) {
        *slot = value.rotate_left(3) ^ 0x5a;
    }
    let table = black_box(table);
    let mut group = c.benchmark_group("reference");
    group.bench_function("fnv_table_1mib", |b| {
        b.iter(|| fnv_table_hash(black_box(&body), &table));
    });
    group.bench_function("ascii_lowercase_1mib", |b| {
        b.iter(|| black_box(&body).to_ascii_lowercase());
    });
    group.finish();
}

/// Eight crafted 1 MiB bodies at once on a four-worker runtime: the WAF
/// screens at most one large body per CPU (at least two) at a time, so this
/// measures the screening slots, not one scan. Reported, not gated: it
/// depends on the runner's CPU count.
fn bench_concurrent_screening(c: &mut Criterion) {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .expect("Tokio runtime");
    let shape = Shape {
        name: "crafted_text_1mib",
        content_type: "text/plain",
        body: padded(CRAFTED_PREFIX, ";", MIB),
    };
    let mut group = c.benchmark_group("waf_concurrent");
    group
        .sampling_mode(SamplingMode::Flat)
        .sample_size(10)
        .warm_up_time(Duration::from_secs(1))
        .measurement_time(Duration::from_secs(6));
    for (behavior, rules) in RULES {
        let app = app(Some(behavior));
        assert_rules(&rt, &app, behavior);
        group.bench_function(BenchmarkId::new("8x_crafted_text_1mib", rules), |b| {
            b.to_async(&rt).iter(|| async {
                let requests = (0..8).map(|_| {
                    let app = app.clone();
                    let request = request(&shape);
                    tokio::spawn(async move { app.oneshot(request).await })
                });
                for response in futures_util::future::join_all(requests).await {
                    let status = response.expect("task").expect("router").status();
                    assert_eq!(status, StatusCode::NO_CONTENT);
                }
            });
        });
    }
    group.finish();
}

criterion_group!(
    name = benches;
    config = Criterion::default().sample_size(100);
    targets = bench_reference, bench_small_bodies, bench_large_bodies, bench_concurrent_screening
);
criterion_main!(benches);
