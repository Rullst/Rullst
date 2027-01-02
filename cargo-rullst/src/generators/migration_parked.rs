//! Migrations that `src/migrations/mod.rs` names only in a comment: the project
//! commented their lines out, so the commands do not register them again.

use super::{functions, line_elsewhere, line_of};
use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use std::ops::Range;

/// The line of the comment that names `module`, when `get_migrations()` and the
/// rest of the code do not.
pub(super) fn commented_line(source: &str, file: &syn::File, module: &str) -> Option<usize> {
    let listed = functions(file)
        .iter()
        .any(|function| line_of(function.block.to_token_stream(), module).is_some());
    if listed || line_elsewhere(file, module).is_some() {
        return None;
    }
    let mut code = Vec::new();
    collect(file.to_token_stream(), &mut code);
    source
        .match_indices(module)
        .map(|(at, _)| at..at + module.len())
        .find(|place| {
            is_whole_name(source, place) && !code.iter().any(|token| token.contains(&place.start))
        })
        .and_then(|place| source.get(..place.start))
        .map(|before| before.matches('\n').count() + 1)
}

/// `modules` without the ones the file names only in a comment.
pub(super) fn without_commented(source: &str, file: &syn::File, modules: &[String]) -> Vec<String> {
    let active = |module: &&String| commented_line(source, file, module).is_none();
    modules.iter().filter(active).cloned().collect()
}

fn is_whole_name(source: &str, place: &Range<usize>) -> bool {
    let in_name = |character: char| character.is_alphanumeric() || character == '_';
    let before = source
        .get(..place.start)
        .and_then(|text| text.chars().last());
    let after = source.get(place.end..).and_then(|text| text.chars().next());
    !before.is_some_and(in_name) && !after.is_some_and(in_name)
}

/// The places of the names and literals of the code. A documentation comment is
/// a literal; every other comment is in none of them.
fn collect(tokens: TokenStream, places: &mut Vec<Range<usize>>) {
    for token in tokens {
        match token {
            TokenTree::Group(group) => collect(group.stream(), places),
            TokenTree::Ident(ident) => places.push(ident.span().byte_range()),
            TokenTree::Literal(literal) => places.push(literal.span().byte_range()),
            TokenTree::Punct(_) => {}
        }
    }
}
