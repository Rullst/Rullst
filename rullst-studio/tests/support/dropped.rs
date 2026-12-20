//! A row edit dropped at any point (the browser went away) returns its
//! connection outside a transaction (see `cancelled_begin`).

use super::cancelled_begin::{self, Server};
use super::fixture;
use axum::{
    body::Body,
    http::{Request, header},
};
use rullst_orm::_sqlx::QueryBuilder;
use tower::ServiceExt;

pub async fn exercise_dropped_row_edits(
    app: &axum::Router,
    pool: &rullst_orm::RullstPool,
    driver: &str,
    table: &str,
) {
    let server = match driver {
        "postgres" => Server::Postgres,
        "mysql" => Server::MySql,
        other => panic!("no transaction probe for {other}"),
    };
    let table = format!("{table}_dropped");
    let quoted = if driver == "mysql" {
        format!("`{table}`")
    } else {
        format!("\"{table}\"")
    };
    let mut create = QueryBuilder::<rullst_orm::RullstDatabase>::new("CREATE TABLE ");
    create
        .push(&quoted)
        .push(" (id BIGINT PRIMARY KEY, name VARCHAR(255) NOT NULL)");
    fixture(&mut create, driver)
        .execute(pool)
        .await
        .expect("create the table of dropped edits");
    let mut insert = QueryBuilder::<rullst_orm::RullstDatabase>::new("INSERT INTO ");
    insert
        .push(&quoted)
        .push(" (id, name) VALUES (")
        .push_bind(1_i64)
        .push(", ")
        .push_bind("before")
        .push(")");
    fixture(&mut insert, driver)
        .execute(pool)
        .await
        .expect("insert the row of dropped edits");

    let update = |value: String| {
        app.clone().oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/studio/tables/{table}/rows/update"))
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
                .body(Body::from(format!("column=name&value={value}&pk_id=1")))
                .expect("valid Studio update request"),
        )
    };
    let first =
        cancelled_begin::assert_dropping_leaves_no_transaction(pool, server, "a row edit", |run| {
            update(format!("dropped-{run}"))
        })
        .await
        .expect("Studio update response");
    assert!(first.status().is_redirection(), "{}", first.status());

    // The pool still serves Studio.
    let last = update("after".to_owned())
        .await
        .expect("Studio update response");
    assert!(last.status().is_redirection());
    let mut select = QueryBuilder::<rullst_orm::RullstDatabase>::new("SELECT name FROM ");
    select.push(&quoted).push(" WHERE id = ").push_bind(1_i64);
    let row = fixture(&mut select, driver)
        .fetch_one(pool)
        .await
        .expect("read the edited row");
    let name: String = rullst_orm::_sqlx::Row::try_get(&row, 0).expect("edited name");
    assert_eq!(name, "after");
}
