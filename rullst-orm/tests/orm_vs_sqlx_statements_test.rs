//! Regression parity suite comparing Rullst ORM statement counts and
//! transaction openings against equivalent plain SQLx queries on the same pool.
//!
//! Ensures common CRUD, filtered/paginated reads, tracked dirty updates,
//! partial updates, deletes, and caller-owned transactions do not silently emit
//! hidden extra queries or per-row transactions.
#![cfg(not(any(feature = "strict-postgres", feature = "strict-mysql")))]
#![allow(clippy::expect_used, clippy::unwrap_used)]

mod save_statements;

use rullst_orm::{_sqlx as sqlx, Orm, RowSnapshot};
use save_statements::{Recorder, record};

#[derive(Debug, Clone, rullst_orm::Orm)]
#[orm(table = "sp_bench_items")]
struct BenchItem {
    id: i32,
    category: String,
    title: String,
    score: i32,
    #[sqlx(skip)]
    snapshot: RowSnapshot,
}

#[derive(Debug, Clone, rullst_orm::Orm)]
#[orm(table = "sp_bench_full", full_row_save)]
struct BenchFullItem {
    id: i32,
    category: String,
    title: String,
    score: i32,
}

#[tokio::test(flavor = "current_thread")]
async fn orm_operations_match_plain_sqlx_statement_counts() {
    let recorder = save_statements::sqlite(&[
        "CREATE TABLE sp_bench_items (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            category TEXT NOT NULL,
            title TEXT NOT NULL,
            score INTEGER NOT NULL
        )",
        "CREATE TABLE sp_bench_full (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            category TEXT NOT NULL,
            title TEXT NOT NULL,
            score INTEGER NOT NULL
        )",
    ])
    .await;

    Orm::set_query_timeout(0);
    Orm::set_single_statement_save(true);
    let pool = Orm::pool().expect("pool");

    verify_insert_parity(&recorder, pool).await;
    verify_read_and_pagination_parity(&recorder, pool).await;
    verify_update_and_delete_parity(&recorder, pool).await;
    verify_caller_owned_batch_transaction(&recorder).await;
}

async fn verify_insert_parity(recorder: &Recorder, pool: &rullst_orm::RullstPool) {
    let mut orm_item = BenchItem {
        id: 0,
        category: "rust".into(),
        title: "orm-row".into(),
        score: 10,
        snapshot: RowSnapshot::default(),
    };
    let (res, orm_seen) = record(recorder, orm_item.save()).await;
    res.expect("orm insert");

    let (sqlx_res, sqlx_seen) = record(recorder, async {
        sqlx::query(
            "INSERT INTO sp_bench_items (category, title, score) VALUES (?, ?, ?) RETURNING id",
        )
        .bind("rust")
        .bind("sqlx-row")
        .bind(20)
        .fetch_one(pool)
        .await
    })
    .await;
    sqlx_res.expect("sqlx insert");

    assert_eq!(orm_seen.begins, 0, "insert should not open a transaction");
    assert_eq!(orm_seen.statements.len(), 1);
    assert_eq!(
        orm_seen.statements.len(),
        sqlx_seen.statements.len(),
        "insert statement count must match plain SQLx: {orm_seen:?}"
    );
}

async fn verify_read_and_pagination_parity(recorder: &Recorder, pool: &rullst_orm::RullstPool) {
    for idx in 1..=6 {
        let mut item = BenchItem {
            id: 0,
            category: "rust".into(),
            title: format!("extra-{idx}"),
            score: 20 + idx,
            snapshot: RowSnapshot::default(),
        };
        item.save().await.expect("seed item");
    }

    // 1. Primary-key find
    let (found, orm_find) = record(recorder, BenchItem::find(1)).await;
    assert!(found.expect("find").is_some());
    let (_, sqlx_find) = record(recorder, async {
        sqlx::query("SELECT id, category, title, score FROM sp_bench_items WHERE id = ? LIMIT 1")
            .bind(1_i32)
            .fetch_optional(pool)
            .await
            .expect("sqlx find")
    })
    .await;
    assert_eq!(orm_find.begins, 0);
    assert_eq!(orm_find.statements.len(), 1);
    assert_eq!(orm_find.statements.len(), sqlx_find.statements.len());

    // 2. Fetch all
    let (all_rows, orm_all) = record(recorder, BenchItem::all()).await;
    assert!(all_rows.expect("all").len() >= 8);
    let (_, sqlx_all) = record(recorder, async {
        sqlx::query("SELECT id, category, title, score FROM sp_bench_items")
            .fetch_all(pool)
            .await
            .expect("sqlx all")
    })
    .await;
    assert_eq!(orm_all.begins, 0);
    assert_eq!(orm_all.statements.len(), 1);
    assert_eq!(orm_all.statements.len(), sqlx_all.statements.len());

    // 3. Filtered + ordered + limit/offset read
    let (filtered, orm_filtered) = record(
        recorder,
        BenchItem::query()
            .where_eq("category", "rust")
            .order_by("score")
            .limit(5)
            .offset(0)
            .get(),
    )
    .await;
    assert_eq!(filtered.expect("filtered").len(), 5);
    let (_, sqlx_filtered) = record(recorder, async {
        sqlx::query(
            "SELECT id, category, title, score FROM sp_bench_items WHERE category = ? ORDER BY score ASC LIMIT ? OFFSET ?",
        )
        .bind("rust")
        .bind(5_i64)
        .bind(0_i64)
        .fetch_all(pool)
        .await
        .expect("sqlx filtered")
    })
    .await;
    assert_eq!(orm_filtered.begins, 0);
    assert_eq!(orm_filtered.statements.len(), 1);
    assert_eq!(
        orm_filtered.statements.len(),
        sqlx_filtered.statements.len()
    );

    // 4. Count
    let (counted, orm_count) = record(
        recorder,
        BenchItem::query().where_eq("category", "rust").count(),
    )
    .await;
    assert!(counted.expect("count") >= 8);
    let (_, sqlx_count) = record(recorder, async {
        sqlx::query("SELECT COUNT(*) FROM sp_bench_items WHERE category = ?")
            .bind("rust")
            .fetch_one(pool)
            .await
            .expect("sqlx count")
    })
    .await;
    assert_eq!(orm_count.begins, 0);
    assert_eq!(orm_count.statements.len(), 1);
    assert_eq!(orm_count.statements.len(), sqlx_count.statements.len());

    // 5. Pagination (exact 2 statements: 1 COUNT + 1 SELECT LIMIT/OFFSET)
    let (page, orm_page) = record(
        recorder,
        BenchItem::query()
            .where_eq("category", "rust")
            .order_by("id")
            .paginate(1, 5),
    )
    .await;
    assert_eq!(page.expect("paginate").data.len(), 5);
    assert_eq!(orm_page.begins, 0);
    assert_eq!(orm_page.statements.len(), 2);
}

async fn verify_update_and_delete_parity(recorder: &Recorder, pool: &rullst_orm::RullstPool) {
    let mut item = BenchItem::find(1)
        .await
        .expect("load item")
        .expect("item 1 exists");

    // 1. Tracked partial dirty update emits 1 UPDATE ... RETURNING * without hidden SELECT queries.
    item.score = 99;
    let (saved, orm_dirty) = record(recorder, item.save()).await;
    saved.expect("dirty save");
    assert_eq!(orm_dirty.begins, 1);
    assert_eq!(orm_dirty.statements.len(), 1);
    assert!(orm_dirty.statements[0].starts_with("UPDATE sp_bench_items SET score = ?"));

    // 2. Full-row model save updates directly without opening a transaction (timeout = 0).
    let mut full = BenchFullItem {
        id: 0,
        category: "rust".into(),
        title: "full-before".into(),
        score: 1,
    };
    full.save().await.expect("insert full item");
    full.score = 42;
    let (saved_full, orm_full) = record(recorder, full.save()).await;
    saved_full.expect("update full item");
    let (_, sqlx_full) = record(recorder, async {
        sqlx::query("UPDATE sp_bench_full SET category = ?, title = ?, score = ? WHERE id = ?")
            .bind("rust")
            .bind("full-before")
            .bind(42_i32)
            .bind(full.id)
            .execute(pool)
            .await
            .expect("sqlx full update")
    })
    .await;
    assert_eq!(orm_full.begins, 0);
    assert_eq!(orm_full.statements.len(), 1);
    assert_eq!(orm_full.statements.len(), sqlx_full.statements.len());

    // 3. Explicit update_partial() reloads inside 1 tx + writes 1 UPDATE (2 statements total).
    let (partial_res, orm_partial) = record(recorder, item.update_partial().score(77).save()).await;
    partial_res.expect("update_partial save");
    assert_eq!(orm_partial.begins, 1);
    assert_eq!(orm_partial.statements.len(), 2);
    assert!(orm_partial.statements[0].starts_with("SELECT "));
    assert!(orm_partial.statements[1].starts_with("UPDATE sp_bench_items SET score = ?"));

    // 4. Delete emits exactly 1 DELETE matching plain SQLx.
    let (del_res, orm_del) = record(recorder, item.delete()).await;
    del_res.expect("orm delete");
    let (_, sqlx_del) = record(recorder, async {
        sqlx::query("DELETE FROM sp_bench_items WHERE id = ?")
            .bind(2_i32)
            .execute(pool)
            .await
            .expect("sqlx delete")
    })
    .await;
    assert_eq!(orm_del.begins, 1);
    assert_eq!(orm_del.statements.len(), 1);
    assert_eq!(orm_del.statements.len(), sqlx_del.statements.len());
}

async fn verify_caller_owned_batch_transaction(recorder: &Recorder) {
    let mut rows = BenchFullItem::query()
        .order_by("id")
        .get()
        .await
        .expect("load full items");
    for idx in 2..=4 {
        let mut extra = BenchFullItem {
            id: 0,
            category: "rust".into(),
            title: format!("batch-{idx}"),
            score: idx,
        };
        extra.save().await.expect("seed batch item");
        rows.push(extra);
    }

    let (tx_res, seen) = record(
        recorder,
        Orm::transaction(move |_tx| {
            Box::pin(async move {
                for (offset, item) in rows.iter_mut().take(3).enumerate() {
                    item.score = 100 + i32::try_from(offset).unwrap_or(0);
                    item.save().await?;
                }
                Ok::<(), rullst_orm::Error>(())
            })
        }),
    )
    .await;
    tx_res.expect("batch transaction");
    assert_eq!(
        seen.begins, 1,
        "batched writes inside Orm::transaction must open only 1 transaction"
    );
    assert_eq!(seen.statements.len(), 3);
}
