//! Text before a call whose argument is a word.

use super::super::budget::START;
use super::*;

fn condition(before: &str) -> bool {
    continues_a_condition(
        before.as_bytes(),
        before.len(),
        None,
        &Budget::of(before.len()),
    )
}

#[test]
fn conditions_end_at_a_value_that_no_sentence_has() {
    for before in [
        "1 and ",
        "1 and not ",
        "1 && ",
        "1=",
        "1-",
        "1|",
        "1 and id or ",
        "id=1 and ",
        "') or ",
        "' or ",
        "\" or ",
        "1) or ",
        "(id)=1 and ",
        "(1)and ",
        "1=(",
        "1 and (",
        "1 and(",
        "select (",
        "select(",
        "x1-1 and ",
        "id = 1 and ",
        "if(1=1,",
        "1 and if(id,",
        "1 and case when id then ",
        "select ",
        "select id, ",
        "1.0and ",
        "1e0and ",
        "pi() and ",
        "abs (id)=1 and ",
        "@a or ",
        "1 and @a:=",
        "{d x} and ",
        "1 and/**/",
        "1 and /*x*/ ",
        "1 and #x\n",
        "1 and '#'or\n",
        "1 and -- x\n",
        "phase and 1 or ",
        // A server may execute these.
        "/*!50000 1 and*/ ",
        "/*!50000 ",
        "x /*m! ",
        "x /*m!100000 ",
        "x*/",
    ] {
        assert!(condition(before), "{before:?}");
    }
    let long = "a and ".repeat(PIECES);
    assert!(condition(&long));
    let far = format!("({}) and ", "x".repeat(GROUP));
    assert!(condition(&far));
}

#[test]
fn sentences_stop_at_words_side_by_side() {
    for before in [
        "",
        " ",
        "more ",
        "eat and ",
        "good food and ",
        "diet (balanced), exercise (daily) and ",
        "hour(s) and ",
        "covid-19 and ",
        "phase 2 and ",
        "22:30 - ",
        "- nap (20 min)\n- ",
        "day 1\n- ",
        "1. eat\n2. ",
        "food, ",
        "work/",
        "for 3 days and ",
        "then: ",
        "why? ",
        "1 then: ",
        "he said \"no\" ",
        "a note (1) ",
        "meet @ and ",
        "a (",
        "see # x\n",
        "it's ",
        "user@example.com and ",
    ] {
        assert!(!condition(before), "{before:?}");
    }
}

#[test]
fn a_chain_goes_on_as_the_name_before_it_did() {
    let text = "eat and sleep (well) and sleep (deep)";
    let last = text.len() - "sleep (deep)".len();
    assert!(!continues_a_condition(
        text.as_bytes(),
        last,
        Some(8),
        &Budget::of(text.len())
    ));
    let text = "1 and x (well) and sleep (deep)";
    let last = text.len() - "sleep (deep)".len();
    assert!(continues_a_condition(
        text.as_bytes(),
        last,
        None,
        &Budget::of(text.len())
    ));
    assert!(!continues_a_condition(
        text.as_bytes(),
        last,
        Some(6),
        &Budget::of(text.len())
    ));
}

#[test]
fn a_group_starts_at_its_own_parenthesis() {
    assert_eq!(group_start(b"(a (b) c)", 8), Some(0));
    assert_eq!(group_start(b"(a (b) c)", 5), Some(3));
    assert_eq!(group_start(b"a) c)", 4), None);
}

#[test]
fn separators_are_passed_backward_one_comment_at_a_time() {
    let budget = Budget::of(0);
    let text = b"aaa/**/b/*c*/ ";
    assert_eq!(
        back_over_separators(text, text.len(), true, &budget),
        Some(8)
    );
    assert_eq!(line_comment(b"#\nx", 3, &budget), None);
    assert_eq!(line_comment(b"#\nx#y", 5, &budget), Some(3));
}

/// Each byte that is passed is paid for, and those of a comment where its start
/// is looked for.
#[test]
fn what_is_read_backward_is_charged() {
    let taken = |text: &[u8]| {
        let budget = Budget::endless();
        back_over_separators(text, text.len(), true, &budget);
        budget.taken()
    };
    // Each run takes some steps more, and one is empty at the end.
    assert_eq!(taken(b"a  "), 2 + 2 * START);
    assert_eq!(taken(b" /*abc*/ "), 1 + 6 + 1 + 3 * START);
    // Behind the `*/` of another one.
    assert_eq!(taken(b"*//*abc*/"), 5 + 2 * START);
    // The line is read for a comment.
    assert_eq!(taken(b"ab\n"), 1 + 2 + 2 * START);
    let budget = Budget::endless();
    assert!(continues_a_condition(b"1 and sleep", 6, None, &budget));
    // Two spaces, `and` and `1`: the runs of them, and of the spaces and the
    // words that do not stand before each.
    assert_eq!(budget.taken(), 2 + 3 + 1 + 8 * START);
}
