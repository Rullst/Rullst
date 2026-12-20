//! A request dropped at any point (the browser went away) returns its
//! connection outside a transaction (see `cancelled_begin`).

use super::cancelled_begin::{self, RUNS, Server};
use super::{CSRF, execute, send};
use crate::support::local_request;
use axum::{body::Body, http::StatusCode};
use rullst_orm::{_sqlx as sqlx, RullstPool};
use tower::ServiceExt;

/// The request [`send`] makes, not sent yet.
fn request(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: String,
) -> impl Future<Output = Result<axum::response::Response, std::convert::Infallible>> + use<> {
    app.clone().oneshot(
        local_request()
            .method(method)
            .uri(uri)
            .header("content-type", "application/x-www-form-urlencoded")
            .header("cookie", format!("rullst_csrf={CSRF}"))
            .header("x-csrf-token", CSRF)
            .body(Body::from(body))
            .expect("valid request"),
    )
}

/// The first run of each request is one the CMS accepts.
fn assert_accepted(
    what: &str,
    response: Result<axum::response::Response, std::convert::Infallible>,
) {
    let status = response.expect("Nexus response").status();
    assert!(
        status.is_success() || status.is_redirection(),
        "{what}: {status}"
    );
}

pub async fn dropped_requests_leave_no_transaction(
    app: &axum::Router,
    pool: &RullstPool,
    driver: &str,
) {
    let server = match driver {
        "postgres" => Server::Postgres,
        "mysql" => Server::MySql,
        other => panic!("no transaction probe for {other}"),
    };
    let products = "/table/nexus_matrix_products";
    let first = cancelled_begin::assert_dropping_leaves_no_transaction(
        pool,
        server,
        "creating a record",
        |run| {
            let body = format!(
                "name=dropped-{run}&price=1&ratio=0.5&is_active=1&featured=1&category_id=7"
            );
            request(app, "POST", products, body)
        },
    )
    .await;
    assert_accepted("creating a record", first);

    // One record for each run of each of the other requests.
    let rows = (0..3 * RUNS)
        .map(|row| format!("('acme', 'target-{row}', 1, 0.5, 1, TRUE, NULL)"))
        .collect::<Vec<_>>()
        .join(", ");
    execute(
        pool,
        &format!(
            "INSERT INTO nexus_matrix_products \
             (tenant_id, name, price, ratio, is_active, featured, category_id) VALUES {rows}"
        ),
    )
    .await;
    let ids: Vec<(i32,)> = sqlx::query_as(
        "SELECT id FROM nexus_matrix_products WHERE name LIKE 'target-%' ORDER BY id",
    )
    .fetch_all(pool)
    .await
    .expect("target record ids");
    assert_eq!(ids.len(), 3 * RUNS);
    let record = |kind: usize, run: usize| ids[kind * RUNS + run].0;

    let first = cancelled_begin::assert_dropping_leaves_no_transaction(
        pool,
        server,
        "updating a record",
        |run| {
            let uri = format!("{products}/{}", record(0, run));
            request(app, "PUT", &uri, "price=2".to_owned())
        },
    )
    .await;
    assert_accepted("updating a record", first);
    let first = cancelled_begin::assert_dropping_leaves_no_transaction(
        pool,
        server,
        "a batch action",
        |run| {
            let body = format!("action=deactivate&selected_ids={}", record(1, run));
            request(app, "POST", &format!("{products}/batch"), body)
        },
    )
    .await;
    assert_accepted("a batch action", first);
    let first = cancelled_begin::assert_dropping_leaves_no_transaction(
        pool,
        server,
        "deleting a record",
        |run| {
            let uri = format!("{products}/{}", record(2, run));
            request(app, "DELETE", &uri, String::new())
        },
    )
    .await;
    assert_accepted("deleting a record", first);

    // The pool still serves the CMS.
    let (status, list) = send(app, "GET", products, "").await;
    assert_eq!(status, StatusCode::OK, "{driver}: {list}");
}
