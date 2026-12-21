//! Structural rules over the syntax tree: derive attributes, `impl` blocks,
//! function signatures, `match` arms, struct literals and comparisons.
//! Attributes are read here explicitly; [`super::tokens`] skips them.

use super::catalog::*;
use super::{Collector, Rule, WorkspaceFacts, markup, minor_13_1, raw_text, test_code, tokens};
use quote::ToTokens;
use syn::punctuated::Punctuated;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::{Attribute, Expr, Fields, Lit, Pat, Token};

#[path = "rust/capital_mail.rs"]
mod capital_mail;
#[path = "rust/functions.rs"]
mod functions;
#[path = "rust/match_cover.rs"]
mod match_cover;
#[path = "rust/nexus_build.rs"]
mod nexus_build;
#[path = "rust/non_exhaustive.rs"]
mod non_exhaustive;
#[path = "rust/removed_ui.rs"]
mod removed_ui;
#[path = "rust/save_mode.rs"]
mod save_mode;
#[path = "rust/sqlx_macros.rs"]
mod sqlx_macros;

/// The file being scanned and the workspace facts some rules need.
pub(super) struct FileContext<'a> {
    pub text: &'a str,
    pub file_name: &'a str,
    /// The file's path relative to its package root.
    pub path: &'a std::path::Path,
    pub facts: &'a WorkspaceFacts,
}

/// Per-file facts aggregated per package.
#[derive(Debug, Default)]
pub(super) struct FileSummary {
    /// Line of the first `Server::new`/`Server::new_hot` call.
    pub server_start: Option<usize>,
    /// The file names `health_router`, `health_router_with_lifecycle` or
    /// one of their `_version` variants.
    pub mounts_health: bool,
    /// Its top-level `mod`, `use` and type items.
    pub module: super::non_exhaustive_globs::ModuleFacts,
}

/// Parses and scans one Rust file; the rules about production behaviour
/// skip its [`test_code`].
pub(super) fn scan_source(
    context: &FileContext<'_>,
    out: &mut Collector,
) -> Result<FileSummary, syn::Error> {
    let file = syn::parse_file(context.text)?;
    let module = super::non_exhaustive_globs::ModuleFacts::of(&file);
    let mut visitor = Visitor {
        context,
        out,
        module: &module,
        chrono_aliases: super::alpha6_jiff::aliases(&file),
    };
    visitor.visit_file(&file);
    functions::scan(&file, context, visitor.out);
    markup::scan(&file, visitor.out);
    nexus_build::scan(&file, visitor.out);
    raw_text::scan(&file, visitor.out);
    removed_ui::scan(file.to_token_stream(), visitor.out);
    minor_13_1::scan(&file, visitor.out);
    let facts = tokens::scan(file.to_token_stream(), context, visitor.out);
    minor_13_1::keep_first(visitor.out);
    if facts.protects_router
        && let Some(line) = facts.root_route
    {
        visitor.out.add(&ERP_DASHBOARD_ACCESS, line);
    }
    let test = test_code::TestLines::of(&file, context.path);
    visitor.out.drop_test_code(&test);
    Ok(FileSummary {
        server_start: facts.server_start,
        mounts_health: facts.mounts_health,
        module,
    })
}

fn line(span: proc_macro2::Span) -> usize {
    span.start().line
}

/// Top-level `key` or `key = "value"` entries of `#[name(...)]` attributes.
/// Nested lists are skipped; values that are not string literals are `None`.
fn entries(attributes: &[Attribute], name: &str) -> Vec<(String, Option<String>, usize)> {
    let mut found = Vec::new();
    for attribute in attributes {
        if !attribute.path().is_ident(name) {
            continue;
        }
        let _ = attribute.parse_nested_meta(|meta| {
            let key = meta
                .path
                .get_ident()
                .map(ToString::to_string)
                .unwrap_or_default();
            let at = line(meta.path.span());
            let mut value = None;
            if meta.input.peek(Token![=]) {
                if let Expr::Lit(literal) = meta.value()?.parse::<Expr>()?
                    && let Lit::Str(text) = literal.lit
                {
                    value = Some(text.value());
                }
            } else if meta.input.peek(syn::token::Paren) {
                let _ = meta.input.parse::<proc_macro2::Group>()?;
            }
            found.push((key, value, at));
            Ok(())
        });
    }
    found
}

/// Last path segments of every `#[derive(...)]` entry.
fn derives(attributes: &[Attribute]) -> Vec<String> {
    attributes
        .iter()
        .filter(|attribute| attribute.path().is_ident("derive"))
        .filter_map(|attribute| {
            attribute
                .parse_args_with(Punctuated::<syn::Path, Token![,]>::parse_terminated)
                .ok()
        })
        .flatten()
        .filter_map(|path| {
            path.segments
                .last()
                .map(|segment| segment.ident.to_string())
        })
        .collect()
}

/// The line of a field's name (its attributes may start earlier).
fn field_line(field: &syn::Field) -> usize {
    field
        .ident
        .as_ref()
        .map_or_else(|| line(field.span()), |name| line(name.span()))
}

fn has_key(entries: &[(String, Option<String>, usize)], keys: &[&str]) -> bool {
    entries
        .iter()
        .any(|(key, _, _)| keys.contains(&key.as_str()))
}

/// Whether the tokens contain the identifier `name`.
pub(super) fn mentions(tokens: proc_macro2::TokenStream, name: &str) -> bool {
    tokens.into_iter().any(|tree| match tree {
        proc_macro2::TokenTree::Ident(ident) => ident == name,
        proc_macro2::TokenTree::Group(group) => mentions(group.stream(), name),
        _ => false,
    })
}

struct Visitor<'a, 'b> {
    context: &'a FileContext<'a>,
    out: &'b mut Collector,
    module: &'a super::non_exhaustive_globs::ModuleFacts,
    /// The file's names for chrono types (`V13-ORM-CHRONO-TYPES`).
    chrono_aliases: std::collections::BTreeSet<String>,
}

impl Visitor<'_, '_> {
    fn hit(&mut self, rule: &'static Rule, line: usize) {
        self.out.add(rule, line);
    }

    fn orm_model(&mut self, item: &syn::ItemStruct, turso_model: bool) {
        let struct_sqlx = entries(&item.attrs, "sqlx");
        for (key, _, at) in &struct_sqlx {
            if key != "default" {
                self.hit(&ORM_SQLX_STRUCT_OPTION, *at);
            }
        }
        let model = entries(&item.attrs, "orm");
        // `FromRow` reads every field it does not skip or default, so such a
        // field names a column of the table.
        let reads_columns =
            !has_key(&model, &["custom_from_row"]) && !has_key(&struct_sqlx, &["default"]);
        for (key, _, at) in &model {
            if key == "auditable" {
                self.hit(&AUDIT_PAYLOADS, *at);
            }
        }
        if has_key(&model, &["searchable"]) {
            for (key, value, at) in &model {
                let invalid = value.as_deref().is_some_and(|table| {
                    !(table.starts_with(|c: char| c.is_ascii_lowercase())
                        && table
                            .bytes()
                            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_'))
                });
                if matches!(key.as_str(), "table" | "table_name") && invalid {
                    self.hit(&ORM_SEARCHABLE_TABLE, *at);
                }
            }
        }
        // Turso models keep `CURRENT_TIMESTAMP` text.
        let turso = turso_model
            || model
                .iter()
                .any(|(key, value, _)| key == "backend" && value.as_deref() == Some("turso"));
        if let Some((rule, at)) = save_mode::finding(item, turso) {
            self.hit(rule, at);
        }
        for field in &item.fields {
            let options = entries(&field.attrs, "orm");
            let at = field_line(field);
            if !turso
                && field
                    .ident
                    .as_ref()
                    .is_some_and(|name| name == "created_at" || name == "updated_at")
                && is_string_type(&field.ty)
            {
                self.hit(&TEXT_TIMESTAMPS, at);
            }
            let relation = options
                .iter()
                .find(|(key, _, _)| {
                    matches!(
                        key.as_str(),
                        "has_many"
                            | "has_one"
                            | "belongs_to"
                            | "belongs_to_many"
                            | "morph_many"
                            | "morph_one"
                            | "morph_to"
                    )
                })
                .map(|(key, _, line)| (key.as_str(), *line));
            match relation {
                Some(("belongs_to", line)) if !has_key(&options, &["foreign_key"]) => {
                    self.hit(&ORM_BELONGS_TO_KEY, line);
                }
                _ => {}
            }
            let ignored = match relation.map(|(key, _)| key) {
                Some("belongs_to" | "morph_to") => Some("local_key"),
                Some("has_one" | "has_many" | "morph_one" | "morph_many") => Some("related_key"),
                _ => None,
            };
            if let Some(ignored) = ignored {
                for (key, _, line) in &options {
                    if key == ignored {
                        self.hit(&ORM_IGNORED_KEY, *line);
                    }
                }
            }
            if has_key(&entries(&field.attrs, "sqlx"), &["json"]) {
                self.hit(&ORM_JSON_SERIALIZE, at);
            }
            if has_key(&options, &["encrypted", "masked"]) {
                self.hit(&PROTECTED_VALUES, at);
            }
            if field
                .ident
                .as_ref()
                .is_some_and(|name| name == "password_hash")
                && !has_key(&options, &["hidden", "skip"])
            {
                self.hit(&PASSWORD_HASH_HIDDEN, at);
            }
            // The 13.0.0-alpha.2 SaaS, LMS and auth `User` models skipped
            // existing columns (`is_admin`, `session_epoch`), as applications
            // then did for others; a field `FromRow` skips or defaults may
            // have no column.
            if reads_columns
                && has_key(&options, &["skip"])
                && !has_key(&entries(&field.attrs, "sqlx"), &["skip", "default"])
            {
                self.hit(&ORM_SKIP_MANAGED_COLUMNS, at);
            }
        }
    }

    /// Fields of an ORM or Nexus model that hold a chrono type, unless
    /// `#[sqlx(skip)]` keeps them out of every row.
    fn chrono_fields(&mut self, item: &syn::ItemStruct) {
        for field in &item.fields {
            if super::alpha6_jiff::chrono_type(&field.ty, &self.chrono_aliases)
                && !has_key(&entries(&field.attrs, "sqlx"), &["skip"])
            {
                self.hit(&ORM_CHRONO_TYPES, field_line(field));
            }
        }
    }

    fn sqlx_derives(&mut self, attributes: &[Attribute]) {
        let sqlx_macros = self.context.facts.sqlx_macros;
        for (rule, at) in sqlx_macros::derive_findings(attributes, sqlx_macros) {
            self.hit(rule, at);
        }
    }

    fn nexus_model(&mut self, item: &syn::ItemStruct) {
        let declared = entries(&item.attrs, "nexus")
            .into_iter()
            .find_map(|(key, value, _)| (key == "primary_key").then_some(value).flatten());
        let mut annotated = 0usize;
        for field in &item.fields {
            let annotation = entries(&field.attrs, "nexus")
                .into_iter()
                .find(|(key, value, _)| key == "primary_key" && value.is_none());
            let Some((_, _, at)) = annotation else {
                continue;
            };
            annotated += 1;
            let contradicts = declared
                .as_deref()
                .is_some_and(|declared| field.ident.as_ref().is_some_and(|name| name != declared));
            if annotated > 1 || contradicts {
                self.hit(&NEXUS_PRIMARY_KEY, at);
            }
        }
    }

    fn deserialized(&mut self, item: &syn::ItemStruct) {
        for field in &item.fields {
            let serde = entries(&field.attrs, "serde");
            let guarded = has_key(
                &serde,
                &["deserialize_with", "with", "skip", "skip_deserializing"],
            );
            let at = field_line(field);
            if !guarded && mentions(field.ty.to_token_stream(), "SecretString") {
                self.hit(&SECRET_STRING_INPUT, at);
            }
            if self.context.file_name == "mfa.rs"
                && field.ident.as_ref().is_some_and(|name| name == "secret")
            {
                self.hit(&MFA_CLIENT_SECRET, at);
            }
        }
    }

    /// `SecretString` fields of a serialized struct or a model, whose
    /// projections no longer carry the plaintext.
    fn serialized_secrets(&mut self, item: &syn::ItemStruct) {
        for field in &item.fields {
            if mentions(field.ty.to_token_stream(), "SecretString") {
                self.hit(&PROTECTED_VALUES, field_line(field));
            }
        }
    }

    fn function(&mut self, attributes: &[Attribute], signature: &syn::Signature) {
        for attribute in attributes {
            if let Some(rule) =
                super::alpha6_deprecated::attribute_rule(attribute, self.context.text)
            {
                self.hit(rule, line(attribute.span()));
            }
            let segments: Vec<String> = attribute
                .path()
                .segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect();
            if let [.., scope, last] = segments.as_slice()
                && last == "test"
                && matches!(scope.as_str(), "rullst_orm" | "orm")
            {
                self.hit(&ORM_SANDBOX_TEST, line(attribute.span()));
            }
        }
        let name = signature.ident.to_string();
        if matches!(name.as_str(), "index_page" | "detail_page")
            && !signature.inputs.iter().any(|input| {
                matches!(input, syn::FnArg::Typed(typed)
                    if typed.pat.to_token_stream().to_string().contains("nonce"))
            })
        {
            self.hit(&PAGE_CSP_NONCE, line(signature.ident.span()));
        }
    }
}

/// A pattern that matches every value (`_`, a plain binding, `(_, _)`).
fn catches_all(pattern: &Pat) -> bool {
    match pattern {
        Pat::Wild(_) => true,
        Pat::Ident(binding) => binding.subpat.is_none(),
        Pat::Tuple(tuple) => tuple.elems.iter().all(catches_all),
        Pat::Or(alternatives) => alternatives.cases.iter().any(catches_all),
        _ => false,
    }
}

/// `String` or `Option<String>`, by the last path segment.
fn is_string_type(field_type: &syn::Type) -> bool {
    let syn::Type::Path(path) = field_type else {
        return false;
    };
    let Some(segment) = path.path.segments.last() else {
        return false;
    };
    match &segment.arguments {
        syn::PathArguments::None => segment.ident == "String",
        syn::PathArguments::AngleBracketed(arguments) if segment.ident == "Option" => {
            matches!(arguments.args.first(), Some(syn::GenericArgument::Type(inner))
                if arguments.args.len() == 1 && is_string_type(inner))
        }
        _ => false,
    }
}

fn is_empty_string(expr: &Expr) -> bool {
    let empty_literal = |expr: &Expr| matches!(expr, Expr::Lit(literal) if matches!(&literal.lit, Lit::Str(text) if text.value().is_empty()));
    match expr {
        Expr::Call(call) => {
            let path = call.func.to_token_stream().to_string().replace(' ', "");
            (path.ends_with("String::new") && call.args.is_empty())
                || (path.ends_with("String::from")
                    && call.args.len() == 1
                    && call.args.first().is_some_and(empty_literal))
        }
        Expr::MethodCall(call) => {
            matches!(
                call.method.to_string().as_str(),
                "to_string" | "into" | "to_owned"
            ) && empty_literal(&call.receiver)
        }
        _ => false,
    }
}

impl<'ast> Visit<'ast> for Visitor<'_, '_> {
    // Attributes are inspected by the item visitors; their literals (doc
    // comments included) must never reach expression rules.
    fn visit_attribute(&mut self, _attribute: &'ast Attribute) {}

    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        let derived = derives(&item.attrs);
        let has_derive = |name: &str| derived.iter().any(|derive| derive == name);
        if matches!(item.fields, Fields::Named(_)) {
            if has_derive("Orm") || has_derive("TursoModel") {
                self.orm_model(item, has_derive("TursoModel"));
            }
            if has_derive("Nexus") {
                self.nexus_model(item);
            }
            // A SQLx `FromRow` of its own decodes chrono fields with SQLx's
            // `chrono` feature, which Rullst no longer enables.
            let sqlx_row = has_derive("FromRow") && !self.context.facts.sqlx_chrono;
            if has_derive("Orm") || has_derive("Nexus") || sqlx_row {
                self.chrono_fields(item);
            }
            if has_derive("Deserialize") {
                self.deserialized(item);
            }
            if has_derive("Serialize") || has_derive("Orm") {
                self.serialized_secrets(item);
            }
        }
        self.sqlx_derives(&item.attrs);
        visit::visit_item_struct(self, item);
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        for (path, at) in super::api_cleanups::use_paths(&item.tree) {
            if let Some(rule) = super::api_cleanups::path_rule(&path) {
                self.hit(rule, at);
            }
            if let Some(rule) = super::alpha5_slimming::path_rule(&path, self.context.text) {
                self.hit(rule, at);
            }
            if let Some(rule) = super::removed_adapters::path_rule(&path, self.context.text) {
                self.hit(rule, at);
            }
            if let Some(rule) = super::alpha6_deprecated::path_rule(&path, self.context.text) {
                self.hit(rule, at);
            }
            let facts = self.context.facts;
            if let Some(rule) = super::alpha6_passkeys::path_rule(&path, self.context.text, facts) {
                self.hit(rule, at);
            }
            // `use rullst::orm::{chrono, Model}`, which the token scan reads
            // as separate paths.
            if let Some(rule) = super::alpha6_jiff::path_rule(&path, None, facts) {
                self.hit(rule, at);
            }
            // `use rullst_labs::sqlite::ResultEvidence::{Experimental}`.
            if let Some(rule) = super::rc1_experimental::path_rule(&path) {
                self.hit(rule, at);
            }
        }
        visit::visit_item_use(self, item);
    }

    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        self.sqlx_derives(&item.attrs);
        visit::visit_item_enum(self, item);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        if !self.context.facts.sqlx_macros && sqlx_macros::is_query_macro(&mac.path) {
            self.hit(&SQLX_MACROS, line(mac.path.span()));
        }
        self.capital_mail_vec(mac);
        visit::visit_macro(self, mac);
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        if let Some((path, _)) = &item.trait_
            && path
                .segments
                .last()
                .is_some_and(|segment| segment.ident == "QueueDriver")
        {
            self.hit(&QUEUE_DRIVER_PREVIEWS, line(path.span()));
        }
        visit::visit_item_impl(self, item);
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.function(&item.attrs, &item.sig);
        visit::visit_item_fn(self, item);
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.function(&item.attrs, &item.sig);
        visit::visit_impl_item_fn(self, item);
    }

    fn visit_expr_match(&mut self, expr: &'ast syn::ExprMatch) {
        if !expr.arms.iter().any(|arm| catches_all(&arm.pat)) {
            // A name inside a constructor another arm matches whole
            // (`Err(_)`) does not count.
            let names = |name: &str| {
                expr.arms
                    .iter()
                    .any(|arm| match_cover::names_uncovered(&arm.pat, name, &expr.arms))
            };
            if names("FieldKind") {
                self.hit(&NEXUS_FIELD_KIND_MATCH, line(expr.match_token.span()));
            }
            if let Some(rule) =
                super::alpha5_runtime::exhaustive_match_rule(names, self.context.text)
            {
                self.hit(rule, line(expr.match_token.span()));
            }
            if let Some(rule) = super::alpha6_media::match_rule(names, self.context.text) {
                self.hit(rule, line(expr.match_token.span()));
            }
            if let Some(rule) = super::alpha6_non_exhaustive::match_rule(names, self.context.text) {
                self.hit(rule, line(expr.match_token.span()));
            }
        }
        visit::visit_expr_match(self, expr);
    }

    fn visit_expr_call(&mut self, expr: &'ast syn::ExprCall) {
        self.non_exhaustive_call(expr);
        visit::visit_expr_call(self, expr);
    }

    fn visit_expr_struct(&mut self, expr: &'ast syn::ExprStruct) {
        self.capital_mail_literal(expr);
        self.non_exhaustive_literal(expr);
        if let Some(last) = expr.path.segments.last()
            && let Some(rule) = super::alpha6_defaults::struct_rule(&last.ident.to_string())
        {
            self.hit(rule, line(last.ident.span()));
        }
        for field in &expr.fields {
            if let syn::Member::Named(name) = &field.member
                && (name == "created_at" || name == "updated_at")
                && is_empty_string(&field.expr)
            {
                self.hit(&EMPTY_TIMESTAMPS, line(name.span()));
            }
        }
        visit::visit_expr_struct(self, expr);
    }

    fn visit_expr_binary(&mut self, expr: &'ast syn::ExprBinary) {
        let ordering = matches!(
            expr.op,
            syn::BinOp::Lt(_) | syn::BinOp::Le(_) | syn::BinOp::Gt(_) | syn::BinOp::Ge(_)
        );
        let length_of_credential = |side: &Expr| match side {
            Expr::MethodCall(call) if call.method == "len" && call.args.is_empty() => {
                let receiver = call.receiver.to_token_stream().to_string();
                receiver.contains("password") || receiver.contains("name")
            }
            _ => false,
        };
        let registration_limit = |side: &Expr| {
            matches!(side, Expr::Lit(literal)
                if matches!(&literal.lit, Lit::Int(value) if matches!(value.base10_digits(), "12" | "120")))
        };
        if ordering
            && ((length_of_credential(&expr.left) && registration_limit(&expr.right))
                || (length_of_credential(&expr.right) && registration_limit(&expr.left)))
        {
            self.hit(&UTF16_LENGTHS, line(expr.span()));
        }
        visit::visit_expr_binary(self, expr);
    }
}
