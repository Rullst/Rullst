//! Tests of what the attribute reading makes of a name and a value.

use super::super::markdown_attributes::{MAX_VALUE_READS, MIN_VALUE_BYTES, has_remote_attribute};
use super::{Attribute, MAX_NAME_BYTES};

fn assert_all(texts: &[&str], loads: bool) {
    for text in texts {
        assert_eq!(has_remote_attribute(text), loads, "{text:?}");
    }
}

#[test]
fn drops_marks_in_a_list_as_its_readers_do() {
    let value = |length: usize, tail: &str| format!("{{src=a {}{tail}", "b".repeat(length));
    assert_all(
        &[
            // In a name.
            "{on\"cut=x}",
            "{on'cut=x}",
            "{on/cut=x}",
            "{on>cut=x}",
            "{on\tcut=x}",
            "{: o\"nc\"ut=x}",
            "{:on\"cut=x}",
            "{b=c on\"cut=x}",
            "{b\nsr\"c=//e.x/a}",
            "{x-\"a=b}",
            // A library's name after another mark.
            "{(:[a]=b}",
            "{b/@\u{e9}=c}",
            &format!("{{on\"{}=x}}", "a".repeat(MAX_NAME_BYTES - 2)),
            // A space in quotes is dropped as well.
            "{\"on cut=x}",
            "{b \"src set=//e.x/a}",
            // In a value.
            "{src=\"\"//e.x/a}",
            "{src=\" \"//e.x/a}",
            "{src=''//e.x/a}",
            "{srcset=\"a\", //e.x/a}",
            "{srcset=\"}, \"//e.x/a}",
            "{srcset=\"a\\\"}, \"//e.x/a}",
            "{src\"set=\"\"a}, //e.x/a}",
            "{\"srcset=\"\"a}, //e.x/a}",
            "{\"src set=\"\"a}, //e.x/a}",
            "{srcset='a\\}, '//e.x/a}",
            // From more than one place where a name can start.
            "{\t:\t:on\"load=x}",
            "{b\tsr\tc=//e.x/a}",
            "{\"\t\"\t\"\tsrcset=\"\"a}, //e.x/a}",
            "{: srcset=a,\n//e.x/a}",
            "{style=\";\"background:url(//e.x/a)}",
            "{style=\"background:u\"rl(//e.x/a)}",
            &value(4_095, "}"),
            &value(4_094, "\n\nb}"),
        ],
        true,
    );
    assert_all(
        &[
            "on\"cut=x",
            "[a](l on\"cut=x)",
            "{b on cut=x}",
            "{b\" on1cut=x}",
            "{on\"cut2=x}",
            &format!("{{on\"{}=x}}", "a".repeat(MAX_NAME_BYTES - 1)),
            "{on\"cu=x}",
            "{on\"cut 1b=x}",
            "{x\"on cut=x}",
            "{b=\"on cut\" d=x}",
            "{s\"rc=l.png}",
            "{src=\"l.png\" alt=\"b: c\"}",
            "{: srcset=a,\n\n//e.x/a}",
            &value(4_094, "}"),
            &value(4_093, "\n\nb}"),
        ],
        false,
    );
}

/// The `:` some lists start with is not a name's unless its value is code.
#[test]
fn reads_a_colon_that_starts_a_list() {
    assert_all(
        &[
            "[a](l){:b=\"c(1)\"}",
            "[a](l){:b=c(1)}",
            "[a](l){:b=\"\"c(1)}",
            "[a](l){:b=\"c\"(1)}",
            "[a](l){c :b=\"c\"}",
            "[a](l){: :b=\"c\"}",
            "[a](l :b=\"c\")",
            // The name after it is one a library reads.
            "[a](l){:x-init=b}",
            "[a](l){:hx-post=b}",
            "[a](l){:data-ng-init=b}",
            "[a](l){:_=\"on load\"}",
            // Words up to another mark, or to the end.
            "[a](l){:b=c:d}",
            "[a](l){:b=\"c d}",
            "[a](l){:b=\"c d\"",
            "[a](l){:b=c\nd}",
        ],
        true,
    );
    assert_all(
        &[
            "[a](l){:target=\"_blank\"}",
            "[a](l){:rel=\"nofollow noopener\" b=c}",
            "[a](l){:width=50% b=c}",
            "[a](l){:wid\"th=50% b=c}",
            "[a](l){: width=\"50%\" height=\"9px\"}",
            "[a](l){:title=\"it's a_b\"}",
            "[a](l){:_=on}",
            "[a](l){:=\"c(1)\"}",
            "[a](l){::b=c(1)}",
            &format!("{{:b={}}}", "c".repeat(4_096)),
        ],
        false,
    );
}

#[test]
fn judges_the_attribute_by_name_and_value() {
    let refused = [
        "src=//e.x/a",
        "src = \n//e.x/a",
        "srcset=\"l.png 1x, //e.x/a 2x\"",
        "imagesrcset=//e.x/a",
        "background=//e.x/a",
        "poster=//e.x/a",
        "srcdoc=x",
        "srcset=\"{a, //e.x/a\"",
        "srcset=a::b,//e.x/a",
        "src=a.b::c",
        "src=ht&#116;ps:&#58;//e.x/a",
        "style=\"{a:url(//e.x/a)\"",
        "oncut=x",
        "onload = x",
        "src='//e.x/a",
        "style=\"background:url(//e.x/a)\"",
        "style=\"background:image-set('//e.x/a' 1x)\"",
        "style=\"background:u\\72l(//e.x/a)\"",
        "style=\"background:u/**/rl(//e.x/a)\"",
        "style=\"background:ur&#108;(//e.x/a)\"",
        "b=c/src=//e.x/a",
        "b='c'src=//e.x/a",
        "b='c':src=a",
        "b/:src=a",
        "-src=//e.x/a",
        "src=data:a",
        // What follows an open value is not known here.
        "onload=>",
        "style=>",
        "srcset=\n",
        // Names a library on the page reads.
        "x-init=a",
        "hx-get=/a",
        "data-hx-get=/a",
        "v-on:a=b",
        "ng-init=a",
        "data-ng-init=a",
        "sse-connect=/a",
        "ws-connect=/a",
        "@click=a",
        "@click.\u{e9}=a",
        "x-on:a+b=a",
        ":src=a",
        ":[a]=b",
        "@[a].b=c",
        "v-bind:[a]=b",
        "_=\"on load\"",
    ];
    let accepted = [
        "src=l.png",
        "src=\"l.png\"",
        "src",
        "data-src=//e.x/a",
        "a_src=//e.x/a",
        "title=//e.x/a",
        "on_delete=x",
        "onto=x",
        "on=x",
        "once1=x",
        "oneof=x",
        "src={a::b(//e.x)}",
        "src=file::open(a)",
        "src=a_1::b:c",
        "poster=\"{a::b}\"",
        "x.onload=x",
        "style=\"color:red\"",
        "style=\"width:calc(1px)\"",
        "style=\"content:'url'\"",
        "title=>",
        "_=x",
        "a_=\"x\"",
        "hx-=a",
        "ax-b=a",
        "::V=a",
        "@=a",
        // A name starts after white space, a quote or a slash.
        "l#:~:text=a",
        "[::1]:80=a",
        "a@b=c",
    ];
    for (attribute, loads) in refused
        .iter()
        .map(|a| (a, true))
        .chain(accepted.iter().map(|a| (a, false)))
    {
        for text in [
            format!("[a](l 't\" {attribute} x"),
            format!("![x\" {attribute} ](l.png)"),
        ] {
            assert_eq!(has_remote_attribute(&text), loads, "{text:?}");
        }
    }
}

/// Attributes repeated inside one value are judged up to the bound.
#[test]
fn overlapping_values_are_judged_up_to_the_bound() {
    // `n` values of 5n, 5(n - 1), … 5 bytes less the name and `=`.
    let nested = |n: usize| "src=/".repeat(n);
    let judged = |n: usize| (1..=n).map(|k| 5 * k - 4).sum::<usize>();
    let bound = |n: usize| MAX_VALUE_READS * 5 * n + MIN_VALUE_BYTES;
    let last = (1..).take_while(|n| judged(*n) < bound(*n)).last().unwrap();
    assert!(!has_remote_attribute(&nested(last)));
    assert!(has_remote_attribute(&nested(last + 1)));
    // A value too long to judge counts too, and values that do not overlap
    // never reach it.
    assert!(!has_remote_attribute(&"src=/ ".repeat(50_000)));
    let long = format!("src={} ", "a".repeat(4_097));
    assert!(!has_remote_attribute(&long.repeat(200)));
}

/// A value that stays open is one a renderer's own quote can end.
#[test]
fn an_open_value_is_told_by_its_first_character() {
    let stays_open = |after, list| {
        Attribute {
            before: "a",
            after,
            list,
            apart: list,
        }
        .stays_open()
    };
    for after in ["", " \t", "'b'", ")", "]", "|", " >", "\nb", " \u{b}\u{c}'"] {
        assert!(stays_open(after, false), "{after:?}");
        assert!(stays_open(after, true), "{after:?}");
    }
    for after in ["b", "\"b\"", " b", "}", "`"] {
        assert!(!stays_open(after, false), "{after:?}");
        assert!(!stays_open(after, true), "{after:?}");
    }
}

/// The time for a text four times as long stays near four times as much.
#[test]
fn time_grows_with_the_length_of_the_text() {
    let shapes: [fn(usize) -> String; 9] = [
        |n| format!("{{{}::x=a}}", "\t:".repeat(n / 2)),
        |n| format!("{{{}src={}}}", "\t:".repeat(n / 2), "a".repeat(4_000)),
        |n| format!("{} ", "&[,,](".repeat(680)).repeat(n / 4_081),
        |n| format!("&[,,{}{}", "[".repeat(n / 6), "](a".repeat(n / 6)),
        |n| "{:b=".repeat(n / 4),
        |n| "{\"\t".repeat(n / 3) + "src=a}",
        |n| format!("[a](b) {}", "\\\"".repeat(n / 2)),
        |n| format!("[a](b) {}", ">{".repeat(n / 2)),
        |n| format!("[a](b) {}", "a`b`".repeat(n / 4)),
    ];
    let time = |text: &str| {
        let run = || {
            let started = std::time::Instant::now();
            std::hint::black_box(has_remote_attribute(text));
            started.elapsed()
        };
        (0..5).map(|_| run()).min().unwrap_or_default()
    };
    for (index, shape) in shapes.iter().enumerate() {
        // A busy machine can slow one of two measurements down; time that
        // grows with the square of the length is too long in every round.
        let (short, long) = (shape(1 << 16), shape(1 << 18));
        let rounds = std::iter::repeat_with(|| (time(&short), time(&long)));
        let slow: Vec<_> = rounds
            .take(5)
            .take_while(|(short, long)| *long >= 9 * *short)
            .collect();
        assert!(slow.len() < 5, "shape {index}: {slow:?}");
    }
}
