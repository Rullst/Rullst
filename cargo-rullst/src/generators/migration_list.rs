//! The `vec![…]` of `get_migrations()` in `src/migrations/mod.rs`: adds and
//! removes single entries and keeps its comments and the project's own entries.
use super::index::{Edit, after_line, entry, mentions, slice, squash, whole_lines};
use crate::generators::ProjectOrmBackend;
use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use std::ops::Range;
use syn::{Expr, Macro, Stmt, Token, punctuated::Punctuated, spanned::Spanned};

pub(super) struct List {
    /// The text between the brackets.
    inside: Range<usize>,
    items: Vec<Item>,
}

struct Item {
    code: Range<usize>,
    comma: Option<Range<usize>>,
    tokens: TokenStream,
    /// The module of an entry as the generators write it.
    generated: Option<String>,
}

impl Item {
    fn end(&self) -> usize {
        self.comma.as_ref().map_or(self.code.end, |comma| comma.end)
    }
}

impl List {
    /// The list when `vec![…]` or `Ok(vec![…])` is all of `block`.
    pub(super) fn of(block: &syn::Block) -> Option<Self> {
        let [Stmt::Expr(expression, None)] = block.stmts.as_slice() else {
            return match block.stmts.as_slice() {
                // syn reads a final `vec![…]` as a statement macro.
                [Stmt::Macro(statement)] if statement.semi_token.is_none() => {
                    Self::read(&statement.mac)
                }
                _ => None,
            };
        };
        match expression {
            Expr::Macro(list) => Self::read(&list.mac),
            Expr::Call(call) => match (call.func.as_ref(), call.args.first()) {
                (Expr::Path(function), Some(Expr::Macro(list)))
                    if call.args.len() == 1 && function.path.is_ident("Ok") =>
                {
                    Self::read(&list.mac)
                }
                _ => None,
            },
            _ => None,
        }
    }

    fn read(list: &Macro) -> Option<Self> {
        if !list.path.is_ident("vec") {
            return None;
        }
        let entries = list
            .parse_body_with(Punctuated::<Expr, Token![,]>::parse_terminated)
            .ok()?;
        let delimiters = list.delimiter.span();
        let items = entries
            .into_pairs()
            .map(|pair| {
                let (expression, comma) = pair.into_tuple();
                Item {
                    code: expression.span().byte_range(),
                    comma: comma.map(|comma| comma.span().byte_range()),
                    generated: generated_module(&expression),
                    tokens: expression.into_token_stream(),
                }
            })
            .collect();
        Some(Self {
            inside: delimiters.open().byte_range().end..delimiters.close().byte_range().start,
            items,
        })
    }

    pub(super) fn generated_modules(&self) -> Vec<String> {
        self.items
            .iter()
            .filter_map(|item| item.generated.clone())
            .collect()
    }

    /// Adds the `modules` no entry names, each after the last entry with an
    /// earlier name (at the end when no later one follows), and removes the
    /// generated entries of `gone`.
    pub(super) fn edits(
        &self,
        source: &str,
        modules: &[String],
        gone: &[String],
        backend: ProjectOrmBackend,
    ) -> Vec<Edit> {
        let (removed, kept): (Vec<&Item>, Vec<&Item>) = self.items.iter().partition(|item| {
            item.generated
                .as_ref()
                .is_some_and(|module| gone.contains(module))
        });
        let mut edits = removed
            .iter()
            .map(|item| (self.lines_of(source, item), String::new()))
            .collect::<Vec<Edit>>();
        // The number of kept entries each new one goes after.
        let mut added: Vec<(usize, Vec<String>)> = Vec::new();
        for module in modules {
            let named = |item: &&Item| mentions(item.tokens.clone(), module);
            if self.items.iter().any(|item| named(&item)) {
                continue;
            }
            let position = kept
                .iter()
                .position(|item| {
                    item.generated
                        .as_ref()
                        .is_some_and(|listed| modules.contains(listed) && listed > module)
                })
                .unwrap_or(kept.len());
            let text = entry(module, backend);
            match added.last_mut() {
                Some((at, entries)) if *at == position => entries.push(text),
                _ => added.push((position, vec![text])),
            }
        }
        for (position, entries) in added {
            let previous = position.checked_sub(1).and_then(|index| kept.get(index));
            self.insert(source, previous.copied(), &entries, &mut edits);
        }
        edits
    }

    fn insert(
        &self,
        source: &str,
        previous: Option<&Item>,
        entries: &[String],
        edits: &mut Vec<Edit>,
    ) {
        let from = previous.map_or(self.inside.start, Item::end);
        // An empty list may hold comments; the entry goes below them.
        let line = if self.items.is_empty() {
            let inside = slice(source, &self.inside);
            inside
                .rfind('\n')
                .filter(|at| slice(inside, &(*at..inside.len())).trim().is_empty())
                .map(|at| self.inside.start + at + 1)
        } else {
            after_line(source, from, self.inside.end)
        };
        let without_comma = previous.filter(|item| item.comma.is_none());
        match line {
            Some(at) => {
                if let Some(item) = without_comma {
                    edits.push((item.code.end..item.code.end, ",".to_owned()));
                }
                let indent = previous
                    .or(self.items.first())
                    .and_then(|item| indent(source, item.code.start))
                    .unwrap_or("        ");
                let lines = entries.iter().map(|entry| format!("{indent}{entry},\n"));
                edits.push((at..at, lines.collect()));
            }
            None => {
                let entries = entries.join(", ");
                let text = match previous {
                    Some(_) if without_comma.is_some() => format!(", {entries}"),
                    Some(_) => format!(" {entries},"),
                    None if self.items.is_empty() => entries,
                    None => format!("{entries}, "),
                };
                edits.push((from..from, text));
            }
        }
    }

    /// `item` with its comma, and with its line when nothing else is on it.
    fn lines_of(&self, source: &str, item: &Item) -> Range<usize> {
        let code = item.code.start..item.end();
        let mut range = whole_lines(source, code.clone());
        if range == code && slice(source, &(code.end..self.inside.end)).starts_with(' ') {
            range.end += 1;
        } else if range == code && item.comma.is_none() {
            let before = slice(source, &(self.inside.start..range.start));
            range.start = self.inside.start + before.trim_end_matches(' ').len();
        }
        range.start.max(self.inside.start)..range.end.min(self.inside.end)
    }
}

/// The whitespace before `at` when it is all its line has there.
fn indent(source: &str, at: usize) -> Option<&str> {
    let line = slice(source, &(0..at)).rsplit('\n').next()?;
    line.trim().is_empty().then_some(line)
}

/// The module of `Box::new(<module>::MigrationImpl)` or
/// `<module>::migration()?`.
fn generated_module(expression: &Expr) -> Option<String> {
    let text = squash(&expression.to_token_stream().to_string());
    let module = text
        .strip_prefix("Box::new(")
        .and_then(|rest| rest.strip_suffix("::MigrationImpl)"))
        .or_else(|| text.strip_suffix("::migration()?"))?;
    syn::parse_str::<syn::Ident>(module)
        .is_ok()
        .then(|| module.to_owned())
}

/// The last generated entry in a `vec![…]` of `tokens`, and its line.
pub(super) fn last_generated_entry(tokens: TokenStream) -> Option<(String, usize)> {
    let mut last = None;
    for token in tokens {
        if let TokenTree::Group(group) = token {
            let found = syn::parse::Parser::parse2(
                Punctuated::<Expr, Token![,]>::parse_terminated,
                group.stream(),
            )
            .ok()
            .filter(|_| group.delimiter() == proc_macro2::Delimiter::Bracket)
            .and_then(|entries| {
                let entry = entries
                    .iter()
                    .rfind(|entry| generated_module(entry).is_some())?;
                Some((
                    squash(&entry.to_token_stream().to_string()),
                    entry.span().end().line,
                ))
            });
            last = found
                .or_else(|| last_generated_entry(group.stream()))
                .or(last);
        }
    }
    last
}
