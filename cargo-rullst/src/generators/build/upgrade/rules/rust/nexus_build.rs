//! `V13-NEXUS-INFALLIBLE-BUILD-REMOVED` at a no-argument `.build()` or
//! `.into_router()` whose receiver is a Nexus builder: a method chain that
//! starts at `Nexus::…(..)` or `NexusBuilder::…(..)`, or a name the same
//! function binds to one (a `let` of such a chain, or a parameter or `let`
//! typed `Nexus`). Another builder's `.build()`, such as Tokio's runtime
//! builder in a file that also names Nexus, is not reported.

use super::super::Collector;
use super::super::catalog::NEXUS_INFALLIBLE_BUILD_REMOVED;
use std::collections::BTreeSet;
use syn::visit::{self, Visit};
use syn::{Expr, Pat, Type};

/// Scans one parsed file.
pub(in super::super) fn scan(file: &syn::File, out: &mut Collector) {
    NexusBuilds {
        bindings: vec![BTreeSet::new()],
        out,
    }
    .visit_file(file);
}

/// `Nexus` or `NexusBuilder`, the type a removed method was called on.
fn is_nexus(name: &syn::Ident) -> bool {
    name == "Nexus" || name == "NexusBuilder"
}

/// A path whose next-to-last segment is a Nexus type (`Nexus::new`).
fn constructs_nexus(path: &syn::Path) -> bool {
    let segments: Vec<&syn::PathSegment> = path.segments.iter().collect();
    segments
        .len()
        .checked_sub(2)
        .and_then(|index| segments.get(index))
        .is_some_and(|segment| is_nexus(&segment.ident))
}

/// A type named `Nexus` or `NexusBuilder` (also behind `&` or `&mut`).
fn nexus_type(ty: &Type) -> bool {
    match ty {
        Type::Path(path) => path
            .path
            .segments
            .last()
            .is_some_and(|segment| is_nexus(&segment.ident)),
        Type::Reference(reference) => nexus_type(&reference.elem),
        _ => false,
    }
}

/// The name a simple pattern binds (`admin`, `mut admin`, `admin: Nexus`).
fn bound_name(pattern: &Pat) -> Option<String> {
    match pattern {
        Pat::Ident(binding) => Some(binding.ident.to_string()),
        Pat::Type(typed) => bound_name(&typed.pat),
        _ => None,
    }
}

struct NexusBuilds<'a> {
    /// Names bound to a Nexus builder, per enclosing function.
    bindings: Vec<BTreeSet<String>>,
    out: &'a mut Collector,
}

impl NexusBuilds<'_> {
    /// `expr` evaluates to a Nexus builder.
    fn is_builder(&self, expr: &Expr) -> bool {
        match expr {
            Expr::MethodCall(call) => self.is_builder(&call.receiver),
            Expr::Call(call) => {
                matches!(&*call.func, Expr::Path(path) if constructs_nexus(&path.path))
            }
            Expr::Path(path) => path.path.get_ident().is_some_and(|name| {
                self.bindings
                    .last()
                    .is_some_and(|scope| scope.contains(&name.to_string()))
            }),
            Expr::Paren(expr) => self.is_builder(&expr.expr),
            Expr::Reference(expr) => self.is_builder(&expr.expr),
            _ => false,
        }
    }

    fn bind(&mut self, pattern: &Pat) {
        if let (Some(name), Some(scope)) = (bound_name(pattern), self.bindings.last_mut()) {
            scope.insert(name);
        }
    }

    /// Visits a function with its own bindings, starting with its
    /// parameters typed as a Nexus builder.
    fn function(&mut self, signature: &syn::Signature, visit_body: impl FnOnce(&mut Self)) {
        self.bindings.push(BTreeSet::new());
        for input in &signature.inputs {
            if let syn::FnArg::Typed(parameter) = input
                && nexus_type(&parameter.ty)
            {
                self.bind(&parameter.pat);
            }
        }
        visit_body(self);
        self.bindings.pop();
    }
}

impl<'ast> Visit<'ast> for NexusBuilds<'_> {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        self.function(&item.sig, |this| visit::visit_item_fn(this, item));
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.function(&item.sig, |this| visit::visit_impl_item_fn(this, item));
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        let typed = matches!(&local.pat, Pat::Type(typed) if nexus_type(&typed.ty));
        let built = local
            .init
            .as_ref()
            .is_some_and(|init| self.is_builder(&init.expr));
        if typed || built {
            self.bind(&local.pat);
        }
        visit::visit_local(self, local);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        if (call.method == "build" || call.method == "into_router")
            && call.args.is_empty()
            && self.is_builder(&call.receiver)
        {
            self.out.add(
                &NEXUS_INFALLIBLE_BUILD_REMOVED,
                call.method.span().start().line,
            );
        }
        visit::visit_expr_method_call(self, call);
    }
}
