//! Controller and SSE realtime delivery template for `cargo rullst make:chat`
//! (SQLx database layer).

pub(crate) const CONTROLLER: &str = r#"//! Tenant-isolated realtime chat routes with SSE delivery, presence tracking,
//! per-member rate limits, message reporting, and moderator controls.

use crate::models::realtime_chat::{
    ChatMessageReport, ChatRoom, ChatRoomMember, ChatRoomMessage, MAX_CHAT_HISTORY, unix_timestamp,
};
use rullst::extract::{Extension, Form, Path, State};
use rullst::html;
use rullst::html::Markup;
use rullst::htmx::{HtmxRequest, render_page_with_head};
use rullst::http::StatusCode;
// rullst-upgrade: reviewed V13-PRESENCE-COUNTING: `PresenceGuard` leaves once per join
use rullst::realtime::PresenceTracker;
use rullst::realtime::{
    BroadcastManager, RealtimeSse, RealtimeSseConfig, TenantPresence, TenantRealtime,
    revalidate_with,
};
use rullst::response::{Html, IntoResponse, Response};
use rullst::security::runtime::{RateLimiter, RbacGuard, UserContext};
use rullst::security::{CspNonce, CsrfToken, TenantContext};
use rullst::web::axum::{
    Router,
    routing::{get, post},
};
use serde::Deserialize;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

const MAX_MESSAGE_BYTES: usize = 2_000;
const MAX_REPORT_REASON_BYTES: usize = 500;
const DEFAULT_MUTE_SECONDS: i64 = 600;
/// Live streams one member may hold open at once, across rooms and tabs.
const MAX_STREAMS_PER_MEMBER: usize = 4;

/// Shared process-local realtime state for chat rooms.
///
/// `sse` admits at most `RealtimeSseConfig::max_connections` streams (1,024
/// by default) for the whole process, shared by every tenant and room. Each
/// member holds at most `MAX_STREAMS_PER_MEMBER` of them, so one member
/// cannot take every slot; raise the process limit with
/// `RealtimeSseConfig::with_max_connections` when more members are online.
#[derive(Clone)]
pub struct ChatHub {
    pub channels: Arc<BroadcastManager>,
    // rullst-upgrade: reviewed V13-PRESENCE-COUNTING: `PresenceGuard` leaves once per join
    pub presence: Arc<PresenceTracker>,
    pub sse: RealtimeSse,
    pub send_limiter: RateLimiter,
    pub report_limiter: RateLimiter,
    streams: StreamSlots,
}

impl Default for ChatHub {
    fn default() -> Self {
        Self::new()
    }
}

impl ChatHub {
    /// Creates a bounded chat hub: 20 messages per 10 s per member and room,
    /// 10 reports per minute per member and `MAX_STREAMS_PER_MEMBER` open
    /// streams per member.
    pub fn new() -> Self {
        Self {
            channels: Arc::new(BroadcastManager::new()),
            // rullst-upgrade: reviewed V13-PRESENCE-COUNTING: `PresenceGuard` leaves once per join
            presence: Arc::new(PresenceTracker::new()),
            sse: RealtimeSse::new(RealtimeSseConfig::new()),
            send_limiter: RateLimiter::new(20, Duration::from_secs(10)),
            report_limiter: RateLimiter::new(10, Duration::from_secs(60)),
            streams: StreamSlots::default(),
        }
    }

    /// Waits for `signal`, then ends every open chat stream and refuses new
    /// ones. Without it an open stream holds the server's graceful drain
    /// until its `max_lifetime` (30 minutes by default).
    pub async fn end_streams_after(self, signal: impl std::future::Future<Output = ()>) {
        signal.await;
        self.sse.shutdown();
    }

    /// Ctrl+C or SIGTERM, the signals `Server::run` drains on, then
    /// [`Self::end_streams_after`]. Serve with
    /// `Server::new(app).run_with_shutdown(3000, hub.clone().shutdown_signal())`.
    pub async fn shutdown_signal(self) {
        self.end_streams_after(rullst::server::builder::shutdown_signal())
            .await;
    }
}

/// Open streams of each member, keyed by `(tenant_id, user_id)`.
#[derive(Clone, Default)]
struct StreamSlots {
    open: Arc<Mutex<HashMap<(String, String), usize>>>,
}

impl StreamSlots {
    /// Takes one of the member's stream slots, or `None` when all are in use.
    fn acquire(&self, tenant_id: &str, user_id: &str) -> Option<StreamSlot> {
        let key = (tenant_id.to_owned(), user_id.to_owned());
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let count = open.entry(key.clone()).or_insert(0);
        if *count >= MAX_STREAMS_PER_MEMBER {
            return None;
        }
        *count += 1;
        Some(StreamSlot {
            slots: self.clone(),
            key,
        })
    }
}

/// One open stream of a member; dropping it frees the slot.
struct StreamSlot {
    slots: StreamSlots,
    key: (String, String),
}

impl Drop for StreamSlot {
    fn drop(&mut self) {
        let mut open = self.slots.open.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(count) = open.get_mut(&self.key) {
            *count = count.saturating_sub(1);
            if *count == 0 {
                open.remove(&self.key);
            }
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
    pub message_id: Option<i32>,
    #[serde(default)]
    pub target_user_id: Option<String>,
    #[serde(default, rename = "_token")]
    pub _token: Option<String>,
}

/// Mounts tenant-isolated chat routes. Wrap with authenticated `TenantContext`
/// and `UserContext` middleware before exposing to users.
pub fn router(hub: ChatHub) -> Router {
    Router::new()
        // rullst-access: owner — the caller's own active membership row of this tenant's room (RbacGuard::authorize_owner_or_role in `membership`).
        .route("/chat/rooms/{room_id}", get(show_room))
        // rullst-access: owner — `membership` as above, revalidated periodically via RealtimeSse.
        .route("/chat/rooms/{room_id}/events", get(room_events))
        // rullst-access: owner — `membership` as above, unmuted, and a per-member rate limit.
        .route("/chat/rooms/{room_id}/messages", post(post_message))
        .route(
            // rullst-access: owner — `membership` as above before filing a message report.
            "/chat/rooms/{room_id}/messages/{message_id}/report",
            post(report_message),
        )
        // rullst-access: role — a member whose room role is moderator, or with the admin role (RbacGuard::authorize).
        .route("/chat/rooms/{room_id}/moderate", post(moderate_room))
        .with_state(hub)
}

fn logical_room(room_id: i32) -> String {
    format!("chat/room/{room_id}")
}

/// The caller's active membership of this tenant's room, or `None` for a
/// non-member, a banned member or another tenant's room. The row must be the
/// caller's own: MySQL and MariaDB match `user_id` without case.
async fn membership(
    tenant: &TenantContext,
    room_id: i32,
    user: &UserContext,
) -> Option<ChatRoomMember> {
    let member = ChatRoom::active_member(&tenant.tenant_id, room_id, &user.user_id)
        .await
        .ok()
        .flatten()?;
    RbacGuard::authorize_owner_or_role(user, &member.user_id, "admin")
        .is_ok()
        .then_some(member)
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
    htmx: HtmxRequest,
    csrf: Option<Extension<CsrfToken>>,
    nonce: Option<Extension<CspNonce>>,
    Path(room_id): Path<i32>,
) -> Response {
    let Ok(Some(room)) = ChatRoom::find_for_tenant(&tenant.tenant_id, room_id).await else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if membership(&tenant, room_id, &user).await.is_none() {
        return StatusCode::FORBIDDEN.into_response();
    }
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

    // htmx loads with the page; the SSE extension follows it.
    let nonce = nonce.map(|Extension(nonce)| nonce.as_str().to_owned());
    let head = html! {
        <script nonce?={nonce} src="/static/htmx-ext-sse-2.2.4.js"></script>
    };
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
    render_page_with_head(&htmx, "en", &room.title, head, page).into_response()
}

/// Leaves the room's presence and frees the member's stream slot when the
/// stream ends.
struct PresenceGuard {
    /// Set once the member has joined the room's presence.
    presence: OnceLock<TenantPresence>,
    room_key: String,
    user_id: String,
    _slot: StreamSlot,
}

impl Drop for PresenceGuard {
    fn drop(&mut self) {
        if let Some(presence) = self.presence.get() {
            let _ = presence.user_left(&self.room_key, &self.user_id);
        }
    }
}

async fn room_events(
    State(hub): State<ChatHub>,
    Extension(tenant): Extension<TenantContext>,
    Extension(user): Extension<UserContext>,
    Path(room_id): Path<i32>,
) -> Response {
    if membership(&tenant, room_id, &user).await.is_none() {
        return StatusCode::FORBIDDEN.into_response();
    }
    let Some(slot) = hub.streams.acquire(&tenant.tenant_id, &user.user_id) else {
        return (StatusCode::TOO_MANY_REQUESTS, "Too many open chat streams.").into_response();
    };

    let room_key = logical_room(room_id);
    let realtime = TenantRealtime::from_context(hub.channels.clone(), &tenant);
    // The tenant's channel for the room. Streaming it by name lets every
    // stream of the room share one encoding of each message.
    let Ok(channel) = realtime.namespaced_channel(&room_key) else {
        return StatusCode::BAD_REQUEST.into_response();
    };

    // Dropped automatically when the SSE stream closes on disconnect or revocation.
    let guard = Arc::new(PresenceGuard {
        presence: OnceLock::new(),
        room_key,
        user_id: user.user_id.clone(),
        _slot: slot,
    });

    let tenant_id = tenant.tenant_id.clone();
    let user_id = user.user_id.clone();
    let stream_guard = Arc::clone(&guard);
    let revalidator = revalidate_with(move || {
        let tenant_id = tenant_id.clone();
        let user_id = user_id.clone();
        let _keep_presence_alive = Arc::clone(&stream_guard);
        async move {
            matches!(
                ChatRoom::active_member(&tenant_id, room_id, &user_id).await,
                Ok(Some(_))
            )
        }
    });

    // Subscribes before the member joins presence, so a message from anyone
    // who sees the member online reaches this stream.
    let response = hub.sse.channel_revalidated(&hub.channels, &channel, revalidator);

    let presence = TenantPresence::from_context(hub.presence.clone(), &tenant);
    // Presence holds identities of `[A-Za-z0-9._:/-]` up to 128 bytes; any
    // other (an e-mail address) streams without counting as online.
    if presence.user_joined(&guard.room_key, &user.user_id).is_ok() {
        let _ = guard.presence.set(presence);
    }
    response
}

async fn post_message(
    State(hub): State<ChatHub>,
    Extension(tenant): Extension<TenantContext>,
    Extension(user): Extension<UserContext>,
    Path(room_id): Path<i32>,
    Form(form): Form<PostMessageForm>,
) -> Response {
    let body = form.body.trim();
    if body.is_empty() || body.len() > MAX_MESSAGE_BYTES {
        return (StatusCode::BAD_REQUEST, "Message must be 1..=2000 bytes.").into_response();
    }

    let Some(member) = membership(&tenant, room_id, &user).await else {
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
        created_at: now,
        snapshot: rullst::db::RowSnapshot::default(),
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
    State(hub): State<ChatHub>,
    Extension(tenant): Extension<TenantContext>,
    Extension(user): Extension<UserContext>,
    Path((room_id, message_id)): Path<(i32, i32)>,
    Form(form): Form<ReportMessageForm>,
) -> Response {
    let reason = form.reason.trim();
    if reason.is_empty() || reason.len() > MAX_REPORT_REASON_BYTES {
        return (StatusCode::BAD_REQUEST, "Report reason must be 1..=500 bytes.").into_response();
    }
    if membership(&tenant, room_id, &user).await.is_none() {
        return StatusCode::FORBIDDEN.into_response();
    }
    let rate_key = format!("chat-report:{}:{}", tenant.tenant_id, user.user_id);
    if hub.report_limiter.check(&rate_key) {
        return (StatusCode::TOO_MANY_REQUESTS, "Slow down before filing another report.")
            .into_response();
    }
    let target = ChatRoomMessage::find_in_room(&tenant.tenant_id, room_id, message_id).await;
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
        created_at: unix_timestamp(),
        snapshot: rullst::db::RowSnapshot::default(),
    };
    match report.save().await {
        Ok(_) => StatusCode::CREATED.into_response(),
        // The migration keeps one report per member and message.
        Err(rullst::orm::Error::UniqueViolation { .. }) => {
            (StatusCode::CONFLICT, "You already reported this message.").into_response()
        }
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn moderate_room(
    State(hub): State<ChatHub>,
    Extension(tenant): Extension<TenantContext>,
    Extension(user): Extension<UserContext>,
    Path(room_id): Path<i32>,
    Form(form): Form<ModerateForm>,
) -> Response {
    let Some(actor) = membership(&tenant, room_id, &user).await else {
        return StatusCode::FORBIDDEN.into_response();
    };
    if actor.role != "moderator" && RbacGuard::authorize(&user, "admin").is_err() {
        return StatusCode::FORBIDDEN.into_response();
    }

    match form.action.as_str() {
        "hide_message" => {
            let Some(message_id) = form.message_id else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            let Ok(Some(mut message)) =
                ChatRoomMessage::find_in_room(&tenant.tenant_id, room_id, message_id).await
            else {
                return StatusCode::NOT_FOUND.into_response();
            };
            message.hidden = 1;
            if message.save().await.is_err() {
                return StatusCode::INTERNAL_SERVER_ERROR.into_response();
            }
            // Open pages delete it: htmx swaps the `hx-swap-oob` element of a
            // `message` event out of band instead of appending it.
            let removal = html! {
                <li id={format!("chat-msg-{message_id}")} hx-swap-oob="delete"></li>
            };
            let realtime = TenantRealtime::from_context(hub.channels.clone(), &tenant);
            let _ = realtime.publish(&logical_room(room_id), "message", &removal.into_string());
            StatusCode::OK.into_response()
        }
        "mute_member" | "ban_member" => {
            let Some(target_user_id) = form.target_user_id.as_deref() else {
                return StatusCode::BAD_REQUEST.into_response();
            };
            let Ok(Some(mut target)) =
                ChatRoomMember::find_in_room(&tenant.tenant_id, room_id, target_user_id).await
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
