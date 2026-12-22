//! `V13-OAUTH-START-LIMITS`, `V13-AGE-GATE-ACCOUNT-LIMIT` and
//! `V13-CREDENTIAL-NETWORK-LIMIT`: files the CLI generated before 13.1.0,
//! without the limits the 13.1 CLI generates.
//!
//! - The shared flow of `make:oauth` (`src/controllers/oauth/mod.rs`): a
//!   flow of the 13.1 CLI passes a budget before it stores a login challenge
//!   (a `check_and_consume` call) and deletes the challenge the browser's
//!   cookie still names (a `.remove(..)` of a `ChallengeId`).
//! - The controller of `make:age-gate` (`src/controllers/age_controller.rs`):
//!   a controller of the 13.1 CLI gives each account a budget before it
//!   assesses a declaration (a `check_and_consume` call).
//! - The authentication controller of `cargo rullst auth` and the SaaS
//!   starter (`src/controllers/auth_controller.rs`): the
//!   `credential_rate_limit` of the 13.1 CLI takes the client's budget and
//!   the share of its IPv6 /48: two `check_and_consume` calls in it and the
//!   functions of the file it calls, whatever other checks the file makes.
//!
//! Each file is recognized by the names its generator wrote, read as
//! tokens: comments and string contents never count.

use super::read_small;
use proc_macro2::{Delimiter, TokenStream, TokenTree};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The shared flow `make:oauth` writes.
pub(super) const OAUTH_FLOW: &str = "src/controllers/oauth/mod.rs";
/// The controller `make:age-gate` writes.
pub(super) const AGE_CONTROLLER: &str = "src/controllers/age_controller.rs";
/// The controller `cargo rullst auth` and the SaaS starter write.
pub(super) const AUTH_CONTROLLER: &str = "src/controllers/auth_controller.rs";

/// The names of one Rust file.
#[derive(Default)]
struct Names {
    /// Every identifier, at any depth.
    idents: BTreeSet<String>,
    /// The first line of each function the file defines (`fn name`).
    functions: Vec<(String, usize)>,
    /// The first line of each function call `name(..)` that is not a method
    /// call or a definition.
    calls: Vec<(String, usize)>,
    /// The first line of each method call `.name(..)`.
    methods: Vec<(String, usize)>,
    /// The body of each function the file defines, by name (the bodies of
    /// functions of one name together).
    bodies: BTreeMap<String, Body>,
}

/// What a function's body calls.
#[derive(Default)]
struct Body {
    /// The functions it calls by name (`name(..)` or `path::name(..)`).
    calls: BTreeSet<String>,
    /// Its budget checks (`.check_and_consume(..)` calls).
    checks: usize,
}

impl Names {
    /// The names of `text`; `None` when it does not tokenize.
    fn of(text: &str) -> Option<Self> {
        Some(Self::of_stream(text.parse::<TokenStream>().ok()?))
    }

    fn of_stream(stream: TokenStream) -> Self {
        let mut names = Self::default();
        names.collect(stream);
        names
    }

    /// The budget checks in the body of `name` and of the functions of the
    /// file it calls, directly or not.
    fn checks_from(&self, name: &str) -> usize {
        let mut seen = BTreeSet::new();
        let mut pending = vec![name.to_string()];
        let mut checks = 0;
        while let Some(name) = pending.pop() {
            let Some(body) = self.bodies.get(&name) else {
                continue;
            };
            if !seen.insert(name) {
                continue;
            }
            checks += body.checks;
            pending.extend(body.calls.iter().cloned());
        }
        checks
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
                        self.functions.push((name.clone(), line));
                        if let Some(body) = body_after(&tokens[index + 1..]) {
                            let inner = Self::of_stream(body);
                            let entry = self.bodies.entry(name.clone()).or_default();
                            entry
                                .calls
                                .extend(inner.calls.into_iter().map(|(name, _)| name));
                            entry.checks += inner
                                .methods
                                .iter()
                                .filter(|(name, _)| name == "check_and_consume")
                                .count();
                        }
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

    fn definition_line(&self, name: &str) -> Option<usize> {
        first_line(&self.functions, name)
    }
}

/// The body of the function whose signature starts `tokens`: its first
/// brace group before a `;`.
fn body_after(tokens: &[TokenTree]) -> Option<TokenStream> {
    for tree in tokens {
        match tree {
            TokenTree::Group(group) if group.delimiter() == Delimiter::Brace => {
                return Some(group.stream());
            }
            TokenTree::Punct(punct) if punct.as_char() == ';' => return None,
            _ => {}
        }
    }
    None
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
    // The generated controller: its assessment and its gate middleware.
    let assess = names.method_line("assess")?;
    names.definition_line("with_age_gate")?;
    names
        .method_line("check_and_consume")
        .is_none()
        .then_some(assess)
}

/// The line of `fn credential_rate_limit` in the authentication controller
/// of `package`, when it and the functions of the file it calls make fewer
/// than two budget checks.
pub(super) fn credential_limit_without_network_share(package: &Path) -> Option<usize> {
    auth_controller_line(&read_small(&package.join(AUTH_CONTROLLER))?)
}

pub(in super::super) fn auth_controller_line(text: &str) -> Option<usize> {
    let names = Names::of(text)?;
    let definition = names.definition_line("credential_rate_limit")?;
    (names.checks_from("credential_rate_limit") < 2).then_some(definition)
}
