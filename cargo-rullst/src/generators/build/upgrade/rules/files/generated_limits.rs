//! `V13-OAUTH-START-LIMITS` and `V13-AGE-GATE-ACCOUNT-LIMIT`: two files the
//! CLI generated before 13.1.0 store one entry in a bounded, shared store
//! for each request, bounded per client or not at all.
//!
//! - The shared flow of `make:oauth` (`src/controllers/oauth/mod.rs`) stores
//!   a login challenge for every sign-in start. A flow of the 13.1 CLI
//!   passes a budget first (a `check_and_consume` call) and deletes the
//!   challenge the browser's cookie still names (a `.remove(..)` of a
//!   `ChallengeId`).
//! - The controller of `make:age-gate` (`src/controllers/age_controller.rs`)
//!   keeps a replay claim for every assessed declaration. A controller of
//!   the 13.1 CLI gives each account a budget (a `check_and_consume` call).
//!
//! Each file is recognized by the names its generator wrote, read as
//! tokens: comments and string contents never count.

use super::read_small;
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use std::collections::BTreeSet;
use std::path::Path;

/// The shared flow `make:oauth` writes.
pub(super) const OAUTH_FLOW: &str = "src/controllers/oauth/mod.rs";
/// The controller `make:age-gate` writes.
pub(super) const AGE_CONTROLLER: &str = "src/controllers/age_controller.rs";

/// The names of one Rust file.
#[derive(Default)]
struct Names {
    /// Every identifier, at any depth.
    idents: BTreeSet<String>,
    /// The functions the file defines (`fn name`).
    functions: BTreeSet<String>,
    /// The first line of each function call `name(..)` that is not a method
    /// call or a definition.
    calls: Vec<(String, usize)>,
    /// The first line of each method call `.name(..)`.
    methods: Vec<(String, usize)>,
}

impl Names {
    /// The names of `text`; `None` when it does not tokenize.
    fn of(text: &str) -> Option<Self> {
        let mut names = Self::default();
        names.collect(text.parse::<TokenStream>().ok()?);
        Some(names)
    }

    fn collect(&mut self, stream: TokenStream) {
        let tokens: Vec<TokenTree> = stream.into_iter().collect();
        for (index, tree) in tokens.iter().enumerate() {
            match tree {
                TokenTree::Ident(word) => {
                    let name = word.to_string();
                    let before = index.checked_sub(1).and_then(|at| tokens.get(at));
                    let called = matches!(tokens.get(index + 1), Some(TokenTree::Group(group))
                        if group.delimiter() == Delimiter::Parenthesis);
                    let line = word.span().start().line;
                    if matches!(before, Some(TokenTree::Ident(keyword)) if keyword == "fn") {
                        self.functions.insert(name.clone());
                    } else if called
                        && matches!(before, Some(TokenTree::Punct(dot)) if dot.as_char() == '.')
                    {
                        self.methods.push((name.clone(), line));
                    } else if called {
                        self.calls.push((name.clone(), line));
                    }
                    self.idents.insert(name);
                }
                TokenTree::Group(group) => self.collect(group.stream()),
                _ => {}
            }
        }
    }

    fn call_line(&self, name: &str) -> Option<usize> {
        first_line(&self.calls, name)
    }

    fn method_line(&self, name: &str) -> Option<usize> {
        first_line(&self.methods, name)
    }
}

fn first_line(lines: &[(String, usize)], name: &str) -> Option<usize> {
    lines
        .iter()
        .filter(|(found, _)| found == name)
        .map(|(_, line)| *line)
        .min()
}

/// The line of the `begin_login(..)` call in the `make:oauth` flow of
/// `package`, when the flow neither passes a start budget nor deletes the
/// browser's earlier challenge.
pub(super) fn oauth_start_without_limits(package: &Path) -> Option<usize> {
    oauth_flow_line(&read_small(&package.join(OAUTH_FLOW))?)
}

pub(in super::super) fn oauth_flow_line(text: &str) -> Option<usize> {
    let names = Names::of(text)?;
    // The generated flow: its store limit and its `begin_login` call.
    let begin = names.call_line("begin_login")?;
    if !names.idents.contains("MAX_LIVE_CHALLENGES") {
        return None;
    }
    let budget = names.method_line("check_and_consume").is_some();
    let discard = names.method_line("remove").is_some() && names.idents.contains("ChallengeId");
    (!(budget && discard)).then_some(begin)
}

/// The line of the `.assess(..)` call in the `make:age-gate` controller of
/// `package`, when no budget is checked in that file.
pub(super) fn age_gate_without_account_limit(package: &Path) -> Option<usize> {
    age_controller_line(&read_small(&package.join(AGE_CONTROLLER))?)
}

pub(in super::super) fn age_controller_line(text: &str) -> Option<usize> {
    let names = Names::of(text)?;
    // The generated controller: its gate middleware and its assessment.
    let assess = names.method_line("assess")?;
    if !names.functions.contains("with_age_gate") {
        return None;
    }
    names
        .method_line("check_and_consume")
        .is_none()
        .then_some(assess)
}
