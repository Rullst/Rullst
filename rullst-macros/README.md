# rullst-macros

`rullst-macros` contains the procedural macros re-exported by the Rullst
facade. Application code should normally import them from `rullst`, so the
generated paths and matching runtime features stay aligned: the expansions
call `rullst::…` paths, `#[require_role]` needs the facade's `auth` feature and
`#[derive(Billable)]` its `capital` feature.

**Maturity: Core** ([tiers](https://rullst.github.io/Rullst/book/maturity.html)),
every macro below included.

## Stable bounded contracts

| Macro | Contract | Important boundary |
| :--- | :--- | :--- |
| `html!` | Parses an HTML-shaped token tree, escapes dynamic text and attribute values, and rejects mismatched tags at compile time. Element names may be Rust keywords (SVG `<use>`), and a leading `<!DOCTYPE html>` is emitted as written. Since 13.0.0-alpha.5 text may be unquoted (`<p>Welcome back, {name}!</p>`): whitespace between words, or between text and a neighbouring node, becomes one space, and whitespace at the edges of an element or block is dropped; text with `<`, `>`, `{`, `}`, `@`, quotes, `//`, emoji or exact whitespace stays a string literal. Attribute names may take the Alpine.js and htmx forms `@click.prevent`, `:class`, `x-on:click` and `hx-on::after-request`. It returns `rullst::html::Markup`: interpolating a `Markup` (such as another `html!` result) inserts it as HTML, so views compose without wrappers, while `String`, `&str` and numbers are escaped; `Option<Markup>` renders nothing for `None` and an iterator of `Markup` collects into one. Attributes are `name="text"`, `name={value}` (always written, escaped), a bare `name` (`<input required>`) or a conditional `name?={value}`: a `bool` writes the bare name or nothing and an `Option<T>` writes the escaped value or nothing. `@if`/`@else if`/`@else` (with `if let`), `@for pattern in iterable` and `@match value { pattern if guard => { … } }` render nodes conditionally or repeatedly, with Rust's own pattern and exhaustiveness checks; other control flow is a `{…}` expression returning `Markup`. Dynamic URL attributes (`href`, `src`, `action`, `formaction`, `poster`, `data`, …) render `#` instead of a `javascript:`/`vbscript:` URL, or a `data:` URL outside media elements (`img`, `audio`, `video`, `source`, `track`, `image`). | `rullst::html::RawHtml` (and `Markup::from_trusted`) is an explicit trust boundary for HTML produced outside `html!`; never wrap untrusted text in it (its entity references are not decoded before the URL check). Static literals are author-owned source code. Dynamic event-handler values (`on*`, `hx-on`, `hx-on-*`, `hx-on:*`, also `data-` prefixed) and Alpine.js directive values (`x-*`, `@*`, `:*`) are rejected at compile time; static strings remain allowed. Dynamic `style` values are only escaped: untrusted CSS can still restyle the page or load remote resources, so `style` is a trusted-only context. Escaping is the same in every element and attribute, which is not enough in raw-text elements, `srcdoc` and htmx's JavaScript-evaluated attributes, so since 13.1.0 `html!` guards them: a `{…}` value in a `<script>` or `<style>` body that is not a `Markup` or `RawHtml`, and a `srcdoc` value that is not a `Markup`, raise a `deprecated` warning (the value is still written, escaped; a build with `-D warnings` fails). Wrap the application's own text in `Markup::from_trusted(…)` or `RawHtml`, never request data; pass data to a script through `data-*` attributes or a JSON endpoint. A dynamic `hx-vals`, `hx-headers` or `hx-request` value that starts with `js:` or `javascript:` is written as `{}`, so htmx evaluates nothing; `hx-vars` and `hx-trigger` filters, which htmx evaluates as JavaScript, are trusted-only. |
| `i18n_catalog!` | Re-exported as `rullst::i18n::catalog!`. Reads `<dir>/<tag>.toml` catalogs at compile time and fails on keys missing from a locale, placeholder or plural-shape mismatches, malformed templates and plural forms the locale's rule does not use; defines `LOCALES` and a `t!` macro whose unknown keys and missing, unexpected or repeated arguments are compile errors. | `t!` returns plain text that `html!` escapes; only `*_html` keys are trusted catalog HTML (arguments still escaped). Plural forms follow CLDR's cardinal rules for 19 languages; catalogs are compiled in; a `build.rs` printing `cargo::rerun-if-changed=locales` rebuilds the crate when a locale file is added or removed (edits are tracked by the macro). |
| `#[require_role("Role")]` | Requires an async handler binding named `user`, checks `HasRole` before the body, and returns HTTP 403 on denial. | Authentication, user extraction, role persistence, tenant policy, and ownership checks remain application responsibilities. |
| `#[derive(Billable)]` | Implements the bounded Capital `Billable` facade for a named-field struct containing `email: String`; optional subscription, tier, and paired grace-period fields are recognized. | It does not charge by itself or invent provider/payment/authorization data. |

## Process-local memoization and removed attributes

`#[island]`, `#[live_component]`, `#[live_event]` and the typed browser RPC
attribute were removed in 13.0.0-alpha.5; see the
[migration guide](https://rullst.github.io/Rullst/book/migration-v13.html#upgrading-an-alpha4-application-to-alpha5).

- `#[memoize]` uses Rullst's process-local memory cache. A key identifies the
  function itself and holds its JSON-serialized arguments, so same-named
  functions in different modules, crates or `impl` blocks never share entries;
  since 13.1.0-rc.2 neither do the instances of a generic function or `impl`.
  Arguments that differ only in a field their JSON leaves out
  (`#[serde(skip)]`) share an entry. So do map arguments that differ only in the
  order of their keys, or in an earlier value of a key that occurs twice.
  Functions may be generic or `async`; a method that uses `self` is refused.
  A part that the function does not use, such as `async` without an `.await`,
  is left out; the attribute's documentation lists them.
  The store is bounded to 4,096 entries and 32 MiB of key plus value bytes;
  an entry larger than 256 KiB is not cached, and the oldest entries are
  evicted first. Entries expire after one hour. Arguments that cannot be
  serialized to JSON (for example a `u128` above `u64::MAX`) run uncached
  instead of panicking.
  It is not tenant-aware, distributed, invalidation-aware, or suitable for
  secrets/authorization decisions.

## Compile-time diagnostics

The UI test suite checks malformed HTML, dynamic event-handler attributes
(also as conditional `name?={…}` attributes) and Alpine.js directives,
unquoted text with `>`, a `//`-cut URL or `if` without `@`, conditional
attributes without a
braced expression, unsupported or malformed `@` control flow and a
non-exhaustive `@match`, missing role identity bindings, invalid
`Billable` shapes, translation catalogs with a
missing key, mismatched placeholders or a missing plural form, and `t!` calls
with an unknown key or wrong arguments.

```console
cargo test -p rullst-macros
```

The macros deliberately avoid runtime reflection. Expansion errors should be
reported as `syn::Error` diagnostics instead of panicking the compiler.

## Reporting problems

If this crate does not behave as documented, open an issue at
<https://github.com/Rullst/Rullst/issues/new/choose> with the Rullst version,
enabled features, platform and a minimal reproduction, without secrets or
private data. Report security vulnerabilities privately as described in
[`SECURITY.md`](https://github.com/Rullst/Rullst/blob/main/SECURITY.md),
never in a public issue.
