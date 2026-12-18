//! Studio's `data_browser::studio_layout` still takes and returns a
//! `String` ([#1011](https://github.com/Rullst/Rullst/issues/1011)).

use super::*;

fn codes(source: &str, code: &str) -> Vec<usize> {
    scan_with(source, "views.rs", &WorkspaceFacts::default())
        .into_iter()
        .filter(|(found, _)| *found == code)
        .map(|(_, line)| line)
        .collect()
}

const STUDIO: &str = "V13-STUDIO-LAYOUT-STRING";

#[test]
fn studio_layout_with_markup_or_inside_html_must_change() {
    let source = r#"use rullst::studio::data_browser::studio_layout;
fn page() -> Html<String> {
    Html(studio_layout(html! { <p>"x"</p> }, None, &[]))
}
fn nested() -> Markup {
    html! { <main>{studio_layout(body.into_string(), None, &[])}</main> }
}
fn fine(body: Markup) -> Html<String> {
    Html(studio_layout(body.into_string(), None, &[]))
}
fn wrapped(a: String, b: String, title: &str) -> Markup {
    html! {
        <main>{(studio_layout(a, None, &[]))}</main>
        <aside>{&studio_layout(b, None, &[])}</aside>
        <p>{title}</p>
    }
}
"#;
    // Other interpolations of the same `html!` body are not reported.
    assert_eq!(codes(source, STUDIO), [3, 6, 13, 14]);
    // A `let` of `html!` output passed on is located too.
    let bound = "use rullst_studio::data_browser;\nfn p() -> String {\n    let body = html! { <p>\"x\"</p> };\n    data_browser::studio_layout(body, None, &[])\n}\n";
    assert_eq!(codes(bound, STUDIO), [4]);
    // An application's own `studio_layout`, or one not imported from
    // Studio's `data_browser`, is not Studio's.
    let own = "use rullst::studio::data_browser;\nfn studio_layout(body: Markup) -> Markup { body }\nfn p() -> Markup { html! { <div>{studio_layout(html! { <p>\"x\"</p> })}</div> } }\n";
    assert_eq!(codes(own, STUDIO), Vec::<usize>::new());
    let elsewhere = "use crate::layouts::studio_layout;\nfn p() -> Markup { html! { <div>{studio_layout(html! { <p>\"x\"</p> })}</div> } }\n";
    assert_eq!(codes(elsewhere, STUDIO), Vec::<usize>::new());
}
