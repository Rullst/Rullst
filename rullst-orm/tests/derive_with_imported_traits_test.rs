//! `#[derive(Orm)]` compiles in a file that imports traits whose methods share
//! a name with those the generated code calls: `sqlx::Connection` and
//! `sqlx::Acquire` both have a `begin` for `&mut` connections, for example.
//! The models below compile under every feature set; the statements run on
//! SQLite.
#![allow(dead_code, unused_imports)]
#![allow(clippy::expect_used, clippy::unwrap_used)]

use futures::{FutureExt, Stream, StreamExt, TryFutureExt, TryStreamExt};
use rullst_orm::snapshot::RowSnapshot;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sqlx::{
    Acquire, Column, ColumnIndex, Connection, Database, Decode, Encode, Execute, Executor, FromRow,
    Row, Statement, Type, TypeInfo, Value, ValueRef,
};
use std::borrow::{Borrow, BorrowMut, Cow};
use std::fmt::Write as FmtWrite;
use std::io::{BufRead, Read, Seek, Write};
use std::iter::{FromIterator, Peekable};
use std::ops::{Deref, DerefMut};
use std::str::FromStr;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Debug, Clone, rullst_orm::Orm)]
#[orm(table = "trait_notes", auditable)]
struct Note {
    id: i32,
    title: String,
    deleted_at: Option<String>,
    #[orm(has_many = "Line", foreign_key = "note_id")]
    #[sqlx(default, skip)]
    lines: Option<Vec<Line>>,
    #[sqlx(skip)]
    snapshot: RowSnapshot,
}

#[derive(Debug, Clone, rullst_orm::Orm)]
#[orm(table = "trait_lines", full_row_save)]
struct Line {
    id: i32,
    note_id: i32,
    body: String,
}

/// Each method that opens a savepoint in the caller's transaction.
#[cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]
#[tokio::test]
async fn savepoint_methods_run_with_the_traits_in_scope() -> Result<(), rullst_orm::Error> {
    let context = rullst_orm::audit::AuditContext::system("imported-traits")?;
    rullst_orm::audit::with_audit_context(context, savepoint_methods()).await
}

#[cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]
async fn savepoint_methods() -> Result<(), rullst_orm::Error> {
    use rullst_orm::Orm;

    let path = std::env::temp_dir().join(format!(
        "rullst-imported-traits-{}-{}.db",
        std::process::id(),
        rand::random::<u64>()
    ));
    Orm::init_with_options(&format!("sqlite:{}?mode=rwc", path.display()), 1, 2).await?;
    for statement in [
        "CREATE TABLE trait_notes (id INTEGER PRIMARY KEY, title TEXT NOT NULL, deleted_at TEXT)",
        "CREATE TABLE trait_lines (id INTEGER PRIMARY KEY, note_id INTEGER NOT NULL, body TEXT NOT NULL)",
    ] {
        sqlx::query(statement).execute(Orm::pool()?).await?;
    }
    rullst_orm::audit::create_audit_table().await?;

    let mut note = Note {
        id: 0,
        title: "first".to_string(),
        deleted_at: None,
        lines: None,
        snapshot: RowSnapshot::default(),
    };
    let mut tx = Orm::begin_transaction().await?;
    note.save_with_tx(&mut tx).await?;
    let mut line = Line {
        id: 0,
        note_id: note.id,
        body: "text".to_string(),
    };
    line.save_with_tx(&mut tx).await?;
    note.update_partial()
        .title("second".to_string())
        .save_with_tx(&mut tx)
        .await?;
    line.delete_with_tx(&mut tx).await?;
    tx.commit().await?;

    let stored = Note::find(note.id).await?.expect("stored note");
    assert_eq!(
        (stored.title.as_str(), stored.deleted_at.as_deref()),
        ("second", None)
    );
    assert_eq!(Line::query().count().await?, 0);

    let revision: i64 = sqlx::query_scalar("SELECT MIN(id) FROM rullst_audits WHERE event = ?")
        .bind("updated")
        .fetch_one(Orm::pool()?)
        .await?;
    let mut tx = Orm::begin_transaction().await?;
    let restored = stored
        .restore_revision_with_tx(&mut tx, i32::try_from(revision).unwrap(), "undo")
        .await?;
    tx.commit().await?;
    assert_eq!(restored.title, "first");

    Orm::transaction(|_| {
        Box::pin(async move {
            restored.delete().await?;
            restored.restore().await?;
            restored.force_delete().await
        })
    })
    .await?;
    assert_eq!(Note::query().with_trashed().count().await?, 0);
    let _ = std::fs::remove_file(path);
    Ok(())
}
