//! Outgoing webhooks routes in a build without the `webhooks` feature:
//! answers with 404 and a notice naming the feature.
#![cfg_attr(feature = "webhooks", allow(dead_code))]

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Html;
use std::sync::Arc;

use crate::nexus::types::NexusState;
use crate::nexus::ui::{render_shell, render_sidebar, wants_fragment};

const NOTICE: &str = "<p>The outgoing webhooks panel is not enabled in this build of Nexus.</p>\
     <p>Enable the <code class=\"nexus-code\">nexus-webhooks</code> feature of \
     <code class=\"nexus-code\">rullst</code> (or the <code class=\"nexus-code\">webhooks</code> \
     feature of <code class=\"nexus-code\">rullst-nexus</code>) and register one or more \
     <code class=\"nexus-code\">WebhookOutbox</code> instances with \
     <code class=\"nexus-code\">Nexus::with_webhook_outbox</code>.</p>";

/// The notice page, as a fragment for htmx requests.
pub(crate) fn page_html(state: &NexusState, headers: &HeaderMap) -> String {
    let content = format!(
        "<div class=\"nexus-page-header\">\
         <h1 class=\"nexus-page-title\">&#128228; Outgoing webhooks not enabled</h1></div>\
         <div class=\"nexus-card\">{NOTICE}</div>"
    );
    if wants_fragment(headers) {
        content
    } else {
        render_shell(state, &render_sidebar(state, None), &content)
    }
}

/// The notice fragment for disabled retry requests.
pub(crate) fn retry_html() -> String {
    format!("<div class=\"nexus-alert-err\">{NOTICE}</div>")
}

/// `GET /webhooks` of the Nexus router when `webhooks` is disabled.
pub(crate) async fn page(
    State(state): State<Arc<NexusState>>,
    headers: HeaderMap,
) -> (StatusCode, Html<String>) {
    (StatusCode::NOT_FOUND, Html(page_html(&state, &headers)))
}

/// `POST /webhooks/{name}/retry` of the Nexus router when `webhooks` is disabled.
pub(crate) async fn retry() -> (StatusCode, Html<String>) {
    (StatusCode::NOT_FOUND, Html(retry_html()))
}
