#![cfg(all(
    debug_assertions,
    feature = "local",
    not(all(feature = "strict-mysql", not(feature = "strict-postgres")))
))]
#![allow(clippy::unwrap_used, clippy::expect_used)]

use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use rullst_studio::{LocalStudioAccess, Studio, nl_sql::MAX_NL_SQL_ROWS};
use tower::ServiceExt;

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

fn extract_hidden_input(html: &str, name: &str) -> Option<String> {
    let marker = format!("name=\"{name}\" value=\"");
    let start = html.find(&marker)? + marker.len();
    let end = html[start..].find('"')?;
    Some(html[start..start + end].to_string())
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

#[cfg(feature = "ai")]
struct SchemaSpyProvider {
    seen_system: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
}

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
        Box::pin(async { Ok("SELECT id, label FROM items ORDER BY id ASC".to_string()) })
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
        Box::pin(async {
            Ok("```sql\nSELECT id, label FROM items ORDER BY id ASC\n```".to_string())
        })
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

async fn draft_and_execute(app: &axum::Router, sql: &str) -> (StatusCode, String) {
    let draft_res = app
        .clone()
        .oneshot(with_loopback(
            local_request(Method::POST, "/studio/sql/draft")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("sql={}", urlencoding::encode(sql))))
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(draft_res.status(), StatusCode::OK);
    let draft_html = read_body(draft_res).await;
    let token = extract_hidden_input(&draft_html, "approval_token").unwrap();

    let exec_res = app
        .clone()
        .oneshot(with_loopback(
            local_request(Method::POST, "/studio/sql/execute")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "sql={}&approval_token={}",
                    urlencoding::encode(sql),
                    urlencoding::encode(&token)
                )))
                .unwrap(),
        ))
        .await
        .unwrap();
    let status = exec_res.status();
    (status, read_body(exec_res).await)
}

async fn exercise_nl_sql_flow(db_url: &str, is_postgres: bool) {
    rullst_orm::Orm::init(db_url).await.unwrap();
    let pool = rullst_orm::Orm::try_pool().unwrap();
    sqlx::query("CREATE TABLE items (id INTEGER PRIMARY KEY, label TEXT NOT NULL)")
        .execute(pool)
        .await
        .unwrap();

    let insert_sql = if is_postgres {
        "INSERT INTO items (id, label) VALUES ($1, $2)"
    } else {
        "INSERT INTO items (id, label) VALUES (?, ?)"
    };
    for i in 1..=(MAX_NL_SQL_ROWS + 5) {
        sqlx::query(insert_sql)
            .bind(i as i64)
            .bind(format!("item-{i}"))
            .execute(pool)
            .await
            .unwrap();
    }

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

    // 1. When AI feature is active, verify live schema grounding includes `items(id, label)`.
    #[cfg(feature = "ai")]
    {
        let ai_draft = app
            .clone()
            .oneshot(with_loopback(
                local_request(Method::POST, "/studio/sql/draft")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("prompt=List+all+items+by+id"))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(ai_draft.status(), StatusCode::OK);
        let ai_html = read_body(ai_draft).await;
        assert!(ai_html.contains("AI Draft (Schema-Grounded)"));
        assert!(extract_hidden_input(&ai_html, "approval_token").is_some());
        let joined = seen_prompts.lock().unwrap().join("\n");
        assert!(
            joined.contains("- items(id, label)"),
            "expected schema context in prompt, got: {joined}"
        );
    }

    // 2. Approved query exceeding MAX_NL_SQL_ROWS enforces cap and marks truncation.
    let (status, exec_html) =
        draft_and_execute(&app, "SELECT id, label FROM items ORDER BY id ASC").await;
    assert_eq!(status, StatusCode::OK);
    assert!(exec_html.contains("Query Results"));
    assert!(exec_html.contains("item-1"));
    assert!(exec_html.contains(&format!("item-{MAX_NL_SQL_ROWS}")));
    assert!(!exec_html.contains(&format!("item-{}", MAX_NL_SQL_ROWS + 1)));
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

    // 5. On PostgreSQL, confirm `SET TRANSACTION READ ONLY` is active inside the transaction.
    if is_postgres {
        let (ro_status, ro_html) = draft_and_execute(
            &app,
            "SELECT current_setting('transaction_read_only') AS ro",
        )
        .await;
        assert_eq!(ro_status, StatusCode::OK);
        assert!(ro_html.contains(">on<"), "expected read-only tx: {ro_html}");
    }

    // 6. Nonexistent table surfaces a clean 400 error.
    let (bad_status, _) = draft_and_execute(&app, "SELECT id FROM missing_table_xyz").await;
    assert_eq!(bad_status, StatusCode::BAD_REQUEST);
}

#[cfg(feature = "strict-postgres")]
#[tokio::test]
async fn approved_read_only_query_executes_against_database_and_enforces_row_cap() {
    use testcontainers::{ImageExt, runners::AsyncRunner};
    use testcontainers_modules::postgres::Postgres;

    let container = match Postgres::default().with_tag("15").start().await {
        Ok(container) => container,
        Err(error) => {
            if std::env::var("RULLST_REQUIRE_TESTCONTAINERS").as_deref() == Ok("true") {
                panic!("PostgreSQL testcontainer is required but failed to start: {error}");
            }
            eprintln!("skipping PostgreSQL Studio NL-to-SQL flow: {error}");
            return;
        }
    };
    let host = container.get_host().await.expect("PostgreSQL host");
    let port = container
        .get_host_port_ipv4(5432)
        .await
        .expect("PostgreSQL port");
    let url = format!("postgres://postgres:postgres@{host}:{port}/postgres");
    exercise_nl_sql_flow(&url, true).await;
}

#[cfg(not(feature = "strict-postgres"))]
#[tokio::test]
async fn approved_read_only_query_executes_against_database_and_enforces_row_cap() {
    let path = std::env::temp_dir().join(format!(
        "rullst-studio-nl-sql-{}-{}.sqlite",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let url = format!("sqlite://{}?mode=rwc", path.display());
    exercise_nl_sql_flow(&url, false).await;
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
    }
}
