//! Arguments that are prose, and those that are not.

use super::*;

fn argument(text: &str) -> Reading {
    read(text.as_bytes(), Rest::Read, false)
}

fn counted(text: &str) -> Reading {
    read(text.as_bytes(), Rest::Read, true)
}

#[test]
fn values_side_by_side_ranges_and_broken_expressions_are_prose() {
    for text in [
        "",
        " )",
        "see below)",
        "7 to 9 hours)",
        "7-9 hours)",
        "6-8)",
        "6 - 8)",
        "7.5-8.5)",
        "8+)",
        "is true)",
        ".)",
        "5%)",
        "80%)",
        "1/2 an hour)",
        "n.)",
        "e.g. a nap)",
        "gpt-4 and others too)",
        "<6h)",
        "< 6 h)",
        "R$ 50)",
        "r$ 1.000.000,00)",
        "6 a 8 horas)",
        "8 de 10)",
        "7,5)",
        "https://example.com)",
        "[`f46b2e1`](https://example.com))",
        "[#4072])",
        "why?)",
        "bad!)",
        "5; then)",
        "/etc)",
        "duration::from_secs(1))",
        "22:30-06:00)",
        "#1 priority)",
        "don't worry)",
        "5, 10)",
        ",)",
        "only with `--bench`)",
        "a deep sleep (rem) phase)",
        "1.0.0)",
        "or not)",
        "p. 12)",
        "pp. 12-15)",
        "...)",
        "well...)",
        "well.. id)",
        "*sigh*)",
        "**8 hours**)",
        "i'm tired)",
        "d'\u{e1}gua)",
        "_deep_ sleep)",
        "C++)",
        "+)",
        "7 + 1 nap)",
        "+1 hour)",
        "C++ and Rust)",
        "C/C++ or Rust)",
        "Rust, C++)",
        "C++ and C#)",
    ] {
        assert_eq!(argument(&text.to_lowercase()), Reading::Prose, "{text:?}");
    }
}

#[test]
fn words_alone_are_left_to_what_precedes_the_call() {
    for text in [
        "well)",
        "select one)",
        "interval training sessions)",
        "id)",
        "t.id)",
        "id/id)",
        "id-id)",
        "id and id)",
        "not id)",
        "id is not like id)",
        "mom & dad)",
        "don't)",
        "caf\u{e9})",
        "src/main.rs)",
        "t. id)",
        "8+ hours)",
        "_deep_)",
        "_utf8 as x)",
        // Names to MySQL and MariaDB.
        "5s)",
        "8h)",
        "7h30)",
        "22h-6h)",
        "10pm-6am)",
        "~7h)",
        "$5)",
        "6\u{2013}8)",
        "5\u{ba})",
        "x.5h)",
        "r$50)",
        "a$b)",
        "abcd$5)",
        "$50.00)",
        "$5$)",
        "5h.1a)",
        "p. 1a)",
        "at)",
        "0+at)",
        // A parameter of a prepared statement.
        "?)",
    ] {
        assert_eq!(argument(text), Reading::Words, "{text:?}");
    }
    assert_eq!(counted("id, id)"), Reading::Words);
    assert_eq!(argument("id, id)"), Reading::Prose);
}

#[test]
fn numbers_expressions_and_literals_are_calls() {
    for text in [
        // A `?` behind a value is no parameter, and the rest is still read.
        "id ? $x)",
        "5)",
        "5",
        "0.5)",
        ".5)",
        "5.)",
        "1e6)",
        "1e6 x)",
        "2e-1)",
        "2e+1)",
        "1e+x)",
        "0xff)",
        "0b11)",
        "-5)",
        "+5)",
        "5+0)",
        "5 + 0)",
        "5+ true)",
        "5-x)",
        "x + 5)",
        "5 + x + 0)",
        "+ true)",
        "id+id)",
        "+id)",
        "id #+ )",
        "#1+ + id)",
        "id - 8+ + id)",
        "rest + recovery)",
        "c++ rust)",
        "not + id and id)",
        "x + null)",
        "x++5)",
        "x-5*2)",
        "x=1)",
        "5 div 2)",
        "5 or 0)",
        "not 0)",
        "true)",
        "null)",
        "current_user)",
        "(5))",
        "pi())",
        "'5')",
        "\"5\")",
        "x'35')",
        "n'5')",
        "b'11')",
        "i')",
        "t .id)",
        "*/ 5)",
        "5 * 2)",
        "_utf8 0x35)",
        "_utf8 b'11')",
        "_utf8'don't')",
        "@a)",
        "$a)",
        "5$)",
        "5$5)",
        "8h$5)",
        // Digits with the letters of a hexadecimal number.
        "5e)",
        "1a)",
        " 3d )",
        "10x)",
        "5x.1a)",
        "_utf8't see me'+1)",
        "`a`)",
        "{fn pi()})",
        "\\n)",
        "interval 5 day)",
        "interval 5 day+x)",
        "case x when 1 then 5 end)",
        "5 sounds like 5)",
        "5 member of ('[5]'))",
        // A range that falls or stands still, a fraction, a product of signs.
        "8-6)",
        "8-8)",
        "6--8)",
        "6-8-1)",
        "7/10)",
        "6/8)",
        "6&8)",
        // A keyword glued to a number is a word of its own.
        "2.0div 1)",
        "2div 1)",
        "2.div 1)",
        "2.0mod 6)",
        "2.0collate utf8mb4_bin)",
        ".5or 1)",
        "1.0and 1)",
        "2.0between 1 and 9)",
        // `!=` is one operator.
        "1!=0)",
        "5 != 6)",
        "2!=1 or 5)",
        "id!=5)",
        // MySQL drops a number whose exponent has no digits.
        "1 1.e)",
        "1.0.0e)",
        "1 .5e+)",
        "x 1.e-)",
    ] {
        assert_eq!(argument(text), Reading::Call, "{text:?}");
    }
}

#[test]
fn a_benchmark_is_idle_with_small_numbers_only() {
    for text in [
        ")",
        "1000000)",
        "100,000)",
        "1,000,000)",
        "3, 4)",
        "3.5, 4)",
        "99999, 1)",
        "1000000 rows)",
        "1000000, 4 threads)",
        "3, see below)",
        "5+5)",
        "5 + 5)",
        "x + 5)",
        "5,)",
        "1.000.000, 2)",
    ] {
        assert_eq!(counted(text), Reading::Prose, "{text:?}");
    }
    for text in [
        "fast, slow)",
        "2023, sorted)",
        "99999,b)",
        "cpu + gpu)",
        "id+id)",
    ] {
        assert_eq!(counted(text), Reading::Words, "{text:?}");
    }
    for text in [
        "100000, 1)",
        "1e5, 1)",
        "1e7div 1, 1)",
        "1000000, sorted)",
        "3, true)",
        "3, 1+1)",
        "3, md5(1))",
        "5*5, 1)",
        "5-3, 1)",
        "5 + 3, 1)",
        "+5, 1)",
        "x + 1000000, 1)",
        "id + id, id)",
        "id, id + id)",
        "3, id + id)",
        "x, true)",
        "x, 1)",
        "-1, 1)",
        "'5', 1)",
        "3, 'x')",
    ] {
        assert_eq!(counted(text), Reading::Call, "{text:?}");
    }
}

#[test]
fn a_cut_argument_is_prose_only_by_what_it_holds() {
    let cut = |text: &str| read(text.as_bytes(), Rest::Cut, false);
    for text in ["see below and", "5 minutes of", "8h of it", "/etc/hosts"] {
        assert_eq!(cut(text), Reading::Prose, "{text:?}");
    }
    for text in ["see below", "well", "5", "5 ", "6-8", "8h of", "pi()", ""] {
        assert_eq!(cut(text), Reading::Call, "{text:?}");
    }
}

#[test]
fn more_text_changes_no_early_decision() {
    let early = |text: &str| read(text.as_bytes(), Rest::Unread, false) == Reading::Prose;
    for text in [
        "see below and",
        "5 minutes of",
        "[a",
        "https://x",
        "a::b",
        "5 x xor y",
        "8h of it",
    ] {
        assert!(early(text), "{text:?}");
    }
    // The rest may join these, or be no prose.
    for text in [
        "see below",
        "8h",
        "8h of",
        "case x y ",
        "interval 5 day ",
        "a, b, c",
        "",
        "5",
    ] {
        assert!(!early(text), "{text:?}");
    }
}

#[test]
fn each_listed_word_joins_values_or_is_one() {
    for list in [INFIX, COMMON, RARE, LITERALS] {
        for word in list {
            let word = String::from_utf8_lossy(word);
            for text in [format!("5 {word} 5)"), format!("5.0{word} 5)")] {
                let literal = list == LITERALS && !text.starts_with("5.0");
                let expected = if literal {
                    Reading::Prose
                } else {
                    Reading::Call
                };
                assert_eq!(argument(&text), expected, "{text}");
            }
            assert_eq!(argument(&format!("5 {word}_ 5)")), Reading::Prose, "{word}");
        }
    }
}

#[test]
fn a_piece_ends_where_a_server_or_a_reader_ends_it() {
    for (text, kind, length) in [
        ("0h", Piece::Word, 2),
        ("5b", Piece::Word, 2),
        ("0b1", Piece::Unknown, 3),
        ("don't x", Piece::Word, 5),
        ("word'xyz", Piece::Unknown, 4),
        ("or's", Piece::Unknown, 2),
        ("i'm", Piece::Proof, 3),
        ("d'agua", Piece::Proof, 6),
        ("x's", Piece::Unknown, 1),
        ("ab\"c", Piece::Unknown, 2),
        ("r$ 5", Piece::Word, 2),
        ("abcd$", Piece::Word, 5),
        ("or$", Piece::Word, 3),
        ("config.toml", Piece::Word, 11),
        ("e.g. x", Piece::Open, 4),
        ("p. 12", Piece::Proof, 2),
        ("a... b", Piece::Proof, 4),
    ] {
        assert_eq!(piece(text.as_bytes(), None), (kind, length), "{text:?}");
    }
    // "<6h" is prose at the start only.
    assert_eq!(piece(b"<6", None), (Piece::Proof, 1));
    assert_eq!(piece(b"<6", Some(Piece::Number)), (Piece::Unknown, 1));
    // `benchmark` takes two arguments.
    assert_eq!(counted("1000000,true)"), Reading::Call);
    assert_eq!(counted("1000000,true,true)"), Reading::Prose);
}
