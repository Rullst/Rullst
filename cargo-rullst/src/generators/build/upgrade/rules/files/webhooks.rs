//! `V13-SIGNED-WEBHOOK-WAF-BODY`: since 13.1.0 a route registered with
//! `MachineEndpoint::signed_webhook` is authenticated in the WAF step and its
//! verified body is not inspected. A path listed only in `[security]
//! csrf_signed_webhook_paths` (what the 13.0 SaaS starter wrote for
//! `/billing/webhook`) skips CSRF but keeps its body inspected, so a payload
//! carrying text the WAF refuses, such as a customer name `ACME; cat food`,
//! is refused on every delivery.

use super::read_small;
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use walkdir::WalkDir;

/// At most this many entries are visited looking for registrations.
const MAX_ENTRIES: usize = 5_000;
/// The constructor a registered signed webhook calls.
const REGISTRATION: &str = "signed_webhook";

/// The 1-based `Rullst.toml` line of each `csrf_signed_webhook_paths` entry
/// that is neither in `waf_body_exempt_paths` nor passed to a
/// `signed_webhook(..)` call in a Rust file of the project. The form POST
/// callback of a `make:oauth` provider is no webhook and is left out. A file
/// `Server` cannot read reports nothing.
pub(super) fn unregistered_paths(root: &Path) -> Vec<usize> {
    let Some(text) = read_small(&root.join("Rullst.toml")) else {
        return Vec::new();
    };
    let Ok(config) = rullst_core::config::RullstConfig::from_toml(&text) else {
        return Vec::new();
    };
    let security = config.security;
    let pending: Vec<&String> = security
        .csrf_signed_webhook_paths
        .iter()
        .filter(|path| !security.waf_body_exempt_paths.contains(path))
        .filter(|path| !crate::generators::oauth::is_form_post_callback(root, path))
        .collect();
    if pending.is_empty() {
        return Vec::new();
    }
    let registered = registered_paths(root);
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .iter()
        .position(|line| line.trim_start().starts_with("csrf_signed_webhook_paths"))
        .unwrap_or(0);
    let mut found: Vec<usize> = pending
        .into_iter()
        .filter(|path| !registered.contains(path.as_str()))
        .filter_map(|path| {
            lines
                .iter()
                .skip(start)
                .position(|line| names(line, path))
                .map(|index| start + index + 1)
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// Whether `text` holds `path` as a TOML or Rust string literal.
fn names(text: &str, path: &str) -> bool {
    text.contains(&format!("\"{path}\"")) || text.contains(&format!("'{path}'"))
}

/// The paths the project's Rust files (outside build output) pass to
/// `signed_webhook(..)`: a string literal among the call's arguments, or a
/// name among them that a `const` or `let` of the scanned files binds to a
/// string literal. Comments and string contents never count, and a file
/// that does not tokenize registers nothing.
fn registered_paths(root: &Path) -> BTreeSet<String> {
    let mut bindings = BTreeMap::new();
    let mut arguments = Vec::new();
    for text in WalkDir::new(root)
        .max_depth(8)
        .follow_links(false)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|entry| {
            entry.depth() == 0
                || !matches!(
                    entry.file_name().to_str(),
                    Some("target" | ".git" | "node_modules" | "vendor" | ".rullst")
                )
        })
        .filter_map(Result::ok)
        .take(MAX_ENTRIES)
        .filter(|entry| entry.path().extension().and_then(|value| value.to_str()) == Some("rs"))
        .filter_map(|entry| read_small(entry.path()))
    {
        if let Ok(tokens) = text.parse::<TokenStream>() {
            collect(tokens, &mut bindings, &mut arguments);
        }
    }
    let mut paths = BTreeSet::new();
    for argument in arguments {
        match argument {
            Argument::Text(path) => {
                paths.insert(path);
            }
            Argument::Name(name) => {
                paths.extend(bindings.get(&name).into_iter().flatten().cloned());
            }
        }
    }
    paths
}

/// A top-level argument of a `signed_webhook(..)` call.
enum Argument {
    Text(String),
    Name(String),
}

/// The value of a string literal token.
fn text_of(tree: Option<&TokenTree>) -> Option<String> {
    let Some(TokenTree::Literal(literal)) = tree else {
        return None;
    };
    syn::parse2::<syn::LitStr>(TokenTree::Literal(literal.clone()).into())
        .ok()
        .map(|literal| literal.value())
}

fn is_punct(tree: Option<&TokenTree>, character: char) -> bool {
    matches!(tree, Some(TokenTree::Punct(punct)) if punct.as_char() == character)
}

/// The string literal bound by `const NAME: T = "…";` or `let NAME = "…";`
/// at `tokens[at]` (the `const` or `let` keyword).
fn binding(tokens: &[TokenTree], at: usize) -> Option<(String, String)> {
    let mut name_at = at + 1;
    if matches!(tokens.get(name_at), Some(TokenTree::Ident(word)) if word == "mut") {
        name_at += 1;
    }
    let Some(TokenTree::Ident(name)) = tokens.get(name_at) else {
        return None;
    };
    let rest = tokens.get(name_at + 1..)?;
    let equals = rest.iter().position(
        |tree| matches!(tree, TokenTree::Punct(punct) if matches!(punct.as_char(), '=' | ';')),
    )?;
    if !is_punct(rest.get(equals), '=') || !is_punct(rest.get(equals + 2), ';') {
        return None;
    }
    Some((name.to_string(), text_of(rest.get(equals + 1))?))
}

/// Records the string bindings and the `signed_webhook(..)` arguments of
/// `stream`, at every nesting level.
fn collect(
    stream: TokenStream,
    bindings: &mut BTreeMap<String, Vec<String>>,
    arguments: &mut Vec<Argument>,
) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    for (index, tree) in tokens.iter().enumerate() {
        match tree {
            TokenTree::Ident(word) if word == "const" || word == "let" => {
                if let Some((name, value)) = binding(&tokens, index) {
                    bindings.entry(name).or_default().push(value);
                }
            }
            TokenTree::Ident(word) if word == REGISTRATION => {
                if let Some(TokenTree::Group(call)) = tokens.get(index + 1)
                    && call.delimiter() == Delimiter::Parenthesis
                {
                    for argument in call.stream() {
                        match &argument {
                            TokenTree::Ident(name) => {
                                arguments.push(Argument::Name(name.to_string()));
                            }
                            TokenTree::Literal(_) => {
                                arguments.extend(text_of(Some(&argument)).map(Argument::Text));
                            }
                            _ => {}
                        }
                    }
                }
            }
            TokenTree::Group(group) => collect(group.stream(), bindings, arguments),
            _ => {}
        }
    }
}
