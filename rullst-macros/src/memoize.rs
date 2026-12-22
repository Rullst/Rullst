//! Expansion of `#[memoize]`; see the attribute's documentation in `lib.rs`.
//!
//! Until 13.1.0-rc.2 the expansion kept only the visibility, name, named
//! parameters and result of a function and dropped the rest without a word.
//! What the body uses is supported now, or refused where a cached value could
//! be wrong; it did not compile before. A part that nothing uses did compile
//! without it, so it is still left out, with a warning at its token.

mod scan;

use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, format_ident, quote, quote_spanned};
use syn::spanned::Spanned;

/// A part of the function that is left out: where it is and what to do.
type Ignored = (Span, &'static str);

pub(crate) fn expand_memoize(options: &TokenStream, input_fn: &syn::ItemFn) -> TokenStream {
    let sig = &input_fn.sig;
    let body = &input_fn.block;
    let body_tokens: TokenStream = body.stmts.iter().map(ToTokens::to_token_stream).collect();
    let mut ignored: Vec<Ignored> = Vec::new();

    if let Some(option) = options.clone().into_iter().next() {
        ignored.push((
            option.span(),
            "`#[memoize]` takes no arguments; remove them",
        ));
    }
    if let Some(receiver) = sig.receiver() {
        let span = receiver.self_token.span();
        if scan::uses_receiver(body_tokens.clone()) {
            let error = syn::Error::new(
                span,
                "`#[memoize]` cannot cache a method: the result can depend on `self`, which is \
                 not part of the cache key; memoize a function that takes the values it needs as \
                 arguments, and call it from the method",
            )
            .to_compile_error();
            // The method itself stays, so that its callers get no errors.
            return quote!(#error #input_fn);
        }
        ignored.push((
            span,
            "`#[memoize]` leaves `self` out of this function, which is called as \
             `Type::name(..)`; remove `self`",
        ));
    }
    let asyncness = sig.asyncness.filter(|token| {
        let awaits = scan::awaits(body_tokens.clone());
        if !awaits {
            ignored.push((
                token.span(),
                "this `#[memoize]` function awaits nothing and is compiled as a synchronous \
                 function; remove `async`",
            ));
        }
        awaits
    });
    if let Some(token) = &sig.constness {
        ignored.push((
            token.span(),
            "a `#[memoize]` function reads the cache, so it is not `const`; remove `const`",
        ));
    }
    if let Some(abi) = &sig.abi {
        ignored.push((
            abi.extern_token.span(),
            "`#[memoize]` leaves the ABI out of this function; memoize a function that the \
             `extern` one calls",
        ));
    }
    let unsafety = match &sig.safety {
        syn::Safety::Unsafe(token) => Some(token),
        _ => None,
    };
    let (generics, where_clause) = generics(sig, &body_tokens, &mut ignored);

    let mut parameters = Vec::new();
    let mut arg_names = Vec::new();
    let mut bindings = Vec::new();
    for arg in &sig.inputs {
        let syn::FnArg::Typed(typed) = arg else {
            continue;
        };
        let ty = &typed.ty;
        if let syn::Pat::Ident(pattern) = &*typed.pat {
            parameters.push(quote!(#pattern: #ty));
            arg_names.push(pattern.ident.clone());
        } else if binds_a_used_name(&typed.pat, &body_tokens) {
            let name = format_ident!("__rullst_memoized_{}", arg_names.len());
            let pattern = &typed.pat;
            parameters.push(quote!(#name: #ty));
            bindings.push(quote!(let #pattern = #name;));
            arg_names.push(name);
        } else {
            ignored.push((
                typed.pat.span(),
                "`#[memoize]` leaves this unnamed parameter out of the function; name it, for \
                 example `_value`, or remove it",
            ));
        }
    }

    let name = &sig.ident;
    let vis = &input_fn.vis;
    let attributes = input_fn.attrs.iter().map(|attribute| {
        // `#![..]` inside the body is written before the function here.
        let mut attribute = attribute.clone();
        attribute.style = syn::AttrStyle::Outer;
        attribute
    });
    let output_type = match &sig.output {
        syn::ReturnType::Default => quote!(()),
        syn::ReturnType::Type(_, ty) => quote!(#ty),
    };
    let warnings = ignored.iter().map(|(span, note)| warning(*span, note));
    // Names of their own, so that a parameter called `result` stays itself.
    let local = |name: &str| Ident::new(name, Span::mixed_site());
    let (cache_key, arguments) = (local("cache_key"), local("arguments"));
    let (cached, result, serialized) = (local("cached"), local("result"), local("serialized"));

    quote! {
        #(#attributes)*
        #vis #asyncness #unsafety fn #name #generics (#(#parameters),*) -> #output_type
        #where_clause
        {
            #(#warnings)*
            // The key combines a per-function identity with the serialized
            // arguments. `module_path!()` separates modules and crates; the
            // attribute's location separates same-named associated functions.
            // `instance_id` separates the instances of a generic function or of
            // a function in a generic `impl`: `parse::<u8>("1")` and
            // `parse::<i64>("1")` have the same arguments.
            // Arguments that cannot be represented as JSON (for example a u128
            // above u64::MAX) run the body uncached instead of panicking.
            // Arguments whose JSON would equal another value's (NaN, +/-inf,
            // `Some(())`, ...) also run uncached rather than share an entry.
            let #cache_key = (|| -> ::core::result::Result<serde_json::Value, serde_json::Error> {
                ::core::result::Result::Ok(serde_json::Value::Array(vec![
                    #(serde_json::to_value(&#arg_names)?),*
                ]))
            })()
            .ok()
            .filter(|_| true #(&& rullst::cache::memory::is_exact_json(&#arg_names))*)
            .map(|#arguments| {
                format!(
                    "{}{}:{}",
                    concat!(
                        module_path!(),
                        "::",
                        stringify!(#name),
                        "@",
                        file!(),
                        ":",
                        line!(),
                        ":",
                        column!(),
                        "#"
                    ),
                    rullst::cache::memory::instance_id(&|| {}),
                    #arguments
                )
            });

            // Check if it exists in the global Rullst memory cache. Serde
            // results are stored as JSON and `Markup` as its HTML. The store
            // is locked inside `get` and `set` only, never while the body
            // runs or awaits.
            if let Some(#cache_key) = &#cache_key {
                if let Some(#cached) = rullst::cache::memory::get(#cache_key) {
                    if let Some(#cached) =
                        <#output_type as rullst::cache::memory::MemoValue>::from_memo(&#cached)
                    {
                        return #cached;
                    }
                }
            }

            // Otherwise, execute the function
            let #result: #output_type = {
                #(#bindings)*
                #body
            };

            // Store it in the cache, unless reading it back would change it.
            if let Some(#cache_key) = &#cache_key {
                if let Some(#serialized) = rullst::cache::memory::MemoValue::to_memo(&#result) {
                    rullst::cache::memory::set(#cache_key, &#serialized);
                }
            }

            #result
        }
    }
}

/// The generic parameters and `where` clause to keep. Type and const
/// parameters that nothing but their own bounds names are left out together.
fn generics(
    sig: &syn::Signature,
    body: &TokenStream,
    ignored: &mut Vec<Ignored>,
) -> (syn::Generics, Option<syn::WhereClause>) {
    let mut generics = sig.generics.clone();
    let where_clause = generics.where_clause.take();
    let names: Vec<(String, Span)> = generics
        .params
        .iter()
        .filter_map(|parameter| match parameter {
            syn::GenericParam::Type(parameter) => Some(&parameter.ident),
            syn::GenericParam::Const(parameter) => Some(&parameter.ident),
            syn::GenericParam::Lifetime(_) => None,
        })
        .map(|ident| (ident.to_string(), ident.span()))
        .collect();
    let (inputs, output) = (&sig.inputs, &sig.output);
    let used = scan::mentions(quote!(#inputs #output #body), &|name: &str| {
        names.iter().any(|(known, _)| known == name)
    });
    let Some((_, span)) = names.first().filter(|_| !used) else {
        return (generics, where_clause);
    };
    ignored.push((
        *span,
        "`#[memoize]` leaves this generic parameter out of the function, which does not use it; \
         remove it",
    ));
    generics.params = generics
        .params
        .into_iter()
        .filter(|parameter| matches!(parameter, syn::GenericParam::Lifetime(_)))
        .collect();
    (generics, None)
}

/// Whether the body names something that `pattern` binds. A pattern's types
/// and variants start with an upper-case letter.
fn binds_a_used_name(pattern: &syn::Pat, body: &TokenStream) -> bool {
    scan::mentions(quote!(#pattern), &|bound: &str| {
        !bound.starts_with(char::is_uppercase)
            && scan::mentions(body.clone(), &|name: &str| name == bound)
    })
}

/// A compiler warning at `span`: a procedural macro has no other way to give
/// one than the use of a deprecated item.
fn warning(span: Span, note: &str) -> TokenStream {
    let function = Ident::new(
        "memoize_leaves_this_out",
        span.resolved_at(Span::call_site()),
    );
    let call = quote_spanned!(span=> #function(););
    quote! {
        {
            #[deprecated(note = #note)]
            fn #function() {}
            #call
        }
    }
}
