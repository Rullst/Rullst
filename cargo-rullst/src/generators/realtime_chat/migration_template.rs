//! Reversible schema migration template for `cargo rullst make:chat` (SQLx
//! database layer).

pub(crate) fn render(stem: &str) -> String {
    MIGRATION.replace("__MIGRATION_NAME__", stem)
}

const MIGRATION: &str = r#"use rullst::db::async_trait;
use rullst::db::schema::{ForeignKeyAction, Migration, Schema};

pub struct MigrationImpl;

// Keyed text columns are bounded VARCHAR on every driver, because MySQL and
// MariaDB cannot put a TEXT column in a key or an index. Tenant identifiers
// are at most 128 bytes (`TenantContext::try_new`).
const TENANT_ID: &str = "VARCHAR(128)";
const USER_ID: &str = "VARCHAR(191)";

#[async_trait]
impl Migration for MigrationImpl {
    fn name(&self) -> &'static str { "__MIGRATION_NAME__" }

    async fn up(&self) -> Result<(), rullst::orm::Error> {
        Schema::create("realtime_chat_rooms", |table| {
            table.id();
            table.string("tenant_id").not_null().col_type = TENANT_ID.to_string();
            table.string("slug").not_null().col_type = "VARCHAR(191)".to_string();
            table.string("title").not_null();
            table.string("created_by").not_null().col_type = USER_ID.to_string();
            table.big_integer("created_at").not_null();
            table.unique(&["tenant_id", "slug"]).name("realtime_chat_rooms_slug_unique");
        }).await?;
        Schema::create("realtime_chat_members", |table| {
            table.id();
            table.string("tenant_id").not_null().col_type = TENANT_ID.to_string();
            table
                .foreign_id("room_id", "realtime_chat_rooms")
                .on_delete(ForeignKeyAction::Cascade);
            table.string("user_id").not_null().col_type = USER_ID.to_string();
            table.enum_col("role", vec!["member", "moderator"]).not_null();
            table.big_integer("muted_until").not_null();
            table.integer("banned").not_null();
            table.big_integer("joined_at").not_null();
            // One membership row per member and room, so a ban or a mute
            // always changes the row every lookup reads.
            table
                .unique(&["tenant_id", "room_id", "user_id"])
                .name("realtime_chat_members_member_unique");
        }).await?;
        Schema::create("realtime_chat_messages", |table| {
            table.id();
            table.string("tenant_id").not_null().col_type = TENANT_ID.to_string();
            table
                .foreign_id("room_id", "realtime_chat_rooms")
                .on_delete(ForeignKeyAction::Cascade);
            table.string("sender_id").not_null().col_type = USER_ID.to_string();
            table.string("body").not_null();
            table.integer("hidden").not_null();
            table.big_integer("created_at").not_null();
            // Serves the room history: visible messages of a room, newest first.
            table
                .index(&["tenant_id", "room_id", "hidden", "id"])
                .name("realtime_chat_messages_history_index");
        }).await?;
        Schema::create("realtime_chat_reports", |table| {
            table.id();
            table.string("tenant_id").not_null().col_type = TENANT_ID.to_string();
            table
                .foreign_id("room_id", "realtime_chat_rooms")
                .on_delete(ForeignKeyAction::Cascade);
            table
                .foreign_id("message_id", "realtime_chat_messages")
                .on_delete(ForeignKeyAction::Cascade);
            table.string("reporter_id").not_null().col_type = USER_ID.to_string();
            table.string("reason").not_null();
            table.string("status").not_null().col_type = "VARCHAR(16)".to_string();
            table.big_integer("created_at").not_null();
            table.check("status IN ('open', 'resolved')");
            // One report per member and message keeps reports bounded.
            table
                .unique(&["tenant_id", "message_id", "reporter_id"])
                .name("realtime_chat_reports_reporter_unique");
            table
                .index(&["tenant_id", "room_id", "status"])
                .name("realtime_chat_reports_status_index");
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
