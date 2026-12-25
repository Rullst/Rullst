//! What crafted and ordinary texts take from the budget, in steps: a time
//! would depend on the machine.

use super::super::Ruleset;
use super::super::text::{contains_malicious_pattern, inspect};
use super::*;

/// The steps that `text` takes.
fn steps(text: &str) -> usize {
    let budget = Budget::endless();
    inspect(text, Ruleset::V13_1, &budget);
    budget.taken()
}

/// `first` again and again, `middle`, and `last` again and again.
fn shape(first: &str, middle: &str, last: &str, length: usize) -> String {
    let half = |unit: &str| unit.repeat(length / 2 / unit.len());
    format!("{}{middle}{}", half(first), half(last))
}

/// Texts of which every statement or call reads the same tail.
const SHARED_TAILS: &[(&str, &str, &str)] = &[
    (";insert u values(#", "\n", "a,"),
    (";insert u(#", "\n", "a,"),
    (";insert u(#", "\n", "("),
    (";insert #", "\n", "a"),
    (";with u as(#", "\n", "("),
    (";with u(#", "\n", "a,"),
    (";delete#", "\n", "quick "),
    (";update u join v on #", "\n", "a "),
    (";truncate#", "\n", "a,"),
    (";select#", "\n", "a,"),
    (";select distinct#", "\n", "a"),
    (";copy#", "\n", "a "),
    ("union#", "\n", "1"),
    ("sleep#", "\n", "1"),
    ("union#", "\n/*!50000*/", "1"),
    ("; insert#", "\n/*!50000 u*/", "(#\n"),
    // Runs that are empty, between two quotes or two signs.
    (";with #", "\n\"", "\"\""),
    (";update #", "\n`", "``"),
    (";delete#", "\n'", "''"),
    (";select distinct #", "\n$", "="),
    (";select distinct #", "\n", "!"),
    (";select distinct #", "\n", "("),
];

/// Reading a tail again is paid for: with a budget without end the steps grow
/// with the square of the length, and with the one granted the text is
/// refused.
#[test]
fn a_tail_read_again_is_paid_for_until_the_budget_is_spent() {
    for (first, middle, last) in SHARED_TAILS {
        let taken = |length: usize| steps(&shape(first, middle, last, length));
        let (short, long) = (taken(8 * 1024), taken(16 * 1024));
        assert!(long > short * 3, "{first:?} {last:?}: {short}, {long}");
        let text = shape(first, middle, last, 256 * 1024);
        let budget = Budget::of(text.len());
        assert!(
            inspect(&text, Ruleset::V13_1, &budget),
            "{first:?} {last:?}"
        );
        assert!(budget.is_spent(), "{first:?} {last:?}");
    }
}

/// So is what is read backward, before a call.
#[test]
fn a_word_before_many_calls_is_paid_for() {
    let taken = |calls: usize| {
        steps(&format!(
            "{} 5 {}",
            "a".repeat(8 * 1024),
            "/*\nsleep (w)*/".repeat(calls)
        ))
    };
    let (some, more) = (taken(50), taken(100));
    assert!(more > some + 50 * 8 * 1024, "{some} {more}");
}

/// A statement is read once for each version that its comments name, not once
/// for each place at which one may go on.
#[test]
fn comments_do_not_multiply_the_reading_of_a_statement() {
    let taken = |comments: usize| {
        let start = format!(";{}u/*!99999x*/as(", "/*!80000with*/".repeat(comments));
        let text = format!("{start}{}", "(#\n".repeat(4 * 1024));
        steps(&text)
    };
    let (one, seven) = (taken(1), taken(7));
    assert!(one > 4 * 1024 && seven < one * 2, "{one} {seven}");
}

/// Bodies as applications send them, with what the 13.1 rules read further:
/// the budget is far from spent.
#[test]
fn ordinary_texts_take_a_small_share() {
    for text in [
        "Meeting notes; update the slides, then select the photos (all of them).",
        "Preheat the oven; insert a skewer; delete duplicates from the list.",
        "body { color: #333; background: #fff; margin: 0; /* reset */ }",
        "for (let i = 0; i < n; i++) { total += a[i]; } // sum\nupdate(total);",
        "# Notes\n\n- first; second\n- `cargo test --lib`; see [docs](/docs#a)\n",
        "Our union #42 members sleep (7 to 9 hours); the union votes -- soon.",
        "x = 1; # set\ny = 2; # and\nprint(x); # show\n",
    ] {
        for text in [text.to_owned(), text.repeat(200)] {
            let budget = Budget::of(text.len());
            let share = steps(&text) * 1_000 / budget.left();
            assert!(!inspect(&text, Ruleset::V13_1, &budget), "{text:.80}");
            assert!(share < 250, "{share} of 1000: {text:.80}");
        }
    }
}

/// A `%` that stands for itself does not make a text be read twice.
#[test]
fn a_text_is_decoded_again_only_when_that_changes_it() {
    let read = |end: &str| steps(&format!("{};{end}", "; delete a".repeat(50)));
    let once = read("abc");
    assert!(once > 0);
    for end in ["%25", "%254", "%254g", "%25g4", "41%25"] {
        assert_eq!(read(end), once, "{end}");
    }
    for end in ["%2541", "%25%2b"] {
        assert_eq!(read(end), once * 2, "{end}");
    }
    for text in ["1 union%2520select 2", "100%25 1%2bunion%2bselect%2b1"] {
        assert!(contains_malicious_pattern(text, Ruleset::V13_1), "{text}");
        assert!(!contains_malicious_pattern(text, Ruleset::V13_0), "{text}");
    }
}

#[test]
fn a_budget_is_spent_at_its_last_step() {
    let budget = Budget::of(0);
    assert_eq!(budget.left(), 8_192);
    assert!(budget.charge(PER_TEXT - 1));
    assert!(!budget.is_spent());
    assert_eq!(budget.left(), 1);
    // The run ends with the text then.
    assert_eq!(budget.run_length(b"aab", |byte| byte == b'a'), 3);
    assert!(budget.is_spent());
    assert!(!budget.charge(1));
    assert_eq!(Budget::of(10).left(), PER_TEXT + 10 * PER_BYTE);
}

/// A run takes steps beside those of its length, so that none is free.
#[test]
fn an_empty_run_is_paid_for() {
    let is_a = |byte: u8| byte == b'a';
    for (bytes, forward, back) in [("aab", 2, 0), ("b", 0, 0), ("baaa", 0, 3), ("", 0, 0)] {
        let budget = Budget::endless();
        assert_eq!(budget.run_length(bytes.as_bytes(), is_a), forward);
        assert_eq!(budget.taken(), forward + START);
        assert_eq!(budget.run_back(bytes.as_bytes(), is_a), back);
        assert_eq!(budget.taken(), forward + back + 2 * START);
    }
}
