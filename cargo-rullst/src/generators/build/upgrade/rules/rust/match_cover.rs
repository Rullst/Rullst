//! Which arm patterns of a `match` without a top-level catch-all still list
//! an enum's variants one by one. A pattern that names the enum inside a
//! constructor that another arm already matches whole, such as
//! `Err(AgeError::MethodNotAllowed)` beside `Err(_)`, does not: the other arm
//! covers every variant, including one a later release adds.

use super::{catches_all, mentions};
use quote::ToTokens;
use syn::{Arm, Pat};

/// Whether an arm pattern names `name` in a place that no unguarded arm of
/// `arms` covers whole. A guard (`x if x == Kind::A`) is not read: the
/// compiler never counts it towards exhaustiveness.
pub(super) fn names_uncovered(pattern: &Pat, name: &str, arms: &[Arm]) -> bool {
    if let Pat::Guard(guarded) = pattern {
        return names_uncovered(&guarded.pat, name, arms);
    }
    alternatives(pattern).into_iter().any(|case| {
        mentions(case.to_token_stream(), name)
            && !arms.iter().any(|arm| subsumes(&arm.pat, case, name))
    })
}

/// The top-level alternatives of a pattern (`A | B`, also in parentheses).
fn alternatives(pattern: &Pat) -> Vec<&Pat> {
    match pattern {
        Pat::Or(or) => or.cases.iter().flat_map(alternatives).collect(),
        Pat::Paren(inner) => alternatives(&inner.pat),
        _ => vec![pattern],
    }
}

/// Whether `cover` matches every value `pattern` matches, whatever variants
/// `name` gains. A constructor that names `name` never counts: a pattern of
/// one of its variants does not cover another one. Neither does an arm with
/// a guard (`Pat::Guard`), which is left to the final `false`.
fn subsumes(cover: &Pat, pattern: &Pat, name: &str) -> bool {
    if catches_all(cover) {
        return true;
    }
    match (unwrap(cover), unwrap(pattern)) {
        (Pat::Or(or), _) => or.cases.iter().any(|case| subsumes(case, pattern, name)),
        (cover, pattern)
            if !mentions(pattern.to_token_stream(), name) && same_tokens(cover, pattern) =>
        {
            true
        }
        (Pat::TupleStruct(cover), Pat::TupleStruct(pattern)) => {
            same_constructor(&cover.path, &pattern.path, name)
                && elements(&cover.elems, &pattern.elems, name)
        }
        (Pat::Tuple(cover), Pat::Tuple(pattern)) => elements(&cover.elems, &pattern.elems, name),
        (Pat::Struct(cover), Pat::Struct(pattern)) => {
            same_constructor(&cover.path, &pattern.path, name)
                && cover.fields.iter().all(|field| {
                    match pattern
                        .fields
                        .iter()
                        .find(|other| other.member == field.member)
                    {
                        Some(other) => subsumes(&field.pat, &other.pat, name),
                        None => catches_all(&field.pat),
                    }
                })
        }
        _ => false,
    }
}

/// The pattern inside parentheses or a reference.
fn unwrap(pattern: &Pat) -> &Pat {
    match pattern {
        Pat::Paren(inner) => unwrap(&inner.pat),
        Pat::Reference(inner) => unwrap(&inner.pat),
        _ => pattern,
    }
}

fn same_tokens(left: &Pat, right: &Pat) -> bool {
    left.to_token_stream().to_string() == right.to_token_stream().to_string()
}

/// The same variant or struct (`Err` and `Result::Err` alike: the arms of one
/// `match` share a type), not one of `name` itself.
fn same_constructor(cover: &syn::Path, pattern: &syn::Path, name: &str) -> bool {
    !mentions(cover.to_token_stream(), name)
        && cover.segments.last().map(|segment| &segment.ident)
            == pattern.segments.last().map(|segment| &segment.ident)
}

/// Element-wise cover of a tuple or tuple-struct pattern: every element of
/// `cover` is `_`, a binding or `..`, or both have the same arity without
/// `..` and each element covers its counterpart.
fn elements<P>(
    cover: &syn::punctuated::Punctuated<Pat, P>,
    pattern: &syn::punctuated::Punctuated<Pat, P>,
    name: &str,
) -> bool {
    if cover
        .iter()
        .all(|element| catches_all(element) || matches!(element, Pat::Rest(_)))
    {
        return true;
    }
    let has_rest = |elements: &syn::punctuated::Punctuated<Pat, P>| {
        elements
            .iter()
            .any(|element| matches!(element, Pat::Rest(_)))
    };
    !has_rest(cover)
        && !has_rest(pattern)
        && cover.len() == pattern.len()
        && cover
            .iter()
            .zip(pattern.iter())
            .all(|(cover, pattern)| subsumes(cover, pattern, name))
}
