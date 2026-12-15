//! HTML views for Studio's read-only SQL assistant (`/studio/sql`).
//!
//! Renders strictly escaped HTML with Studio's compiled utility classes (no
//! inline styles or inline scripts).

use rullst_core::html::escape_str;
use std::fmt::Write;

use super::guard::{MAX_NL_PROMPT_BYTES, MAX_NL_SQL_BYTES, MAX_NL_SQL_ROWS};

pub(crate) struct DraftPreview {
    pub(crate) sql: String,
    pub(crate) approval_token: String,
    pub(crate) source_label: &'static str,
}

pub(crate) struct QueryResults {
    pub(crate) sql: String,
    pub(crate) columns: Vec<String>,
    pub(crate) rows: Vec<Vec<String>>,
    pub(crate) truncated: bool,
}

pub(crate) struct SqlPageModel<'a> {
    pub(crate) ai_connected: bool,
    pub(crate) prompt_value: &'a str,
    pub(crate) sql_value: &'a str,
    pub(crate) draft: Option<&'a DraftPreview>,
    pub(crate) results: Option<&'a QueryResults>,
    pub(crate) error: Option<&'a str>,
}

pub(crate) fn render_sql_page(model: &SqlPageModel<'_>) -> String {
    let mut out = String::with_capacity(4096);
    let badge = if model.ai_connected {
        "<span class=\"px-2.5 py-1 rounded-full text-xs font-bold bg-emerald-500/10 text-emerald-400 border border-emerald-500/30\">AI Client Connected</span>"
    } else {
        "<span class=\"px-2.5 py-1 rounded-full text-xs font-bold bg-slate-800 text-slate-300 border border-slate-700\">Manual Read-Only Mode</span>"
    };

    let _ = write!(
        out,
        "<div class=\"p-6 sm:p-8 space-y-6 max-w-6xl mx-auto w-full\">\
           <header class=\"flex flex-wrap items-start justify-between gap-4\">\
             <div>\
               <h1 class=\"text-3xl font-extrabold text-white tracking-tight\">Read-Only SQL Assistant</h1>\
               <p class=\"text-sm text-slate-400 mt-1\">\
                 Draft SQL from natural language or review a read-only SELECT statement. \
                 Every query is screened, shown for inspection, and requires explicit approval \
                 before it runs read-only in a rolled-back transaction (at most {MAX_NL_SQL_ROWS} rows shown, 5-second wait).\
               </p>\
             </div>\
             {badge}\
           </header>"
    );

    if let Some(error) = model.error {
        let escaped = escape_str(error);
        let _ = write!(
            out,
            "<div role=\"alert\" class=\"p-4 rounded-xl border border-rose-800/60 bg-rose-950/40 text-sm text-rose-200\">\
               <p class=\"font-bold text-rose-300\">Query Refused</p>\
               <p class=\"mt-1 font-mono text-xs\">{escaped}</p>\
             </div>"
        );
    }

    render_ai_section(&mut out, model.ai_connected, model.prompt_value);
    render_manual_section(&mut out, model.sql_value);

    if let Some(draft) = model.draft {
        render_approval_card(&mut out, draft);
    }
    if let Some(results) = model.results {
        render_results_card(&mut out, results);
    }

    out.push_str("</div>");
    out
}

pub(crate) fn render_unavailable_page(reason: &str) -> String {
    let escaped = escape_str(reason);
    format!(
        "<div class=\"p-8 font-mono space-y-4 max-w-3xl mx-auto\">\
           <h1 class=\"text-3xl font-extrabold text-white\">Read-Only SQL Assistant</h1>\
           <div class=\"p-5 rounded-xl border border-amber-800/50 bg-amber-950/20\">\
             <p class=\"text-sm font-bold text-amber-400\">Unavailable</p>\
             <p class=\"text-xs text-slate-300 mt-2\">{escaped}</p>\
           </div>\
         </div>"
    )
}

fn render_ai_section(out: &mut String, ai_connected: bool, prompt_value: &str) {
    if ai_connected {
        let escaped_prompt = escape_str(prompt_value);
        let _ = write!(
            out,
            "<section class=\"p-5 rounded-2xl border border-slate-800 bg-slate-900/60 space-y-3\">\
               <h2 class=\"text-base font-bold text-white\">1. Draft from Natural Language</h2>\
               <p class=\"text-xs text-slate-400\">\
                 Studio sends your question together with the bounded table/column schema (never row data) \
                 to the configured AiClient and validates the drafted SELECT before showing an approval button.\
               </p>\
               <form method=\"post\" action=\"/studio/sql/draft\" class=\"space-y-3\">\
                 <label for=\"nl-prompt\" class=\"block text-xs font-semibold text-slate-300\">Question</label>\
                 <textarea id=\"nl-prompt\" name=\"prompt\" rows=\"3\" maxlength=\"{MAX_NL_PROMPT_BYTES}\" \
                   placeholder=\"Show the 20 most recently created users with their email and role\" \
                   class=\"w-full rounded-xl bg-slate-950 border border-slate-700 px-3 py-2 text-sm text-slate-100 font-mono\">{escaped_prompt}</textarea>\
                 <button type=\"submit\" class=\"px-4 py-2 rounded-lg bg-sky-600 hover:bg-sky-500 text-white text-xs font-bold transition\">\
                   Draft Read-Only SQL\
                 </button>\
               </form>\
             </section>"
        );
    } else {
        out.push_str(
            "<section class=\"p-5 rounded-2xl border border-amber-800/40 bg-amber-950/20 space-y-2\">\
               <h2 class=\"text-base font-bold text-amber-300\">Natural-Language Drafting Not Connected</h2>\
               <p class=\"text-xs text-slate-300\">\
                 Enable the <code class=\"px-1.5 py-0.5 rounded bg-slate-900 text-sky-300\">studio-ai</code> \
                 facade feature (or <code class=\"px-1.5 py-0.5 rounded bg-slate-900 text-sky-300\">rullst-studio/ai</code>) \
                 and supply an <code class=\"px-1.5 py-0.5 rounded bg-slate-900 text-sky-300\">AiClient</code> \
                 with <code class=\"px-1.5 py-0.5 rounded bg-slate-900 text-sky-300\">Studio::new().with_ai_client(client)</code> \
                 to draft SQL from natural language. Manual read-only SQL review remains available below.\
               </p>\
             </section>",
        );
    }
}

fn render_manual_section(out: &mut String, sql_value: &str) {
    let escaped_sql = escape_str(sql_value);
    let _ = write!(
        out,
        "<section class=\"p-5 rounded-2xl border border-slate-800 bg-slate-900/60 space-y-3\">\
           <h2 class=\"text-base font-bold text-white\">Validate &amp; Preview Read-Only SQL</h2>\
           <form method=\"post\" action=\"/studio/sql/draft\" class=\"space-y-3\">\
             <label for=\"manual-sql\" class=\"block text-xs font-semibold text-slate-300\">SELECT Query</label>\
             <textarea id=\"manual-sql\" name=\"sql\" rows=\"3\" maxlength=\"{MAX_NL_SQL_BYTES}\" \
               placeholder=\"SELECT id, email FROM users ORDER BY id DESC LIMIT 20\" \
               class=\"w-full rounded-xl bg-slate-950 border border-slate-700 px-3 py-2 text-sm text-slate-100 font-mono\">{escaped_sql}</textarea>\
             <button type=\"submit\" class=\"px-4 py-2 rounded-lg bg-slate-800 hover:bg-slate-700 border border-slate-700 text-slate-100 text-xs font-bold transition\">\
               Validate &amp; Prepare Approval\
             </button>\
           </form>\
         </section>"
    );
}

fn render_approval_card(out: &mut String, draft: &DraftPreview) {
    let escaped_sql = escape_str(&draft.sql);
    let escaped_token = escape_str(&draft.approval_token);
    let escaped_source = escape_str(draft.source_label);
    let _ = write!(
        out,
        "<section class=\"p-5 rounded-2xl border border-emerald-700/50 bg-emerald-950/20 space-y-4\">\
           <div class=\"flex flex-wrap items-center justify-between gap-2\">\
             <h2 class=\"text-base font-bold text-emerald-300\">Review &amp; Explicit Approval Required</h2>\
             <span class=\"text-xs font-mono text-emerald-400\">{escaped_source}</span>\
           </div>\
           <p class=\"text-xs text-slate-300\">\
             This statement passed Studio's word scan, which does not parse SQL and does not vet functions. \
             Read the exact SQL below before approving it: the database role decides what a SELECT may call.\
           </p>\
           <pre class=\"p-4 rounded-xl bg-slate-950 border border-slate-800 text-xs text-sky-300 font-mono overflow-x-auto whitespace-pre-wrap\">{escaped_sql}</pre>\
           <form method=\"post\" action=\"/studio/sql/execute\" class=\"flex flex-wrap items-center gap-3\">\
             <input type=\"hidden\" name=\"sql\" value=\"{escaped_sql}\" />\
             <input type=\"hidden\" name=\"approval_token\" value=\"{escaped_token}\" />\
             <button type=\"submit\" class=\"px-4 py-2 rounded-lg bg-emerald-600 hover:bg-emerald-500 text-white text-xs font-bold transition\">\
               Approve &amp; Execute Read-Only Query\
             </button>\
             <span class=\"text-xs text-slate-400\">Runs read-only in a rolled-back transaction, on a connection that is closed afterwards (at most {MAX_NL_SQL_ROWS} rows shown, 5-second wait).</span>\
           </form>\
         </section>"
    );
}

fn render_results_card(out: &mut String, results: &QueryResults) {
    let escaped_sql = escape_str(&results.sql);
    let row_count = results.rows.len();
    let truncation = if results.truncated {
        format!("Showing the first {MAX_NL_SQL_ROWS} rows (additional rows were truncated).")
    } else {
        format!("Returned {row_count} row(s).")
    };

    let _ = write!(
        out,
        "<section class=\"p-5 rounded-2xl border border-slate-800 bg-slate-900/60 space-y-4\">\
           <div class=\"flex flex-wrap items-center justify-between gap-2\">\
             <h2 class=\"text-base font-bold text-white\">Query Results</h2>\
             <span class=\"text-xs font-mono text-slate-400\">{truncation}</span>\
           </div>\
           <pre class=\"p-3 rounded-xl bg-slate-950 border border-slate-800 text-xs text-slate-300 font-mono overflow-x-auto whitespace-pre-wrap\">{escaped_sql}</pre>"
    );

    if results.rows.is_empty() {
        out.push_str(
            "<div class=\"p-6 rounded-xl border border-slate-800 bg-slate-950/50 text-center text-xs text-slate-400\">\
               Query executed cleanly and returned 0 rows.\
             </div>",
        );
    } else {
        out.push_str(
            "<div class=\"overflow-x-auto rounded-xl border border-slate-800\">\
               <table class=\"w-full text-left font-mono text-xs\">\
                 <thead class=\"bg-slate-950 text-slate-400 uppercase border-b border-slate-800\"><tr>",
        );
        for column in &results.columns {
            let escaped = escape_str(column);
            let _ = write!(out, "<th scope=\"col\" class=\"px-4 py-3\">{escaped}</th>");
        }
        out.push_str("</tr></thead><tbody>");
        for row in &results.rows {
            out.push_str("<tr class=\"border-b border-slate-800/50 hover:bg-slate-900/40\">");
            for cell in row {
                let escaped = escape_str(cell);
                let _ = write!(
                    out,
                    "<td class=\"px-4 py-2.5 text-slate-200 whitespace-nowrap\">{escaped}</td>"
                );
            }
            out.push_str("</tr>");
        }
        out.push_str("</tbody></table></div>");
    }

    out.push_str("</section>");
}
