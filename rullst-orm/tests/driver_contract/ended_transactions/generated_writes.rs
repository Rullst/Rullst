//! Every generated write joins the closure's transaction in a savepoint of
//! its own, and a query's `delete_all()` without one. After an ignored error
//! that ended the transaction, each is refused before it sends anything.

use rullst_orm::audit::{AuditContext, create_audit_table, with_audit_context};
use rullst_orm::schema::{Blueprint, Schema};
use rullst_orm::{Error, Orm};

use super::{assert_ended, assert_not_stored, insert, mysql, run, take_notes};

#[derive(Debug, Clone, Orm)]
#[orm(table = "contract_ended_docs", auditable, full_row_save)]
struct ContractEndedDoc {
    id: i32,
    title: String,
    deleted_at: Option<String>,
}

pub(super) async fn are_refused_after_an_ignored_error(driver: &'static str, strict: bool) {
    Schema::create("contract_ended_docs", |table: &mut Blueprint| {
        table.id();
        table.string("title").not_null();
        table.soft_deletes();
    })
    .await
    .expect("create docs");
    create_audit_table().await.expect("audit table");
    run(&insert("taken")).await;
    let context = AuditContext::system("ended-contract").expect("audit context");
    with_audit_context(context, Box::pin(refuse_each_write(driver, strict))).await;
    Schema::drop_if_exists("contract_ended_docs")
        .await
        .expect("drop docs");
}

async fn refuse_each_write(driver: &'static str, strict: bool) {
    let mut doc = ContractEndedDoc {
        id: 0,
        title: "first".to_string(),
        deleted_at: None,
    };
    doc.save().await.expect("insert");
    doc.title = "second".to_string();
    doc.save().await.expect("update");
    let id = doc.id;
    let audits = audits().await;
    let (revision, _) = *audits.last().expect("the update's revision");

    let other = match driver {
        "mysql" => Some(mysql::lock_other_rows().await),
        _ => None,
    };
    let result = Orm::transaction(move |_| {
        Box::pin(async move {
            run(&insert("before")).await;
            if let Some(other) = other {
                mysql::lose_a_deadlock(other).await;
            } else {
                let failing = match driver {
                    "sqlite" => insert("taken").replacen("INSERT", "INSERT OR ROLLBACK", 1),
                    _ => insert("taken"),
                };
                let failed = Orm::raw(failing).execute().await;
                assert!(failed.is_err(), "{failed:?}");
            }
            let mut created = ContractEndedDoc {
                id: 0,
                ..doc.clone()
            };
            assert_ended(Box::pin(created.save()).await, "save() of a new row");
            doc.title = "third".to_string();
            assert_ended(Box::pin(doc.save()).await, "save()");
            let patch = doc.update_partial().title("fourth".to_string());
            assert_ended(Box::pin(patch.save()).await, "update_partial()");
            let restored = Box::pin(doc.restore_revision(revision, "contract")).await;
            assert_ended(restored, "restore_revision()");
            assert_ended(Box::pin(doc.delete()).await, "delete()");
            assert_ended(Box::pin(doc.restore()).await, "restore()");
            assert_ended(Box::pin(doc.force_delete()).await, "force_delete()");
            let all = Box::pin(ContractEndedDoc::query().where_id(id).delete_all()).await;
            assert_not_stored(all, "delete_all()");
            assert_not_stored(Orm::raw(insert("after")).execute().await, "raw");
            Ok::<_, Error>(())
        })
    })
    .await;
    if driver == "postgres" && !strict {
        result.expect("13.0's result");
    } else {
        assert_ended(result, "commit after refused writes");
    }

    assert_eq!(take_notes().await, ["taken"], "{driver}");
    let stored = ContractEndedDoc::query().with_trashed().get().await;
    let stored: Vec<_> = stored
        .expect("read docs")
        .into_iter()
        .map(|doc| (doc.id, doc.title, doc.deleted_at))
        .collect();
    assert_eq!(stored, [(id, "second".to_string(), None)], "{driver}");
    assert_eq!(self::audits().await, audits, "{driver}");
}

async fn audits() -> Vec<(i32, String)> {
    Orm::raw(
        "SELECT id, event FROM rullst_audits WHERE model_type = 'contract_ended_docs' ORDER BY id",
    )
    .map_to::<(i32, String)>()
    .await
    .expect("read audits")
}
