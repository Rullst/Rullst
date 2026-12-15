//! `html!` values that 13.1.0 deprecates: a `{…}` value inside a `<script>`
//! or `<style>` body that is not `RawHtml` or `Markup`, and a dynamic
//! `srcdoc` value that is not `Markup`. The macro raises a `deprecated`
//! warning at the expression, which a `-D warnings` build turns into an
//! error; the 13.0 SaaS starter, `make:mfa` and `make:controller` wrote
//! `<style nonce={…}>{STYLES}</style>`. The rule reads the token stream of
//! every `html!` invocation, so it cannot know a value's type: a value that
//! already is a `Markup` is marked reviewed.

use super::Collector;
use super::catalog::HTML_RAW_TEXT_INTERPOLATION;
use proc_macro2::{Delimiter, Group, TokenStream, TokenTree};
use quote::ToTokens;
use syn::Expr;
use syn::visit::Visit;

/// Scans the `html!` invocations of one parsed file.
pub(super) fn scan(file: &syn::File, out: &mut Collector) {
    HtmlInvocations { out }.visit_file(file);
}

struct HtmlInvocations<'a> {
    out: &'a mut Collector,
}

impl<'ast> Visit<'ast> for HtmlInvocations<'_> {
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if mac
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "html")
        {
            walk(mac.tokens.clone(), false, self.out);
        }
    }
}

fn is_raw_text_element(tree: Option<&TokenTree>) -> bool {
    matches!(tree, Some(TokenTree::Ident(name))
        if ["script", "style"].iter().any(|tag| name.to_string().eq_ignore_ascii_case(tag)))
}

fn is_punct(tree: Option<&TokenTree>, ch: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == ch)
}

fn brace(tree: Option<&TokenTree>) -> Option<&Group> {
    match tree {
        Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => Some(group),
        _ => None,
    }
}

/// Walks `tokens` of an `html!` body; `raw` is true inside a `<script>` or
/// `<style>` body, where every `{…}` value is checked and the bodies of
/// `@if`, `@else`, `@for` and `@match` stay inside the element.
fn walk(tokens: TokenStream, raw: bool, out: &mut Collector) {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    let mut raw = raw;
    // After `@if`, `@else`, `@for` (false) or `@match` (true) in a body.
    let mut control: Option<bool> = None;
    let mut index = 0;
    while let Some(tree) = trees.get(index) {
        match tree {
            TokenTree::Punct(punct) if punct.as_char() == '<' => {
                if is_raw_text_element(trees.get(index + 1)) {
                    // The start tag ends at the next `>`; `/>` has no body.
                    let end = (index + 2..trees.len())
                        .find(|at| is_punct(trees.get(*at), '>'))
                        .unwrap_or(trees.len());
                    raw = !is_punct(trees.get(end.saturating_sub(1)), '/');
                    index = end;
                } else if is_punct(trees.get(index + 1), '/')
                    && is_raw_text_element(trees.get(index + 2))
                {
                    raw = false;
                    index += 2;
                }
            }
            TokenTree::Punct(punct) if raw && punct.as_char() == '@' => {
                if let Some(TokenTree::Ident(keyword)) = trees.get(index + 1)
                    && ["if", "else", "for", "match"]
                        .iter()
                        .any(|name| keyword == name)
                {
                    control = Some(keyword == "match");
                }
            }
            TokenTree::Ident(name) if name.to_string().eq_ignore_ascii_case("srcdoc") => {
                let optional = usize::from(is_punct(trees.get(index + 1), '?'));
                let assigned = is_punct(trees.get(index + 1 + optional), '=');
                let binding = index
                    .checked_sub(1)
                    .and_then(|before| trees.get(before))
                    .is_some_and(|before| matches!(before, TokenTree::Ident(word) if word == "let" || word == "mut"));
                if let Some(group) = brace(trees.get(index + 2 + optional))
                    && assigned
                    && !binding
                {
                    srcdoc_value(group, out);
                }
            }
            TokenTree::Group(group) if raw && group.delimiter() == Delimiter::Brace => {
                match control.take() {
                    Some(true) => match_arms(group.stream(), out),
                    Some(false) => walk(group.stream(), true, out),
                    None => {
                        raw_text_value(group, out);
                        walk(group.stream(), false, out);
                    }
                }
            }
            TokenTree::Group(group) => walk(group.stream(), false, out),
            TokenTree::Punct(_) | TokenTree::Ident(_) | TokenTree::Literal(_) => {}
        }
        index += 1;
    }
}

/// The arms of an `@match` inside a raw-text body: each `{…}` after `=>` is
/// a body of nodes.
fn match_arms(tokens: TokenStream, out: &mut Collector) {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    for (index, tree) in trees.iter().enumerate() {
        let after_arrow = index >= 2
            && is_punct(trees.get(index - 1), '>')
            && is_punct(trees.get(index - 2), '=');
        if let Some(group) = brace(Some(tree))
            && after_arrow
        {
            walk(group.stream(), true, out);
        }
    }
}

fn line(group: &Group) -> usize {
    group.span_open().start().line
}

/// The path of a call's function, by segment.
fn call_path(expr: &Expr) -> Vec<String> {
    match expr {
        Expr::Call(call) => match &*call.func {
            Expr::Path(path) => path
                .path
                .segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect(),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// Builds a `Markup`: `html!` or `Markup::from_trusted(..)`, possibly
/// borrowed or parenthesized.
fn builds_markup(expr: &Expr) -> bool {
    match expr {
        Expr::Macro(mac) => mac
            .mac
            .path
            .segments
            .last()
            .is_some_and(|segment| segment.ident == "html"),
        Expr::Reference(reference) => builds_markup(&reference.expr),
        Expr::Paren(paren) => builds_markup(&paren.expr),
        _ => {
            matches!(call_path(expr).as_slice(), [.., markup, trusted] if markup == "Markup" && trusted == "from_trusted")
        }
    }
}

/// Builds a `RawHtml`: `RawHtml(..)` or `RawHtml::new(..)`.
fn builds_raw_html(expr: &Expr) -> bool {
    match expr {
        Expr::Reference(reference) => builds_raw_html(&reference.expr),
        Expr::Paren(paren) => builds_raw_html(&paren.expr),
        _ => matches!(call_path(expr).as_slice(), [.., raw] | [.., raw, _] if raw == "RawHtml"),
    }
}

/// A `{…}` value inside a `<script>` or `<style>` body.
fn raw_text_value(group: &Group, out: &mut Collector) {
    let Ok(expr) = syn::parse2::<Expr>(group.stream()) else {
        out.add(&HTML_RAW_TEXT_INTERPOLATION, line(group));
        return;
    };
    if builds_markup(&expr) || builds_raw_html(&expr) {
        return;
    }
    match &expr {
        Expr::Path(path) => {
            let path = path.to_token_stream().to_string().replace(' ', "");
            out.add_note(
                &HTML_RAW_TEXT_INTERPOLATION,
                line(group),
                format!(
                    "write `{{rullst::html::Markup::from_trusted({path})}}` if `{path}` is the application's own text"
                ),
            );
        }
        _ => out.add(&HTML_RAW_TEXT_INTERPOLATION, line(group)),
    }
}

/// A dynamic `srcdoc={…}` or `srcdoc?={…}` value.
fn srcdoc_value(group: &Group, out: &mut Collector) {
    let markup = syn::parse2::<Expr>(group.stream()).is_ok_and(|expr| builds_markup(&expr));
    if !markup {
        out.add(&HTML_RAW_TEXT_INTERPOLATION, line(group));
    }
}
