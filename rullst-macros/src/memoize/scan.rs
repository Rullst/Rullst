//! What a memoized function's tokens use. Macro arguments are searched like
//! any other tokens, because `syn` does not parse them. They can be the text
//! of `html!`, where `use`, `type`, `mod` or `async` is a word of a sentence and
//! hides nothing.

use proc_macro2::{Delimiter, Group, Ident, Literal, TokenStream, TokenTree};

/// Macros that await their arguments without an `await` of their own there,
/// and the crates they come from. Without its crate, such a name can be the
/// application's own macro, which awaits nothing.
const AWAITING_MACROS: [&str; 4] = ["join", "try_join", "select", "select_biased"];
const AWAITING_CRATES: [&str; 3] = ["tokio", "futures", "futures_util"];

/// Macros that evaluate every argument, so that a `self` among them is used.
/// The compiler itself refuses a `self` that another macro uses.
const EVALUATING_MACROS: [&str; 23] = [
    "assert",
    "assert_eq",
    "assert_ne",
    "dbg",
    "debug_assert",
    "debug_assert_eq",
    "debug_assert_ne",
    "eprint",
    "eprintln",
    "format",
    "format_args",
    "html",
    "json",
    "matches",
    "panic",
    "print",
    "println",
    "todo",
    "unimplemented",
    "unreachable",
    "vec",
    "write",
    "writeln",
];

/// Where tokens are written.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Body,
    /// In a macro of [`EVALUATING_MACROS`]: Rust code.
    Arguments,
    /// In `html!`, whose text can hold any word, or in an unknown macro.
    Text,
}

impl Place {
    fn inside(name: &Ident) -> Self {
        if name != "html" && EVALUATING_MACROS.iter().any(|known| name == known) {
            Self::Arguments
        } else {
            Self::Text
        }
    }
}

/// What to do with a token.
enum Step<'a> {
    Found,
    /// Search inside it if it is a group, then go on after it.
    Enter,
    /// Go on with these tokens.
    Resume(&'a [TokenTree]),
}

/// Whether `step`, which gets each token and those after it, finds something.
fn search(
    tokens: TokenStream,
    step: &impl for<'a> Fn(&'a TokenTree, &'a [TokenTree]) -> Step<'a>,
) -> bool {
    let tokens: Vec<TokenTree> = tokens.into_iter().collect();
    let mut rest = tokens.as_slice();
    while let Some((token, after)) = rest.split_first() {
        rest = match (step(token, after), token) {
            (Step::Found, _) => return true,
            (Step::Enter, TokenTree::Group(group)) if search(group.stream(), step) => return true,
            (Step::Enter, _) => after,
            (Step::Resume(tokens), _) => tokens,
        };
    }
    false
}

/// `ident` without the `r#` of a raw identifier, which names the same thing.
pub(super) fn name_of(ident: &Ident) -> String {
    let name = ident.to_string();
    name.strip_prefix("r#").map_or(name.clone(), str::to_owned)
}

/// Whether `tokens` hold an identifier that `matches`, at any depth.
pub(super) fn mentions(tokens: TokenStream, matches: &impl Fn(&str) -> bool) -> bool {
    search(tokens, &|token, _| match token {
        TokenTree::Ident(ident) if matches(&name_of(ident)) => Step::Found,
        _ => Step::Enter,
    })
}

/// Whether a function body holds a name that `matches`, outside nested items,
/// which cannot use the function's own names. Inside a macro a string may be a
/// format string, so the names in its `{name}` count too.
pub(super) fn body_mentions(tokens: TokenStream, matches: &impl Fn(&str) -> bool) -> bool {
    names_in_body(tokens, Place::Body, matches)
}

fn names_in_body(tokens: TokenStream, place: Place, matches: &impl Fn(&str) -> bool) -> bool {
    search(tokens, &|token, after| match token {
        TokenTree::Ident(ident) => match macro_arguments(ident, after) {
            _ if matches(&name_of(ident)) => Step::Found,
            Some((arguments, _))
                if names_in_body(arguments.clone(), Place::inside(ident), matches) =>
            {
                Step::Found
            }
            Some((_, after)) => Step::Resume(after),
            None if place != Place::Text && starts_item(ident, after) => {
                Step::Resume(after_item(after))
            }
            None => Step::Enter,
        },
        TokenTree::Literal(literal) if place != Place::Body && names_inline(literal, matches) => {
            Step::Found
        }
        _ => Step::Enter,
    })
}

/// Whether the function itself awaits: an `await`, or a macro that awaits its
/// arguments, outside `async` blocks and closures and outside nested items.
pub(super) fn awaits(tokens: TokenStream) -> bool {
    awaits_in(tokens, false)
}

fn awaits_in(tokens: TokenStream, in_html: bool) -> bool {
    search(tokens, &|token, after| match token {
        TokenTree::Ident(ident) if ident == "await" || names_awaiting_macro(ident, after) => {
            Step::Found
        }
        TokenTree::Ident(_) if in_html => Step::Enter,
        // Arguments that start with an `async` block or closure are code.
        TokenTree::Group(group) if in_html && starts_with_async(group) => {
            if awaits_in(group.stream(), false) {
                Step::Found
            } else {
                Step::Resume(after)
            }
        }
        TokenTree::Ident(ident) if ident == "html" => match macro_arguments(ident, after) {
            Some((arguments, _)) if awaits_in(arguments.clone(), true) => Step::Found,
            _ => Step::Enter,
        },
        TokenTree::Ident(ident) if ident == "async" => Step::Resume(after_async(after)),
        TokenTree::Ident(ident) if starts_item(ident, after) => Step::Resume(after_item(after)),
        _ => Step::Enter,
    })
}

/// Whether `group` is `(async {..`, `(async |..` or one of them with `move`. In
/// `(async jobs: ..)` the word is text.
fn starts_with_async(group: &Group) -> bool {
    let tokens: Vec<TokenTree> = group.stream().into_iter().take(3).collect();
    let code = |token: &TokenTree| is_brace(token) || is_punct(token, '|');
    group.delimiter() == Delimiter::Parenthesis
        && match tokens.as_slice() {
            [TokenTree::Ident(word), TokenTree::Ident(keyword), token] => {
                word == "async" && keyword == "move" && code(token)
            }
            [TokenTree::Ident(word), token, ..] => word == "async" && code(token),
            _ => false,
        }
}

/// Whether the function uses its receiver: a `self` outside nested items that
/// is not a path (`self::helper`) or an import (`use a::{self, B}`).
pub(super) fn uses_receiver(tokens: TokenStream) -> bool {
    receiver_in(tokens, Place::Body)
}

fn receiver_in(tokens: TokenStream, place: Place) -> bool {
    search(tokens, &|token, after| match token {
        TokenTree::Ident(ident) if ident == "self" => match after {
            [first, second, ..] if is_punct(first, ':') && is_punct(second, ':') => Step::Enter,
            _ => Step::Found,
        },
        TokenTree::Ident(ident) if place != Place::Text && starts_item(ident, after) => {
            Step::Resume(after_item(after))
        }
        TokenTree::Ident(ident) => match macro_arguments(ident, after) {
            Some((arguments, after)) => {
                let evaluated = EVALUATING_MACROS.iter().any(|name| ident == name);
                if evaluated && receiver_in(arguments, Place::inside(ident)) {
                    Step::Found
                } else {
                    Step::Resume(after)
                }
            }
            None => Step::Enter,
        },
        TokenTree::Literal(literal)
            if place != Place::Body && names_inline(literal, &|name| name == "self") =>
        {
            Step::Found
        }
        _ => Step::Enter,
    })
}

/// The arguments of the macro call that `ident` starts, and what follows it. A
/// keyword before `!(..)`, as in `if !(a)`, is not a macro.
fn macro_arguments<'a>(
    ident: &Ident,
    after: &'a [TokenTree],
) -> Option<(TokenStream, &'a [TokenTree])> {
    match after {
        [bang, TokenTree::Group(arguments), after @ ..]
            if is_punct(bang, '!') && syn::parse_str::<Ident>(&ident.to_string()).is_ok() =>
        {
            Some((arguments.stream(), after))
        }
        _ => None,
    }
}

/// Whether `literal` is a string that names, as a format string does in
/// `{name}`, `{name:?}`, `{:width$}` and `{:.precision$}`, one that `matches`.
fn names_inline(literal: &Literal, matches: &impl Fn(&str) -> bool) -> bool {
    let Ok(text) = syn::parse2::<syn::LitStr>(TokenTree::from(literal.clone()).into()) else {
        return false;
    };
    let text = text.value().replace("{{", "");
    text.split('{').skip(1).any(|field| {
        let field = field.split('}').next().unwrap_or_default();
        let (name, spec) = field.split_once(':').unwrap_or((field, ""));
        let counts = spec.rsplit_once('$').map_or("", |(counts, _)| counts);
        matches(name.trim())
            || counts.split('$').any(|count| {
                let name = |character: char| character == '_' || character.is_alphanumeric();
                let count = count.rsplit(|character| !name(character)).next();
                // `{:08$}` and the `0` of `{:0width$}` are flags and positions.
                count.is_some_and(|count| matches(count.trim_start_matches(char::is_numeric)))
            })
    })
}

fn is_punct(token: &TokenTree, expected: char) -> bool {
    matches!(token, TokenTree::Punct(punct) if punct.as_char() == expected)
}

/// Whether `ident` starts `tokio::join!` or another macro that awaits.
fn names_awaiting_macro(ident: &Ident, after: &[TokenTree]) -> bool {
    let [first, second, TokenTree::Ident(name), bang, ..] = after else {
        return false;
    };
    is_punct(first, ':')
        && is_punct(second, ':')
        && is_punct(bang, '!')
        && AWAITING_CRATES.iter().any(|known| ident == known)
        && AWAITING_MACROS.iter().any(|known| name == known)
}

/// Whether `ident` starts a nested item, which has its own `self`, `await` and
/// parameters. A function pointer type (`fn(i32)`) is not an item.
fn starts_item(ident: &Ident, after: &[TokenTree]) -> bool {
    match ident.to_string().as_str() {
        "fn" | "struct" | "enum" | "type" => matches!(after, [TokenTree::Ident(_), ..]),
        "impl" | "trait" | "mod" | "use" => true,
        _ => false,
    }
}

/// What follows an item: its first brace group or its `;` ends it.
fn after_item(tokens: &[TokenTree]) -> &[TokenTree] {
    let ends = |token: &TokenTree| is_brace(token) || is_punct(token, ';');
    tokens.splitn(2, ends).nth(1).unwrap_or_default()
}

/// What follows an `async` block, function or closure, given what is after
/// its `async`. A closure without braces goes on up to the `,` or `;`.
fn after_async(tokens: &[TokenTree]) -> &[TokenTree] {
    // The `move` of a closure.
    let parameters = match tokens {
        [TokenTree::Ident(_), after @ ..] => after,
        _ => tokens,
    };
    let bar = |token: &TokenTree| is_punct(token, '|');
    let Some((_, parameters)) = parameters.split_first().filter(|(first, _)| bar(first)) else {
        return after_item(tokens);
    };
    let body = parameters.splitn(2, bar).nth(1).unwrap_or_default();
    match body {
        // A result type may hold a `,`; braces follow it.
        [first, second, ..] if is_punct(first, '-') && is_punct(second, '>') => after_item(body),
        _ => after_expression(body),
    }
}

/// What follows the first `,` or `;` that is not in the generics of a `::<..>`.
fn after_expression(mut tokens: &[TokenTree]) -> &[TokenTree] {
    while let Some((token, after)) = tokens.split_first() {
        if is_punct(token, ',') || is_punct(token, ';') {
            return after;
        }
        tokens = match tokens {
            [first, second, third, generics @ ..]
                if is_punct(first, ':') && is_punct(second, ':') && is_punct(third, '<') =>
            {
                after_generics(generics)
            }
            _ => after,
        };
    }
    tokens
}

/// What follows the `>` that closes the generics that `tokens` start in, or
/// `tokens` themselves when nothing closes them. The `>` of `->` does not.
fn after_generics(tokens: &[TokenTree]) -> &[TokenTree] {
    let (mut open, mut arrow, mut rest) = (1, false, tokens);
    while let Some((token, after)) = rest.split_first() {
        if is_punct(token, '<') {
            open += 1;
        } else if is_punct(token, '>') && !arrow {
            open -= 1;
        }
        if open == 0 {
            return after;
        }
        arrow = is_punct(token, '-');
        rest = after;
    }
    tokens
}

fn is_brace(token: &TokenTree) -> bool {
    matches!(token, TokenTree::Group(group) if group.delimiter() == Delimiter::Brace)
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
            ("::tokio::try_join!(a, b)", true),
            ("tokio::pin!(a)", false),
            ("tokio::join(a, b)", false),
            ("tokio.x.join!(a)", false),
            ("tokio:x join!(a)", false),
            // The application's own macros.
            ("join!(a, b)", false),
            ("own::join!(a, b)", false),
            ("join(a, b)", false),
            ("1 + 1", false),
            ("let later = async { load(id).await }; 1", false),
            ("let later = async move { load(id).await }; x.await", true),
            ("run(async |id| load(id).await, 1)", false),
            ("run(async |id| load(id).await, x.await)", true),
            ("run(async |P { x }: P| x.await)", false),
            ("run(async move |P { x }: P| { x.await }, y.await)", true),
            ("run(async move |P { x }: P| { x.await }, 1)", false),
            ("run(async |x| -> u8 { x.await }, 1)", false),
            ("run(async |x| -> Pair<u8, u8> { x.await }, 1)", false),
            // The generics of the body may hold a `,`.
            ("run(async |x| own::<u8, u8>(x).await, 1)", false),
            ("run(async |x| own::<u8, u8>(x).await, y.await)", true),
            ("run(async |x| own::<A<u8, B<u8>>, u8>(x).await, 1)", false),
            ("run(async |x| own::<A<u8>, u8>(x), y.await)", true),
            ("run(async |x| own::<fn(u8) -> u8, u8>(x).await, 1)", false),
            ("run(async |x| own::<u8,>(x).await, 1)", false),
            ("run(async |x| own::<u8>(x); y.await)", true),
            ("run(async |x| x::<u8, y.await)", true),
            ("run(async |x| x < 1, y.await > 2)", true),
            ("run(async |x| x:<u8, y.await>(1))", true),
            ("fn inner() { own!(x.await) } 1", false),
            ("use a::{b, c}; x.await", true),
            // A word of `html!` text, and an SVG element.
            ("html! { <p>Please use {load(a).await} now</p> }", true),
            ("html! { <p>Please use {load(a).await}; bye</p> }", true),
            ("html! { <use href={load(a).await}/> }", true),
            ("html! { <p>1</p> }", false),
            ("html! { <p>1</p> } fn inner() { own!(x.await) }", false),
            ("html; async { x.await }", false),
            // Arguments inside `html!`.
            ("html! { <p>{block(async move { x.await })}</p> }", false),
            ("html! { <p>{run(f(async |x| x.await), 1)}</p> }", false),
            ("html! { <p>{run(async { x.await }, y.await)}</p> }", true),
            ("html! { <p>{run(async { 1 }).await}</p> }", true),
            ("html! { <p>{run(async || { x.await })}</p> }", false),
            ("html! { <p>{run(async move || { x.await })}</p> }", false),
            // Text in parentheses, unless it reads as code.
            ("html! { <p>Queue (async jobs: {load(a).await})</p> }", true),
            ("html! { <p>(async jobs {load(a).await})</p> }", true),
            ("html! { <p>(async: {load(a).await})</p> }", true),
            ("html! { <p>(jobs {load(a).await})</p> }", true),
            ("html! { <p>(then move {async { x.await }})</p> }", true),
            ("html! { <p>(async move {load(a).await})</p> }", false),
            ("html! { <p>{async { x.await }}</p> }", true),
            ("html! { <p>{run(load(a).await)}</p> }", true),
            ("vec![async { x.await }]", false),
            ("run(async |x| -x.await, 1)", false),
            ("run(async |x| -x.await, y.await)", true),
            ("run(async |x| -x.await, { y.await })", true),
            ("run(async |x| x > { 1 }, y.await, {})", true),
            ("let f = async |x| x.await; 1", false),
            ("let f = async |x| x.await; f(1).await", true),
            ("run(async || { x.await })", false),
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
            ("a(self : b)", true),
            ("a(self, ::b)", true),
            ("format!(\"{self}\")", true),
            ("std::write!(f, \"{self:?}\")", true),
            ("format!(\"{{self}}\")", false),
            ("format!(\"{other}\")", false),
            ("html! { <use href={self.x}/> }", true),
            ("impl X { fn f(&self) { self.y } } self.x", true),
            ("use a::{b::{self}, c}; 1", false),
            ("\"{self}\"", false),
            ("own!(self)", false),
            ("own!(1); self.x", true),
            ("own!(\"{self}\")", false),
            ("vec![own!(self), 1]", false),
            (
                "format!(\"{}\", { impl L { fn g(&self) { self.0 } } 1 })",
                false,
            ),
            (
                "format!(\"{}\", { impl L { fn g(&self) { self.0 } } self.0 })",
                true,
            ),
            ("vec![1, self.x]", true),
            ("if !(self.x) { 1 } else { 2 }", true),
            ("a != (self.x)", true),
            ("struct S(u8); self.x", true),
        ] {
            assert_eq!(uses_receiver(tokens(source)), expected, "{source}");
        }
    }

    #[test]
    fn identifiers_are_found_at_any_depth() {
        let is_t = |name: &str| name == "T";
        assert!(mentions(tokens("Vec<(u8, [T; 2])>"), &is_t));
        assert!(mentions(tokens("impl Fn(T)"), &is_t));
        assert!(!mentions(tokens("Vec<(u8, [U; 2])>"), &is_t));
        assert!(mentions(tokens("r#type"), &|name| name == "type"));
    }

    #[test]
    fn a_body_names_things_in_format_strings_and_not_in_nested_items() {
        for (source, expected) in [
            ("a", true),
            ("{ [1, a] }", true),
            ("r#a", true),
            ("own!(a)", true),
            ("b!(1); a", true),
            ("if !(a) { 1 }", true),
            // Format strings.
            ("format!(\"{a}\")", true),
            ("format!(r#\"x {a:?}\"#)", true),
            ("format!(\"{b} { a }\")", true),
            ("format!(\"{:a$}\", 1)", true),
            ("format!(\"{b:>0a$.c$}\")", true),
            ("format!(\"{b:.a$}\")", true),
            ("format!(\"{b:c$.a$?}\")", true),
            ("vec![(1, format!(\"{a}\"))]", true),
            ("format!(\"{{{a}}}\")", true),
            ("format!(\"{{a}}\")", false),
            ("format!(\"a {b:a} {ab} {b:ba$}\")", false),
            ("format!(\"{}\", b)", false),
            ("format!(b\"{a}\")", false),
            // Not in a macro, so not a format string.
            ("\"{a}\"", false),
            // `use` is a word of `html!` text, and an SVG element.
            ("html! { <svg><use href={a}/></svg> }", true),
            ("html! { <p>Please use {a} now</p> }", true),
            ("html! { <p>use {a}; bye</p> }", true),
            ("html! { <p>We use: {a}; bye</p> }", true),
            ("html! { <p>use :x {a}; bye</p> }", true),
            ("html! { <p>use x: {a}; bye</p> }", true),
            ("html! { <p>To use a</p> }", true),
            ("use x::{a, b}; 1", false),
            ("use x::a; 1", false),
            ("use x::b; a", true),
            // Items cannot name what is outside them.
            ("fn g<a>(x: a) -> a { x } 1", false),
            ("fn g() {} a", true),
            ("vec![{ fn g<a>(t: a) -> a { t } g(1) }]", false),
            ("vec![{ fn g<a>(t: a) -> a { t } g(a) }]", true),
            ("html! { <p>{vec![{ fn g<a>(t: a) {} 1 }]}</p> }", false),
            // The words of an unknown macro.
            ("own!(The type of {a})", true),
            ("struct S<a>(a); 1", false),
            ("enum E<a> { X(a) } 1", false),
            ("impl<a> S<a> {} 1", false),
            ("trait R<a> {} 1", false),
            ("mod a {} 1", false),
            ("type X<a> = [a; 2]; a", true),
            ("type X<a> = [a; 2]; 1", false),
            ("let f: fn(a) = g;", true),
            ("x.fn_type(a)", true),
        ] {
            let found = body_mentions(tokens(source), &|name| name == "a");
            assert_eq!(found, expected, "{source}");
        }
    }

    #[test]
    fn a_word_of_html_text_hides_nothing_after_it() {
        let html = |text: &str| tokens(&format!("html! {{ <p>{text}</p> }}"));
        for words in [
            "Please use",
            "The type of",
            "The mod",
            "The fn name",
            "The enum value",
            "The struct field",
            "The impl",
            "The trait",
            "An async",
        ] {
            let awaited = html(&format!("{words} {{load(a).await}} now"));
            assert!(awaits(awaited.clone()), "{words}");
            assert!(body_mentions(awaited, &|name| name == "a"), "{words}");
            let receiver = html(&format!("{words} {{self.x}} now"));
            assert!(uses_receiver(receiver), "{words}");
        }
    }

    #[test]
    fn a_nested_item_of_every_kind_is_skipped() {
        for item in [
            "use x::{a, self};",
            "use x::a;",
            "type X<a> = Y<a>;",
            "mod m { fn f(&self) { own!(self.a.await) } }",
            "fn f<a>(self) { own!(self.a.await) }",
            "enum E<a> { X(a) }",
            "struct S<a> { a: a }",
            "impl<a> S<a> { fn f(&self) { own!(self.a.await) } }",
            "trait R<a> { fn f(&self) { own!(self.a.await) } }",
        ] {
            for source in [format!("{item} 1"), format!("run(|| {{ {item} 1 }})")] {
                let body = tokens(&source);
                assert!(!awaits(body.clone()), "{source}");
                assert!(!uses_receiver(body.clone()), "{source}");
                assert!(!body_mentions(body, &|name| name == "a"), "{source}");
            }
        }
    }
}
