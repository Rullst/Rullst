#![deny(deprecated)]
extern crate self as rullst;

pub mod html {
    pub struct Markup;

    impl Markup {
        pub fn from_trusted(_: String) -> Self {
            Markup
        }
    }

    pub struct RawHtml;

    pub enum AttributePresence {
        Absent,
        Bare,
        Value(String),
    }

    pub trait OptionalAttribute {
        fn presence(&self) -> AttributePresence;
    }

    impl<T> OptionalAttribute for Option<T> {
        fn presence(&self) -> AttributePresence {
            AttributePresence::Absent
        }
    }

    pub fn optional_attr<T: OptionalAttribute + ?Sized>(value: &T) -> AttributePresence {
        value.presence()
    }

    pub fn push_escaped<T: ?Sized>(_: &mut String, _: &T) {}

    pub fn push_escaped_attr<T: ?Sized>(_: &mut String, _: &T) {}
}

use rullst_macros::html;

fn main() {
    let script_data = "alert(1)";
    let css_data = "red";
    let doc_text = "<p>untrusted</p>";
    let maybe_doc: Option<&str> = Some(doc_text);
    let safe_markup = html::Markup;
    let safe_opt_markup = Some(&safe_markup);
    let safe_raw = html::RawHtml;
    let flag = true;
    let _ = html! {
        <script>{script_data}</script>
        <style>@if flag { {css_data} }</style>
        <iframe srcdoc={doc_text}></iframe>
        <iframe srcdoc?={maybe_doc}></iframe>
        <iframe srcdoc={&safe_markup}></iframe>
        <iframe srcdoc?={safe_opt_markup}></iframe>
        <script>{&safe_raw}</script>
        <style>{&safe_markup}</style>
    };
}
