//! Model template for `cargo rullst make:chat` (SQLx database layer).

pub(crate) const MODELS: &str = r#"use rullst::db::{Orm, RowSnapshot};

/// Maximum chat messages loaded per room view.
pub const MAX_CHAT_HISTORY: usize = 100;

/// Tenant-scoped chat room; `(tenant_id, slug)` is unique.
#[derive(Debug, Clone, Orm)]
#[orm(table = "realtime_chat_rooms")]
pub struct ChatRoom {
    pub id: i32,
    pub tenant_id: String,
    pub slug: String,
    pub title: String,
    pub created_by: String,
    pub created_at: i64,
    #[sqlx(skip)]
    pub snapshot: RowSnapshot,
}

/// Authoritative room membership with mute and ban moderation state; one row
/// per `(tenant_id, room_id, user_id)`.
#[derive(Debug, Clone, Orm)]
#[orm(table = "realtime_chat_members")]
pub struct ChatRoomMember {
    pub id: i32,
    pub tenant_id: String,
    pub room_id: i32,
    pub user_id: String,
    pub role: String,
    pub muted_until: i64,
    pub banned: i32,
    pub joined_at: i64,
    #[sqlx(skip)]
    pub snapshot: RowSnapshot,
}

/// Persisted message inside a tenant-scoped room.
#[derive(Debug, Clone, Orm)]
#[orm(table = "realtime_chat_messages")]
pub struct ChatRoomMessage {
    pub id: i32,
    pub tenant_id: String,
    pub room_id: i32,
    pub sender_id: String,
    pub body: String,
    pub hidden: i32,
    pub created_at: i64,
    #[sqlx(skip)]
    pub snapshot: RowSnapshot,
}

/// User-submitted moderation report for a chat message; one per member and
/// message.
#[derive(Debug, Clone, Orm)]
#[orm(table = "realtime_chat_reports")]
pub struct ChatMessageReport {
    pub id: i32,
    pub tenant_id: String,
    pub room_id: i32,
    pub message_id: i32,
    pub reporter_id: String,
    pub reason: String,
    pub status: String,
    pub created_at: i64,
    #[sqlx(skip)]
    pub snapshot: RowSnapshot,
}

impl ChatRoom {
    /// Loads a room only when it belongs to `tenant_id`.
    pub async fn find_for_tenant(
        tenant_id: &str,
        room_id: i32,
    ) -> Result<Option<Self>, rullst::orm::Error> {
        Self::query()
            .where_eq("tenant_id", tenant_id)
            .where_eq("id", room_id)
            .first()
            .await
    }

    /// Loads the unbanned membership of `user_id` inside `(tenant_id, room_id)`.
    pub async fn active_member(
        tenant_id: &str,
        room_id: i32,
        user_id: &str,
    ) -> Result<Option<ChatRoomMember>, rullst::orm::Error> {
        let member = ChatRoomMember::find_in_room(tenant_id, room_id, user_id).await?;
        Ok(member.filter(|record| record.banned == 0))
    }

    /// Returns at most `MAX_CHAT_HISTORY` visible messages in chronological order.
    pub async fn recent_messages(
        tenant_id: &str,
        room_id: i32,
        limit: usize,
    ) -> Result<Vec<ChatRoomMessage>, rullst::orm::Error> {
        let bounded = limit.clamp(1, MAX_CHAT_HISTORY);
        let mut messages = ChatRoomMessage::query()
            .where_eq("tenant_id", tenant_id)
            .where_eq("room_id", room_id)
            .where_eq("hidden", 0)
            .order_by_desc("id")
            .limit(bounded)
            .get()
            .await?;
        messages.reverse();
        Ok(messages)
    }
}

impl ChatRoomMember {
    /// Loads the membership of `user_id` inside `(tenant_id, room_id)`, banned
    /// or not. It fails closed: anything but exactly one matching row (which
    /// the migration's unique key guarantees) is no membership.
    pub async fn find_in_room(
        tenant_id: &str,
        room_id: i32,
        user_id: &str,
    ) -> Result<Option<Self>, rullst::orm::Error> {
        let mut rows = Self::query()
            .where_eq("tenant_id", tenant_id)
            .where_eq("room_id", room_id)
            .where_eq("user_id", user_id)
            .limit(2)
            .get()
            .await?;
        Ok(if rows.len() == 1 { rows.pop() } else { None })
    }
}

impl ChatRoomMessage {
    /// Loads message `message_id` only when it belongs to `(tenant_id, room_id)`.
    pub async fn find_in_room(
        tenant_id: &str,
        room_id: i32,
        message_id: i32,
    ) -> Result<Option<Self>, rullst::orm::Error> {
        Self::query()
            .where_eq("tenant_id", tenant_id)
            .where_eq("room_id", room_id)
            .where_eq("id", message_id)
            .first()
            .await
    }
}

pub fn unix_timestamp() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_secs()).unwrap_or(i64::MAX)
        })
}
"#;
