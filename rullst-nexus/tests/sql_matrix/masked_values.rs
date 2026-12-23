//! What an administrator can submit instead of a masked value: a partly
//! edited one, a new record and a masked option. See `masked.rs`.

use super::masked::{
    audits, body, customer, edit_form, execute, masked_panel, original, panel, record, send,
    stored, value,
};
use axum::http::StatusCode;
use rullst_nexus::{FieldKind, FieldMeta, NexusModel};
use rullst_orm::{_sqlx as sqlx, RullstPool};

/// A model whose options the masker rewrites, two of them to the same text.
pub(super) struct Ticket;

impl NexusModel for Ticket {
    fn nexus_table() -> &'static str {
        "masked_tickets"
    }
    fn nexus_label() -> &'static str {
        "Tickets"
    }
    fn nexus_pk() -> &'static str {
        "code"
    }
    fn nexus_fields() -> Vec<FieldMeta> {
        let options = vec![
            "ana@example.com",
            "ada@example.com",
            "bia@example.org",
            "5*",
        ];
        vec![
            FieldMeta::new("code", "Code", FieldKind::Text),
            FieldMeta::new("title", "Title", FieldKind::Text),
            FieldMeta::new("owner", "Owner", FieldKind::Enum { options }),
            FieldMeta::new("token", "Token", FieldKind::Password),
        ]
    }
}

pub async fn create_table(pool: &RullstPool) {
    execute(
        pool,
        "CREATE TABLE masked_tickets (code VARCHAR(64) PRIMARY KEY, title VARCHAR(255), \
         owner VARCHAR(255), token VARCHAR(255))",
    )
    .await;
}

/// Title, owner and token of a ticket, if it exists.
async fn ticket(pool: &RullstPool, code: &str) -> Option<(String, String, String)> {
    let sql = format!("SELECT title, owner, token FROM masked_tickets WHERE code = '{code}'");
    sqlx::query_as(sqlx::AssertSqlSafe(sql.as_str()))
        .fetch_optional(pool)
        .await
        .expect("read ticket")
}

/// Too little of the mask is left to recognize it, but the field held one
/// address or number without any asterisk.
pub async fn partly_edited_single_line_values_are_refused(pool: &RullstPool) {
    let app = masked_panel();
    let id = customer(pool).await;
    for (name, changed) in [
        ("email", "o'm**********nna@example.com"),
        ("email", "o'm**********@localhost"),
        ("card", "**** **** 1111"),
        ("card", "**** **** **** 111"),
        ("card", "4*"),
        ("account", "********0123"),
    ] {
        let submitted = body(&[(name.to_string(), changed.to_string())]);
        let (status, text) = send(&app, "POST", &record(id), &submitted).await;
        assert_eq!(stored(pool, id).await, original("Maria"), "{changed}");
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{changed}: {text}"
        );
        assert!(text.contains(&format!("field `{name}`")), "{text}");
        assert!(text.contains("masked"), "{text}");
    }
    assert_eq!(audits(pool, id).await, 0);
}

pub async fn asterisks_beside_a_masked_value_are_ordinary_text(pool: &RullstPool) {
    let app = masked_panel();
    let id = customer(pool).await;
    // Nothing in this field was masked.
    let (status, text) = send(&app, "POST", &record(id), "name=Maria+*").await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert_eq!(stored(pool, id).await, original("Maria *"));
    // The stored value has an asterisk of its own.
    let sql = format!("UPDATE masked_customers SET name = '* ana@example.com' WHERE id = {id}");
    execute(pool, &sql).await;
    let (status, text) = send(&app, "POST", &record(id), "name=*+a**nna%40example.com").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{text}");
    assert_eq!(stored(pool, id).await, original("* ana@example.com"));
    let submitted = "name=*+bia%40example.org";
    let (status, text) = send(&app, "POST", &record(id), submitted).await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert_eq!(stored(pool, id).await, original("* bia@example.org"));
    // The documented limit: a textarea or JSON field accepts what is left of
    // a masked value once it no longer looks like one.
    for (name, changed) in [
        ("notes", "* call j**nna@example.com, ********0004"),
        ("details", r#"{"owner":"r**@localhost"}"#),
    ] {
        let submitted = body(&[(name.to_string(), changed.to_string())]);
        let (status, text) = send(&app, "POST", &record(id), &submitted).await;
        assert_eq!(status, StatusCode::OK, "{name}: {text}");
    }
    let row = stored(pool, id).await;
    assert_eq!(row.4, "* call j**nna@example.com, ********0004");
    assert_eq!(row.5, r#"{"owner":"r**@localhost"}"#);
}

pub async fn a_stored_literal_does_not_stand_in_for_a_masked_address(pool: &RullstPool) {
    const HISTORY: &str = "was a**@example.com, now ana@example.com. ok";
    let app = masked_panel();
    let id = customer(pool).await;
    let sql = format!("UPDATE masked_customers SET notes = '{HISTORY}' WHERE id = {id}");
    execute(pool, &sql).await;
    let rendered = edit_form(&app, id).await;
    let shown = value(&rendered, "notes");
    assert_eq!(shown, "was a**@example.com, now a**@example.com. ok");
    for changed in [
        shown.replace("ok", "done"),
        shown.replace("was a**@example.com, ", ""),
    ] {
        let submitted = body(&[("notes".to_string(), changed.clone())]);
        let (status, text) = send(&app, "POST", &record(id), &submitted).await;
        assert_eq!(stored(pool, id).await.4, HISTORY, "{changed}");
        assert_eq!(
            status,
            StatusCode::UNPROCESSABLE_ENTITY,
            "{changed}: {text}"
        );
    }
}

pub async fn a_new_record_with_masked_text_is_refused(pool: &RullstPool) {
    let app = masked_panel();
    for (field, submitted) in [
        ("code", "code=*********0123&title=copied"),
        ("title", "code=N1&title=mail+a**%40example.com"),
        ("owner", "code=N1&title=copied&owner=b**%40example.org"),
    ] {
        let (status, text) = send(&app, "POST", "/table/masked_tickets", submitted).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{field}: {text}");
        assert!(text.contains(&format!("field `{field}`")), "{text}");
        assert!(text.contains("masked"), "{text}");
    }
    assert_eq!(ticket(pool, "N1").await, None);
    assert_eq!(ticket(pool, "*********0123").await, None);

    // A password is never shown, so its asterisks were typed; full values and
    // asterisks that do not look masked are saved.
    let submitted = "code=N1&title=*+ana%40example.com&owner=bia%40example.org&token=a**%40b.com";
    let (status, text) = send(&app, "POST", "/table/masked_tickets", submitted).await;
    let saved = |title: &str| {
        Some((
            title.to_string(),
            "bia@example.org".to_string(),
            "a**@b.com".to_string(),
        ))
    };
    assert_eq!(
        ticket(pool, "N1").await,
        saved("* ana@example.com"),
        "{status}: {text}"
    );

    // Without masking the same text is ordinary.
    let submitted = "code=N2&title=a**%40example.com&owner=bia%40example.org&token=a**%40b.com";
    let (status, text) = send(&panel("acme"), "POST", "/table/masked_tickets", submitted).await;
    assert_eq!(
        ticket(pool, "N2").await,
        saved("a**@example.com"),
        "{status}: {text}"
    );
}

pub async fn masked_options_are_kept_only_when_they_name_the_stored_one(pool: &RullstPool) {
    let app = masked_panel();
    for (code, owner) in [
        ("shared", "ana@example.com"),
        ("single", "bia@example.org"),
        ("unregistered", "bob@example.org"),
    ] {
        let sql = format!("INSERT INTO masked_tickets VALUES ('{code}', 'old', '{owner}', 'kept')");
        execute(pool, &sql).await;
    }
    let uri = |code: &str| format!("/table/masked_tickets/record/{code}");
    let row = |title: &str, owner: &str| Some((title.into(), owner.into(), "kept".into()));

    let (_, form) = send(&app, "GET", &format!("{}/edit", uri("shared")), "").await;
    let options = form.matches("<option value=\"a**@example.com\"").count();
    assert_eq!(options, 2, "{form}");

    // The text names two options, or not the stored one: which was meant is
    // unknown, and saying "no changes" would hide a choice.
    for (code, owner, submitted) in [
        (
            "shared",
            "ana@example.com",
            "title=new&owner=a**%40example.com",
        ),
        ("single", "bia@example.org", "owner=a**%40example.com"),
        ("unregistered", "bob@example.org", "owner=b**%40example.org"),
    ] {
        let (status, text) = send(&app, "POST", &uri(code), submitted).await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{code}: {text}");
        assert!(text.contains("field `owner`"), "{text}");
        assert_eq!(ticket(pool, code).await, row("old", owner), "{code}");
    }

    // The panel's script sends only the changed title; a complete form post
    // also works when the text names the stored option alone.
    for (code, owner, submitted) in [
        ("shared", "ana@example.com", "title=new"),
        (
            "single",
            "bia@example.org",
            "title=new&owner=b**%40example.org",
        ),
    ] {
        let (status, text) = send(&app, "POST", &uri(code), submitted).await;
        assert_eq!(status, StatusCode::OK, "{code}: {text}");
        assert_eq!(ticket(pool, code).await, row("new", owner), "{code}");
    }

    // An option that masking leaves alone can be chosen, asterisk included.
    let (status, text) = send(&app, "POST", &uri("single"), "owner=5*").await;
    assert_eq!(status, StatusCode::OK, "{text}");
    assert_eq!(ticket(pool, "single").await, row("new", "5*"));
}
