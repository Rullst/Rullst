//! The statements of an `html!` expansion. Every node writes into one
//! `String`: text known at compile time is joined into one `push_str` per
//! run, and interpolated values are escaped (numbers formatted) into the same
//! buffer, so a page allocates its buffer once instead of a `String` per
//! element and per value.
//!
//! `continue` and `break` inside an `@for` body leave the expansion's loop in
//! the middle of a node. Each node used to build its own `String`, so the
//! node they cut short wrote nothing; a top-level body node that mentions
//! either keyword still writes into a buffer of its own, which is appended
//! only when the node completes. So does a body node with a macro call
//! (`skip!()`), whose expansion may hold either keyword without spelling it
//! in the template: such a node costs one `String` allocation and one copy
//! of its bytes per iteration, as every node did before the single buffer.

use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{ToTokens, quote};
use syn::{Expr, Ident};

use super::HtmlNode;

/// Collects the statements that write into one buffer.
pub(super) struct Writer {
    buffer: Ident,
    /// How many node buffers enclose this one (see [`write_loop_body`]).
    depth: usize,
    statements: TokenStream,
    text: String,
}

impl Writer {
    pub(super) fn new(buffer: Ident, depth: usize) -> Self {
        Self {
            buffer,
            depth,
            statements: TokenStream::new(),
            text: String::new(),
        }
    }

    /// A writer for a block body (`@if`, `@for` or `@match`) that writes
    /// into the same buffer.
    pub(super) fn body(&self) -> Self {
        Self::new(self.buffer.clone(), self.depth)
    }

    pub(super) fn buffer(&self) -> &Ident {
        &self.buffer
    }

    /// Appends text known at compile time.
    pub(super) fn text(&mut self, text: &str) {
        self.text.push_str(text);
    }

    /// Appends statements, after the text written before them.
    pub(super) fn code(&mut self, tokens: TokenStream) {
        self.flush();
        self.statements.extend(tokens);
    }

    fn flush(&mut self) {
        if !self.text.is_empty() {
            let text = std::mem::take(&mut self.text);
            let buffer = &self.buffer;
            self.statements.extend(quote! { #buffer.push_str(#text); });
        }
    }

    pub(super) fn finish(mut self) -> TokenStream {
        self.flush();
        self.statements
    }
}

/// Local items the expansion needs once, whichever elements use them.
#[derive(Default)]
pub(super) struct Helpers {
    pub(super) url_guard: bool,
    pub(super) animated_url_guard: bool,
    pub(super) htmx_json_guard: bool,
    pub(super) option_probe: bool,
    pub(super) srcdoc_probe: bool,
    pub(super) raw_element_probe: bool,
}

impl Helpers {
    pub(super) fn to_tokens(&self) -> TokenStream {
        let mut tokens = TokenStream::new();
        if self.url_guard {
            tokens.extend(super::attributes::url_guard_tokens());
        }
        if self.animated_url_guard {
            tokens.extend(super::guards::animated_url_guard_tokens());
        }
        if self.htmx_json_guard {
            tokens.extend(super::guards::htmx_json_guard_tokens());
        }
        if self.option_probe {
            tokens.extend(super::attributes::option_value_probe_tokens());
        }
        if self.srcdoc_probe {
            tokens.extend(super::guards::srcdoc_probe_tokens());
        }
        if self.raw_element_probe {
            tokens.extend(super::guards::raw_element_probe_tokens());
        }
        tokens
    }
}

/// Writes `{expr}`: the value escaped as text, straight into the buffer.
pub(super) fn escaped_text(buffer: &Ident, expr: &Expr) -> TokenStream {
    quote! { rullst::html::push_escaped(&mut #buffer, &(#expr)); }
}

/// Writes `value` (a reference) escaped as text, straight into the buffer.
pub(super) fn escaped_text_ref(buffer: &Ident, value: &Ident) -> TokenStream {
    quote! { rullst::html::push_escaped(&mut #buffer, #value); }
}

/// Writes `value` (a reference) escaped for a double-quoted attribute.
pub(super) fn escaped_attribute(buffer: &Ident, value: &Ident) -> TokenStream {
    quote! { rullst::html::push_escaped_attr(&mut #buffer, #value); }
}

/// Writes the nodes of an `@for` body. A node that mentions `continue` or
/// `break`, or calls a macro, writes into a buffer of its own, appended when
/// it completes.
pub(super) fn write_loop_body(
    body: &[HtmlNode],
    out: &mut Writer,
    helpers: &mut Helpers,
    in_raw_text: bool,
) {
    for node in body {
        if !node.mentions_loop_exit() {
            node.write(out, helpers, in_raw_text);
            continue;
        }
        let depth = out.depth + 1;
        let own = Ident::new(&format!("s{depth}"), Span::mixed_site());
        let mut inner = Writer::new(own.clone(), depth);
        node.write(&mut inner, helpers, in_raw_text);
        let statements = inner.finish();
        let capacity = node.static_size();
        let buffer = out.buffer().clone();
        out.code(quote! {
            {
                let mut #own = String::with_capacity(#capacity);
                #statements
                #buffer.push_str(&#own);
            }
        });
    }
}

/// Whether `expr` contains the keyword `continue` or `break`, or a macro call
/// whose expansion may contain one, anywhere, even where it leaves a loop of
/// its own.
pub(super) fn expr_mentions_loop_exit(expr: &Expr) -> bool {
    mentions_loop_exit(expr.to_token_stream())
}

/// Keywords that a prefix `!` can follow (`if !(ready)`): not macro calls.
const KEYWORDS_BEFORE_NOT: [&str; 11] = [
    "if", "while", "match", "return", "in", "yield", "become", "else", "let", "as", "mut",
];

fn mentions_loop_exit(tokens: TokenStream) -> bool {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    tokens.iter().enumerate().any(|(index, token)| match token {
        TokenTree::Ident(ident) => {
            ident == "continue"
                || ident == "break"
                || (is_macro_call(tokens.get(index + 1..).unwrap_or_default())
                    && !KEYWORDS_BEFORE_NOT.iter().any(|keyword| ident == keyword))
        }
        TokenTree::Group(group) => mentions_loop_exit(group.stream()),
        TokenTree::Punct(_) | TokenTree::Literal(_) => false,
    })
}

/// Whether the tokens after an identifier are a macro call's `!` and
/// delimited input (`!(..)`, `![..]`, `!{..}`). In `a != b` a `=` follows
/// the `!`.
fn is_macro_call(rest: &[TokenTree]) -> bool {
    matches!(
        rest,
        [TokenTree::Punct(bang), TokenTree::Group(_), ..] if bang.as_char() == '!'
    )
}

#[cfg(test)]
#[path = "html_write_tests.rs"]
mod tests;
