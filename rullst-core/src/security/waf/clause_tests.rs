//! Text before a call whose argument is a word.

use super::*;

fn condition(before: &str) -> bool {
    continues_a_condition(before.as_bytes(), before.len(), None)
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
    assert!(!continues_a_condition(text.as_bytes(), last, Some(8)));
    let text = "1 and x (well) and sleep (deep)";
    let last = text.len() - "sleep (deep)".len();
    assert!(continues_a_condition(text.as_bytes(), last, None));
    assert!(!continues_a_condition(text.as_bytes(), last, Some(6)));
}

#[test]
fn a_group_starts_at_its_own_parenthesis() {
    assert_eq!(group_start(b"(a (b) c)", 8), Some(0));
    assert_eq!(group_start(b"(a (b) c)", 5), Some(3));
    assert_eq!(group_start(b"a) c)", 4), None);
}

#[test]
fn separators_are_passed_backward_one_comment_at_a_time() {
    let text = b"aaa/**/b/*c*/ ";
    assert_eq!(back_over_separators(text, text.len(), true), Some(8));
    assert_eq!(line_comment(b"#\nx", 3), None);
    assert_eq!(line_comment(b"#\nx#y", 5), Some(3));
}
