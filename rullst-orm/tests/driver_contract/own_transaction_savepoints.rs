//! `delete()`, `update_partial().save()`, `force_delete()`, `restore()`,
//! `restore_revision()` and an auditable `save()` open a savepoint only when
//! they join a caller's transaction. Called directly they own their
//! transaction, which rolls back as a whole, so they send `BEGIN`, their
//! statements and `COMMIT` (or `ROLLBACK`) and no savepoint. Inside
//! `Orm::transaction` each still runs in one savepoint, so a caught failure
//! leaves the rest of the transaction intact.
//!
//! Every case fails once after its write (an observer refuses it) and
//! succeeds once; the stored row, the audit entries and the `committed`
//! callbacks show what each kept. The transaction ends are recorded where
//! SQLx logs them (PostgreSQL and MySQL/MariaDB, see `save_recorder`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::save_recorder::{Recorded, Recorder};
use rullst_orm::audit::{AuditContext, with_audit_context};
use rullst_orm::schema::{Blueprint, Schema};
use rullst_orm::{Error, ModelCommittedEvent, Orm};

#[derive(Debug, Clone, Orm)]
#[orm(table = "contract_sp_notes", auditable, full_row_save)]
struct ContractSpNote {
    id: i32,
    title: String,
    deleted_at: Option<String>,
}

/// While set, the observer refuses every write after it ran.
static REFUSE: AtomicBool = AtomicBool::new(false);
static COMMITTED: AtomicUsize = AtomicUsize::new(0);

struct Refuser;

fn refuse() -> Result<(), Error> {
    if REFUSE.load(Ordering::SeqCst) {
        return Err(Error::Validation("refused after the write".to_string()));
    }
    Ok(())
}

#[rullst_orm::async_trait]
impl ContractSpNoteObserver for Refuser {
    async fn saved(&self, _: &ContractSpNote) -> Result<(), Error> {
        refuse()
    }

    async fn deleted(&self, _: &ContractSpNote) -> Result<(), Error> {
        refuse()
    }

    async fn committed(&self, _: &ModelCommittedEvent) -> Result<(), Error> {
        COMMITTED.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

/// Boxed, like every call here: the generated futures are large, and the
/// contract runs them on one test thread's stack.
async fn audited<T>(future: impl Future<Output = T>) -> T {
    let context = AuditContext::system("savepoint-contract").expect("audit context");
    with_audit_context(context, Box::pin(future)).await
}

async fn count(sql: &str) -> i64 {
    let query = rullst_orm::_sqlx::query_as(rullst_orm::_sqlx::AssertSqlSafe(sql));
    let (count,): (i64,) = query
        .fetch_one(Orm::pool().expect("pool"))
        .await
        .unwrap_or_else(|error| panic!("{sql}: {error}"));
    count
}

async fn audit_entries() -> i64 {
    count("SELECT COUNT(*) FROM rullst_audits WHERE model_type = 'contract_sp_notes'").await
}

/// The newest `updated` revision of `id`.
async fn latest_revision(id: i32) -> i32 {
    let sql = format!(
        "SELECT id FROM rullst_audits WHERE model_type = 'contract_sp_notes' \
         AND model_id = {id} AND event = 'updated' ORDER BY id DESC LIMIT 1"
    );
    let query = rullst_orm::_sqlx::query_as(rullst_orm::_sqlx::AssertSqlSafe(sql));
    let (revision,): (i32,) = query
        .fetch_one(Orm::pool().expect("pool"))
        .await
        .expect("read the latest revision");
    revision
}

/// The stored title and whether the row is trashed; `None` once erased.
async fn stored(id: i32) -> Option<(String, bool)> {
    ContractSpNote::query()
        .with_trashed()
        .where_id(id)
        .first()
        .await
        .expect("read note")
        .map(|note| (note.title, note.deleted_at.is_some()))
}

/// Checks what one call opened and how its transaction or savepoint ended.
struct Check {
    driver: &'static str,
}

impl Check {
    fn sent(&self, seen: &Recorded, begins: usize, ends: &[&str], case: &str) {
        let driver = self.driver;
        assert_eq!(seen.begins, begins, "{driver} {case}: transactions opened");
        if driver == "sqlite" {
            return;
        }
        assert_eq!(seen.ends, ends, "{driver} {case}: transaction ends");
        if driver == "mysql" {
            let closed = ends
                .iter()
                .filter(|end| matches!(**end, "RELEASE" | "ROLLBACK TO"))
                .count();
            assert_eq!(seen.savepoints, closed, "{driver} {case}: savepoints");
        }
    }

    /// A direct call: its own transaction, committed, and no savepoint.
    fn owned(&self, seen: &Recorded, case: &str) {
        self.sent(seen, 1, &["COMMIT"], case);
    }

    /// A direct call that failed: its transaction rolled back.
    fn owned_failed(&self, seen: &Recorded, case: &str) {
        self.sent(seen, 1, &["ROLLBACK"], case);
    }

    /// A call joining `Orm::transaction`: one savepoint, released.
    fn joined(&self, seen: &Recorded, case: &str) {
        self.sent(seen, 0, &["RELEASE"], case);
    }

    /// A joining call that failed: its one savepoint rolled back.
    fn joined_failed(&self, seen: &Recorded, case: &str) {
        self.sent(seen, 0, &["ROLLBACK TO"], case);
    }
}

/// `update_partial().save()` and `restore_revision()` have no query span of
/// their own: each records the one `save_with_tx` span of the save it runs,
/// successful or not, so the development dashboard and the monitor count it.
fn one_save_span(seen: &Recorded, case: &str) {
    assert_eq!(
        seen.queries,
        ["save_with_tx"],
        "{case}: outermost query spans"
    );
}

/// Runs `call` once refused and returns what it sent; the call must fail.
async fn refused<T: std::fmt::Debug>(
    recorder: &Recorder,
    call: impl Future<Output = Result<T, Error>>,
    case: &str,
) -> Recorded {
    REFUSE.store(true, Ordering::SeqCst);
    recorder.take();
    let result = Box::pin(call).await;
    let seen = recorder.take();
    REFUSE.store(false, Ordering::SeqCst);
    assert!(
        matches!(result, Err(Error::Validation(ref message)) if message == "refused after the write"),
        "{case}: {result:?}"
    );
    seen
}

pub(super) async fn exercise() {
    let driver = Orm::driver().expect("initialized driver");
    Schema::create("contract_sp_notes", |table: &mut Blueprint| {
        table.id();
        table.string("title").not_null();
        table.soft_deletes();
    })
    .await
    .expect("create savepoint contract table");
    rullst_orm::audit::create_audit_table()
        .await
        .expect("create audit table");
    ContractSpNote::observe(Arc::new(Refuser));
    let (recorder, _guard) = Recorder::install_local(&["contract_sp_", "rullst_audits"]);
    let check = Check { driver };

    Box::pin(direct_calls(&recorder, &check)).await;
    Box::pin(joined_calls(&recorder, &check)).await;

    Schema::drop_if_exists("contract_sp_notes")
        .await
        .expect("drop savepoint contract table");
}

async fn direct_calls(recorder: &Recorder, check: &Check) {
    let mut note = ContractSpNote {
        id: 0,
        title: "a".to_string(),
        deleted_at: None,
    };
    let seen = refused(recorder, audited(note.save()), "refused insert").await;
    check.owned_failed(&seen, "refused insert");
    assert_eq!(note.id, 0, "a refused insert keeps the handle new");
    assert_eq!(audit_entries().await, 0);
    recorder.take();
    audited(note.save()).await.expect("insert");
    check.owned(&recorder.take(), "auditable insert");

    note.title = "b".to_string();
    let seen = refused(recorder, audited(note.save()), "refused update").await;
    check.owned_failed(&seen, "refused update");
    assert_eq!(stored(note.id).await, Some(("a".to_string(), false)));
    assert_eq!(audit_entries().await, 1);
    let committed = COMMITTED.load(Ordering::SeqCst);
    recorder.take();
    audited(note.save()).await.expect("update");
    check.owned(&recorder.take(), "auditable update");
    assert_eq!(COMMITTED.load(Ordering::SeqCst), committed + 1);

    let seen = refused(
        recorder,
        audited(note.update_partial().title("x".to_string()).save()),
        "refused update_partial",
    )
    .await;
    check.owned_failed(&seen, "refused update_partial");
    one_save_span(&seen, "refused update_partial");
    assert_eq!(note.title, "b", "a refused patch leaves the handle");
    assert_eq!(stored(note.id).await, Some(("b".to_string(), false)));
    recorder.take();
    audited(note.update_partial().title("c".to_string()).save())
        .await
        .expect("update_partial");
    let seen = recorder.take();
    check.owned(&seen, "update_partial");
    one_save_span(&seen, "update_partial");
    assert_eq!(note.title, "c");

    // Restores b -> c back to b.
    let revision = latest_revision(note.id).await;
    let entries = audit_entries().await;
    let seen = refused(
        recorder,
        audited(note.restore_revision(revision, "contract")),
        "refused restore_revision",
    )
    .await;
    check.owned_failed(&seen, "refused restore_revision");
    one_save_span(&seen, "refused restore_revision");
    assert_eq!(stored(note.id).await, Some(("c".to_string(), false)));
    assert_eq!(audit_entries().await, entries);
    recorder.take();
    note = audited(note.restore_revision(revision, "contract"))
        .await
        .expect("restore_revision");
    let seen = recorder.take();
    check.owned(&seen, "restore_revision");
    one_save_span(&seen, "restore_revision");
    assert_eq!(stored(note.id).await, Some(("b".to_string(), false)));
    assert_eq!(audit_entries().await, entries + 1);

    let seen = refused(recorder, audited(note.delete()), "refused delete").await;
    check.owned_failed(&seen, "refused delete");
    assert_eq!(stored(note.id).await, Some(("b".to_string(), false)));
    recorder.take();
    audited(note.delete()).await.expect("delete");
    check.owned(&recorder.take(), "soft delete");
    assert_eq!(stored(note.id).await, Some(("b".to_string(), true)));

    let seen = refused(recorder, audited(note.restore()), "refused restore").await;
    check.owned_failed(&seen, "refused restore");
    assert_eq!(stored(note.id).await, Some(("b".to_string(), true)));
    recorder.take();
    audited(note.restore()).await.expect("restore");
    check.owned(&recorder.take(), "restore");
    assert_eq!(stored(note.id).await, Some(("b".to_string(), false)));

    let entries = audit_entries().await;
    let seen = refused(
        recorder,
        audited(note.force_delete()),
        "refused force_delete",
    )
    .await;
    check.owned_failed(&seen, "refused force_delete");
    assert_eq!(stored(note.id).await, Some(("b".to_string(), false)));
    assert_eq!(audit_entries().await, entries);
    recorder.take();
    audited(note.force_delete()).await.expect("force_delete");
    check.owned(&recorder.take(), "force_delete");
    assert_eq!(stored(note.id).await, None);
    assert_eq!(audit_entries().await, entries + 1);
}

/// Inside `Orm::transaction` every call fails once and succeeds once; the
/// transaction then commits. Only the successful calls persist, and their
/// `committed` callbacks run after that commit.
async fn joined_calls(recorder: &Recorder, check: &Check) {
    let mut note = ContractSpNote {
        id: 0,
        title: "j1".to_string(),
        deleted_at: None,
    };
    audited(note.save()).await.expect("insert");
    note.title = "j2".to_string();
    audited(note.save()).await.expect("update");
    let revision = latest_revision(note.id).await;
    let id = note.id;
    let entries = audit_entries().await;
    let committed = COMMITTED.load(Ordering::SeqCst);
    let driver = check.driver;
    let recorder = recorder.clone();

    let calls = audited(Orm::transaction(move |_| {
        Box::pin(async move {
            let check = Check { driver };
            let recorder = &recorder;
            // Restores j1 -> j2 back to j1.
            let seen = refused(
                recorder,
                note.restore_revision(revision, "contract"),
                "joined refused restore_revision",
            )
            .await;
            check.joined_failed(&seen, "joined refused restore_revision");
            one_save_span(&seen, "joined refused restore_revision");
            recorder.take();
            let mut note = Box::pin(note.restore_revision(revision, "contract"))
                .await
                .expect("joined restore_revision");
            let seen = recorder.take();
            check.joined(&seen, "joined restore_revision");
            one_save_span(&seen, "joined restore_revision");

            note.title = "jx".to_string();
            let seen = refused(recorder, note.save(), "joined refused update").await;
            check.joined_failed(&seen, "joined refused update");
            note.title = "j3".to_string();
            recorder.take();
            Box::pin(note.save()).await.expect("joined update");
            check.joined(&recorder.take(), "joined update");

            let seen = refused(
                recorder,
                note.update_partial().title("jy".to_string()).save(),
                "joined refused update_partial",
            )
            .await;
            check.joined_failed(&seen, "joined refused update_partial");
            one_save_span(&seen, "joined refused update_partial");
            recorder.take();
            Box::pin(note.update_partial().title("j4".to_string()).save())
                .await
                .expect("joined update_partial");
            let seen = recorder.take();
            check.joined(&seen, "joined update_partial");
            one_save_span(&seen, "joined update_partial");

            let seen = refused(recorder, note.delete(), "joined refused delete").await;
            check.joined_failed(&seen, "joined refused delete");
            recorder.take();
            Box::pin(note.delete()).await.expect("joined delete");
            check.joined(&recorder.take(), "joined delete");

            let seen = refused(recorder, note.restore(), "joined refused restore").await;
            check.joined_failed(&seen, "joined refused restore");
            recorder.take();
            Box::pin(note.restore()).await.expect("joined restore");
            check.joined(&recorder.take(), "joined restore");

            let seen = refused(recorder, note.force_delete(), "joined refused force_delete").await;
            check.joined_failed(&seen, "joined refused force_delete");
            assert_eq!(
                COMMITTED.load(Ordering::SeqCst),
                committed,
                "callbacks wait for the outer commit"
            );
            Ok::<ContractSpNote, Error>(note)
        })
    }))
    .await
    .expect("the transaction commits after the caught failures");

    // restore_revision, update, update_partial, delete and restore.
    assert_eq!(COMMITTED.load(Ordering::SeqCst), committed + 5);
    assert_eq!(audit_entries().await, entries + 5);
    assert_eq!(stored(id).await, Some(("j4".to_string(), false)));
    assert_eq!(calls.title, "j4");
    audited(calls.force_delete()).await.expect("force_delete");
}
