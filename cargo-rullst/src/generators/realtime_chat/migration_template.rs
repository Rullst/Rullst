//! Reversible schema migration templates for `cargo rullst make:chat`.

use crate::generators::ProjectOrmBackend;

pub(crate) fn render(stem: &str, backend: ProjectOrmBackend) -> String {
    match backend {
        ProjectOrmBackend::Sqlx => SQLX_MIGRATION.replace("__MIGRATION_NAME__", stem),
        ProjectOrmBackend::Turso => TURSO_MIGRATION.replace("__MIGRATION_NAME__", stem),
    }
}

const SQLX_MIGRATION: &str = r#"use rullst::db::async_trait;
use rullst::db::schema::{Migration, Schema};

pub struct MigrationImpl;

#[async_trait]
impl Migration for MigrationImpl {
    fn name(&self) -> &'static str { "__MIGRATION_NAME__" }

    async fn up(&self) -> Result<(), rullst::orm::Error> {
        Schema::create("realtime_chat_rooms", |table| {
            table.id();
            table.string("tenant_id").not_null();
            table.string("slug").not_null();
            table.string("title").not_null();
            table.string("created_by").not_null();
            table.big_integer("created_at").not_null();
        }).await?;
        Schema::create("realtime_chat_members", |table| {
            table.id();
            table.string("tenant_id").not_null();
            table.integer("room_id").not_null();
            table.string("user_id").not_null();
            table.enum_col("role", vec!["member", "moderator"]).not_null();
            table.big_integer("muted_until").not_null();
            table.integer("banned").not_null();
            table.big_integer("joined_at").not_null();
        }).await?;
        Schema::create("realtime_chat_messages", |table| {
            table.id();
            table.string("tenant_id").not_null();
            table.integer("room_id").not_null();
            table.string("sender_id").not_null();
            table.string("body").not_null();
            table.integer("hidden").not_null();
            table.big_integer("created_at").not_null();
        }).await?;
        Schema::create("realtime_chat_reports", |table| {
            table.id();
            table.string("tenant_id").not_null();
            table.integer("room_id").not_null();
            table.integer("message_id").not_null();
            table.string("reporter_id").not_null();
            table.string("reason").not_null();
            table.enum_col("status", vec!["open", "resolved"]).not_null();
            table.big_integer("created_at").not_null();
        }).await
    }

    async fn down(&self) -> Result<(), rullst::orm::Error> {
        Schema::drop_if_exists("realtime_chat_reports").await?;
        Schema::drop_if_exists("realtime_chat_messages").await?;
        Schema::drop_if_exists("realtime_chat_members").await?;
        Schema::drop_if_exists("realtime_chat_rooms").await
    }
}
"#;

const TURSO_MIGRATION: &str = r#"use rullst::orm::polyglot::{PolyglotError, TursoMigration, TursoStatement};

pub fn migration() -> Result<TursoMigration, PolyglotError> {
    TursoMigration::new(
        "__MIGRATION_NAME__",
        vec![
            TursoStatement::new(
                "CREATE TABLE realtime_chat_rooms (id INTEGER PRIMARY KEY AUTOINCREMENT, tenant_id TEXT NOT NULL, slug TEXT NOT NULL, title TEXT NOT NULL, created_by TEXT NOT NULL, created_at INTEGER NOT NULL)",
                vec![],
            )?,
            TursoStatement::new(
                "CREATE TABLE realtime_chat_members (id INTEGER PRIMARY KEY AUTOINCREMENT, tenant_id TEXT NOT NULL, room_id INTEGER NOT NULL, user_id TEXT NOT NULL, role TEXT NOT NULL CHECK(role IN ('member', 'moderator')), muted_until INTEGER NOT NULL, banned INTEGER NOT NULL, joined_at INTEGER NOT NULL)",
                vec![],
            )?,
            TursoStatement::new(
                "CREATE TABLE realtime_chat_messages (id INTEGER PRIMARY KEY AUTOINCREMENT, tenant_id TEXT NOT NULL, room_id INTEGER NOT NULL, sender_id TEXT NOT NULL, body TEXT NOT NULL, hidden INTEGER NOT NULL, created_at INTEGER NOT NULL)",
                vec![],
            )?,
            TursoStatement::new(
                "CREATE TABLE realtime_chat_reports (id INTEGER PRIMARY KEY AUTOINCREMENT, tenant_id TEXT NOT NULL, room_id INTEGER NOT NULL, message_id INTEGER NOT NULL, reporter_id TEXT NOT NULL, reason TEXT NOT NULL, status TEXT NOT NULL CHECK(status IN ('open', 'resolved')), created_at INTEGER NOT NULL)",
                vec![],
            )?,
        ],
    )?
    .with_down(vec![
        TursoStatement::new("DROP TABLE realtime_chat_reports", vec![])?,
        TursoStatement::new("DROP TABLE realtime_chat_messages", vec![])?,
        TursoStatement::new("DROP TABLE realtime_chat_members", vec![])?,
        TursoStatement::new("DROP TABLE realtime_chat_rooms", vec![])?,
    ])
}
"#;
