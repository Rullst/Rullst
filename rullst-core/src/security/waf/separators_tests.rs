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
                run.executable |= rest[2] == b'!' || rest[2..].starts_with(b"m!");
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
                separators.at(dialect, at),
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
    assert_eq!(separators.at(Dialect::MySql, 4).end(), 8);
    assert!(!separators.same_for_all());
    assert_eq!(separators.at(Dialect::PostgreSql, 4).end(), 5);
    assert!(!separators.same_for_all());
    assert!(separators.same_for_all());
}
