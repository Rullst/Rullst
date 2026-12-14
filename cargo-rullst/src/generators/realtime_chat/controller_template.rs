//! Controller and SSE realtime delivery templates for `cargo rullst make:chat`.

use crate::generators::ProjectOrmBackend;

pub(crate) fn render(backend: ProjectOrmBackend) -> String {
    let (id_type, snapshot_field) = match backend {
        ProjectOrmBackend::Sqlx => (
            "i32",
            "\n        snapshot: rullst::db::RowSnapshot::default(),",
        ),
        ProjectOrmBackend::Turso => ("i64", ""),
    };
    CONTROLLER_TEMPLATE
        .replace("__ID_TYPE__", id_type)
        .replace("__SNAPSHOT_FIELD__", snapshot_field)
}

const CONTROLLER_TEMPLATE: &str = r#"//! Tenant-isolated realtime chat routes with SSE delivery, presence tracking,
//! per-member rate limits, message reporting, and moderator controls.

use crate::models::realtime_chat::{
    ChatMessageReport, ChatRoom, ChatRoomMember, ChatRoomMessage, MAX_CHAT_HISTORY, unix_timestamp,
};
use rullst::html::{Markup, html};
use rullst::realtime::{
    BroadcastManager, PresenceTracker, RealtimeSse, RealtimeSseConfig, TenantPresence,
    TenantRealtime, revalidate_with,
};
use rullst::security::runtime::{RateLimiter, RbacGuard, UserContext};
use rullst::security::{CsrfToken, TenantContext};
use rullst::web::axum::{
    Extension, Form, Router,
    extract::{Path, State},
    http::StatusCode,
    response::{Html, IntoResponse, Response},
    routing::{get, post},
};
use serde::Deserialize;
use std::sync::Arc;
use std::time::Duration;

const MAX_MESSAGE_BYTES: usize = 2_000;
const MAX_REPORT_REASON_BYTES: usize = 500;
const DEFAULT_MUTE_SECONDS: i64 = 600;

/// Shared process-local realtime state for chat rooms.
#[derive(Clone)]
pub struct ChatHub {
    pub channels: Arc<BroadcastManager>,
    pub presence: Arc<PresenceTracker>,
    pub sse: RealtimeSse,
    pub send_limiter: RateLimiter,
}

impl Default for ChatHub {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatHub {
    /// Creates a bounded chat hub (20 messages / 10s per member & room).
    pub fn new() -> Self {
        Self {
            channels: Arc::new(BroadcastManager::new()),
            presence: Arc::new(PresenceTracker::new()),
            sse: RealtimeSse::new(RealtimeSseConfig::new()),
            send_limiter: RateLimiter::new(20, Duration::from_secs(10)),
        }
    }
}

#[derive(Deserialize)]
pub struct PostMessageForm {
    pub body: String,
    #[serde(default, rename = "_token")]
    pub _token: Option<String>,
}

#[derive(Deserialize)]
pub struct ReportMessageForm {
    pub reason: String,
    #[serde(default, rename = "_token")]
    pub _token: Option<String>,
}

#[derive(Deserialize)]
pub struct ModerateForm {
    pub action: String,
    #[serde(default)]
    pub message_id: Option<__ID_TYPE__>,
    #[serde(default)]
    pub target_user_id: Option<String>,
    #[serde(default, rename = "_token")]
    pub _token: Option<String>,
}

/// Mounts tenant-isolated chat routes. Wrap with authenticated `TenantContext`
/// and `UserContext` middleware before exposing to users.
pub fn router(hub: ChatHub) -> Router {
    Router::new()
        // rullst-access: owner — verifies TenantContext and active ChatRoomMember membership.
        .route("/chat/rooms/{room_id}", get(show_room))
        // rullst-access: owner — verifies membership and revalidates periodically via RealtimeSse.
        .route("/chat/rooms/{room_id}/events", get(room_events))
        // rullst-access: owner — verifies unmuted/unbanned membership and per-member rate limit.
        .route("/chat/rooms/{room_id}/messages", post(post_message))
        .route(
            // rullst-access: owner — verifies room membership before filing a message report.
            "/chat/rooms/{room_id}/messages/{message_id}/report",
            post(report_message),
        )
        // rullst-access: role — requires room moderator or admin role via RbacGuard.
        .route("/chat/rooms/{room_id}/moderate", post(moderate_room))
        .with_state(hub)
}

fn logical_room(room_id: __ID_TYPE__) -> String {
    format!("chat/room/{room_id}")
}

fn render_message_item(message: &ChatRoomMessage) -> Markup {
    html! {
        <li id={format!("chat-msg-{}", message.id)} class="p-3 rounded-lg border border-slate-800 bg-slate-900">
            <div class="text-xs font-semibold text-sky-400">{&message.sender_id}</div>
            <p class="text-sm text-slate-100 mt-1">{&message.body}</p>
        </li>
    }
}

async fn show_room(
    State(hub): State<ChatHub>,
    Extension(tenant): Extension<TenantContext>,
    Extension(user): Extension<UserContext>,
    csrf: Option<Extension<CsrfToken>>,
    Path(room_id): Path<__ID_TYPE__>,
) -> Response {
    let Ok(Some(room)) = ChatRoom::find_for_tenant(&tenant.tenant_id, room_id).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(Some(_member)) = ChatRoom::active_member(&tenant.tenant_id, room_id, &user.user_id).await
    else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let Ok(messages) = ChatRoom::recent_messages(&tenant.tenant_id, room_id, MAX_CHAT_HISTORY).await
    else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };

    let room_key = logical_room(room_id);
    let presence = TenantPresence::from_context(hub.presence.clone(), &tenant);
    let online = presence.count_online(&room_key).unwrap_or(0);
    let csrf_value = csrf
        .as_ref()
        .map(|token| token.0.as_str())
        .unwrap_or_default();

    let page = html! {
        <section class="max-w-3xl mx-auto p-6 space-y-4">
            <header class="flex items-center justify-between">
                <h1 class="text-2xl font-bold">{&room.title}</h1>
                <span class="text-xs text-slate-400">{format!("{online} online")}</span>
            </header>
            <ul id="chat-feed" class="space-y-2" hx-ext="sse"
                sse-connect={format!("/chat/rooms/{room_id}/events")} sse-swap="message" hx-swap="beforeend">
                @for message in &messages {
                    {render_message_item(message)}
                }
            </ul>
            <form method="post" action={format!("/chat/rooms/{room_id}/messages")}
                  hx-post={format!("/chat/rooms/{room_id}/messages")} hx-swap="none" class="flex gap-2">
                <input type="hidden" name="_token" value={csrf_value} />
                <input type="text" name="body" required maxlength="2000"
                       placeholder="Write a message..." class="flex-1 rounded-lg border px-3 py-2" />
                <button type="submit" class="px-4 py-2 rounded-lg bg-sky-600 text-white font-semibold">
                    "Send"
                </button>
            </form>
        </section>
    };
    Html(page.into_string()).into_response()
}

struct PresenceGuard {
    presence: TenantPresence,
    room_key: String,
    user_id: String,
}

impl Drop for PresenceGuard {
    fn drop(&mut self) {
        let _ = self.presence.user_left(&self.room_key, &self.user_id);
    }
}

async fn room_events(
    State(hub): State<ChatHub>,
    Extension(tenant): Extension<TenantContext>,
    Extension(user): Extension<UserContext>,
    Path(room_id): Path<__ID_TYPE__>,
) -> Response {
    let Ok(Some(_)) = ChatRoom::active_member(&tenant.tenant_id, room_id, &user.user_id).await
    else {
        return StatusCode::FORBIDDEN.into_response();
    };

    let room_key = logical_room(room_id);
    let realtime = TenantRealtime::from_context(hub.channels.clone(), &tenant);
    let Ok(receiver) = realtime.subscribe(&room_key) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    let presence = TenantPresence::from_context(hub.presence.clone(), &tenant);
    if presence.user_joined(&room_key, &user.user_id).is_err() {
        return StatusCode::BAD_REQUEST.into_response();
    }

    // Dropped automatically when the SSE stream closes on disconnect or revocation.
    let guard = Arc::new(PresenceGuard {
        presence,
        room_key,
        user_id: user.user_id.clone(),
    });

    let tenant_id = tenant.tenant_id.clone();
    let user_id = user.user_id.clone();
    let revalidator = revalidate_with(move || {
        let tenant_id = tenant_id.clone();
        let user_id = user_id.clone();
        let _keep_presence_alive = Arc::clone(&guard);
        async move {
            matches!(
                ChatRoom::active_member(&tenant_id, room_id, &user_id).await,
                Ok(Some(_))
            )
        }
    });

    hub.sse.subscribe_revalidated(receiver, revalidator)
}

async fn post_message(
    State(hub): State<ChatHub>,
    Extension(tenant): Extension<TenantContext>,
    Extension(user): Extension<UserContext>,
    Path(room_id): Path<__ID_TYPE__>,
    Form(form): Form<PostMessageForm>,
) -> Response {
    let body = form.body.trim();
    if body.is_empty() || body.len() > MAX_MESSAGE_BYTES {
        return (StatusCode::BAD_REQUEST, "Message must be 1..=2000 bytes.").into_response();
    }

    let Ok(Some(member)) = ChatRoom::active_member(&tenant.tenant_id, room_id, &user.user_id).await
    else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let now = unix_timestamp();
    if member.muted_until > now {
        return (StatusCode::FORBIDDEN, "You are temporarily muted in this room.").into_response();
    }

    let rate_key = format!("chat:{}:{}:{}", tenant.tenant_id, room_id, user.user_id);
    if hub.send_limiter.check(&rate_key) {
        return (StatusCode::TOO_MANY_REQUESTS, "Slow down before sending another message.")
            .into_response();
    }

    let mut message = ChatRoomMessage {
        id: 0,
        tenant_id: tenant.tenant_id.clone(),
        room_id,
        sender_id: user.user_id.clone(),
        body: body.to_string(),
        hidden: 0,
        created_at: now,__SNAPSHOT_FIELD__
    };
    if message.save().await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }

    let fragment = render_message_item(&message).into_string();
    let realtime = TenantRealtime::from_context(hub.channels.clone(), &tenant);
    // Zero subscribers is normal when nobody else has the room open right now.
    let _ = realtime.publish(&logical_room(room_id), "message", &fragment);

    (StatusCode::CREATED, Html(fragment)).into_response()
}

async fn report_message(
    Extension(tenant): Extension<TenantContext>,
    Extension(user): Extension<UserContext>,
    Path((room_id, message_id)): Path<(__ID_TYPE__, __ID_TYPE__)>,
    Form(form): Form<ReportMessageForm>,
) -> Response {
    let reason = form.reason.trim();
    if reason.is_empty() || reason.len() > MAX_REPORT_REASON_BYTES {
        return (StatusCode::BAD_REQUEST, "Report reason must be 1..=500 bytes.").into_response();
    }
    let Ok(Some(_)) = ChatRoom::active_member(&tenant.tenant_id, room_id, &user.user_id).await
    else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let target = ChatRoomMessage::query()
        .where_eq("tenant_id", &tenant.tenant_id)
        .where_eq("room_id", room_id)
        .where_eq("id", message_id)
        .first()
        .await;
    if !matches!(target, Ok(Some(_))) {
        return StatusCode::NOT_FOUND.into_response();
    }

    let mut report = ChatMessageReport {
        id: 0,
        tenant_id: tenant.tenant_id.clone(),
        room_id,
        message_id,
        reporter_id: user.user_id.clone(),
        reason: reason.to_string(),
        status: "open".to_string(),
        created_at: unix_timestamp(),__SNAPSHOT_FIELD__
    };
    if report.save().await.is_err() {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    }
    StatusCode::CREATED.into_response()
}

async fn moderate_room(
    State(hub): State<ChatHub>,
    Extension(tenant): Extension<TenantContext>,
    Extension(user): Extension<UserContext>,
    Path(room_id): Path<__ID_TYPE__>,
    Form(form): Form<ModerateForm>,
) -> Response {
    let Ok(Some(actor)) = ChatRoom::active_member(&tenant.tenant_id, room_id, &user.user_id).await
    else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let is_room_moderator = actor.role == "moderator";
    if !is_room_moderator
        && RbacGuard::authorize_owner_or_role(&user, "", "admin").is_err()
    {
        return StatusCode::FORBIDDEN.into_response();
    }

    match form.action.as_str() {
        "hide_message" => {
            let Some(message_id) = form.message_id else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            let Ok(Some(mut message)) = ChatRoomMessage::query()
                .where_eq("tenant_id", &tenant.tenant_id)
                .where_eq("room_id", room_id)
                .where_eq("id", message_id)
                .first()
                .await
            else {
                return StatusCode::NOT_FOUND.into_response();
            };
            message.hidden = 1;
            if message.save().await.is_err() {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            let realtime = TenantRealtime::from_context(hub.channels.clone(), &tenant);
            let _ = realtime.publish(
                &logical_room(room_id),
                "moderation",
                &format!("message:{message_id}:hidden"),
            );
            StatusCode::OK.into_response()
        }
        "mute_member" | "ban_member" => {
            let Some(target_user_id) = form.target_user_id.as_deref() else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            let Ok(Some(mut target)) = ChatRoomMember::query()
                .where_eq("tenant_id", &tenant.tenant_id)
                .where_eq("room_id", room_id)
                .where_eq("user_id", target_user_id)
                .first()
                .await
            else {
                return StatusCode::NOT_FOUND.into_response();
            };
            if form.action == "ban_member" {
                target.banned = 1;
            } else {
                target.muted_until = unix_timestamp().saturating_add(DEFAULT_MUTE_SECONDS);
            }
            if target.save().await.is_err() {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            StatusCode::OK.into_response()
        }
        _ => StatusCode::BAD_REQUEST.into_response(),
    }
}
"#;
