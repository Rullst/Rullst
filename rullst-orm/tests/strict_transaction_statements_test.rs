//! What a strict transaction sends besides the application's statements: one
//! probe before the commit (`BEGIN`, which SQLite refuses inside a
//! transaction), only when the application used `execute_query!` or
//! `dispatch_executor!`.
#![cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod save_statements;

use rullst_orm::audit::{AuditContext, with_audit_context};
use rullst_orm::schema::Schema;
use rullst_orm::{_sqlx as sqlx, Error, Orm, RowSnapshot};
use save_statements::save_recorder::Recorder;

#[derive(Debug, Clone, rullst_orm::Orm)]
#[orm(table = "sp_strict_items", auditable)]
struct StrictItem {
    id: i32,
    title: String,
    #[sqlx(skip)]
    snapshot: RowSnapshot,
}

/// Every kind of ORM call that uses the two macros itself.
async fn orm_calls() -> Result<(), Error> {
    let mut item = StrictItem {
        id: 0,
        title: "one".into(),
        snapshot: RowSnapshot::default(),
    };
    item.save().await?;
    assert_eq!(StrictItem::query().count().await?, 1);
    StrictItem::query().paginate(1, 5).await?;
    StrictItem::query().pluck_string("title").await?;
    StrictItem::query().pluck_i32("id").await?;
    Orm::raw("SELECT id FROM sp_strict_items")
        .map_to::<(i32,)>()
        .await?;
    Orm::raw("UPDATE sp_strict_items SET title = 'two'")
        .execute()
        .await?;
    rullst_orm::audit::log_audit("StrictItem", item.id, "checked", None, None).await?;
    Schema::create("sp_strict_other", |table| {
        table.id();
    })
    .await?;
    Schema::drop_if_exists("sp_strict_other").await?;
    StrictItem::query().delete_all().await?;
    Ok(())
}

#[tokio::test(flavor = "current_thread")]
async fn only_an_applications_macro_statement_costs_a_probe() {
    let recorder = Recorder::install_global(&["BEGIN"]);
    Orm::init_with_options("sqlite::memory:", 1, 10)
        .await
        .expect("initialize SQLite");
    save_statements::execute(
        "CREATE TABLE sp_strict_items (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL)",
    )
    .await;
    rullst_orm::audit::create_audit_table()
        .await
        .expect("audit table");

    for (strict, with_macro, probes) in [
        (false, false, 0),
        (false, true, 0),
        (true, false, 0),
        (true, true, 1),
    ] {
        Orm::set_strict_transactions(strict);
        let context = AuditContext::system("strict-transactions").expect("audit context");
        let (result, seen) = save_statements::record(
            &recorder,
            with_audit_context(
                context,
                Orm::transaction(move |_| {
                    Box::pin(async move {
                        orm_calls().await?;
                        if with_macro {
                            for _ in 0..3 {
                                rullst_orm::execute_query!(sqlx::query("SELECT 1"), execute, pool)?;
                            }
                            rullst_orm::dispatch_executor!(pool, |executor| {
                                sqlx::query("SELECT 1").execute(executor).await
                            })?;
                            orm_calls().await?;
                        }
                        Ok::<_, Error>(())
                    })
                }),
            ),
        )
        .await;
        result.expect("commit");
        assert_eq!(
            seen.statements.len(),
            probes,
            "strict {strict}, macro {with_macro}: {seen:?}"
        );
    }
    Orm::set_strict_transactions(false);
}
