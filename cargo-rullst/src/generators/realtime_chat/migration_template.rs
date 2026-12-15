//! Reversible schema migration template for `cargo rullst make:chat` (SQLx
//! database layer).

pub(crate) fn render(stem: &str) -> String {
    MIGRATION.replace("__MIGRATION_NAME__", stem)
}

const MIGRATION: &str = r#"use rullst::db::async_trait;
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
