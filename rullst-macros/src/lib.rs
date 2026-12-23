//! Procedural macros of the Rullst framework: `html!`, `#[require_role]`,
//! `#[derive(Billable)]`, the catalog macro behind `rullst::i18n::catalog!`,
//! and the `#[memoize]` attribute.
//!
//! **Maturity: Core**
//! ([tiers](https://rullst.github.io/Rullst/book/maturity.html)). `#[memoize]`
//! caches in process memory only; the README lists its bounds and limits.
//!
//! Use these macros through the `rullst` facade rather than this crate: the
//! expansions call `rullst::…` paths, `#[require_role]` needs the facade's
//! `auth` feature and `#[derive(Billable)]` its `capital` feature. This crate
//! has no Cargo features of its own. The
//! [README](https://github.com/Rullst/Rullst/blob/main/rullst-macros/README.md)
//! lists the contract and the limits of each macro.
//!
//! # Reporting problems
//!
//! If this crate does not behave as documented, open an issue at
//! <https://github.com/Rullst/Rullst/issues/new/choose> with the Rullst version,
//! enabled features, platform and a minimal reproduction, without secrets or
//! private data. Report security vulnerabilities privately as described in
//! [`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md),
//! never in a public issue.
extern crate proc_macro;

use memoize::expand_memoize;
use proc_macro::TokenStream;
use syn::parse_macro_input;

#[cfg(test)]
mod billable_tests;
mod html_parser;
mod i18n;
mod memoize;
#[cfg(test)]
mod memoize_tests;
#[cfg(test)]
mod require_role_tests;

/// A macro for writing HTML inline in Rust.
/// It compiles to code that writes the page into one `String` (text known at
/// compile time is joined into one write per run), and automatically escapes
/// dynamic variables to prevent XSS.
///
/// The result is a `rullst::html::Markup`: escaped HTML that a handler can
/// return directly (`text/html; charset=utf-8`) and that another `html!`
/// inserts as it is.
///
/// Dynamic URL attributes (`href`, `src`, `action`, …) render `#` for script or
/// non-media `data:` URLs; dynamic `on*`/`hx-on*` values and Alpine.js
/// directives (`x-*`, `@*`, `:*`) do not compile.
///
/// # Example
///
/// This block is ignored only in the standalone proc-macro crate because the
/// expansion deliberately calls the `rullst::html` runtime and adding that
/// facade here would create a circular development dependency. The same dynamic
/// expansion is compiled and asserted in `rullst/tests/html_snapshot_tests.rs`.
///
/// ```rust,ignore
/// use rullst_macros::html;
///
/// let name = "Mundo";
/// let page = html! {
///     <div class="container">
///         <h1>"Olá, " {name} "!"</h1>
///     </div>
/// };
/// assert!(page.contains("Olá, Mundo!"));
/// ```
///
/// Element names may be Rust keywords, such as SVG's `<use href="#icon" />`.
/// A document may start with `<!DOCTYPE html>`, which is emitted as written.
///
/// # Text
///
/// Since 13.0.0-alpha.5 text can be written without quotes:
/// `<p>Welcome back, {name}!</p>`. Rust passes the macro tokens, so the text
/// is rebuilt from where they were written:
///
/// - words, numbers and punctuation written together stay together, and any
///   whitespace between them (a line break or a comment too) becomes one
///   space;
/// - between text and an element, `{…}` or `@` block next to it, whitespace
///   becomes one space and none stays none;
/// - whitespace at the start and end of an element's content, of an `@` block
///   body and of the whole input is dropped;
/// - `(…)` and `[…]` are text and may contain `{…}` and elements:
///   `Inbox ({count})`.
///
/// Write the text as a string literal (`<p>"it's 100%"</p>`), which keeps
/// every character and space, when it contains `<`, `>`, `{`, `}` or `@`
/// (`html!` syntax), quotes or apostrophes (`it's` is reserved Rust syntax),
/// `//` or `/*` (comments, as in a URL), `#` right after a word (`C#`),
/// characters that are not Rust tokens (emoji, `€`, `—`), or needs exact
/// whitespace (`<pre>`, `<textarea>`). `>`, character literals, a URL cut by
/// `//`, a `///` doc comment, `if cond { <tag> }` without `@` and a string
/// literal written directly before a word (`"quoted"text`, a Rust literal
/// suffix) are compile errors that say so. Text, quoted or not, is author-owned source written as
/// it is: `&amp;` stays a character reference. Whitespace between two nodes
/// that are not unquoted text is ignored, as before. When the tokens carry no
/// source positions (an `html!` that another macro generated), words are
/// separated by single spaces.
///
/// ```rust,ignore
/// let page = html! {
///     <p>
///         Welcome back, {name}. You have {count} new messages.
///         Read <a href="/terms">the terms</a> first.
///     </p>
/// };
/// // <p>Welcome back, Ana. You have 3 new messages. Read <a href="/terms">the terms</a> first.</p>
/// ```
///
/// # Attributes
///
/// - `name="text"` is written as it is (author-owned source), except that a
///   `"` (a Rust `\"`) is written `&quot;` so it cannot end the attribute:
///   `content="{\"a\":1}"` writes `content="{&quot;a&quot;:1}"`.
/// - `name={value}` is always written, with the value escaped; a `bool` is
///   written as `"true"`/`"false"`, as `aria-*` attributes expect. An
///   `Option` there is deprecated and warns at compile time: `None` writes
///   `name=""`, and an empty boolean attribute such as `disabled` or
///   `selected` is still on. Write `name?={value}` instead, or pass
///   `value.unwrap_or_default()` to keep the empty value. Text interpolation
///   (`{option}`) is unaffected.
/// - A bare `name` is written without a value: `<input required disabled>`.
/// - `name?={value}` is present or absent at runtime: a `bool` writes the bare
///   name or nothing, an `Option<T>` writes `name="value"` (escaped like
///   `name={value}`) or nothing. HTML boolean attributes mean presence, so
///   `disabled="false"` would still disable: write `disabled?={locked}`.
///
/// Names are identifiers (Rust keywords included) and segments that start
/// with a digit (`500ms`), joined by `-`, `:`, `::` or `.`, optionally after
/// a leading `@` or `:`, as Alpine.js and htmx write them (since
/// 13.0.0-alpha.5): `@click.prevent`, `:class`, `x-on:click`,
/// `x-bind:disabled`, `hx-on::after-request`, `xlink:href`. A `:` continues
/// a name only when written directly after it, so `required :value="v"` is
/// two attributes. A dynamic or conditional value is rejected for every name
/// a browser or Alpine.js runs as JavaScript: `on*`, `hx-on`, `hx-on-*`,
/// `hx-on:*` (also `data-` prefixed), `x-*`, `@*` and `:*`.
///
/// htmx evaluates some other attributes as JavaScript, which a CSP without
/// `'unsafe-eval'` refuses. A dynamic `hx-vals`, `hx-headers` or `hx-request`
/// value (also `data-` prefixed) that starts with `js:` or `javascript:`,
/// after any whitespace JavaScript's `trim()` removes, is written as `{}`;
/// JSON is written unchanged. `hx-vars` is for trusted values only: htmx
/// evaluates its whole value, with or without a prefix, so `html!` writes a
/// dynamic value as given (escaped). Send request data with `hx-vals` as JSON.
/// `hx-trigger` is for trusted values too: htmx compiles a `[…]` event
/// filter in it as JavaScript. Entity references inside an explicit
/// `RawHtml` value are not decoded by these checks.
///
/// # Raw-text elements and `srcdoc`
///
/// HTML escaping does not make a value safe inside a `<script>` or `<style>`
/// body, or in `srcdoc`, which the browser decodes and parses as an HTML
/// document. Since 13.1.0 a `{…}` value in a `<script>` or `<style>` body
/// (also inside `@if`, `@for` and `@match`) that is not a `Markup` or
/// `RawHtml`, or a reference to one, raises a `deprecated` warning at the
/// value, and so does a `srcdoc={…}` value that is not a `Markup` (for
/// `srcdoc?={…}`, an `Option` of one). The value is still written, escaped; a
/// build with `-D warnings`, such as the CI `cargo rullst new` writes, fails.
/// Quoted text (`<style>"p { color: red }"</style>`) does not warn. Pass data
/// to a script through `data-*` attributes or a JSON endpoint; wrap the
/// application's own text in `Markup::from_trusted(…)` or `RawHtml`, never
/// request data; build a `srcdoc` document with `html!` or serve it from a
/// sandboxed `src` route.
///
/// # Control flow
///
/// `@if`/`@else if`/`@else` (including `@if let`), `@for pattern in
/// iterable` and `@match value { pattern if guard => { … } … }` take `html!`
/// nodes in their braces. `@match` arms are Rust patterns with optional
/// guards; each body is in braces and the commas between arms are optional.
/// Rust checks the patterns and exhaustiveness as for its own `match`. For
/// other control flow, interpolate a Rust expression that returns `Markup`.
///
/// A `continue` or `break` in an `@for` body leaves out the node it cuts
/// short, also when a macro call expands to it: a body node that spells either
/// keyword or calls a macro (`format!` included) is built in a `String` of its
/// own and appended when it completes, one allocation and copy per iteration;
/// the other nodes write straight into the page's buffer.
///
/// ```rust,ignore
/// use rullst::html;
///
/// let user: Option<&str> = Some("Ana");
/// let items = ["a", "b"];
/// let page = html! {
///     @if let Some(name) = user { <p>"Hi " {name}</p> } @else { <a href="/login">"Sign in"</a> }
///     <ul>
///         @for (index, item) in items.iter().enumerate() {
///             <li aria-current?={(index == 0).then_some("true")}>{item}</li>
///         }
///     </ul>
///     <button disabled?={items.is_empty()}>"Export"</button>
///     @match items.len() {
///         0 => { <p>"No items"</p> }
///         n if n > 9 => { <p>"Many items"</p> }
///         n => { <p>{n} " items"</p> }
///     }
/// };
/// assert_eq!(
///     page,
///     "<p>Hi Ana</p><ul><li aria-current=\"true\">a</li><li>b</li></ul>\
///      <button>Export</button><p>2 items</p>"
/// );
/// ```
///
/// This example is compiled and asserted in `rullst/tests/html_snapshot_tests.rs`.
///
/// # Composing views
///
/// Interpolating a `Markup` built by another `html!` call inserts it as it
/// is, while `String`, `&str` and numbers are escaped. `Option<T>` renders
/// nothing for `None`, and an iterator of `Markup` collects into one `Markup`.
/// `rullst::html::RawHtml` is only for trusted HTML produced outside `html!`,
/// never for request data.
///
/// ```rust,ignore
/// use rullst::html;
/// use rullst::html::Markup;
///
/// fn badge(label: &str) -> Markup {
///     html! { <span class="badge">{label}</span> }
/// }
///
/// let rows: Markup = ["Ana", "<Bob>"]
///     .iter()
///     .map(|name| html! { <li>{name}{badge("new")}</li> })
///     .collect();
/// let list = html! { <ul>{rows}</ul> };
/// assert_eq!(
///     list,
///     "<ul><li>Ana<span class=\"badge\">new</span></li>\
///      <li>&lt;Bob&gt;<span class=\"badge\">new</span></li></ul>"
/// );
/// ```
///
/// This example is compiled and run as a doc test of `rullst::html::Markup`.
#[proc_macro]
pub fn html(input: TokenStream) -> TokenStream {
    let document = parse_macro_input!(input as html_parser::HtmlDocument);
    let expanded = document.to_tokens();
    expanded.into()
}

#[doc = include_str!("i18n/catalog.md")]
#[proc_macro]
pub fn i18n_catalog(input: TokenStream) -> TokenStream {
    i18n::expand_catalog(input.into()).into()
}

/// Expands a `t!` call against the catalog that `catalog!` encoded into it.
// Used by the `t!` that `catalog!` generates, as `rullst::i18n::__translate!`.
#[doc(hidden)]
#[proc_macro]
pub fn __i18n_translate(input: TokenStream) -> TokenStream {
    i18n::expand_translate(input.into()).into()
}

/// A macro for intelligent caching of component renders or database queries.
/// It wraps a function, caching the returned output based on the function's arguments.
/// If the function is called again with the same arguments, it returns the cached HTML immediately.
///
/// A cache key identifies the annotated function itself, so same-named
/// functions in different modules, crates or `impl` blocks never share cached
/// results, and holds its arguments as JSON. Two arguments with the same JSON
/// are the same argument: values that differ only in a field marked
/// `#[serde(skip)]` share an entry, so pass what such a field holds as an
/// argument of its own when the result depends on it. Maps are compared by
/// their keys and values: two that differ only in the order of their keys, or
/// in an earlier value of a key that occurs twice, share an entry too (the
/// order counts if the application enables `serde_json`'s `preserve_order`).
///
/// Results live in the bounded process-wide `rullst::cache::memory` store
/// (4,096 entries, 32 MiB, one hour each; oldest evicted first). A call whose
/// key plus stored result exceeds 256 KiB, or whose arguments cannot be
/// serialized to JSON (e.g. a `u128` above `u64::MAX`), runs uncached.
///
/// JSON writes NaN and infinite floats as `null`, and `Some(())` or
/// `Some(None)` as `null` too. A call with such an argument runs uncached
/// rather than sharing another argument's entry, and such a result is not
/// cached. Since 13.1.0-rc.2 a finite float in a cached result is bit for bit
/// the computed one.
///
/// Since 13.1.0-rc.2 the function keeps its attributes and doc comments, its
/// `where` clause and generic parameters (each instance has its own entries)
/// and destructured parameters, and may be `async`: calls that miss at the same
/// time each run the body, and no lock is held while it awaits. A `return` or
/// `?` in the body leaves the function without storing the result.
///
/// A method whose body uses `self` is refused, because the result can depend on
/// a value outside the key.
///
/// # Parts that are left out
///
/// As in earlier versions, the function is compiled, and called, without a part
/// that it does not use, and without a warning:
///
/// - `async` when the body awaits nothing. An `.await` counts, and so do
///   `join!`, `try_join!`, `select!` and `select_biased!` written with their
///   crate (`tokio::join!`, `futures::select!`);
/// - `const`, and an ABI such as `extern "C"` with its `no_mangle` or
///   `export_name`;
/// - `self`, type and const parameters, and a parameter with a pattern (such as
///   `_`), when the body does not name them;
/// - `#[target_feature]`, unless the function is `unsafe`;
/// - arguments of the attribute: `#[memoize(ttl = 60)]` is `#[memoize]`.
#[proc_macro_attribute]
pub fn memoize(_attr: TokenStream, item: TokenStream) -> TokenStream {
    let input_fn = parse_macro_input!(item as syn::ItemFn);
    expand_memoize(&input_fn).into()
}

#[proc_macro_attribute]
pub fn require_role(attr: TokenStream, item: TokenStream) -> TokenStream {
    let role = parse_macro_input!(attr as syn::LitStr);
    let input_fn = parse_macro_input!(item as syn::ItemFn);
    match expand_require_role(&role, &input_fn) {
        Ok(expanded) => expanded.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

fn expand_require_role(
    role: &syn::LitStr,
    input_fn: &syn::ItemFn,
) -> Result<proc_macro2::TokenStream, syn::Error> {
    if input_fn.sig.asyncness.is_none() {
        return Err(syn::Error::new_spanned(
            input_fn.sig.fn_token,
            "#[require_role] supports async handlers only",
        ));
    }
    let role_value = role.value();
    if role_value.trim().is_empty()
        || role_value.chars().count() > 128
        || role_value.chars().any(char::is_control)
    {
        return Err(syn::Error::new_spanned(
            role,
            "#[require_role] needs a non-empty role of at most 128 characters without controls",
        ));
    }
    let has_user = input_fn.sig.inputs.iter().any(|argument| match argument {
        syn::FnArg::Receiver(_) => false,
        syn::FnArg::Typed(argument) => pattern_binds_user(&argument.pat),
    });
    if !has_user {
        return Err(syn::Error::new_spanned(
            &input_fn.sig.inputs,
            "#[require_role] requires a handler parameter that binds an authenticated `user`",
        ));
    }

    let attributes = &input_fn.attrs;
    let vis = &input_fn.vis;
    let mut signature = input_fn.sig.clone();
    signature.output = syn::parse_quote!(-> rullst::response::Response);
    let body = &input_fn.block;

    let expanded = quote::quote! {
        #(#attributes)*
        #vis #signature {
            if !rullst::auth::HasRole::has_role(&user, #role) {
                return rullst::response::IntoResponse::into_response((
                    rullst::http::StatusCode::FORBIDDEN,
                    "Forbidden: Insufficient privileges",
                ));
            }

            let result = async move { #body }.await;
            rullst::response::IntoResponse::into_response(result)
        }
    };
    Ok(expanded)
}

fn pattern_binds_user(pattern: &syn::Pat) -> bool {
    match pattern {
        syn::Pat::Ident(binding) => {
            binding.ident == "user"
                || binding
                    .subpat
                    .as_ref()
                    .is_some_and(|(_, pattern)| pattern_binds_user(pattern))
        }
        syn::Pat::Or(pattern) => pattern.cases.iter().any(pattern_binds_user),
        syn::Pat::Paren(pattern) => pattern_binds_user(&pattern.pat),
        syn::Pat::Reference(pattern) => pattern_binds_user(&pattern.pat),
        syn::Pat::Slice(pattern) => pattern.elems.iter().any(pattern_binds_user),
        syn::Pat::Struct(pattern) => pattern
            .fields
            .iter()
            .any(|field| pattern_binds_user(&field.pat)),
        syn::Pat::Tuple(pattern) => pattern.elems.iter().any(pattern_binds_user),
        syn::Pat::TupleStruct(pattern) => pattern.elems.iter().any(pattern_binds_user),
        syn::Pat::Type(pattern) => pattern_binds_user(&pattern.pat),
        _ => false,
    }
}

#[proc_macro_derive(Billable)]
pub fn derive_billable(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as syn::DeriveInput);
    match expand_billable(&input) {
        Ok(expanded) => expanded.into(),
        Err(error) => error.into_compile_error().into(),
    }
}

fn expand_billable(input: &syn::DeriveInput) -> syn::Result<proc_macro2::TokenStream> {
    let name = &input.ident;
    let syn::Data::Struct(data_struct) = &input.data else {
        return Err(syn::Error::new_spanned(
            input,
            "Billable can only be derived for a struct with named fields",
        ));
    };
    let syn::Fields::Named(fields) = &data_struct.fields else {
        return Err(syn::Error::new_spanned(
            &data_struct.fields,
            "Billable requires a struct with a named `email: String` field",
        ));
    };
    let has_field = |expected: &str| {
        fields
            .named
            .iter()
            .any(|field| field.ident.as_ref().is_some_and(|ident| ident == expected))
    };
    if !has_field("email") {
        return Err(syn::Error::new_spanned(
            fields,
            "Billable requires a named `email: String` field",
        ));
    }

    let sub_id_fn = if has_field("subscription_id") {
        quote::quote! {
            fn subscription_id(&self) -> Option<String> {
                self.subscription_id.clone()
            }
        }
    } else {
        quote::quote! {}
    };

    let tier_fn = if has_field("tier") {
        quote::quote! {
            fn tier(&self) -> Option<String> {
                self.tier.clone()
            }
        }
    } else {
        quote::quote! {}
    };

    let has_grace_start = has_field("grace_period_starts_at");
    let has_grace_end = has_field("grace_period_ends_at");
    if has_grace_start != has_grace_end {
        return Err(syn::Error::new_spanned(
            fields,
            "Billable grace periods require both `grace_period_starts_at: Option<i64>` and `grace_period_ends_at: Option<i64>`",
        ));
    }
    let grace_period_fn = if has_grace_start {
        quote::quote! {
            fn grace_period(
                &self,
            ) -> Result<Option<rullst::capital::GracePeriod>, rullst::capital::CapitalError> {
                match (self.grace_period_starts_at, self.grace_period_ends_at) {
                    (Some(starts_at), Some(ends_at)) => {
                        rullst::capital::GracePeriod::new(starts_at, ends_at).map(Some)
                    }
                    (None, None) => Ok(None),
                    _ => Err(rullst::capital::CapitalError::SubscriptionError(
                        "grace period requires both start and end timestamps".to_string(),
                    )),
                }
            }
        }
    } else {
        quote::quote! {}
    };

    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();
    Ok(quote::quote! {
        impl #impl_generics rullst::capital::Billable for #name #type_generics #where_clause {
            fn email(&self) -> String {
                self.email.clone()
            }

            #sub_id_fn
            #tier_fn
            #grace_period_fn
        }
    })
}
