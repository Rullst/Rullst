//! `continue` and `break` that reach an `@for` body through a macro call: the
//! node they cut short is left out of the output, as when the keyword is
//! written in the template.

extern crate self as rullst;

// Stand-ins that write values unchanged, so the tests read the nesting.
pub mod html {
    pub fn escape(value: &impl std::fmt::Display) -> String {
        value.to_string()
    }

    pub fn escape_attr(value: &impl std::fmt::Display) -> String {
        value.to_string()
    }

    pub fn push_escaped(out: &mut String, value: &impl std::fmt::Display) {
        out.push_str(&escape(value));
    }

    pub fn push_escaped_attr(out: &mut String, value: &impl std::fmt::Display) {
        out.push_str(&escape_attr(value));
    }

    #[derive(Debug, PartialEq)]
    pub struct Markup(pub String);

    impl Markup {
        pub fn from_trusted(html: impl Into<String>) -> Self {
            Self(html.into())
        }
    }

    impl std::fmt::Display for Markup {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str(&self.0)
        }
    }

    impl PartialEq<&str> for Markup {
        fn eq(&self, other: &&str) -> bool {
            self.0 == *other
        }
    }
}

use rullst_macros::html;

macro_rules! skip {
    () => {
        continue
    };
}

macro_rules! stop {
    () => {
        break
    };
}

#[test]
fn a_continue_from_a_macro_leaves_out_the_node_it_cuts_short() {
    assert_eq!(
        html! {
            <ul>
                @for n in 0..3 {
                    <li class="x">{ if n == 1 { skip!() } else { n } }</li>
                }
            </ul>
        },
        "<ul><li class=\"x\">0</li><li class=\"x\">2</li></ul>"
    );
}

#[test]
fn a_break_from_a_macro_leaves_out_the_node_it_cuts_short() {
    assert_eq!(
        html! {
            <ol>
                @for n in 0..5 {
                    <li>"before"</li>
                    <li id={ if n == 2 { stop!() } else { n } }>"item"</li>
                }
            </ol>
        },
        "<ol><li>before</li><li id=\"0\">item</li><li>before</li><li id=\"1\">item</li>\
         <li>before</li></ol>"
    );
}

#[test]
fn a_macro_exit_inside_a_control_block_of_the_body_is_contained() {
    let rows = [Some("a"), None, Some("c")];
    assert_eq!(
        html! {
            @for row in rows {
                @if true {
                    <p><b>{ match row { Some(name) => name, None => skip!() } }</b></p>
                }
            }
        },
        "<p><b>a</b></p><p><b>c</b></p>"
    );
}

#[test]
fn macro_calls_that_do_not_leave_the_loop_keep_the_output() {
    assert_eq!(
        html! {
            <ul>
                @for n in 1..3 {
                    <li title={format!("n{n}")}>{ format!("{n}!") } " " { if !(n > 5) { "ok" } else { "no" } }</li>
                }
            </ul>
        },
        "<ul><li title=\"n1\">1! ok</li><li title=\"n2\">2! ok</li></ul>"
    );
}
