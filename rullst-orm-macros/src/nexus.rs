use proc_macro::TokenStream;
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;
use syn::{Data, DeriveInput, Fields, LitStr, Type, parse_macro_input};

mod integer;
mod primary_key;
use crate::option_hint::{
    NEXUS_FIELD_KINDS, NEXUS_FIELD_OPTIONS, NEXUS_MODEL_OPTIONS, unsupported,
};
use integer::{integer_field_kind, is_integer_type};
use primary_key::{parse_key_list, resolve_primary_key};

#[derive(Default)]
struct ModelOptions {
    table: Option<String>,
    label: Option<String>,
    icon: Option<String>,
    primary_key: Option<Vec<String>>,
    /// The literal of `primary_key`, where a wrong column is reported.
    primary_key_literal: Option<LitStr>,
    tenant_column: Option<LitStr>,
}

#[derive(Default)]
struct FieldOptions {
    label: Option<String>,
    kind: Option<String>,
    /// The literal of `kind`, where an unknown kind is reported.
    kind_literal: Option<LitStr>,
    options: Vec<String>,
    hidden: bool,
    readonly: bool,
    primary_key: bool,
    relation: bool,
    /// `#[orm(skip)]` / `#[sqlx(skip)]`: the field has no column.
    skipped: bool,
    orm_hidden: bool,
    masked: bool,
    encrypted: bool,
}

/// ORM relation declarations; such fields hold related models, not columns.
const ORM_RELATIONS: &[&str] = &[
    "has_many",
    "has_one",
    "belongs_to",
    "belongs_to_many",
    "morph_many",
    "morph_one",
    "morph_to",
];

/// Consumes the value of a shared `#[orm(...)]` option that Nexus does not
/// read, so `key = value` and `key(...)` options of `#[derive(Orm)]` parse.
pub(crate) fn skip_orm_option(meta: &syn::meta::ParseNestedMeta<'_>) -> syn::Result<()> {
    if meta.input.peek(syn::Token![=]) {
        meta.value()?.parse::<syn::Expr>()?;
    } else if meta.input.peek(syn::token::Paren) {
        let content;
        syn::parenthesized!(content in meta.input);
        content.parse::<TokenStream2>()?;
    }
    Ok(())
}

/// The error for an option that is not in `known`, at the option.
fn unknown_option(meta: &syn::meta::ParseNestedMeta<'_>, what: &str, known: &[&str]) -> syn::Error {
    let given = meta.path.get_ident().map(ToString::to_string);
    meta.error(unsupported(what, &given.unwrap_or_default(), known))
}

fn parse_model_options(input: &DeriveInput) -> syn::Result<ModelOptions> {
    let mut options = ModelOptions::default();
    for attribute in &input.attrs {
        if !attribute.path().is_ident("nexus") && !attribute.path().is_ident("orm") {
            continue;
        }
        attribute.parse_nested_meta(|meta| {
            // `table_name` is the ORM's alias of `table`.
            if meta.path.is_ident("table")
                || (meta.path.is_ident("table_name") && attribute.path().is_ident("orm"))
            {
                options.table = Some(meta.value()?.parse::<LitStr>()?.value());
            } else if meta.path.is_ident("label") && attribute.path().is_ident("nexus") {
                options.label = Some(meta.value()?.parse::<LitStr>()?.value());
            } else if meta.path.is_ident("icon") && attribute.path().is_ident("nexus") {
                options.icon = Some(meta.value()?.parse::<LitStr>()?.value());
            } else if meta.path.is_ident("primary_key") && attribute.path().is_ident("nexus") {
                let literal = meta.value()?.parse::<LitStr>()?;
                options.primary_key = Some(parse_key_list(&literal)?);
                options.primary_key_literal = Some(literal);
            } else if meta.path.is_ident("tenant") {
                options.tenant_column = Some(meta.value()?.parse::<LitStr>()?);
            } else if attribute.path().is_ident("nexus") {
                return Err(unknown_option(
                    &meta,
                    "Nexus model option",
                    NEXUS_MODEL_OPTIONS,
                ));
            } else {
                skip_orm_option(&meta)?;
            }
            Ok(())
        })?;
    }
    Ok(options)
}

fn parse_field_options(field: &syn::Field) -> syn::Result<FieldOptions> {
    let mut options = FieldOptions::default();
    for attribute in &field.attrs {
        if attribute.path().is_ident("sqlx") {
            attribute.parse_nested_meta(|meta| {
                options.skipped |= meta.path.is_ident("skip");
                skip_orm_option(&meta)
            })?;
            continue;
        }
        if !attribute.path().is_ident("nexus") && !attribute.path().is_ident("orm") {
            continue;
        }
        attribute.parse_nested_meta(|meta| {
            let nexus_attribute = attribute.path().is_ident("nexus");
            if meta.path.is_ident("primary_key") {
                options.primary_key = true;
            } else if meta.path.is_ident("label") && nexus_attribute {
                options.label = Some(meta.value()?.parse::<LitStr>()?.value());
            } else if meta.path.is_ident("kind") && nexus_attribute {
                let literal = meta.value()?.parse::<LitStr>()?;
                options.kind = Some(literal.value());
                options.kind_literal = Some(literal);
            } else if meta.path.is_ident("options") && nexus_attribute {
                let raw = meta.value()?.parse::<LitStr>()?.value();
                options.options = raw
                    .split(',')
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string)
                    .collect();
            } else if meta.path.is_ident("hidden") && nexus_attribute {
                options.hidden = true;
            } else if meta.path.is_ident("readonly") && nexus_attribute {
                options.readonly = true;
            } else if nexus_attribute {
                return Err(unknown_option(
                    &meta,
                    "Nexus field option",
                    NEXUS_FIELD_OPTIONS,
                ));
            } else if meta.path.is_ident("skip") {
                options.skipped = true;
            } else if meta.path.is_ident("hidden") {
                options.orm_hidden = true;
            } else if meta.path.is_ident("masked") {
                options.masked = true;
            } else if meta.path.is_ident("encrypted") {
                options.encrypted = true;
            } else if meta.path.is_ident("db_default") {
                // Generated writes leave the column to the database.
                options.readonly = true;
            } else {
                options.relation |= ORM_RELATIONS.iter().any(|key| meta.path.is_ident(key));
                skip_orm_option(&meta)?;
            }
            Ok(())
        })?;
    }
    Ok(options)
}

fn type_name(field_type: &Type) -> String {
    quote!(#field_type).to_string().replace(' ', "")
}

fn unwrapped_type_name(field_type: &Type) -> String {
    let mut type_name = type_name(field_type);
    if type_name.starts_with("Option<") && type_name.ends_with('>') {
        type_name = type_name[7..type_name.len() - 1].to_string();
    }
    type_name
}

fn inferred_field_kind(field_type: &Type) -> TokenStream2 {
    if let Some(kind) = integer_field_kind(field_type) {
        return kind;
    }
    match unwrapped_type_name(field_type).as_str() {
        "bool" => quote!(::rullst::nexus::FieldKind::Boolean),
        "f32" | "f64" => quote!(::rullst::nexus::FieldKind::Number),
        "String" => quote!(::rullst::nexus::FieldKind::Text),
        _ => temporal_or_text(field_type),
    }
}

/// The widget of a field whose spelling names none: by type, the ORM's
/// `Timestamp`, `DateTime`, `Date` and `Time` (or an `Option` of one, under
/// any path, import or alias) are `DateTimeUtc`, `DateTime`, `Date` and
/// `Time`; every other type, such as an application type spelled `Date`, is
/// `Text`. The compiler decides through `rullst_orm::__field_kind`, which
/// Nexus re-exports, because the derive only sees the type's tokens.
fn temporal_or_text(field_type: &Type) -> TokenStream2 {
    quote! {{
        use ::rullst::nexus::__orm_field_kind::{Other as _, Temporal as _};
        match (&::rullst::nexus::__orm_field_kind::Probe::<#field_type>::new())
            .__rullst_temporal_kind()
        {
            ::core::option::Option::Some(::rullst::nexus::__orm_field_kind::TemporalKind::Timestamp) => {
                ::rullst::nexus::FieldKind::DateTimeUtc
            }
            ::core::option::Option::Some(::rullst::nexus::__orm_field_kind::TemporalKind::DateTime) => {
                ::rullst::nexus::FieldKind::DateTime
            }
            ::core::option::Option::Some(::rullst::nexus::__orm_field_kind::TemporalKind::Date) => {
                ::rullst::nexus::FieldKind::Date
            }
            ::core::option::Option::Some(::rullst::nexus::__orm_field_kind::TemporalKind::Time) => {
                ::rullst::nexus::FieldKind::Time
            }
            ::core::option::Option::None => ::rullst::nexus::FieldKind::Text,
        }
    }}
}

/// How the ORM's confidentiality markers constrain a field in Nexus.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Protection {
    None,
    /// `#[orm(masked)]`: a `Password` widget by default (never listed,
    /// searched, sorted or pre-filled); an explicit `kind` may relax it.
    Masked,
    /// `#[orm(hidden)]`: hidden and read-only by default; an explicit
    /// `kind = "password"` makes it a write-only `Password` field.
    Hidden,
    /// `#[orm(encrypted)]` or `SecretString`: the column holds an envelope that
    /// Nexus must never list, search or overwrite with plaintext.
    Sealed,
}

fn protection(field: &syn::Field, options: &FieldOptions) -> syn::Result<Protection> {
    let sealed = options.encrypted || crate::parser::is_secret_string_type(&field.ty);
    let explicit_widget = options.kind.is_some() || !options.options.is_empty();
    let password_widget = options.kind.as_deref() == Some("password") && options.options.is_empty();
    if sealed {
        if explicit_widget && !password_widget {
            return Err(syn::Error::new_spanned(
                field,
                "`#[orm(encrypted)]` and `SecretString` fields are hidden and read-only in Nexus; remove the #[nexus(kind/options)] override",
            ));
        }
        return Ok(Protection::Sealed);
    }
    if options.orm_hidden {
        if explicit_widget && !password_widget {
            return Err(syn::Error::new_spanned(
                field,
                "`#[orm(hidden)]` fields are hidden in Nexus; only #[nexus(kind = \"password\")] may expose them as a write-only field",
            ));
        }
        return Ok(Protection::Hidden);
    }
    if options.masked {
        return Ok(Protection::Masked);
    }
    Ok(Protection::None)
}

fn configured_field_kind(field: &syn::Field, options: &FieldOptions) -> syn::Result<TokenStream2> {
    let Some(kind) = options.kind.as_deref() else {
        if options.options.is_empty() {
            return Ok(inferred_field_kind(&field.ty));
        }
        return enum_field_kind(field, &options.options);
    };

    let tokens = match kind {
        "text" => quote!(::rullst::nexus::FieldKind::Text),
        "textarea" => quote!(::rullst::nexus::FieldKind::Textarea),
        "email" => quote!(::rullst::nexus::FieldKind::Email),
        "url" => quote!(::rullst::nexus::FieldKind::Url),
        // An integer field keeps its range under an explicit number widget.
        "number" => integer_field_kind(&field.ty)
            .unwrap_or_else(|| quote!(::rullst::nexus::FieldKind::Number)),
        "boolean" => quote!(::rullst::nexus::FieldKind::Boolean),
        "date" => quote!(::rullst::nexus::FieldKind::Date),
        "datetime" => quote!(::rullst::nexus::FieldKind::DateTime),
        "time" => quote!(::rullst::nexus::FieldKind::Time),
        "datetime_utc" => quote!(::rullst::nexus::FieldKind::DateTimeUtc),
        "password" => quote!(::rullst::nexus::FieldKind::Password),
        "json" => quote!(::rullst::nexus::FieldKind::Json),
        "enum" => return enum_field_kind(field, &options.options),
        other => {
            let message = unsupported("Nexus field kind", other, NEXUS_FIELD_KINDS);
            return Err(match &options.kind_literal {
                Some(literal) => syn::Error::new_spanned(literal, message),
                None => syn::Error::new_spanned(field, message),
            });
        }
    };
    if !options.options.is_empty() {
        return Err(syn::Error::new_spanned(
            field,
            "Nexus `options` can only be used with kind = \"enum\"",
        ));
    }
    Ok(tokens)
}

fn enum_field_kind(field: &syn::Field, options: &[String]) -> syn::Result<TokenStream2> {
    if options.is_empty() {
        return Err(syn::Error::new_spanned(
            field,
            "Nexus enum fields require a non-empty comma-separated `options` value",
        ));
    }
    Ok(quote!(::rullst::nexus::FieldKind::Enum {
        options: vec![#(#options),*]
    }))
}

fn humanize_field_name(field_name: &str) -> String {
    let label = field_name.replace('_', " ");
    let mut characters = label.chars();
    match characters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + characters.as_str(),
        None => String::new(),
    }
}

pub(crate) fn expand_nexus(input: &DeriveInput) -> syn::Result<TokenStream2> {
    let name = &input.ident;
    let model_options = parse_model_options(input)?;
    let fields = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => &fields.named,
            _ => {
                return Err(syn::Error::new_spanned(
                    input,
                    "Nexus macro only supports structs with named fields",
                ));
            }
        },
        _ => {
            return Err(syn::Error::new_spanned(
                input,
                "Nexus macro can only be used on structs",
            ));
        }
    };

    let table = model_options
        .table
        .unwrap_or_else(|| format!("{}s", name.to_string().to_lowercase()));
    let label = model_options.label.unwrap_or_else(|| format!("{name}s"));
    let icon = model_options.icon.unwrap_or_else(|| "📄".to_string());
    let tenant_literal = model_options.tenant_column;
    let tenant_column = tenant_literal.as_ref().map(LitStr::value);
    let primary_key_literal = model_options.primary_key_literal;
    let mut columns = Vec::with_capacity(fields.len());
    for field in fields {
        let field_ident = field.ident.as_ref().ok_or_else(|| {
            syn::Error::new_spanned(field, "Nexus fields must have an identifier")
        })?;
        let raw_field_name = field_ident.to_string();
        let field_name = raw_field_name
            .strip_prefix("r#")
            .unwrap_or(&raw_field_name)
            .to_string();
        let options = parse_field_options(field)?;
        // Relations hold related models and skipped fields have no column.
        if !options.relation && !options.skipped {
            columns.push((field, field_name, options));
        }
    }
    let primary_key = resolve_primary_key(model_options.primary_key, &columns)?;
    let mut field_metas = Vec::with_capacity(columns.len());

    for (field, field_name, options) in columns {
        let protection = protection(field, &options)?;
        if tenant_column.as_deref() == Some(field_name.as_str())
            && (type_name(&field.ty) != "String"
                || options.kind.as_deref().is_some_and(|kind| kind != "text")
                || !options.options.is_empty())
        {
            return Err(syn::Error::new_spanned(
                field,
                "Nexus tenant columns must use a non-optional `String` with text metadata",
            ));
        }
        let password = quote!(::rullst::nexus::FieldKind::Password);
        let kind = match protection {
            Protection::Sealed | Protection::Hidden => password,
            Protection::Masked if options.kind.is_none() && options.options.is_empty() => password,
            Protection::Masked | Protection::None => configured_field_kind(field, &options)?,
        };
        // Sealed fields, and hidden ones without an explicit write-only
        // widget, are never listed, searched, rendered or written.
        let concealed = protection == Protection::Sealed
            || (protection == Protection::Hidden && options.kind.is_none());
        let label = options
            .label
            .unwrap_or_else(|| humanize_field_name(&field_name));
        // A single integer key is taken to be database-generated and stays
        // out of the forms. Any other key (a UUID, a code, the columns of a
        // composite key) is entered on create; the runtime still keeps every
        // key column read-only on edit.
        let generated_key = matches!(primary_key.as_slice(), [key] if *key == field_name)
            && is_integer_type(&field.ty);
        let hidden = options.hidden
            || concealed
            || generated_key
            || matches!(field_name.as_str(), "password_hash" | "deleted_at");
        let readonly = options.readonly
            || concealed
            || generated_key
            || tenant_column.as_deref() == Some(field_name.as_str())
            || matches!(field_name.as_str(), "created_at" | "updated_at");
        let hidden = hidden || tenant_column.as_deref() == Some(field_name.as_str());

        field_metas.push(quote! {
            {
                let mut field = ::rullst::nexus::FieldMeta::new(#field_name, #label, #kind,);
                field.hidden = #hidden;
                field.readonly = #readonly;
                field
            }
        });
    }

    for column in &primary_key {
        if !fields
            .iter()
            .filter_map(|field| field.ident.as_ref())
            .any(|field| field == column.as_str())
        {
            let message = format!("Nexus primary key `{column}` is not a field on `{name}`");
            return Err(match &primary_key_literal {
                Some(literal) => syn::Error::new_spanned(literal, message),
                None => syn::Error::new_spanned(
                    name,
                    format!(
                        "{message}; name the key column with `#[nexus(primary_key = \"...\")]` on the struct"
                    ),
                ),
            });
        }
    }
    if let Some(tenant_column) = tenant_column.as_deref()
        && !fields
            .iter()
            .filter_map(|field| field.ident.as_ref())
            .any(|field| field == tenant_column)
    {
        return Err(syn::Error::new_spanned(
            &tenant_literal,
            format!("Nexus tenant column `{tenant_column}` is not a field on `{name}`"),
        ));
    }

    let tenant_method = tenant_column
        .as_deref()
        .map(|column| quote!(fn nexus_tenant_column() -> Option<&'static str> { Some(#column) }));
    let first_key = primary_key.first().map_or("id", String::as_str);
    let key_columns_method = (primary_key.len() > 1).then(|| {
        quote!(
            fn nexus_pk_columns() -> Vec<&'static str> {
                vec![#(#primary_key),*]
            }
        )
    });

    Ok(quote! {
        impl ::rullst::nexus::NexusModel for #name {
            fn nexus_table() -> &'static str { #table }
            fn nexus_label() -> &'static str { #label }
            fn nexus_icon() -> &'static str { #icon }
            fn nexus_fields() -> Vec<::rullst::nexus::FieldMeta> {
                vec![#(#field_metas),*]
            }
            fn nexus_pk() -> &'static str { #first_key }
            #key_columns_method
            #tenant_method
        }
    })
}

#[cfg_attr(mutants, mutants::skip)]
pub fn derive_nexus_impl(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    match expand_nexus(&input) {
        Ok(expanded) => expanded.into(),
        Err(error) => error.to_compile_error().into(),
    }
}

#[cfg(test)]
mod tests;
