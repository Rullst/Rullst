//! Expansion of `#[memoize]`; see the attribute's documentation in `lib.rs`.
//!
//! Until 13.1.0-rc.2 the expansion kept only the visibility, name, named
//! parameters and result of a function. What the body uses is kept now, or
//! refused where a cached value could be wrong; it did not compile before. A
//! part that nothing uses did compile without it, so it is still left out:
//! callers written for the function without it must keep compiling.

mod scan;

use proc_macro2::{Ident, Span, TokenStream};
use quote::{ToTokens, format_ident, quote};
use syn::spanned::Spanned;

pub(crate) fn expand_memoize(input_fn: &syn::ItemFn) -> TokenStream {
    let sig = &input_fn.sig;
    let body = &input_fn.block;
    let body_tokens: TokenStream = body.stmts.iter().map(ToTokens::to_token_stream).collect();

    if let Some(receiver) = sig.receiver()
        && scan::uses_receiver(body_tokens.clone())
    {
        let error = syn::Error::new(
            receiver.self_token.span(),
            "`#[memoize]` cannot cache a method: the result can depend on `self`, which is \
             not part of the cache key; memoize a function that takes the values it needs as \
             arguments, and call it from the method",
        )
        .to_compile_error();
        // The method itself stays, so that its callers get no errors.
        return quote!(#error #input_fn);
    }
    let asyncness = sig.asyncness.filter(|_| scan::awaits(body_tokens.clone()));
    let unsafety = match &sig.safety {
        syn::Safety::Unsafe(token) => Some(token),
        _ => None,
    };
    let (generics, where_clause) = generics(sig, body, &body_tokens);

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
        }
    }

    let name = &sig.ident;
    let vis = &input_fn.vis;
    let kept = input_fn
        .attrs
        .iter()
        .filter(|attribute| !needs_a_dropped_part(attribute, sig));
    let attributes = kept.map(|attribute| {
        // `#![..]` inside the body is written before the function here.
        let mut attribute = attribute.clone();
        attribute.style = syn::AttrStyle::Outer;
        attribute
    });
    let output_type = match &sig.output {
        syn::ReturnType::Default => quote!(()),
        syn::ReturnType::Type(_, ty) => quote!(#ty),
    };
    // Names of their own, so that a parameter called `result` stays itself.
    let local = |name: &str| Ident::new(name, Span::mixed_site());
    let (cache_key, arguments) = (local("cache_key"), local("arguments"));
    let (cached, result) = (local("cached"), local("result"));

    quote! {
        #(#attributes)*
        #vis #asyncness #unsafety fn #name #generics (#(#parameters),*) -> #output_type
        #where_clause
        {
            // The key is the type of a closure written here, which identifies
            // this function and its instance (`parse::<u8>("1")` and
            // `parse::<i64>("1")` have the same arguments), and the serialized
            // arguments.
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
            .map(|#arguments| rullst::cache::memory::MemoKey::new(&|| {}, &#arguments));

            // The store is locked inside `recall` and `remember` only, never
            // while the body runs or awaits.
            if let Some(#cache_key) = &#cache_key {
                if let Some(#cached) = rullst::cache::memory::recall::<#output_type>(#cache_key) {
                    return #cached;
                }
            }

            // Otherwise, execute the function
            let #result: #output_type = {
                #(#bindings)*
                #body
            };

            // Store it, unless reading it back would change it.
            if let Some(#cache_key) = #cache_key {
                rullst::cache::memory::remember(#cache_key, &#result);
            }

            #result
        }
    }
}

/// Whether `attribute` would go wrong, or break a caller, without a part that
/// is left out or was before: an exported name without the ABI written next to
/// it, and `target_feature`, which makes a safe function unsafe to call.
fn needs_a_dropped_part(attribute: &syn::Attribute, sig: &syn::Signature) -> bool {
    scan::mentions(attribute.meta.to_token_stream(), &|name: &str| match name {
        "no_mangle" | "export_name" => sig.abi.is_some(),
        "target_feature" => !matches!(sig.safety, syn::Safety::Unsafe(_)),
        _ => false,
    })
}

/// The generic parameters and `where` clause to keep. Type and const
/// parameters that nothing but their own bounds names are left out together.
fn generics(
    sig: &syn::Signature,
    block: &syn::Block,
    body: &TokenStream,
) -> (syn::Generics, Option<syn::WhereClause>) {
    let mut generics = sig.generics.clone();
    let where_clause = generics.where_clause.take();
    let names: Vec<String> = generics
        .params
        .iter()
        .filter_map(|parameter| match parameter {
            syn::GenericParam::Type(parameter) => Some(&parameter.ident),
            syn::GenericParam::Const(parameter) => Some(&parameter.ident),
            syn::GenericParam::Lifetime(_) => None,
        })
        .map(scan::name_of)
        .collect();
    let (inputs, output) = (&sig.inputs, &sig.output);
    let known = |name: &str| names.iter().any(|known| known == name);
    // An item of the block hides a const parameter in all of it.
    let hidden = |name: &str| {
        generics.params.iter().any(|parameter| {
            matches!(parameter, syn::GenericParam::Const(parameter)
                if scan::name_of(&parameter.ident) == name && defines_const(block, name))
        })
    };
    if names.is_empty()
        || scan::mentions(quote!(#inputs #output), &known)
        || scan::body_mentions(body.clone(), &|name: &str| known(name) && !hidden(name))
    {
        return (generics, where_clause);
    }
    generics.params = generics
        .params
        .into_iter()
        .filter(|parameter| matches!(parameter, syn::GenericParam::Lifetime(_)))
        .collect();
    (generics, None)
}

/// Whether `block` itself has a `const` item called `name`. One with an
/// attribute does not count, because a `cfg` can remove it.
fn defines_const(block: &syn::Block, name: &str) -> bool {
    block.stmts.iter().any(|statement| {
        matches!(statement, syn::Stmt::Item(syn::Item::Const(item))
            if item.attrs.is_empty() && scan::name_of(&item.ident) == name)
    })
}

/// Whether the body names something that `pattern` binds. A pattern's types
/// and variants start with an upper-case letter.
fn binds_a_used_name(pattern: &syn::Pat, body: &TokenStream) -> bool {
    scan::mentions(quote!(#pattern), &|bound: &str| {
        !bound.starts_with(char::is_uppercase)
            && scan::body_mentions(body.clone(), &|name: &str| name == bound)
    })
}
