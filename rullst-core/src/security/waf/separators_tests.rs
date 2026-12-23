//! The table of separators against a plain reader.

use super::*;

/// The run at `at`, read forward as the documentation of each dialect
/// describes it.
fn plain(text: &[u8], start: usize, dialect: Dialect) -> Run {
    let mut run = Run::none(start);
    'separator: loop {
        let at = run.end();
        let rest = &text[at..];
        match rest {
            [byte, ..] if is_space(*byte) => run.end += 1,
            [b'/', b'*', ..] => {
                let (mut depth, mut inner) = (1_usize, at + 2);
                while depth > 0 {
                    match &text[inner.min(text.len())..] {
                        [] => return run,
                        [b'*', b'/', ..] => (depth, inner) = (depth - 1, inner + 2),
                        [b'/', b'*', ..] if dialect == Dialect::PostgreSql => {
                            (depth, inner) = (depth + 1, inner + 2);
                        }
                        _ => inner += 1,
                    }
                }
                run.end = offset(inner);
                run.comment = true;
                if rest[2] == b'!' || rest[2..].starts_with(b"m!") {
                    run.executable = run.executable.or(NonZeroU32::new(offset(at + 1)));
                }
            }
            [b'-', b'-', ..] | [b'#', ..] => {
                let opens = match dialect {
                    Dialect::PostgreSql => rest[0] == b'-',
                    Dialect::MySql => {
                        rest[0] == b'#' || rest.get(2).is_none_or(|byte| *byte <= b' ')
                    }
                };
                if !opens {
                    return run;
                }
                for (offset, byte) in rest.iter().enumerate() {
                    if *byte == b'\n' || (*byte == b'\r' && dialect == Dialect::PostgreSql) {
                        run = Run {
                            comment: true,
                            ..Run {
                                end: super::offset(at + offset),
                                ..run
                            }
                        };
                        continue 'separator;
                    }
                }
                return run;
            }
            _ => return run,
        }
    }
}

fn agrees(text: &[u8]) {
    let mut separators = Separators::of(text, 0);
    for at in 0..=text.len() {
        separators.forget_before(at);
        // The table is asked for the start of a run of whitespace only.
        if at > 0 && is_space(text[at - 1]) {
            continue;
        }
        for dialect in DIALECTS {
            assert_eq!(
                separators.at(dialect, at).0,
                plain(text, at, dialect),
                "{dialect:?} {:?} at {at}",
                String::from_utf8_lossy(text)
            );
        }
    }
}

#[test]
fn the_table_agrees_with_a_plain_reader_on_every_short_text() {
    let alphabet = b"/*-#\n\r x";
    let mut texts = vec![Vec::new()];
    for length in 1..=6 {
        let longer: Vec<Vec<u8>> = texts
            .iter()
            .filter(|text| text.len() == length - 1)
            .flat_map(|text| {
                alphabet
                    .iter()
                    .map(|byte| [text.as_slice(), &[*byte]].concat())
            })
            .collect();
        texts.extend(longer);
    }
    texts.iter().for_each(|text| agrees(text));
    assert!(texts.len() > 200_000);
}

#[test]
fn long_runs_and_executable_comments_agree_too() {
    for text in [
        "/*!x*/ y",
        "/*m!x*/ y",
        "/* ! */ /*! */ # z\n y",
        "x/*!/* */ */ y",
        "/*!",
        "a /*b*/ /*!c*/ d /*e*/",
    ] {
        agrees(text.as_bytes());
    }
    for spaces in [SHORT - 1, SHORT, SHORT + 1, 200] {
        for tail in ["", "x", "/*x*/ y", "#x", "-- x\n\u{b}\n y", "/ x"] {
            agrees(format!("a{0}{tail}{0}b{0}{tail}", " ".repeat(spaces)).as_bytes());
        }
    }
}

#[test]
fn a_dialect_differs_only_where_a_comment_may_start() {
    let separators = Separators::of(b"a  b #c\nd", 0);
    separators.at(Dialect::MySql, 1);
    assert!(separators.same_for_all());
    assert_eq!(separators.at(Dialect::MySql, 4).0.end(), 8);
    assert!(!separators.same_for_all());
    assert_eq!(separators.at(Dialect::PostgreSql, 4).0.end(), 5);
    assert!(!separators.same_for_all());
    assert!(separators.same_for_all());
}

/// A run that is read where it stands takes the same steps in every text, and
/// one that is searched for takes more in a text with more of them.
#[test]
fn a_search_takes_steps_by_what_is_stored() {
    let steps = |text: &str, dialect| Separators::of(text.as_bytes(), 0).at(dialect, 1).1;
    assert_eq!(steps("a  b", Dialect::MySql), READ);
    assert_eq!(steps("a b /*x*/ c /*y*/ d", Dialect::MySql), READ);
    assert_eq!(steps("a/*x*/", Dialect::MySql), READ);
    assert_eq!(steps(&"a#\n".repeat(16), Dialect::MySql), READ + 4 * SEARCH);
    assert_eq!(
        steps(&"a/*x*/".repeat(16), Dialect::MySql),
        READ + 4 * SEARCH
    );
    // Only PostgreSQL reads a comment in these.
    assert_eq!(
        steps(&"a--b\n".repeat(16), Dialect::MySql),
        READ + 4 * SEARCH
    );
}

#[test]
fn the_first_executable_comment_and_its_content_are_found() {
    let first = |text: &str| {
        Separators::of(text.as_bytes(), 0)
            .at(Dialect::MySql, 0)
            .0
            .executable()
    };
    assert_eq!(first("/*!x*/ y"), Some(0));
    assert_eq!(first(" /*x*/ /*m!x*/ /*!y*/z"), Some(7));
    assert_eq!(first(" /*x*/ y /*!z*/"), None);
    for (text, content) in [
        ("/*!x*/", Some(3)),
        ("/*!50000 x*/", Some(8)),
        ("/*m!100000x*/", Some(10)),
        ("/*x*/", None),
        ("/* !x*/", None),
        ("/*mx*/", None),
        ("!x", None),
    ] {
        assert_eq!(executable_content(text.as_bytes(), 0), content, "{text}");
    }
    assert_eq!(executable_content(b"x", 5), None);
}

#[test]
fn a_dropped_number_has_a_point_and_an_exponent_without_digits() {
    for (text, end) in [
        ("1.e(", Some(3)),
        ("1.e", Some(3)),
        (".5e+(", Some(4)),
        ("1.0e- x", Some(5)),
        ("1.0.0e)", Some(6)),
        ("1e(", None),
        ("1.e5", None),
        ("1.e+5", None),
        ("1.ex", None),
        ("1.e_", None),
        ("1.e\u{e9}", None),
        (".e(", None),
        ("1.5(", None),
        ("x1.e", None),
        ("", None),
    ] {
        assert_eq!(dropped_number(text.as_bytes(), 0), end, "{text}");
    }
    assert_eq!(dropped_number(b"1", 9), None);
}

#[test]
fn only_runs_that_are_asked_for_are_kept() {
    let kept = |text: &str| Separators::of(text.as_bytes(), 0).runs.len();
    assert_eq!(kept(&format!("a{}b", " ".repeat(SHORT))), 0);
    assert_eq!(kept(&format!("a{}b", " ".repeat(SHORT + 1))), 1);
    assert_eq!(kept("a /*x*/ b"), 1);
    let mut separators = Separators::of(b"a/*x*/b/*y*/c#d\n", 0);
    assert_eq!((separators.runs.len(), separators.others.len()), (3, 1));
    separators.forget_before(7);
    assert_eq!((separators.runs.len(), separators.others.len()), (2, 1));
    separators.forget_before(14);
    assert_eq!((separators.runs.len(), separators.others.len()), (0, 0));
}
