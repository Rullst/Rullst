//! HTML rendering for the Nexus outgoing webhooks panel.
//!
//! Renders strictly minimized delivery metadata (never payloads, destination
//! URLs, or signing credentials) using same-origin CSS classes so the strict
//! production CSP stays intact without inline styles or scripts.

use std::fmt::Write;

use rullst_messaging::webhooks::{
    WebhookDeliveryRecord, WebhookDeliveryState, WebhookDeliverySummary,
};

use crate::nexus::types::NexusState;
use crate::nexus::ui::{render_shell, render_sidebar, wants_fragment};

pub(crate) enum RetryFeedback {
    Ok(String),
    Err(String),
}

/// Recent records, each with whether the outbox would accept a retry of it
/// now (dead-lettered and inside its delivery window).
pub(crate) type RetryableRecords = Vec<(WebhookDeliveryRecord, bool)>;

pub(crate) struct OutboxSnapshot {
    pub(crate) name: String,
    pub(crate) namespace: String,
    pub(crate) state: Result<(WebhookDeliverySummary, RetryableRecords), &'static str>,
}

pub(crate) fn state_badge(state: WebhookDeliveryState) -> (&'static str, &'static str) {
    match state {
        WebhookDeliveryState::Pending => ("Pending", "nexus-badge-pending"),
        WebhookDeliveryState::InFlight => ("In Flight", "nexus-badge-tokio"),
        WebhookDeliveryState::Delivered => ("Delivered", "nexus-badge-verified"),
        WebhookDeliveryState::DeadLettered => ("Dead Letter", "nexus-badge-dead"),
        WebhookDeliveryState::Cancelled => ("Cancelled", "nexus-badge-cancelled"),
        _ => ("Unknown", "nexus-badge-unsigned"),
    }
}

pub(crate) fn render_webhooks_page(
    state: &NexusState,
    headers: &axum::http::HeaderMap,
    snapshots: &[OutboxSnapshot],
    csrf_token: Option<&str>,
    feedback: Option<&RetryFeedback>,
) -> String {
    let content = render_webhooks_content(snapshots, csrf_token, feedback);
    if wants_fragment(headers) {
        content
    } else {
        render_shell(state, &render_sidebar(state, Some("webhooks")), &content)
    }
}

pub(crate) fn render_webhooks_content(
    snapshots: &[OutboxSnapshot],
    csrf_token: Option<&str>,
    feedback: Option<&RetryFeedback>,
) -> String {
    let mut out = String::with_capacity(2048);
    let count = snapshots.len();
    let badge_label = if count == 1 {
        "1 Outbox".to_string()
    } else {
        format!("{count} Outboxes")
    };

    let _ = write!(
        out,
        "<div class=\"nexus-stack\">\
         <div class=\"nexus-panel-header\">\
           <div>\
             <h1 class=\"nexus-panel-title\">&#128228; Outgoing Webhooks</h1>\
             <p class=\"nexus-panel-lead\">\
               Live delivery status and one-click dead-letter retry for \
               rullst-messaging webhook outboxes (metadata only; payloads and secrets are never shown).\
             </p>\
           </div>\
           <span class=\"nexus-badge nexus-badge-live\">{badge_label}</span>\
         </div>"
    );

    if let Some(banner) = feedback {
        match banner {
            RetryFeedback::Ok(message) => {
                let escaped = rullst_core::html::escape_str(message);
                let _ = write!(
                    out,
                    "<div class=\"nexus-alert-ok\" role=\"status\">{escaped}</div>"
                );
            }
            RetryFeedback::Err(message) => {
                let escaped = rullst_core::html::escape_str(message);
                let _ = write!(
                    out,
                    "<div class=\"nexus-alert-err\" role=\"alert\">{escaped}</div>"
                );
            }
        }
    }

    if snapshots.is_empty() {
        out.push_str(
            "<div class=\"nexus-box\">\
               <h2 class=\"nexus-box-title\">No outgoing webhook outboxes attached</h2>\
               <p class=\"nexus-muted\">Register one or more <code class=\"nexus-code\">WebhookOutbox</code> \
               instances on your Nexus builder with <code class=\"nexus-code\">.with_webhook_outbox(\"billing\", outbox)</code> \
               to monitor delivery status and retry dead-lettered events here.</p>\
             </div>",
        );
    } else {
        for snapshot in snapshots {
            render_outbox_card(&mut out, snapshot, csrf_token);
        }
    }

    out.push_str("</div>");
    out
}

fn render_outbox_card(out: &mut String, snapshot: &OutboxSnapshot, csrf_token: Option<&str>) {
    let escaped_name = rullst_core::html::escape_str(&snapshot.name);
    let escaped_ns = rullst_core::html::escape_str(&snapshot.namespace);
    let encoded_name = urlencoding::encode(&snapshot.name);

    let _ = write!(
        out,
        "<section class=\"nexus-box\">\
           <div class=\"nexus-panel-header\">\
             <div>\
               <h2 class=\"nexus-box-title\">{escaped_name}</h2>\
               <p class=\"nexus-panel-lead\">Namespace: <strong>{escaped_ns}</strong></p>\
             </div>\
           </div>"
    );

    match &snapshot.state {
        Err(reason) => {
            let escaped = rullst_core::html::escape_str(reason);
            let _ = write!(
                out,
                "<div class=\"nexus-alert-err\" role=\"alert\">{escaped}</div>"
            );
        }
        Ok((summary, records)) => {
            render_summary_metrics(out, summary);
            render_deliveries_table(out, &encoded_name, records, csrf_token);
        }
    }

    out.push_str("</section>");
}

fn render_summary_metrics(out: &mut String, summary: &WebhookDeliverySummary) {
    let _ = write!(
        out,
        "<div class=\"nexus-metric-grid\">\
           <div class=\"nexus-metric\">\
             <div class=\"nexus-metric-label\">Pending</div>\
             <div class=\"nexus-metric-value nexus-tone-amber\">{}</div>\
             <div class=\"nexus-metric-hint\">Queued for dispatch</div>\
           </div>\
           <div class=\"nexus-metric\">\
             <div class=\"nexus-metric-label\">In Flight</div>\
             <div class=\"nexus-metric-value nexus-tone-cyan\">{}</div>\
             <div class=\"nexus-metric-hint\">Leased by a worker</div>\
           </div>\
           <div class=\"nexus-metric\">\
             <div class=\"nexus-metric-label\">Delivered</div>\
             <div class=\"nexus-metric-value nexus-tone-emerald\">{}</div>\
             <div class=\"nexus-metric-hint\">Acknowledged by receiver</div>\
           </div>\
           <div class=\"nexus-metric\">\
             <div class=\"nexus-metric-label\">Dead Letters</div>\
             <div class=\"nexus-metric-value nexus-tone-rose\">{}</div>\
             <div class=\"nexus-metric-hint\">Retry within the delivery window</div>\
           </div>\
           <div class=\"nexus-metric\">\
             <div class=\"nexus-metric-label\">Cancelled</div>\
             <div class=\"nexus-metric-value nexus-tone-slate\">{}</div>\
             <div class=\"nexus-metric-hint\">Permanently fenced</div>\
           </div>\
         </div>",
        summary.pending(),
        summary.in_flight(),
        summary.delivered(),
        summary.dead_lettered(),
        summary.cancelled(),
    );
}

fn render_deliveries_table(
    out: &mut String,
    encoded_outbox_name: &str,
    records: &[(WebhookDeliveryRecord, bool)],
    csrf_token: Option<&str>,
) {
    if records.is_empty() {
        out.push_str(
            "<div class=\"nexus-feed-empty\">No webhook deliveries recorded in this outbox yet.</div>",
        );
        return;
    }

    let token_input = csrf_token
        .map(|token| {
            format!(
                "<input type=\"hidden\" name=\"_token\" value=\"{}\" />",
                rullst_core::html::escape_str(token)
            )
        })
        .unwrap_or_default();

    out.push_str(
        "<div class=\"nexus-table-wrap\">\
         <table class=\"nexus-table\">\
           <thead>\
             <tr>\
               <th>Delivery ID</th>\
               <th>Event</th>\
               <th>Status</th>\
               <th>Attempts</th>\
               <th>Failure</th>\
               <th>Action</th>\
             </tr>\
           </thead>\
           <tbody>",
    );

    for (record, retryable) in records {
        let escaped_id = rullst_core::html::escape_str(record.delivery_id());
        let escaped_kind = rullst_core::html::escape_str(record.event_kind());
        let (label, badge_class) = state_badge(record.state());
        let failure = record
            .failure_code()
            .map(rullst_core::html::escape_str)
            .unwrap_or(std::borrow::Cow::Borrowed("—"));

        let _ = write!(
            out,
            "<tr>\
               <td><code>{escaped_id}</code></td>\
               <td>{escaped_kind}</td>\
               <td><span class=\"nexus-badge {badge_class}\">{label}</span></td>\
               <td>{}</td>\
               <td>{failure}</td>\
               <td>",
            record.attempts(),
        );

        if *retryable {
            let _ = write!(
                out,
                "<form method=\"post\" action=\"/nexus/webhooks/{encoded_outbox_name}/retry\" \
                   hx-post=\"/nexus/webhooks/{encoded_outbox_name}/retry\" \
                   hx-target=\"#nexus-content\" class=\"nexus-inline-form\">\
                   {token_input}\
                   <input type=\"hidden\" name=\"delivery_id\" value=\"{escaped_id}\" />\
                   <button type=\"submit\" class=\"nexus-btn nexus-btn-primary nexus-btn-sm\">Retry</button>\
                 </form>"
            );
        } else {
            out.push_str("<span class=\"nexus-muted\">—</span>");
        }

        out.push_str("</td></tr>");
    }

    out.push_str("</tbody></table></div>");
}
