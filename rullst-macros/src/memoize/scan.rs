//! What a memoized function's tokens use. Macro arguments are searched like
//! any other tokens, because `syn` does not parse them.

use proc_macro2::{Delimiter, TokenStream, TokenTree};

/// Macros that await their arguments without an `await` of their own there.
const AWAITING_MACROS: [&str; 4] = ["join", "try_join", "select", "select_biased"];

/// Whether `tokens` hold an identifier that `matches`, at any depth.
pub(super) fn mentions(tokens: TokenStream, matches: &impl Fn(&str) -> bool) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(ident) => matches(&ident.to_string()),
        TokenTree::Group(group) => mentions(group.stream(), matches),
        _ => false,
    })
}

/// Whether the function itself awaits: an `await`, or a macro that awaits its
/// arguments, outside `async` blocks and closures and outside nested items.
pub(super) fn awaits(tokens: TokenStream) -> bool {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    let mut index = 0;
    while let Some(token) = tokens.get(index) {
        match token {
            TokenTree::Group(group) if awaits(group.stream()) => return true,
            TokenTree::Ident(ident) => {
                let name = ident.to_string();
                if name == "async" || starts_item(&name, tokens.get(index + 1)) {
                    index = end_of(&tokens, index, name == "async");
                    continue;
                }
                if name == "await"
                    || (AWAITING_MACROS.contains(&name.as_str())
                        && is_punct(tokens.get(index + 1), '!'))
                {
                    return true;
                }
            }
            _ => {}
        }
        index += 1;
    }
    false
}

/// Whether the function uses its receiver: a `self` outside nested items that
/// is not a path (`self::helper`) or an import (`use a::{self, B}`).
pub(super) fn uses_receiver(tokens: TokenStream) -> bool {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    let mut index = 0;
    while let Some(token) = tokens.get(index) {
        match token {
            TokenTree::Group(group) if uses_receiver(group.stream()) => return true,
            TokenTree::Ident(ident) => {
                let name = ident.to_string();
                if starts_item(&name, tokens.get(index + 1)) {
                    index = end_of(&tokens, index, false);
                    continue;
                }
                let path =
                    is_punct(tokens.get(index + 1), ':') && is_punct(tokens.get(index + 2), ':');
                if name == "self" && !path {
                    return true;
                }
            }
            _ => {}
        }
        index += 1;
    }
    false
}

fn is_punct(token: Option<&TokenTree>, expected: char) -> bool {
    matches!(token, Some(TokenTree::Punct(punct)) if punct.as_char() == expected)
}

/// Whether `name` starts a nested item with its own `self` and `await`. A
/// function pointer type (`fn(i32)`) is not an item.
fn starts_item(name: &str, next: Option<&TokenTree>) -> bool {
    match name {
        "fn" => matches!(next, Some(TokenTree::Ident(_))),
        "impl" | "trait" | "mod" | "use" => true,
        _ => false,
    }
}

/// The index after the item or `async` expression that starts at `index`: its
/// first brace group, or its closing `;` (or `,` for an expression).
fn end_of(tokens: &[TokenTree], index: usize, expression: bool) -> usize {
    let length = tokens[index..].iter().position(|token| match token {
        TokenTree::Group(group) => group.delimiter() == Delimiter::Brace,
        TokenTree::Punct(punct) => punct.as_char() == ';' || (expression && punct.as_char() == ','),
        _ => false,
    });
    length.map_or(tokens.len(), |length| index + length + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(source: &str) -> TokenStream {
        source.parse().expect("tokens")
    }

    #[test]
    fn only_an_await_of_the_function_itself_counts() {
        for (source, expected) in [
            ("load(id).await", true),
            ("{ if a { b.await } }", true),
            ("vec![load(id).await]", true),
            ("tokio::join!(a, b)", true),
            ("futures::select! { x = a => x }", true),
            ("join(a, b)", false),
            ("1 + 1", false),
            ("let later = async { load(id).await }; 1", false),
            ("let later = async move { load(id).await }; x.await", true),
            ("run(async |id| load(id).await, 1)", false),
            ("run(async |id| load(id).await, x.await)", true),
            ("async fn inner() { x.await } 1", false),
            ("async fn inner() { x.await } inner().await", true),
            ("let f: fn(i32) = g; f.await", true),
        ] {
            assert_eq!(awaits(tokens(source)), expected, "{source}");
        }
    }

    #[test]
    fn a_receiver_is_told_from_paths_imports_and_nested_items() {
        for (source, expected) in [
            ("self.total", true),
            ("{ format!(\"{}\", self.total) }", true),
            ("Self::compute(self)", true),
            ("self::helper(1)", false),
            ("use a::{self, B}; B::new()", false),
            ("use a::{self, B}; self.x", true),
            ("impl X { fn f(&self) { self.y } } 1", false),
            ("fn inner(x: i32) { x } inner(self.x)", true),
            ("Self::compute(1)", false),
        ] {
            assert_eq!(uses_receiver(tokens(source)), expected, "{source}");
        }
    }

    #[test]
    fn identifiers_are_found_at_any_depth() {
        let is_t = |name: &str| name == "T";
        assert!(mentions(tokens("Vec<(u8, [T; 2])>"), &is_t));
        assert!(!mentions(tokens("Vec<(u8, [U; 2])>"), &is_t));
    }
}
