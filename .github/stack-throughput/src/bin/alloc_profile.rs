//! Deterministic per-request heap allocation counter for Rullst middleware
//! stacks (`minimal`, individual `layer:*` middlewares, and `layer:baseline`
//! with and without a pre-minted `rullst_csrf` cookie).

use rullst::web::axum;
use rullst_stack_throughput::build_stack_router;
use serde::Serialize;
use std::alloc::{GlobalAlloc, Layout, System};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tower::{Service, ServiceExt};

struct CountingAlloc;

static MEASURING: AtomicBool = AtomicBool::new(false);
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static DEALLOCS: AtomicUsize = AtomicUsize::new(0);
static REALLOCS: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);

#[global_allocator]
static GLOBAL: CountingAlloc = CountingAlloc;

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if MEASURING.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
            BYTES.fetch_add(layout.size(), Ordering::Relaxed);
        }
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if MEASURING.load(Ordering::Relaxed) {
            DEALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if MEASURING.load(Ordering::Relaxed) {
            REALLOCS.fetch_add(1, Ordering::Relaxed);
            BYTES.fetch_add(new_size, Ordering::Relaxed);
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[derive(Serialize)]
struct Measurement {
    stack: String,
    endpoint: String,
    iterations: usize,
    allocs_per_req: f64,
    reallocs_per_req: f64,
    deallocs_per_req: f64,
    bytes_per_req: f64,
    delta_allocs_vs_minimal: f64,
    delta_bytes_vs_minimal: f64,
}

const WARMUP: usize = 200;
const ITERS: usize = 2_000;
const ENDPOINTS: &[&str] = &["/text", "/json", "/html"];
const STACKS: &[&str] = &[
    "minimal",
    "layer:headers",
    "layer:waf",
    "layer:csrf",
    "layer:baseline",
    "layer:baseline-cookie",
    "layer:baseline-shared",
    "layer:baseline-shared-cookie",
];

fn reset_counters() {
    ALLOCS.store(0, Ordering::SeqCst);
    DEALLOCS.store(0, Ordering::SeqCst);
    REALLOCS.store(0, Ordering::SeqCst);
    BYTES.store(0, Ordering::SeqCst);
}

fn extract_csrf_cookie(headers: &axum::http::HeaderMap) -> Option<String> {
    for value in headers.get_all(axum::http::header::SET_COOKIE) {
        if let Ok(raw) = value.to_str()
            && let Some(first) = raw.split(';').next()
            && first.starts_with("rullst_csrf=")
        {
            return Some(first.to_string());
        }
    }
    None
}

async fn send_once(
    app: &mut axum::Router,
    path: &str,
    cookie: Option<&str>,
) -> Result<(axum::http::StatusCode, Option<String>), Box<dyn std::error::Error>> {
    let mut builder = axum::http::Request::builder().uri(path);
    if let Some(cookie_value) = cookie {
        builder = builder.header(axum::http::header::COOKIE, cookie_value);
    }
    let req: axum::http::Request<axum::body::Body> = builder.body(axum::body::Body::empty())?;
    let ready = ServiceExt::<axum::http::Request<axum::body::Body>>::ready(app).await?;
    let resp = Service::call(ready, req).await?;
    let status = resp.status();
    let minted = extract_csrf_cookie(resp.headers());
    let _body = axum::body::to_bytes(resp.into_body(), 1024 * 1024).await?;
    Ok((status, minted))
}

async fn measure_pair(
    stack_label: &str,
    router_name: &str,
    endpoint: &str,
    with_cookie: bool,
) -> Result<(f64, f64, f64, f64), Box<dyn std::error::Error>> {
    let mut app = build_stack_router(router_name)?;
    let cookie = if with_cookie {
        let (status, minted) = send_once(&mut app, endpoint, None).await?;
        if status != axum::http::StatusCode::OK {
            return Err(format!("{stack_label} {endpoint} cookie seed status {status}").into());
        }
        Some(minted.ok_or("baseline did not mint a rullst_csrf cookie")?)
    } else {
        None
    };

    for _ in 0..WARMUP {
        let (status, _) = send_once(&mut app, endpoint, cookie.as_deref()).await?;
        if status != axum::http::StatusCode::OK {
            return Err(format!("{stack_label} {endpoint} returned status {status}").into());
        }
    }

    reset_counters();
    MEASURING.store(true, Ordering::SeqCst);
    for _ in 0..ITERS {
        let _ = send_once(&mut app, endpoint, cookie.as_deref()).await?;
    }
    MEASURING.store(false, Ordering::SeqCst);

    let iters = ITERS as f64;
    Ok((
        ALLOCS.load(Ordering::SeqCst) as f64 / iters,
        REALLOCS.load(Ordering::SeqCst) as f64 / iters,
        DEALLOCS.load(Ordering::SeqCst) as f64 / iters,
        BYTES.load(Ordering::SeqCst) as f64 / iters,
    ))
}

fn parse_json_out() -> Result<Option<PathBuf>, Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    match (args.next().as_deref(), args.next(), args.next()) {
        (None, _, _) => Ok(None),
        (Some("--json"), Some(path), None) => Ok(Some(PathBuf::from(path))),
        (Some("--json"), None, _) => Err("--json requires an output file path argument".into()),
        (Some("--json"), Some(_), Some(extra)) => {
            Err(format!("unexpected argument `{extra}`").into())
        }
        (Some(flag), _, _) => Err(format!("unknown flag `{flag}`").into()),
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let json_out = parse_json_out()?;
    let mut rows = Vec::new();
    let mut minimal_by_endpoint = std::collections::HashMap::new();

    for &endpoint in ENDPOINTS {
        for &stack in STACKS {
            let with_cookie = stack.ends_with("-cookie");
            let router_name = stack.strip_suffix("-cookie").unwrap_or(stack);
            let (allocs, reallocs, deallocs, bytes) =
                measure_pair(stack, router_name, endpoint, with_cookie).await?;
            let (base_allocs, base_bytes) = *minimal_by_endpoint
                .entry(endpoint)
                .or_insert((allocs, bytes));
            rows.push(Measurement {
                stack: stack.to_string(),
                endpoint: endpoint.to_string(),
                iterations: ITERS,
                allocs_per_req: allocs,
                reallocs_per_req: reallocs,
                deallocs_per_req: deallocs,
                bytes_per_req: bytes,
                delta_allocs_vs_minimal: allocs - base_allocs,
                delta_bytes_vs_minimal: bytes - base_bytes,
            });
        }
    }

    println!("## Deterministic Per-Request Heap Allocations ({ITERS} in-process requests)");
    println!();
    println!(
        "| Endpoint | Stack | Allocs/req | Delta vs minimal | Bytes/req | Delta B/req | Reallocs/req |"
    );
    println!("| :--- | :--- | ---: | ---: | ---: | ---: | ---: |");
    for row in &rows {
        println!(
            "| {} | `{}` | {:.2} | {:+.2} | {:.0} | {:+.0} | {:.2} |",
            row.endpoint,
            row.stack,
            row.allocs_per_req,
            row.delta_allocs_vs_minimal,
            row.bytes_per_req,
            row.delta_bytes_vs_minimal,
            row.reallocs_per_req
        );
    }

    if let Some(path) = json_out {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(path, serde_json::to_vec_pretty(&rows)?).await?;
    }
    Ok(())
}
