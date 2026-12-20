//! The two contexts on decoded, lowercased text, the evasions of each, and
//! the same rules stated with `str` methods for the differential tests.

use super::super::Ruleset;
use super::super::text::contains_malicious_pattern;
use super::*;

/// Pieces of the two signatures and of their contexts, for the corpora of
/// the differential tests.
pub(in crate::security::waf) const FRAGMENTS: &[&str] = &[
    "javascript:",
    "javascript: ",
    " in javascript: use",
    "sleep(",
    "sleep(5)",
    "sleep (",
    "::",
    "duration::from_",
    "duration::from_secs(",
    "std::time::",
    "tokio::time::",
    "time::",
    "secs",
    "j",
    "s",
];

/// Whether `text` holds `sleep(` before anything but a Rust `Duration`
/// constructor: [`sleep_probe`] at every offset, written with `str` methods.
pub(in crate::security::waf) fn sleeps(text: &str) -> bool {
    text.match_indices("sleep(").any(|(at, probe)| {
        let argument = &text[at + probe.len()..];
        ![
            "duration::from_",
            "time::duration::from_",
            "std::time::duration::from_",
            "core::time::duration::from_",
            "tokio::time::duration::from_",
        ]
        .iter()
        .filter_map(|path| argument.strip_prefix(path))
        .any(|unit| {
            let rest = unit
                .trim_start_matches(|character| matches!(character, 'a'..='z' | '0'..='9' | '_'));
            rest.len() < unit.len() && rest.starts_with('(')
        })
    })
}

/// Whether a `javascript:` of `text` stands outside a sentence:
/// [`has_script_scheme`], written with `str` methods.
pub(in crate::security::waf) fn schemes(text: &str) -> bool {
    text.match_indices("javascript:").any(|(at, scheme)| {
        let after = text[at + scheme.len()..].chars().next();
        let word = text[..at].trim_end_matches(' ');
        let sentence = after.is_none_or(|character| character.is_ascii_whitespace())
            && word.len() < at
            && word.chars().next_back().is_some_and(char::is_alphabetic);
        !sentence
    })
}

fn refused(text: &str, rules: Ruleset) -> bool {
    contains_malicious_pattern(text, rules)
}

const RULES: [Ruleset; 2] = [Ruleset::V13_0, Ruleset::V13_1];

/// Sentences that name the language, which 13.0.0 refused.
const SENTENCES: &[&str] = &[
    "In JavaScript: use let instead of var",
    "I like JS and JavaScript: both are fine",
    "Aprendi JavaScript: vari\u{e1}veis e fun\u{e7}\u{f5}es",
    "\u{e9} JavaScript: sim",
    "\u{5b66}\u{4e60} JavaScript: \u{57fa}\u{7840}",
    "written in   JavaScript:",
    "In JavaScript:\nuse let",
    "In JavaScript:\tuse let",
    "learn javascript: then more javascript: again",
    "we type javascript: alert('hi') in the console",
    "bio=In+JavaScript%3A+use+let",
    "note=in%20javascript:%20use%20let",
];

#[test]
fn the_script_scheme_inside_a_sentence_passes() {
    for text in SENTENCES {
        for rules in RULES {
            assert!(!refused(text, rules), "{rules:?}: {text:?}");
        }
        let lower = super::super::text::url_decode(text).to_lowercase();
        assert!(!has_script_scheme(lower.as_bytes()), "{text:?}");
        assert!(!schemes(&lower), "{text:?}");
    }
}

/// Texts in which a browser, a Markdown renderer or a line-based reader can
/// meet `javascript:` at the start of a URL.
const SCHEMES: &[&str] = &[
    "javascript:alert(1)",
    "JAVASCRIPT:alert(1)",
    "JaVaScRiPt:alert(1)",
    "javascript:",
    // A space after the colon is still a script URL, so the start of a
    // value is refused whatever follows.
    "javascript: alert(1)",
    "JavaScript: The Good Parts",
    " javascript: alert(1)",
    "   javascript: alert(1)",
    "\tjavascript: alert(1)",
    "\n javascript: alert(1)",
    "\u{1}javascript:alert(1)",
    "\u{1} \u{0}javascript: alert(1)",
    // A tab or a line break starts a value: one URL per line, a TSV cell.
    "home\njavascript: alert(1)",
    "home\n javascript: alert(1)",
    "home \njavascript: alert(1)",
    "home\r\njavascript: alert(1)",
    "home\tjavascript: alert(1)",
    "home \t javascript: alert(1)",
    "home\u{c}javascript: alert(1)",
    "home\u{b}javascript: alert(1)",
    "home\u{b} javascript: alert(1)",
    "home\u{0} javascript: alert(1)",
    "home \u{1}javascript: alert(1)",
    "home\u{7f} javascript: alert(1)",
    // Separators that are not letters, with a space or without.
    "home\u{2028}javascript: alert(1)",
    "home\u{2028} javascript: alert(1)",
    "home\u{2029} javascript: alert(1)",
    "home\u{85} javascript: alert(1)",
    "home\u{a0} javascript: alert(1)",
    "home\u{200b} javascript: alert(1)",
    "\u{feff} javascript: alert(1)",
    "home\u{301} javascript: alert(1)",
    // A word directly before the scheme, and digits before the space (the
    // delay of a `Refresh` value).
    "xjavascript: alert(1)",
    "\u{e9}javascript: alert(1)",
    "0 javascript: alert(1)",
    "es6 javascript: alert(1)",
    "x_ javascript: alert(1)",
    // Code after the colon: a URL that whitespace delimits.
    "click javascript:alert(1)",
    "in javascript:x",
    "in javascript:/",
    "in javascript:\u{b}alert(1)",
    "in javascript:\u{0} alert(1)",
    "in javascript:\u{a0}alert(1)",
    // Markup.
    "<a href=\"javascript:alert(1)\">",
    "<a href=javascript:alert(1)>",
    "<a href = \" javascript: alert(1)\">",
    "<a href='\tjavascript: alert(1)'>",
    "url(javascript:alert(1))",
    "url( javascript: alert(1) )",
    "[x](javascript: alert(1))",
    "[x](<javascript: alert(1)>)",
    "[x]: javascript:alert(1)",
    "[x]: <javascript: alert(1)>",
    "<javascript:alert(1)>",
    "<link>javascript: alert(1)</link>",
    "[url]javascript: alert(1)[/url]",
    "0;url=javascript: alert(1)",
    "0; javascript: alert(1)",
    "a.png; javascript: alert(1)",
    "name, javascript: alert(1)",
    "{\"href\":\"javascript: alert(1)\"}",
    // One occurrence inside a sentence does not excuse another.
    "in javascript: use let. javascript:alert(1)",
    "javascript:alert(1) and in javascript: use let",
    "javascript:alert(1) javascript:alert(2)",
    "in javascript: use javascript: alert(1)\njavascript: alert(2)",
    // Percent-encoded forms of the above.
    "%6aavascript:alert(1)",
    "javascript%3Aalert(1)",
    "q=javascript:+alert(1)",
    "home%0Ajavascript:+alert(1)",
    "home%0D%0A+javascript:+alert(1)",
    "home%09javascript:+alert(1)",
    "home%00+javascript:+alert(1)",
    "home%E2%80%A8+javascript:+alert(1)",
];

#[test]
fn the_script_scheme_where_a_url_can_start_is_refused() {
    for text in SCHEMES {
        for rules in RULES {
            assert!(refused(text, rules), "{rules:?}: {text:?}");
        }
        let lower = super::super::text::url_decode(text).to_lowercase();
        assert!(has_script_scheme(lower.as_bytes()), "{text:?}");
        assert!(schemes(&lower), "{text:?}");
    }
}

#[test]
fn every_delimiter_before_the_scheme_refuses_it() {
    for delimiter in (0x21..0x7f_u8)
        .map(char::from)
        .filter(|character| !character.is_ascii_alphabetic())
    {
        for text in [
            format!("x{delimiter} javascript: alert(1)"),
            format!("x{delimiter}javascript: alert(1)"),
            format!("x {delimiter}  javascript: alert(1)"),
        ] {
            assert!(has_script_scheme(text.as_bytes()), "{text:?}");
            assert!(schemes(&text), "{text:?}");
        }
    }
    // Every letter keeps a sentence a sentence.
    for letter in ('a'..='z').chain(['\u{e7}', '\u{3b1}', '\u{44f}', '\u{8a9e}']) {
        let text = format!("{letter} javascript: use let");
        assert!(!has_script_scheme(text.as_bytes()), "{text:?}");
    }
}

#[test]
fn references_and_a_second_decoding_meet_the_same_contexts_under_13_1() {
    for (text, with_13_0, with_13_1) in [
        // 13.0.0 did not decode these; the 13.1 rules find the scheme.
        ("&#106;avascript:alert(1)", false, true),
        ("&#106;avascript: alert(1)", false, true),
        ("&#34; &#106;avascript: alert(1)", false, true),
        ("home&#59; &#106;avascript: alert(1)", false, true),
        ("%256aavascript:alert(1)", false, true),
        ("in+javascript%253Aalert(1)", false, true),
        // The decoded text is a sentence.
        ("in &#106;avascript: use let", false, false),
        ("tom &#38; jerry write javascript: daily", false, false),
        ("in+javascript%253A+use+let", false, false),
        // The text as sent already has the scheme after a delimiter.
        ("a&#32;javascript: alert(1)", true, true),
        ("x&#10;javascript: alert(1)", true, true),
        ("in%2520javascript:%2520use", true, true),
    ] {
        assert_eq!(refused(text, Ruleset::V13_0), with_13_0, "{text:?}");
        assert_eq!(refused(text, Ruleset::V13_1), with_13_1, "{text:?}");
    }
}

#[test]
fn the_scheme_is_met_only_where_it_is_written_in_full() {
    assert!(script_scheme_at(b"javascript:", 0));
    assert!(script_scheme_at(b"a javascript:x", 2));
    assert!(!script_scheme_at(b"a javascript:x", 1));
    assert!(!script_scheme_at(b"javascript", 0));
    assert!(!script_scheme_at(b"javascript;", 0));
    assert!(!script_scheme_at(b"java", 0));
    assert!(!script_scheme_at(b"j", 0));
    assert!(!script_scheme_at(b"j", 1));
    assert!(!script_scheme_at(b"", 5));
    assert!(!has_script_scheme(b"java script: x"));
    assert!(!has_script_scheme(b"javascript"));
    assert!(!has_script_scheme(b""));
}

#[test]
fn the_last_character_is_read_across_its_bytes() {
    assert_eq!(last_char(b""), None);
    assert_eq!(last_char(b"a"), Some('a'));
    assert_eq!(last_char("caf\u{e9}".as_bytes()), Some('\u{e9}'));
    assert_eq!(last_char("\u{8a9e}".as_bytes()), Some('\u{8a9e}'));
    assert_eq!(last_char("\u{1f600}".as_bytes()), Some('\u{1f600}'));
    // The four bytes read may start inside an earlier character.
    assert_eq!(last_char("\u{8a9e}\u{e9}".as_bytes()), Some('\u{e9}'));
    assert_eq!(last_char("\u{1f600}ab".as_bytes()), Some('b'));
    // A character cut by the caller is not a letter.
    assert_eq!(last_char(&[b'a', 0xc3]), Some(char::REPLACEMENT_CHARACTER));
}

/// Rust source that calls a `sleep` function, which 13.0.0 refused.
const RUST_SLEEPS: &[&str] = &[
    "std::thread::sleep(Duration::from_millis(10));",
    "tokio::time::sleep(Duration::from_secs(1)).await;",
    "sleep(Duration::from_secs_f64(0.5))",
    "thread::sleep(std::time::Duration::from_secs(2));",
    "sleep(core::time::Duration::from_nanos(1))",
    "sleep(tokio::time::Duration::from_micros(5)).await",
    "sleep(time::Duration::from_millis(1))",
    "loop { thread::sleep(Duration::from_secs(1)); thread::sleep(Duration::from_millis(5)); }",
    "code=thread%3A%3Asleep(Duration%3A%3Afrom_millis(10))%3B",
];

#[test]
fn sleep_before_a_rust_duration_passes() {
    for text in RUST_SLEEPS {
        for rules in RULES {
            assert!(!refused(text, rules), "{rules:?}: {text:?}");
        }
        let lower = super::super::text::url_decode(text).to_lowercase();
        assert!(!sleeps(&lower), "{text:?}");
    }
    assert!(!sleep_probe(b"sleep(duration::from_secs(1))"));
    assert!(!sleep_probe(b"sleep"));
    assert!(!sleep_probe(b"sleep (5)"));
    assert!(!sleep_probe(b"xsleep(5)"));
    assert!(!sleep_probe(b""));
}

/// Time-based probes, and every near miss of the Rust form.
const SLEEP_PROBES: &[&str] = &[
    "sleep(5)",
    "1 AND SLEEP(5)",
    "' or sleep(5)#",
    "if(1=1,sleep(5),0)",
    "(select*from(select(sleep(5)))a)",
    "sleep(if(1=1,5,0))",
    "sleep(0x5)",
    "sleep( 5 )",
    "sleep(@a)",
    "sleep('5')",
    "sleep()",
    "sleep(",
    "select pg_sleep(5)",
    "select pg_sleep(duration::from_secs(1))",
    "benchmark(1000000,md5(1))",
    "'; waitfor delay '0:0:5'--",
    "begin dbms_lock.sleep(5); end;",
    "time.sleep(5)",
    "thread.sleep(5000)",
    "Thread::sleep(5000)",
    "Kernel::sleep(5)",
    "CORE::sleep(5)",
    "std::thread::sleep(5)",
    "thread::sleep(delay)",
    "usleep(100)",
    // Anything but the constructor itself directly after the parenthesis.
    "sleep( duration::from_secs(1))",
    "sleep(\nduration::from_secs(1))",
    "sleep(duration ::from_secs(1))",
    "sleep(duration:: from_secs(1))",
    "sleep(duration::from_ secs(1))",
    "sleep(duration::from_secs (1))",
    "sleep(duration::from_(1))",
    "sleep(duration::from_secs)",
    "sleep(duration::from_secs",
    "sleep(duration::from_secs-1)",
    "sleep(duration::from)",
    "sleep(duration::new(5, 0))",
    "sleep(duration::numeric(5,2))",
    "sleep(duration::int)",
    "sleep(duration:from_secs(1))",
    "sleep(duration.from_secs(1))",
    "sleep(xduration::from_secs(1))",
    "sleep(a::duration::from_secs(1))",
    "sleep(5::duration::from_secs(1))",
    "sleep(std::duration::from_secs(1))",
    "sleep(::duration::from_secs(1))",
    "sleep(duration::from_s\u{e9}cs(1))",
    // Comments cannot put the constructor there, or take the probe away.
    "sleep(/*duration::from_secs(*/5)",
    "sleep(/**/duration::from_secs(1))",
    "sleep(/*!duration::from_secs(*/5)",
    "sleep(5/*duration::from_secs(1)*/)",
    "sleep(duration/**/::from_secs(1))",
    "sleep(duration::from_secs/**/(1))",
    "sleep(#duration::from_secs(\n5)",
    // A Rust call does not excuse a probe beside it.
    "sleep(duration::from_secs(1)) and sleep(5)",
    "sleep(5) or sleep(duration::from_secs(1))",
    "q=1+and+sleep%285%29",
];

#[test]
fn every_other_sleep_call_is_a_probe() {
    for text in SLEEP_PROBES {
        for rules in RULES {
            assert!(refused(text, rules), "{rules:?}: {text:?}");
        }
    }
    assert!(sleep_probe(b"sleep(5)"));
    assert!(sleep_probe(b"sleep("));
    assert!(sleep_probe(b"sleep(duration::from_(1))"));
    assert!(sleep_probe(b"sleep(duration::from_secs"));
    assert!(sleep_probe(b"sleep(duration::from_secs)"));
    assert!(sleep_probe(b"sleep(duration::from_secs_f64"));
    assert!(!sleep_probe(b"sleep(duration::from_secs_f64("));
    assert!(!sleep_probe(b"sleep(duration::from_x("));
    assert!(!sleep_probe(b"sleep(duration::from__("));
    assert!(!sleep_probe(b"sleep(duration::from_9("));
}

#[test]
fn the_str_statements_of_the_contexts_agree_with_the_scan() {
    for text in SENTENCES
        .iter()
        .chain(SCHEMES)
        .chain(RUST_SLEEPS)
        .chain(SLEEP_PROBES)
    {
        let lower = super::super::text::url_decode(text).to_lowercase();
        assert_eq!(
            has_script_scheme(lower.as_bytes()),
            schemes(&lower),
            "{text:?}"
        );
        let probe = (0..lower.len()).any(|at| sleep_probe(&lower.as_bytes()[at..]));
        assert_eq!(probe, sleeps(&lower), "{text:?}");
    }
}
