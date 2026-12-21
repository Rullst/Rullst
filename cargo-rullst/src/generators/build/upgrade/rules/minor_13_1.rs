//! Rust rules for 13.1 changes that still build: a dropped queue worker
//! handle (`V13-WORKER-HANDLE-DROPPED`), a shutdown future that waits only
//! for Ctrl+C (`V13-SHUTDOWN-CTRL-C-ONLY`), and the names of the `rullst-ai`,
//! `rullst-mail`, `rullst-studio` and `rullst-nexus` APIs whose behaviour
//! changed without `[app] behavior`. [`super::tokens`] calls [`ident_rule`]
//! and [`string_rule`]; [`super::rust`] calls [`scan`] and then
//! [`keep_first`], which leaves the broad informational rules at the first
//! line of each file.

use super::catalog::{
    AI_GUARDRAIL_IMAGES, AI_TRUNCATED_REPLIES, LOCAL_ACCESS_ERRORS, MAIL_MOCK_CHECKS,
    SHUTDOWN_CTRL_C_ONLY, WORKER_HANDLE_DROPPED,
};
use super::{Collector, Rule};
use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use std::collections::BTreeSet;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

/// The names through which text reaches the `rullst-ai` guardrail.
const GUARDED_AI_NAMES: &[&str] = &[
    "AiClient",
    "AiGuardrails",
    "StatefulChat",
    "StreamingAiClient",
    "RagPipeline",
    "OpenAiProvider",
    "AnthropicProvider",
    "GeminiProvider",
    "OpenAiCompatibleProvider",
];

/// Rules reported once per file, at their first line: they name an API in
/// use, not a location that needs a change.
const FIRST_LINE_ONLY: &[&Rule] = &[
    &AI_GUARDRAIL_IMAGES,
    &AI_TRUNCATED_REPLIES,
    &MAIL_MOCK_CHECKS,
];

/// The rules an identifier reports.
pub(super) fn ident_rule(name: &str, text: &str) -> Vec<&'static Rule> {
    let mut rules = Vec::new();
    if GUARDED_AI_NAMES.contains(&name) {
        rules.push(&AI_GUARDRAIL_IMAGES);
    }
    if name == "OpenAiCompatibleProvider" {
        rules.push(&AI_TRUNCATED_REPLIES);
    }
    if matches!(name, "SmtpDriver" | "AwsSesDriver") {
        rules.push(&MAIL_MOCK_CHECKS);
    }
    if name == "LocalAccessRequiresDebugBuild"
        && !text.contains("LocalAccessRequiresDevelopmentEnvironment")
    {
        rules.push(&LOCAL_ACCESS_ERRORS);
    }
    rules
}

/// `AiClient::auto`, which selects the OpenAI-compatible transport for
/// Groq and a custom `OPENAI_BASE_URL`.
pub(super) fn path_rule(segments: &[String]) -> Option<&'static Rule> {
    segments
        .windows(2)
        .any(|pair| pair[0] == "AiClient" && pair[1] == "auto")
        .then_some(&AI_TRUNCATED_REPLIES)
}

/// Whether `value` is a Mail driver whose mock changed: `smtp`, `ses` or
/// `aws_ses`, quoted or not.
pub(crate) fn mock_checked_driver(value: &str) -> bool {
    let value = value.trim().trim_matches(['"', '\'']).trim();
    ["smtp", "ses", "aws_ses"]
        .iter()
        .any(|driver| value.eq_ignore_ascii_case(driver))
}

/// A string literal: the value of a `"MAIL_DRIVER", "smtp"` pair, as in
/// `set_var`.
pub(super) fn string_rule(value: &str, key: Option<&str>) -> Option<&'static Rule> {
    (key == Some("MAIL_DRIVER") && mock_checked_driver(value)).then_some(&MAIL_MOCK_CHECKS)
}

/// Keeps only the first line of each [`FIRST_LINE_ONLY`] rule.
pub(super) fn keep_first(out: &mut Collector) {
    for rule in FIRST_LINE_ONLY {
        let mut seen = false;
        out.lines.retain(|(code, _), _| {
            if *code != rule.code {
                return true;
            }
            let keep = !seen;
            seen = true;
            keep
        });
    }
}

/// The worker-handle and shutdown-signal rules of one file.
pub(super) fn scan(file: &syn::File, out: &mut Collector) {
    let mut visitor = WorkerVisitor {
        out,
        handles: BTreeSet::new(),
    };
    visitor.visit_file(file);
    let mut signals = Signals::default();
    signals.read(file.to_token_stream());
    if signals.ctrl_c && !signals.sigterm {
        for line in signals.run_with_shutdown {
            out.add(&SHUTDOWN_CTRL_C_ONLY, line);
        }
    }
}

struct WorkerVisitor<'a> {
    out: &'a mut Collector,
    /// Names the file binds to a worker handle so far.
    handles: BTreeSet<String>,
}

/// Whether `pattern` drops what it binds: `_` or a name that starts with `_`.
fn drops_binding(pattern: &syn::Pat) -> bool {
    match pattern {
        syn::Pat::Wild(_) => true,
        syn::Pat::Ident(ident) => ident.ident.to_string().starts_with('_'),
        syn::Pat::Type(typed) => drops_binding(&typed.pat),
        _ => false,
    }
}

/// Whether `expr` calls `start_workers`, as a function or a method.
fn starts_workers(expr: &syn::Expr) -> bool {
    struct Finder(bool);
    impl<'ast> Visit<'ast> for Finder {
        fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
            if let syn::Expr::Path(path) = call.func.as_ref()
                && path
                    .path
                    .segments
                    .last()
                    .is_some_and(|segment| segment.ident == "start_workers")
            {
                self.0 = true;
            }
            visit::visit_expr_call(self, call);
        }
        fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
            if call.method == "start_workers" {
                self.0 = true;
            }
            visit::visit_expr_method_call(self, call);
        }
    }
    let mut finder = Finder(false);
    finder.visit_expr(expr);
    finder.0
}

/// Whether `expr` calls `.run()` on something whose name says it is a worker
/// (`worker.run()`, `Worker::new(&queue).run()`).
fn runs_worker(expr: &syn::Expr) -> bool {
    struct Finder(bool);
    impl<'ast> Visit<'ast> for Finder {
        fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
            if call.method == "run" && call.args.is_empty() && names_worker(&call.receiver) {
                self.0 = true;
            }
            visit::visit_expr_method_call(self, call);
        }
    }
    let mut finder = Finder(false);
    finder.visit_expr(expr);
    finder.0
}

/// Whether the tokens of `node` name a worker, in any case.
fn names_worker(node: &impl ToTokens) -> bool {
    node.to_token_stream()
        .to_string()
        .to_lowercase()
        .contains("worker")
}

/// The name a `let` binds a worker handle to: the pattern is a plain name
/// and the value comes from `start_workers` or a worker's `run()`, or the
/// type says `WorkerHandle`.
fn handle_binding(local: &syn::Local) -> Option<String> {
    let typed = match &local.pat {
        syn::Pat::Type(typed) => typed.ty.to_token_stream().to_string(),
        _ => String::new(),
    };
    let from_workers = local
        .init
        .as_ref()
        .is_some_and(|init| starts_workers(&init.expr) || runs_worker(&init.expr));
    if from_workers || typed.contains("WorkerHandle") {
        bound_name(&local.pat)
    } else {
        None
    }
}

/// The name a pattern binds, when it is a plain name.
fn bound_name(pattern: &syn::Pat) -> Option<String> {
    match pattern {
        syn::Pat::Ident(ident) => Some(ident.ident.to_string()),
        syn::Pat::Type(typed) => bound_name(&typed.pat),
        _ => None,
    }
}

/// Whether `expr` is `<receiver>.shutdown().await` on a worker handle: a
/// name bound to one in this file or, failing that, a receiver whose name
/// says it is a worker.
fn awaits_worker_shutdown(expr: &syn::Expr, handles: &BTreeSet<String>) -> bool {
    let syn::Expr::Await(awaited) = expr else {
        return false;
    };
    let syn::Expr::MethodCall(call) = awaited.base.as_ref() else {
        return false;
    };
    let tracked = match call.receiver.as_ref() {
        syn::Expr::Path(path) => path
            .path
            .get_ident()
            .is_some_and(|name| handles.contains(&name.to_string())),
        _ => false,
    };
    call.method == "shutdown" && call.args.is_empty() && (tracked || names_worker(&call.receiver))
}

impl<'ast> Visit<'ast> for WorkerVisitor<'_> {
    fn visit_local(&mut self, local: &'ast syn::Local) {
        if drops_binding(&local.pat)
            && let Some(init) = &local.init
            && starts_workers(&init.expr)
        {
            self.out
                .add(&WORKER_HANDLE_DROPPED, local.pat.span().start().line);
        }
        visit::visit_local(self, local);
        // A later `let` of the same name shadows the handle.
        if let Some(name) = handle_binding(local) {
            self.handles.insert(name);
        } else if let Some(name) = bound_name(&local.pat) {
            self.handles.remove(&name);
        }
    }

    fn visit_expr_try(&mut self, expr: &'ast syn::ExprTry) {
        if awaits_worker_shutdown(&expr.expr, &self.handles) {
            self.out.add_note(
                &WORKER_HANDLE_DROPPED,
                expr.question_token.span().start().line,
                "`shutdown().await?` ends this function with the first unread worker error, a job that failed earlier included; log it instead".to_string(),
            );
        }
        visit::visit_expr_try(self, expr);
    }
}

/// What the file's tokens, macro bodies included, say about shutdown.
#[derive(Default)]
struct Signals {
    /// Lines of `run_with_shutdown(..)` calls.
    run_with_shutdown: Vec<usize>,
    /// The file waits for `ctrl_c`.
    ctrl_c: bool,
    /// The file names `shutdown_signal`, `SignalKind::terminate` or `SIGTERM`.
    sigterm: bool,
}

impl Signals {
    fn read(&mut self, stream: TokenStream) {
        let tokens: Vec<TokenTree> = stream.into_iter().collect();
        for (index, tree) in tokens.iter().enumerate() {
            match tree {
                TokenTree::Group(group) => self.read(group.stream()),
                TokenTree::Ident(ident) => match ident.to_string().as_str() {
                    "ctrl_c" => self.ctrl_c = true,
                    "shutdown_signal" | "terminate" | "SIGTERM" => self.sigterm = true,
                    "run_with_shutdown"
                        if matches!(tokens.get(index + 1), Some(TokenTree::Group(_))) =>
                    {
                        self.run_with_shutdown.push(ident.span().start().line);
                    }
                    _ => {}
                },
                _ => {}
            }
        }
    }
}
