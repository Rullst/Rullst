//! Shared `/studio/sql` flow for the SQLite, PostgreSQL, MySQL and MariaDB
//! test binaries. Each binary owns one process-wide ORM pool.
#![allow(clippy::unwrap_used, clippy::expect_used, dead_code)]

pub mod memory;

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use rullst_studio::{LocalStudioAccess, Studio, nl_sql::MAX_NL_SQL_ROWS};
use tower::ServiceExt;

/// The database server behind the ORM pool of the running test binary.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Backend {
    Sqlite,
    Postgres,
    MySql,
}

/// Rows seeded into `items`: five more than Studio shows.
pub const SEEDED_ROWS: i64 = 205;

pub fn handle_container_start_error(provider: &str, error: impl std::fmt::Display) {
    if std::env::var("RULLST_REQUIRE_TESTCONTAINERS").as_deref() == Ok("true") {
        panic!("{provider} testcontainer is required but failed to start: {error}");
    }
    eprintln!("skipping {provider} Studio SQL flow: {error}");
}

fn local_request(method: Method, uri: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, "127.0.0.1:5555")
        .header(header::ORIGIN, "http://127.0.0.1:5555")
}

fn with_loopback(mut req: Request<Body>) -> Request<Body> {
    req.extensions_mut()
        .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
            [127, 0, 0, 1],
            51240,
        ))));
    req
}

pub fn extract_hidden_input(html: &str, name: &str) -> Option<String> {
    let marker = format!("name=\"{name}\" value=\"");
    let start = html.find(&marker)? + marker.len();
    let end = html[start..].find('"')?;
    Some(html[start..start + end].to_string())
}

/// The refusal a page shows, for assertion messages.
pub fn refusal(html: &str) -> &str {
    html.split_once("Query Refused</p>")
        .and_then(|(_, rest)| rest.split_once("</p>"))
        .map_or("(no refusal on the page)", |(alert, _)| alert)
}

async fn read_body(response: axum::response::Response) -> String {
    String::from_utf8(
        to_bytes(response.into_body(), 512 * 1024)
            .await
            .unwrap()
            .to_vec(),
    )
    .unwrap()
}

/// Posts an `application/x-www-form-urlencoded` body as verified local Studio.
pub async fn post_form(app: &axum::Router, uri: &str, body: String) -> (StatusCode, String) {
    let response = app
        .clone()
        .oneshot(with_loopback(
            local_request(Method::POST, uri)
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(body))
                .unwrap(),
        ))
        .await
        .unwrap();
    let status = response.status();
    (status, read_body(response).await)
}

/// The value of a form control as a browser submits it. The HTML parser
/// turns CRLF and CR of the page source into LF, and form submission then
/// writes every line break of a value as CRLF, hidden fields included
/// (HTML Standard, "constructing the entry list").
pub fn browser_form_value(attribute_text: &str) -> String {
    let parsed = attribute_text.replace("\r\n", "\n").replace('\r', "\n");
    urlencoding::encode(&parsed.replace('\n', "\r\n")).into_owned()
}

/// Submits `sql` for review and returns the response.
pub async fn draft(app: &axum::Router, sql: &str) -> (StatusCode, String) {
    post_form(
        app,
        "/studio/sql/draft",
        format!("sql={}", urlencoding::encode(sql)),
    )
    .await
}

/// Approves the statement of a draft page the way a browser posts its form.
pub async fn approve_like_a_browser(app: &axum::Router, draft_html: &str) -> (StatusCode, String) {
    let token = extract_hidden_input(draft_html, "approval_token").expect("approval token");
    let sql = extract_hidden_input(draft_html, "sql").expect("hidden statement");
    post_form(
        app,
        "/studio/sql/execute",
        format!(
            "sql={}&approval_token={}",
            browser_form_value(&sql),
            urlencoding::encode(&token)
        ),
    )
    .await
}

pub async fn draft_and_execute(app: &axum::Router, sql: &str) -> (StatusCode, String) {
    let (draft_status, draft_html) = draft(app, sql).await;
    assert_eq!(
        draft_status,
        StatusCode::OK,
        "draft of {sql}: {}",
        refusal(&draft_html)
    );
    let token = extract_hidden_input(&draft_html, "approval_token").unwrap();
    post_form(
        app,
        "/studio/sql/execute",
        format!(
            "sql={}&approval_token={}",
            urlencoding::encode(sql),
            urlencoding::encode(&token)
        ),
    )
    .await
}

/// Drafts `sql` and, when Studio offers an approval, executes it. Returns the
/// draft status and the execution status, if there was one.
pub async fn attempt(app: &axum::Router, sql: &str) -> (StatusCode, Option<StatusCode>) {
    let (draft_status, draft_html) = draft(app, sql).await;
    let Some(token) = extract_hidden_input(&draft_html, "approval_token") else {
        return (draft_status, None);
    };
    let (status, _) = post_form(
        app,
        "/studio/sql/execute",
        format!(
            "sql={}&approval_token={}",
            urlencoding::encode(sql),
            urlencoding::encode(&token)
        ),
    )
    .await;
    (draft_status, Some(status))
}

pub async fn count_items() -> i64 {
    let pool = rullst_orm::Orm::try_pool().unwrap();
    sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM items")
        .fetch_one(pool)
        .await
        .unwrap()
}

#[cfg(feature = "ai")]
struct SchemaSpyProvider {
    seen_system: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

/// A reply shaped like a real model's: fenced, one clause per line.
#[cfg(feature = "ai")]
const MODEL_REPLY: &str = "```sql\nSELECT id, label\nFROM items\nORDER BY id ASC\n```";

#[cfg(feature = "ai")]
impl rullst_ai::AiProvider for SchemaSpyProvider {
    fn prompt<'life0, 'life1, 'async_trait>(
        &'life0 self,
        _text: &'life1 str,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<String, rullst_ai::AiError>>
                + Send
                + 'async_trait,
        >,
    >
    where
        'life0: 'async_trait,
        'life1: 'async_trait,
        Self: 'async_trait,
    {
        Box::pin(async { Ok(MODEL_REPLY.to_string()) })
    }

    fn chat<'life0, 'life1, 'async_trait>(
        &'life0 self,
        messages: &'life1 [rullst_ai::Message],
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<String, rullst_ai::AiError>>
                + Send
                + 'async_trait,
        >,
    >
    where
        'life0: 'async_trait,
        'life1: 'async_trait,
        Self: 'async_trait,
    {
        let mut guard = self.seen_system.lock().unwrap();
        for message in messages {
            guard.push(message.content.clone());
        }
        Box::pin(async { Ok(MODEL_REPLY.to_string()) })
    }

    fn embed<'life0, 'life1, 'async_trait>(
        &'life0 self,
        _text: &'life1 str,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = Result<Vec<f32>, rullst_ai::AiError>>
                + Send
                + 'async_trait,
        >,
    >
    where
        'life0: 'async_trait,
        'life1: 'async_trait,
        Self: 'async_trait,
    {
        Box::pin(async { Ok(vec![0.0]) })
    }
}

/// Creates `studio_write_item()`, a function whose call inserts one row, so
/// a `SELECT` that the guard accepts attempts a write on the server.
async fn create_writing_function(backend: Backend) {
    let pool = rullst_orm::Orm::try_pool().unwrap();
    let definition = match backend {
        Backend::Postgres => {
            "CREATE FUNCTION studio_write_item() RETURNS integer LANGUAGE sql AS \
             'INSERT INTO items (id, label) VALUES (900001, ''written'') RETURNING 1'"
        }
        Backend::MySql => {
            "CREATE FUNCTION studio_write_item() RETURNS INT DETERMINISTIC MODIFIES SQL DATA \
             BEGIN INSERT INTO items (id, label) VALUES (900001, 'written'); RETURN 1; END"
        }
        Backend::Sqlite => return,
    };
    // The text protocol: MySQL does not prepare `CREATE FUNCTION`. With its
    // binary log on, MySQL 8 wants the function declared deterministic.
    sqlx::raw_sql(definition).execute(pool).await.unwrap();
}

/// Studio answers 504 after 5 seconds; PostgreSQL must not keep working on
/// the statement afterwards.
async fn postgres_stops_a_statement_studio_gave_up_on(app: &axum::Router) {
    let pool = rullst_orm::Orm::try_pool().unwrap();
    let started = std::time::Instant::now();
    let (status, _) = draft_and_execute(app, "SELECT pg_sleep(30)").await;
    assert_eq!(status, StatusCode::GATEWAY_TIMEOUT);
    assert!(started.elapsed() < std::time::Duration::from_secs(15));

    let give_up = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let running = sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM pg_stat_activity \
             WHERE state = 'active' AND pid <> pg_backend_pid() \
             AND query LIKE '%pg_sleep(30)%'",
        )
        .fetch_one(pool)
        .await
        .unwrap();
        if running == 0 {
            break;
        }
        assert!(
            std::time::Instant::now() < give_up,
            "PostgreSQL still runs the statement Studio stopped waiting for"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// The text of the first result cell of a Studio SQL answer page.
pub fn first_cell(html: &str) -> String {
    html.split_once("<td class=\"px-4 py-2.5")
        .and_then(|(_, cell)| cell.split_once('>'))
        .and_then(|(_, cell)| cell.split_once('<'))
        .map(|(value, _)| value.trim().to_string())
        .unwrap_or_default()
}

/// The same for MySQL and MariaDB, whose server only notices a closed
/// connection when it writes to it: Studio sets a server-side time limit
/// (`max_execution_time`, or MariaDB's `max_statement_time`), so the server
/// stops the statement by itself.
async fn mysql_stops_a_statement_studio_gave_up_on(app: &axum::Router) {
    let pool = rullst_orm::Orm::try_pool().unwrap();
    let version = sqlx::query_scalar::<_, String>("SELECT VERSION()")
        .fetch_one(pool)
        .await
        .unwrap();
    let variable = if version.to_ascii_lowercase().contains("mariadb") {
        "max_statement_time"
    } else {
        "max_execution_time"
    };
    let (limit_status, limit_html) = draft_and_execute(
        app,
        &format!("SELECT CAST(@@{variable} AS CHAR) AS stop_after"),
    )
    .await;
    assert_eq!(limit_status, StatusCode::OK, "{}", refusal(&limit_html));
    let shown = first_cell(&limit_html);
    let seconds: f64 = shown.parse().unwrap_or(0.0);
    let seconds = if variable == "max_execution_time" {
        seconds / 1000.0
    } else {
        seconds
    };
    assert!(
        seconds > 0.0 && seconds <= 5.0,
        "expected a server-side limit within 5 seconds, got {variable} = {shown:?}"
    );

    // Would run for hours. `SLEEP()` checks for the server's limit only every
    // 5 s and can miss the moment it expires, so it does not show whether a
    // statement that works is stopped.
    let busy = "SELECT SUM(a.id + b.id + c.id + d.id + e.id + f.id) AS rullst_busy \
                FROM items a, items b, items c, items d, items e, items f";
    for statement in ["SELECT SLEEP(30)", busy] {
        studio_gives_up_on(app, statement).await;
    }

    let give_up = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        let running = sqlx::query_scalar::<_, String>(
            "SELECT CONCAT_WS(' ', command, time, state) \
             FROM information_schema.processlist \
             WHERE id <> CONNECTION_ID() AND info LIKE '%rullst_busy%'",
        )
        .fetch_all(pool)
        .await
        .unwrap();
        if running.is_empty() {
            break;
        }
        assert!(
            std::time::Instant::now() < give_up,
            "{version} still runs the statement Studio stopped waiting for: {running:?}"
        );
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

async fn studio_gives_up_on(app: &axum::Router, statement: &str) {
    let started = std::time::Instant::now();
    let (status, html) = draft_and_execute(app, statement).await;
    // The server's limit never expires before Studio's deadline, and rows
    // that arrive after it are refused, so the answer is the deadline's even
    // when the server stops the statement first (MySQL then ends the
    // interrupted `SLEEP()` with the value 1 and no error).
    assert_eq!(
        status,
        StatusCode::GATEWAY_TIMEOUT,
        "expected 504, got {status}: {}",
        refusal(&html)
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(15));
}

pub async fn exercise_nl_sql_flow(db_url: &str, backend: Backend) {
    rullst_orm::Orm::init(db_url).await.unwrap();
    let pool = rullst_orm::Orm::try_pool().unwrap();
    sqlx::query("CREATE TABLE items (id INTEGER PRIMARY KEY, label TEXT NOT NULL)")
        .execute(pool)
        .await
        .unwrap();

    let insert_sql = if backend == Backend::Postgres {
        "INSERT INTO items (id, label) VALUES ($1, $2)"
    } else {
        "INSERT INTO items (id, label) VALUES (?, ?)"
    };
    for i in 1..=SEEDED_ROWS {
        sqlx::query(insert_sql)
            .bind(i)
            .bind(format!("item-{i}"))
            .execute(pool)
            .await
            .unwrap();
    }
    assert_eq!(SEEDED_ROWS, MAX_NL_SQL_ROWS as i64 + 5);

    #[cfg(feature = "ai")]
    let seen_prompts = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));

    let studio = Studio::new();
    #[cfg(feature = "ai")]
    let studio = studio.with_ai_client(rullst_ai::AiClient::new(SchemaSpyProvider {
        seen_system: seen_prompts.clone(),
    }));
    let app = studio
        .into_router(LocalStudioAccess::loopback_only())
        .unwrap();

    // 1. With the AI feature, the draft is grounded in the live schema, and a
    //    reply that spans several lines can be approved from a browser.
    #[cfg(feature = "ai")]
    {
        let (ai_status, ai_html) = post_form(
            &app,
            "/studio/sql/draft",
            "prompt=List+all+items+by+id".to_string(),
        )
        .await;
        assert_eq!(ai_status, StatusCode::OK);
        assert!(ai_html.contains("AI Draft (Schema-Grounded)"));
        let joined = seen_prompts.lock().unwrap().join("\n");
        assert!(
            joined.contains("- items(id, label)"),
            "expected schema context in prompt, got: {joined}"
        );
        assert_eq!(
            extract_hidden_input(&ai_html, "sql").as_deref(),
            Some("SELECT id, label\nFROM items\nORDER BY id ASC")
        );
        let (approved, approved_html) = approve_like_a_browser(&app, &ai_html).await;
        assert_eq!(approved, StatusCode::OK, "{}", refusal(&approved_html));
        assert!(approved_html.contains("item-1"));
    }

    // 2. Approved query exceeding MAX_NL_SQL_ROWS enforces cap and marks truncation.
    let (status, exec_html) =
        draft_and_execute(&app, "SELECT id, label FROM items ORDER BY id ASC").await;
    assert_eq!(status, StatusCode::OK, "{}", refusal(&exec_html));
    assert!(exec_html.contains("Query Results"));
    assert!(exec_html.contains("item-1"));
    assert!(exec_html.contains("item-200<"));
    assert!(!exec_html.contains("item-201<"));
    assert!(exec_html.contains("additional rows were truncated"));

    // 3. Single-row query reports exact row count without truncation.
    let (one_status, one_html) =
        draft_and_execute(&app, "SELECT id, label FROM items WHERE id = 1").await;
    assert_eq!(one_status, StatusCode::OK);
    assert!(one_html.contains("Returned 1 row(s)."));
    assert!(one_html.contains("item-1"));

    // 4. Zero-row query renders empty result message.
    let (zero_status, zero_html) =
        draft_and_execute(&app, "SELECT id, label FROM items WHERE id = -1").await;
    assert_eq!(zero_status, StatusCode::OK);
    assert!(zero_html.contains("returned 0 rows"));

    // 5. A statement drafted with LF line endings is approved by a form post
    //    that carries CRLF, as every browser sends a multi-line hidden field.
    let (multi_status, multi_html) =
        draft(&app, "SELECT id, label\nFROM items\nWHERE id = 2").await;
    assert_eq!(multi_status, StatusCode::OK);
    let (crlf_status, crlf_html) = approve_like_a_browser(&app, &multi_html).await;
    assert_eq!(crlf_status, StatusCode::OK, "{}", refusal(&crlf_html));
    assert!(crlf_html.contains("item-2<"));
    assert!(crlf_html.contains("Returned 1 row(s)."));

    // 6. The server itself runs the statement read-only: a function that
    //    writes passes the guard (its name says nothing) and is refused.
    if backend != Backend::Sqlite {
        create_writing_function(backend).await;
        let (write_status, write_html) =
            draft_and_execute(&app, "SELECT studio_write_item() AS wrote").await;
        assert_eq!(
            write_status,
            StatusCode::BAD_REQUEST,
            "the server ran a function that writes: {}",
            refusal(&write_html)
        );
        assert_eq!(count_items().await, SEEDED_ROWS);
        // The same call outside Studio writes, so the refusal above came
        // from the read-only transaction and not from the function.
        sqlx::query("SELECT studio_write_item()")
            .execute(pool)
            .await
            .unwrap();
        assert_eq!(count_items().await, SEEDED_ROWS + 1);
        sqlx::query("DELETE FROM items WHERE id = 900001")
            .execute(pool)
            .await
            .unwrap();
    }
    if backend == Backend::Postgres {
        let (ro_status, ro_html) = draft_and_execute(
            &app,
            "SELECT current_setting('transaction_read_only') AS ro, \
             current_setting('statement_timeout') AS stop_after",
        )
        .await;
        assert_eq!(ro_status, StatusCode::OK);
        assert!(ro_html.contains(">on<"), "expected read-only tx");
        assert!(ro_html.contains(">5s<"), "expected a server-side limit");
        postgres_stops_a_statement_studio_gave_up_on(&app).await;
    }
    if backend == Backend::MySql {
        // The server caps a top-level SELECT that has no LIMIT of its own.
        let (cap_status, cap_html) =
            draft_and_execute(&app, "SELECT CAST(@@sql_select_limit AS CHAR) AS cap").await;
        assert_eq!(cap_status, StatusCode::OK);
        assert!(cap_html.contains(">201<"), "expected a server-side row cap");
        // A join whose columns share a name is sent as written.
        let (join_status, join_html) = draft_and_execute(
            &app,
            "SELECT a.id, b.id FROM items a JOIN items b ON b.id = a.id WHERE a.id = 3",
        )
        .await;
        assert_eq!(join_status, StatusCode::OK);
        assert!(join_html.contains("Returned 1 row(s)."));
        mysql_stops_a_statement_studio_gave_up_on(&app).await;
    }
    // The setting Studio made for its statement ended with its connection.
    if backend == Backend::MySql {
        let pooled = sqlx::query_scalar::<_, String>("SELECT CAST(@@sql_select_limit AS CHAR)")
            .fetch_one(pool)
            .await
            .unwrap();
        assert_ne!(pooled, "201", "Studio's connection went back to the pool");
        // So did its time limit: the application's connections keep the
        // server default, 0 (no limit), on MySQL and MariaDB alike.
        let version = sqlx::query_scalar::<_, String>("SELECT VERSION()")
            .fetch_one(pool)
            .await
            .unwrap();
        let variable = if version.to_ascii_lowercase().contains("mariadb") {
            "max_statement_time"
        } else {
            "max_execution_time"
        };
        let pooled_limit = sqlx::query_scalar::<_, String>(sqlx::AssertSqlSafe(format!(
            "SELECT CAST(@@{variable} AS CHAR)"
        )))
        .fetch_one(pool)
        .await
        .unwrap();
        assert_eq!(
            pooled_limit.parse::<f64>().ok(),
            Some(0.0),
            "{variable} = {pooled_limit} on a pooled connection"
        );
    }

    // 7. Text that hides statements from a quote-aware scan never changes the
    //    table: SQLite reads `[...]` as an identifier, MySQL reads `\'` as an
    //    escaped quote, PostgreSQL reads `$tag$...$tag$` as a string.
    for hostile in [
        "SELECT 1 AS [\"]; COMMIT; DELETE FROM items; SELECT 1 AS [\"]",
        "SELECT 1 AS [x'], 2; COMMIT; DELETE FROM items; SELECT 1 AS [']",
        "WITH c([\"]) AS (SELECT 1) DELETE FROM items WHERE id IN (SELECT [\"] FROM c) AND 1 IN (SELECT 1)",
        "SELECT '\\''; DELETE FROM items; SELECT '\\''",
        "SELECT $a$'$a$; DELETE FROM items; SELECT $a$'$a$",
    ] {
        let (draft_status, executed) = attempt(&app, hostile).await;
        assert_eq!(
            count_items().await,
            SEEDED_ROWS,
            "{hostile} changed the table (draft {draft_status}, execute {executed:?})"
        );
        assert_eq!(draft_status, StatusCode::BAD_REQUEST, "{hostile}");
        assert_eq!(executed, None, "{hostile}");
    }

    // 8. Nonexistent table surfaces a clean 400 error.
    let (bad_status, _) = draft_and_execute(&app, "SELECT id FROM missing_table_xyz").await;
    assert_eq!(bad_status, StatusCode::BAD_REQUEST);
}
