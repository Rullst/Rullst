//! `truncate` without `table`, and the sentences beside it.

use super::super::Ruleset;
use super::super::text::contains_malicious_pattern;
use super::*;

/// Refused under `behavior = "13.1"`, accepted by 13.0.0.
const ADDED: &[&str] = &[
    "1; truncate users",
    "1;TRUNCATE users;",
    "1); truncate users -- x",
    "1; truncate users--",
    "1; truncate users#",
    "1; truncate users /* x",
    "1; truncate `users`",
    "1; truncate \"users\"",
    "1; truncate u&\"users\"",
    "1; truncate`users`",
    "1; truncate a.b.c.d",
    "1; truncate a . `b`",
    "1; truncate 1a",
    "1; truncate a$b",
    "1; truncate a, b",
    "1; truncate only a",
    "1; truncate a *",
    "1; truncate a *, b",
    "1; truncate a cascade",
    "1; truncate a restart identity cascade",
    "1; truncate a continue identity restrict;",
    "1; truncate a nowait",
    "1; truncate a wait 5",
    "1; truncate it",
    "1; truncate .a",
    "1; truncate . a.b",
    "1; truncate usu\u{e1}rios",
];

/// Ordinary text and code, which both rule sets pass.
const PASSES: &[&str] = &[
    "Sort it; truncate the list",
    "Read the names; truncate long names",
    "First sort; truncate long names, then print them",
    "Too long; truncate it.",
    "Too long; truncate them all",
    "Round first; truncate later if needed",
    "Round; truncate output.",
    "Round; truncate to 2 digits",
    "Round; truncate 10",
    "Round; truncate",
    "Round; truncate, then print",
    "Use rounding; truncate (never) the total",
    "Texto longo; truncate o t\u{ed}tulo",
    "Se passar de 80 caracteres; truncate no fim da linha",
    "Ordene; truncate os nomes, depois imprima",
    "v.sort(); truncate(v, 5);",
    "let a = 1; truncate = true;",
    "cd /tmp; truncate -s 0 app.log",
    "x; truncate --size=0 app.log",
    "display: block; truncate: yes",
    "overflow: hidden; truncate-lines: 2;",
    "a; truncate a b",
    "a; truncate a wait",
    "a; truncate a restart",
    "a; truncate ``",
    "a; truncate `a",
    "a; truncate a.",
    "a; truncate a,",
    "a; truncate ..a",
    "the users; truncated names",
];

#[test]
fn table_names_refuse_only_under_the_13_1_rules() {
    for text in ADDED {
        assert!(
            contains_malicious_pattern(text, Ruleset::V13_1),
            "13.1 should refuse: {text:?}"
        );
        assert!(
            !contains_malicious_pattern(text, Ruleset::V13_0),
            "13.0.0 accepted: {text:?}"
        );
    }
    for text in PASSES {
        for rules in [Ruleset::V13_0, Ruleset::V13_1] {
            assert!(
                !contains_malicious_pattern(text, rules),
                "{rules:?} should pass: {text:?}"
            );
        }
    }
}

#[test]
fn long_statements_are_bounded() {
    let empties = |text: &str| empties_tables(text.as_bytes(), &|at| at, 0);
    assert!(empties(&format!("{}a", "a,".repeat(TABLES - 1))));
    assert!(!empties(&format!("{}a b", "a,".repeat(TABLES - 1))));
    assert!(empties(&format!("{}a b", "a,".repeat(TABLES))));
    assert!(empties(&format!("`{}`", "a".repeat(QUOTED - 1))));
    assert!(!empties(&format!("`{}`", "a".repeat(QUOTED))));
    assert!(empties("a.b.c.d"));
    assert!(!empties("a.b.c.d.e"));
}
