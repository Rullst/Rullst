#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::approval::{APPROVAL_TTL_SECS, ApprovalSigner};
use super::guard::{
    MAX_NL_SQL_BYTES, SqlGuardError, extract_sql_from_model_response, validate_read_only_sql,
};
use super::views::{QueryResults, SqlPageModel, render_sql_page};
use super::*;
use crate::data_browser::limits::MAX_CELL_BYTES;
#[cfg(debug_assertions)]
use crate::{LocalStudioAccess, Studio};
use axum::body::{Body, to_bytes};
#[cfg(debug_assertions)]
use axum::http::Method;
use axum::http::{Request, StatusCode, header};
use tower::ServiceExt;

#[cfg(debug_assertions)]
fn local_request(method: Method, uri: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::HOST, "127.0.0.1:5555")
        .header(header::ORIGIN, "http://127.0.0.1:5555")
}

#[cfg(debug_assertions)]
fn with_loopback(mut req: Request<Body>) -> Request<Body> {
    req.extensions_mut()
        .insert(axum::extract::ConnectInfo(std::net::SocketAddr::from((
            [127, 0, 0, 1],
            51234,
        ))));
    req
}

async fn body_text(response: axum::response::Response) -> String {
    let bytes = to_bytes(response.into_body(), 256 * 1024).await.unwrap();
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[cfg(debug_assertions)]
fn extract_hidden_input(html: &str, name: &str) -> Option<String> {
    let marker = format!("name=\"{name}\" value=\"");
    let start = html.find(&marker)? + marker.len();
    let end = html[start..].find('"')?;
    Some(html[start..start + end].to_string())
}

#[test]
fn guard_allows_read_only_select_and_cte_and_rejects_mutations_or_obfuscation() {
    assert_eq!(
        validate_read_only_sql("  SELECT id, email FROM users WHERE status = 'drop -- /* x' ;  ")
            .unwrap(),
        "SELECT id, email FROM users WHERE status = 'drop -- /* x'"
    );
    assert_eq!(
        validate_read_only_sql("SELECT 'a', 'it''s fine', \"col\"\"name\", `tbl``1` FROM users")
            .unwrap(),
        "SELECT 'a', 'it''s fine', \"col\"\"name\", `tbl``1` FROM users"
    );
    assert_eq!(
        validate_read_only_sql(
            "WITH recent AS (SELECT id, name FROM users ORDER BY id DESC LIMIT 10) \
             SELECT SUBSTRING(name FROM 1 FOR 3) FROM recent"
        )
        .unwrap(),
        "WITH recent AS (SELECT id, name FROM users ORDER BY id DESC LIMIT 10) \
         SELECT SUBSTRING(name FROM 1 FOR 3) FROM recent"
    );

    // Exact MAX_NL_SQL_BYTES succeeds; +1 fails.
    let prefix = "SELECT '";
    let exact = format!(
        "{prefix}{}'",
        "a".repeat(MAX_NL_SQL_BYTES - prefix.len() - 1)
    );
    assert_eq!(exact.len(), MAX_NL_SQL_BYTES);
    assert!(validate_read_only_sql(&exact).is_ok());
    let over = format!("{prefix}{}'", "a".repeat(MAX_NL_SQL_BYTES - prefix.len()));
    assert_eq!(over.len(), MAX_NL_SQL_BYTES + 1);
    assert_eq!(validate_read_only_sql(&over), Err(SqlGuardError::TooLong));

    assert_eq!(validate_read_only_sql(""), Err(SqlGuardError::Empty));
    assert_eq!(validate_read_only_sql("   ;  "), Err(SqlGuardError::Empty));
    assert_eq!(
        validate_read_only_sql("SELECT 1; SELECT 2"),
        Err(SqlGuardError::MultipleStatements)
    );
    assert_eq!(
        validate_read_only_sql("SELECT 1 -- comment"),
        Err(SqlGuardError::CommentsDisallowed)
    );
    assert_eq!(
        validate_read_only_sql("SELECT _col_1, 10 - 2, 10 / 2 FROM _tbl WHERE id = $1").unwrap(),
        "SELECT _col_1, 10 - 2, 10 / 2 FROM _tbl WHERE id = $1"
    );
    assert_eq!(
        validate_read_only_sql("SELECT /* unclosed"),
        Err(SqlGuardError::CommentsDisallowed)
    );
    assert_eq!(
        validate_read_only_sql("SELECT /* comment */ 1"),
        Err(SqlGuardError::CommentsDisallowed)
    );
    assert_eq!(
        validate_read_only_sql("SELECT */ 1"),
        Err(SqlGuardError::CommentsDisallowed)
    );
    assert_eq!(
        validate_read_only_sql("SELECT 1 # mysql comment"),
        Err(SqlGuardError::CommentsDisallowed)
    );
    assert_eq!(
        validate_read_only_sql("SELECT 'unclosed"),
        Err(SqlGuardError::UnclosedLiteral)
    );
    assert_eq!(
        validate_read_only_sql("SELECT \"unclosed"),
        Err(SqlGuardError::UnclosedLiteral)
    );
    assert_eq!(
        validate_read_only_sql("SELECT `unclosed"),
        Err(SqlGuardError::UnclosedLiteral)
    );
    assert_eq!(
        validate_read_only_sql("SELECT $$body$$"),
        Err(SqlGuardError::NotReadOnly)
    );
    assert_eq!(
        validate_read_only_sql("123"),
        Err(SqlGuardError::NotReadOnly)
    );
    assert_eq!(
        validate_read_only_sql("VALUES (1)"),
        Err(SqlGuardError::NotReadOnly)
    );
    assert_eq!(
        validate_read_only_sql("WITH x AS (VALUES (1)) TABLE x"),
        Err(SqlGuardError::NotReadOnly)
    );

    for (query, keyword) in [
        ("SELECT * FROM users; DROP TABLE users", ""),
        ("WITH a AS (SELECT 1) DELETE FROM users", "delete"),
        ("SELECT * FROM users INTO OUTFILE '/tmp/x'", "into"),
        ("SELECT load_file('/etc/passwd')", "load_file"),
        ("SELECT * FROM users FOR UPDATE", "update"),
        ("SELECT * FROM users FOR SHARE", "for share"),
        ("SELECT * FROM users FOR NO KEY UPDATE", "update"),
        ("SELECT * FROM users FOR KEY SHARE", "for key"),
    ] {
        let err = validate_read_only_sql(query).unwrap_err();
        if !keyword.is_empty() {
            assert_eq!(err, SqlGuardError::ForbiddenKeyword(keyword.to_string()));
        }
        assert!(!err.to_string().is_empty());
    }

    for mutating in [
        "INSERT INTO users VALUES (1)",
        "UPDATE users SET role = 'admin'",
        "DELETE FROM users",
        "DROP TABLE users",
        "PRAGMA table_info(users)",
        "ATTACH DATABASE ':memory:' AS x",
    ] {
        assert!(validate_read_only_sql(mutating).is_err(), "{mutating}");
    }

    // Verify Display formatting on every variant.
    for err in [
        SqlGuardError::Empty,
        SqlGuardError::TooLong,
        SqlGuardError::CommentsDisallowed,
        SqlGuardError::MultipleStatements,
        SqlGuardError::UnclosedLiteral,
        SqlGuardError::NotReadOnly,
        SqlGuardError::ForbiddenKeyword("drop".to_string()),
    ] {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn extract_sql_strips_markdown_fences_cleanly() {
    assert_eq!(
        extract_sql_from_model_response("```sql\nSELECT id FROM users\n```"),
        "SELECT id FROM users"
    );
    assert_eq!(
        extract_sql_from_model_response("```\nSELECT 1\n```"),
        "SELECT 1"
    );
    assert_eq!(
        extract_sql_from_model_response("```SELECT 1```"),
        "SELECT 1"
    );
    assert_eq!(
        extract_sql_from_model_response("```sql\nSELECT 2"),
        "SELECT 2"
    );
    assert_eq!(extract_sql_from_model_response("  SELECT 3  "), "SELECT 3");
}

#[test]
fn approval_signer_enforces_exact_sql_binding_and_ttl_bounds() {
    let signer = ApprovalSigner::from_key([0x5a_u8; 32]);
    let sql = "SELECT id FROM users";
    let issued_at = 1_700_000_000_u64;
    let token = signer.sign_at(sql, issued_at).unwrap();

    assert!(signer.verify_at(sql, &token, issued_at));
    assert!(signer.verify_at(sql, &token, issued_at + APPROVAL_TTL_SECS));
    assert!(!signer.verify_at(sql, &token, issued_at + APPROVAL_TTL_SECS + 1));
    assert!(!signer.verify_at(sql, &token, issued_at - 1));
    assert!(!signer.verify_at("SELECT id FROM orders", &token, issued_at));
    assert!(!signer.verify_at(sql, "not-a-token", issued_at));
    assert!(!signer.verify_at(sql, "abc.def", issued_at));
    assert!(!signer.verify_at(sql, "1700000000.!!!invalid-b64!!!", issued_at));
    assert!(!signer.verify_at(sql, "1700000000.AAAA", issued_at));

    let other_signer = ApprovalSigner::from_key([0x99_u8; 32]);
    assert!(!other_signer.verify_at(sql, &token, issued_at));

    let live_token = signer.sign(sql).unwrap();
    let live_ts: u64 = live_token.split_once('.').unwrap().0.parse().unwrap();
    assert!(live_ts > 1_700_000_000);
    assert!(signer.verify(sql, &live_token));
}

#[test]
fn truncate_cell_respects_exact_byte_bound_and_utf8_boundaries() {
    let exact = "a".repeat(MAX_CELL_BYTES);
    assert_eq!(handlers::truncate_cell(exact.clone()), exact);

    let over = "a".repeat(MAX_CELL_BYTES + 1);
    let cut = handlers::truncate_cell(over);
    assert!(cut.ends_with('…'));
    assert_eq!(cut.len(), MAX_CELL_BYTES + '…'.len_utf8());

    // Place a 2-byte UTF-8 char straddling MAX_CELL_BYTES.
    let mut utf8 = "a".repeat(MAX_CELL_BYTES - 1);
    utf8.push('é');
    let cut_utf8 = handlers::truncate_cell(utf8);
    assert_eq!(cut_utf8, format!("{}…", "a".repeat(MAX_CELL_BYTES - 1)));
}

#[test]
fn views_render_empty_and_truncated_results_without_inline_scripts_or_styles() {
    let empty_results = QueryResults {
        sql: "SELECT 1".to_string(),
        columns: Vec::new(),
        rows: Vec::new(),
        truncated: false,
    };
    let html = render_sql_page(&SqlPageModel {
        ai_connected: false,
        prompt_value: "",
        sql_value: "SELECT 1",
        draft: None,
        results: Some(&empty_results),
        error: None,
    });
    assert!(html.contains("returned 0 rows"));
    assert!(html.contains("Manual Read-Only Mode"));
    assert!(html.contains("Natural-Language Drafting Not Connected"));
    assert!(html.contains("Validate &amp; Preview Read-Only SQL"));
    assert!(html.contains(">SELECT 1</textarea>"));
    assert!(!html.contains("<script"));
    assert!(!html.contains(" style=\""));

    let truncated_results = QueryResults {
        sql: "SELECT id FROM items".to_string(),
        columns: vec!["id".to_string()],
        rows: vec![vec!["1".to_string()]],
        truncated: true,
    };
    let trunc_html = render_sql_page(&SqlPageModel {
        ai_connected: true,
        prompt_value: "list items",
        sql_value: "",
        draft: None,
        results: Some(&truncated_results),
        error: None,
    });
    assert!(trunc_html.contains("AI Client Connected"));
    assert!(trunc_html.contains("1. Draft from Natural Language"));
    assert!(trunc_html.contains(">list items</textarea>"));
    assert!(trunc_html.contains("Validate &amp; Preview Read-Only SQL"));
    assert!(trunc_html.contains("additional rows were truncated"));
}

#[tokio::test]
async fn raw_router_exposes_unavailable_notice_and_rejects_unverified_posts() {
    let raw = unavailable_router();
    let res = raw
        .oneshot(Request::get("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let html = body_text(res).await;
    assert!(html.contains("Unavailable"));

    let unprotected = router(
        #[cfg(feature = "ai")]
        None,
    )
    .unwrap();
    let draft_res = unprotected
        .clone()
        .oneshot(
            Request::post("/draft")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("sql=SELECT+1"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(draft_res.status(), StatusCode::FORBIDDEN);

    let exec_res = unprotected
        .oneshot(
            Request::post("/execute")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("sql=SELECT+1&approval_token=fake"))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(exec_res.status(), StatusCode::FORBIDDEN);
}

#[cfg(debug_assertions)]
#[tokio::test]
async fn studio_sql_draft_requires_approval_and_rejects_tampered_tokens_or_mutations() {
    let app = Studio::new()
        .into_router(LocalStudioAccess::loopback_only())
        .unwrap();

    // GET full page + HTMX fragment.
    let get_res = app
        .clone()
        .oneshot(with_loopback(
            local_request(Method::GET, "/studio/sql")
                .body(Body::empty())
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(get_res.status(), StatusCode::OK);
    let full_html = body_text(get_res).await;
    assert!(full_html.contains("<!DOCTYPE html>"));
    assert!(full_html.contains("Read-Only SQL Assistant"));
    assert!(full_html.contains("Manual Read-Only Mode"));

    let hx_res = app
        .clone()
        .oneshot(with_loopback(
            local_request(Method::GET, "/sql")
                .header("hx-request", "true")
                .body(Body::empty())
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(hx_res.status(), StatusCode::OK);
    let frag_html = body_text(hx_res).await;
    assert!(!frag_html.contains("<!DOCTYPE html>"));
    assert!(frag_html.contains("Read-Only SQL Assistant"));

    // Prompt without connected AI returns 503.
    let no_ai = app
        .clone()
        .oneshot(with_loopback(
            local_request(Method::POST, "/studio/sql/draft")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("prompt=show+users"))
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(no_ai.status(), StatusCode::SERVICE_UNAVAILABLE);

    // Mutating SQL is refused at draft stage with 400 and no approval token.
    let bad_draft = app
        .clone()
        .oneshot(with_loopback(
            local_request(Method::POST, "/studio/sql/draft")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("sql=DROP+TABLE+users"))
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(bad_draft.status(), StatusCode::BAD_REQUEST);
    let bad_html = body_text(bad_draft).await;
    assert!(bad_html.contains("Query Refused"));
    assert!(extract_hidden_input(&bad_html, "approval_token").is_none());

    // Valid SELECT draft produces an approval preview with signed token.
    let ok_draft = app
        .clone()
        .oneshot(with_loopback(
            local_request(Method::POST, "/studio/sql/draft")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from("sql=SELECT+1+AS+n"))
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(ok_draft.status(), StatusCode::OK);
    let draft_html = body_text(ok_draft).await;
    assert!(draft_html.contains("Manual Read-Only Draft"));
    let token = extract_hidden_input(&draft_html, "approval_token").unwrap();
    assert!(!token.is_empty());

    // Tampering with SQL invalidates the signed approval token (403).
    let tampered = app
        .clone()
        .oneshot(with_loopback(
            local_request(Method::POST, "/studio/sql/execute")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "sql=SELECT+2+AS+n&approval_token={}",
                    urlencoding::encode(&token)
                )))
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(tampered.status(), StatusCode::FORBIDDEN);
    assert!(body_text(tampered).await.contains("Invalid or expired"));

    // Mutating SQL sent directly to execute returns 400 before approval check.
    let bad_exec = app
        .oneshot(with_loopback(
            local_request(Method::POST, "/studio/sql/execute")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!(
                    "sql=DELETE+FROM+users&approval_token={}",
                    urlencoding::encode(&token)
                )))
                .unwrap(),
        ))
        .await
        .unwrap();
    assert_eq!(bad_exec.status(), StatusCode::BAD_REQUEST);
}

#[cfg(all(debug_assertions, feature = "ai"))]
mod ai_draft_tests {
    use super::*;
    use rullst_ai::{AiClient, AiError, AiProvider, Message};
    use std::sync::{Arc, Mutex};

    struct StubSqlProvider {
        reply: Result<String, String>,
        seen_system: Arc<Mutex<Vec<String>>>,
    }

    impl AiProvider for StubSqlProvider {
        fn prompt<'life0, 'life1, 'async_trait>(
            &'life0 self,
            _text: &'life1 str,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<String, AiError>> + Send + 'async_trait>,
        >
        where
            'life0: 'async_trait,
            'life1: 'async_trait,
            Self: 'async_trait,
        {
            let res = self.reply.clone().map_err(AiError::ApiError);
            Box::pin(async move { res })
        }

        fn chat<'life0, 'life1, 'async_trait>(
            &'life0 self,
            messages: &'life1 [Message],
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<String, AiError>> + Send + 'async_trait>,
        >
        where
            'life0: 'async_trait,
            'life1: 'async_trait,
            Self: 'async_trait,
        {
            let mut guard = self.seen_system.lock().unwrap();
            for msg in messages {
                guard.push(msg.content.clone());
            }
            let res = self.reply.clone().map_err(AiError::ApiError);
            Box::pin(async move { res })
        }

        fn embed<'life0, 'life1, 'async_trait>(
            &'life0 self,
            _text: &'life1 str,
        ) -> std::pin::Pin<
            Box<dyn std::future::Future<Output = Result<Vec<f32>, AiError>> + Send + 'async_trait>,
        >
        where
            'life0: 'async_trait,
            'life1: 'async_trait,
            Self: 'async_trait,
        {
            Box::pin(async { Ok(vec![0.0]) })
        }
    }

    #[tokio::test]
    async fn ai_draft_validates_model_sql_and_rejects_unsafe_model_output() {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let good_client = AiClient::new(StubSqlProvider {
            reply: Ok("```sql\nSELECT 1 AS answer;\n```".to_string()),
            seen_system: seen.clone(),
        });
        let app = Studio::new()
            .with_ai_client(good_client)
            .into_router(LocalStudioAccess::loopback_only())
            .unwrap();

        let res = app
            .clone()
            .oneshot(with_loopback(
                local_request(Method::POST, "/studio/sql/draft")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("prompt=Return+one"))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let html = body_text(res).await;
        assert!(html.contains("AI Client Connected"));
        assert!(html.contains("AI Draft (Schema-Grounded)"));
        assert!(html.contains("SELECT 1 AS answer"));
        assert!(extract_hidden_input(&html, "approval_token").is_some());
        assert!(!seen.lock().unwrap().is_empty());

        // Exact MAX_NL_PROMPT_BYTES succeeds; +1 rejected with 400.
        let exact_prompt = "a".repeat(MAX_NL_PROMPT_BYTES);
        let exact_res = app
            .clone()
            .oneshot(with_loopback(
                local_request(Method::POST, "/studio/sql/draft")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from(format!("prompt={exact_prompt}")))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(exact_res.status(), StatusCode::OK);

        let overlong = "a".repeat(MAX_NL_PROMPT_BYTES + 1);
        let too_long = app
            .oneshot(with_loopback(
                local_request(Method::POST, "/studio/sql/draft")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from(format!("prompt={overlong}")))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(too_long.status(), StatusCode::BAD_REQUEST);

        // Unsafe SQL emitted by the LLM is blocked at draft time with 400.
        let evil_client = AiClient::new(StubSqlProvider {
            reply: Ok("DELETE FROM users".to_string()),
            seen_system: Arc::new(Mutex::new(Vec::new())),
        });
        let evil_app = Studio::new()
            .with_ai_client(evil_client)
            .into_router(LocalStudioAccess::loopback_only())
            .unwrap();
        let blocked = evil_app
            .oneshot(with_loopback(
                local_request(Method::POST, "/studio/sql/draft")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("prompt=clear+all+users"))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(blocked.status(), StatusCode::BAD_REQUEST);
        assert!(extract_hidden_input(&body_text(blocked).await, "approval_token").is_none());

        // Provider error maps cleanly to 502 Bad Gateway.
        let failing_client = AiClient::new(StubSqlProvider {
            reply: Err("upstream unavailable".to_string()),
            seen_system: Arc::new(Mutex::new(Vec::new())),
        });
        let failing_app = Studio::new()
            .with_ai_client(failing_client)
            .into_router(LocalStudioAccess::loopback_only())
            .unwrap();
        let err_res = failing_app
            .oneshot(with_loopback(
                local_request(Method::POST, "/studio/sql/draft")
                    .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                    .body(Body::from("prompt=list+users"))
                    .unwrap(),
            ))
            .await
            .unwrap();
        assert_eq!(err_res.status(), StatusCode::BAD_GATEWAY);
    }
}
