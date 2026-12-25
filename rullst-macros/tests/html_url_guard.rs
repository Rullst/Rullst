extern crate self as rullst;

// Stand-ins that pass values through unchanged (escaping only `"`), so the
// generated URL guard sees the scheme a browser would. Real escaping is
// tested by the facade; these tests check which attributes and elements the
// expansion guards.
pub mod html {
    pub fn escape(value: &impl std::fmt::Display) -> String {
        value.to_string()
    }

    pub fn escape_attr(value: &impl std::fmt::Display) -> String {
        value.to_string().replace('"', "&quot;")
    }

    pub fn push_escaped(out: &mut String, value: &impl std::fmt::Display) {
        out.push_str(&escape(value));
    }

    pub fn push_escaped_attr(out: &mut String, value: &impl std::fmt::Display) {
        out.push_str(&escape_attr(value));
    }

    pub enum AttributePresence {
        Absent,
        Bare,
        Value(String),
    }

    pub trait OptionalAttribute {
        fn presence(&self) -> AttributePresence;
    }

    impl OptionalAttribute for bool {
        fn presence(&self) -> AttributePresence {
            if *self {
                AttributePresence::Bare
            } else {
                AttributePresence::Absent
            }
        }
    }

    impl<T: std::fmt::Display> OptionalAttribute for Option<T> {
        fn presence(&self) -> AttributePresence {
            match self {
                Some(value) => AttributePresence::Value(escape_attr(value)),
                None => AttributePresence::Absent,
            }
        }
    }

    pub fn optional_attr<T: OptionalAttribute + ?Sized>(value: &T) -> AttributePresence {
        value.presence()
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

    pub struct RawHtml(pub String);

    impl std::fmt::Display for RawHtml {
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

const SCRIPT: &str = "javascript:alert(1)";
const DATA: &str = "data:text/html,<b>x</b>";

#[test]
fn every_url_attribute_replaces_a_script_url() {
    let url = SCRIPT;
    assert_eq!(
        html! {
            <form action={url} data={url} formaction={url}>
                <a href={url} cite={url} xlink:href={url}>"a"</a>
                <img src={url} longdesc={url} usemap={url} />
                <video poster={url}></video>
                <body background={url}></body>
                <object codebase={url}></object>
                <menuitem icon={url}></menuitem>
                <html manifest={url}></html>
            </form>
        },
        "<form action=\"#\" data=\"#\" formaction=\"#\"><a href=\"#\" cite=\"#\" \
         xlink:href=\"#\">a</a><img src=\"#\" longdesc=\"#\" usemap=\"#\" /><video \
         poster=\"#\"></video><body background=\"#\"></body><object codebase=\"#\"></object>\
         <menuitem icon=\"#\"></menuitem><html manifest=\"#\"></html></form>"
    );
}

#[test]
fn url_attribute_names_match_in_any_case() {
    let url = SCRIPT;
    assert_eq!(
        html! { <a HREF={url} Src={url}>"a"</a> },
        "<a HREF=\"#\" Src=\"#\">a</a>"
    );
}

#[test]
fn other_attributes_keep_a_script_like_value() {
    let url = SCRIPT;
    assert_eq!(
        html! { <a title={url} data-href={url} hrefs={url}>"a"</a> },
        "<a title=\"javascript:alert(1)\" data-href=\"javascript:alert(1)\" \
         hrefs=\"javascript:alert(1)\">a</a>"
    );
}

#[test]
fn data_urls_stay_only_on_media_elements() {
    let url = DATA;
    assert_eq!(
        html! {
            <div>
                <img src={url} /><IMG src={url} /><image href={url}></image>
                <audio src={url}></audio><video src={url}></video>
                <source src={url} /><track src={url} />
                <a href={url}>"a"</a><iframe src={url}></iframe>
            </div>
        },
        "<div><img src=\"data:text/html,<b>x</b>\" /><IMG src=\"data:text/html,<b>x</b>\"></IMG>\
         <image href=\"data:text/html,<b>x</b>\"></image><audio src=\"data:text/html,<b>x</b>\">\
         </audio><video src=\"data:text/html,<b>x</b>\"></video><source \
         src=\"data:text/html,<b>x</b>\" /><track src=\"data:text/html,<b>x</b>\" /><a \
         href=\"#\">a</a><iframe src=\"#\"></iframe></div>"
    );
    // A script URL is replaced on media elements too.
    let url = SCRIPT;
    assert_eq!(html! { <img src={url} /> }, "<img src=\"#\" />");
}

#[test]
fn conditional_url_attributes_are_guarded() {
    let script = Some(SCRIPT);
    let data = Some(DATA);
    let safe = Some("/path?a=1");
    assert_eq!(
        html! { <a href?={script} cite?={safe}>"a"</a> },
        "<a href=\"#\" cite=\"/path?a=1\">a</a>"
    );
    assert_eq!(
        html! { <img src?={data} /> },
        "<img src=\"data:text/html,<b>x</b>\" />"
    );
    assert_eq!(html! { <a href?={data}>"a"</a> }, "<a href=\"#\">a</a>");
    // A conditional value that is not a URL attribute is written unchanged.
    assert_eq!(
        html! { <a title?={script}>"a"</a> },
        "<a title=\"javascript:alert(1)\">a</a>"
    );
}

#[test]
fn values_an_svg_animation_writes_into_a_link_are_guarded() {
    for script in [
        SCRIPT,
        "VBScript:x",
        " \u{1}java\tscript\n:x",
        "/a;javascript:x",
        "/a; \r\njavascript:x;/b",
        ";;javascript:x",
    ] {
        let optional = Some(script);
        assert_eq!(
            html! {
                <a href="/"><set attributeName="href" to={script} />
                <SET to?={optional} />
                <animate attributeName="xlink:href" from={script} TO={script} values?={optional} /></a>
            },
            "<a href=\"/\"><set attributeName=\"href\" to=\"#\"></set><SET to=\"#\"></SET>\
             <animate attributeName=\"xlink:href\" from=\"#\" TO=\"#\" values=\"#\"></animate></a>",
            "{script:?}"
        );
    }
    // A template whose only animated value is conditional has the guard too.
    let script = Some(SCRIPT);
    assert_eq!(html! { <set to?={script} /> }, "<set to=\"#\"></set>");
    // Every other animated value is written as it is.
    for kept in [
        "0;0.5;1",
        "/a;/b?c=javascript:x",
        "data:image/png;base64,AA",
        "",
        ";",
        "é;à",
    ] {
        assert_eq!(
            html! { <animate from={kept} to={kept} values={kept} /> }.0,
            format!("<animate from=\"{kept}\" to=\"{kept}\" values=\"{kept}\"></animate>")
        );
    }
    // The names mean something else on other elements.
    let (script, seconds) = (SCRIPT, 3);
    assert_eq!(
        html! { <p to={script} values={script}><set by={script} to={seconds} /></p> },
        "<p to=\"javascript:alert(1)\" values=\"javascript:alert(1)\">\
         <set by=\"javascript:alert(1)\" to=\"3\"></set></p>"
    );
}

#[test]
fn safe_urls_and_static_values_are_written_unchanged() {
    let url = "https://example.com/a?b=\"c\"";
    assert_eq!(
        html! { <a href={url} title="javascript:static">"a"</a> },
        "<a href=\"https://example.com/a?b=&quot;c&quot;\" title=\"javascript:static\">a</a>"
    );
}

#[test]
fn htmx_json_attributes_neutralize_js_prefixes_and_keep_json() {
    let js_short = "js:alert(1)";
    let js_upper = "  \tJ\nS:foo()";
    let js_long = "JavaScript:alert(2)";
    let json = r#"{"X-CSRF-Token": "tok-123"}"#;
    let opt_js = Some(js_short);
    let opt_json = Some(json);
    assert_eq!(
        html! {
            <button
                hx-vals={js_short}
                HX-HEADERS={js_long}
                data-hx-vals={js_upper}
                data-hx-headers={json}
            >"Go"</button>
        },
        "<button hx-vals=\"{}\" HX-HEADERS=\"{}\" data-hx-vals=\"{}\" \
         data-hx-headers=\"{&quot;X-CSRF-Token&quot;: &quot;tok-123&quot;}\">Go</button>"
    );
    assert_eq!(
        html! {
            <button hx-vals?={opt_js} hx-headers?={opt_json} title={js_short}>"Go"</button>
        },
        "<button hx-vals=\"{}\" hx-headers=\"{&quot;X-CSRF-Token&quot;: &quot;tok-123&quot;}\" \
         title=\"js:alert(1)\">Go</button>"
    );
    // Longer unknown prefixes such as `javascriptx:` are not `js:`/`javascript:`.
    let not_js = "javascriptx:1";
    assert_eq!(
        html! { <div hx-vals={not_js}></div> },
        "<div hx-vals=\"javascriptx:1\"></div>"
    );
}

/// What JavaScript's `String.prototype.trim()` strips besides ASCII
/// whitespace: htmx 2.0.11 reads `hx-vals`, `hx-headers` and `hx-request`
/// with `trim()` before it looks for `js:` or `javascript:`.
const JS_TRIMMED: [&str; 18] = [
    "\u{a0}", "\u{feff}", "\u{1680}", "\u{2000}", "\u{2001}", "\u{2002}", "\u{2003}", "\u{2004}",
    "\u{2005}", "\u{2006}", "\u{2007}", "\u{2008}", "\u{2009}", "\u{200a}", "\u{2028}", "\u{2029}",
    "\u{202f}", "\u{205f}",
];

#[test]
fn htmx_json_attributes_skip_the_whitespace_javascript_trims() {
    for lead in JS_TRIMMED
        .into_iter()
        .chain(["\u{3000}", "\u{180e}", " \u{a0}\t\u{3000}\u{feff}"])
    {
        let short = format!("{lead}js:alert(1)");
        let long = format!("{lead}JavaScript:alert(1)");
        assert_eq!(
            html! { <div hx-vals={short} hx-headers={long} data-hx-vals={short}></div> },
            "<div hx-vals=\"{}\" hx-headers=\"{}\" data-hx-vals=\"{}\"></div>",
            "{lead:?}"
        );
        let json = format!("{lead}{{\"q\": 1}}");
        assert_eq!(
            html! { <div hx-vals={json}></div> }.0,
            format!("<div hx-vals=\"{lead}{{&quot;q&quot;: 1}}\"></div>"),
            "{lead:?}"
        );
    }
    // JavaScript's `trim()` keeps these, so htmx reads the value as JSON and
    // never evaluates it: it is written unchanged. (U+180E is replaced too:
    // engines with Unicode tables older than 6.3 trim it.)
    for lead in ["\u{85}", "\u{200b}", "x"] {
        let value = format!("{lead}js:alert(1)");
        assert_eq!(
            html! { <div hx-vals={value}></div> }.0,
            format!("<div hx-vals=\"{lead}js:alert(1)\"></div>"),
            "{lead:?}"
        );
    }
}

#[test]
fn hx_request_is_guarded_like_hx_vals_and_hx_vars_is_written_as_given() {
    let script = "\u{a0}js:{timeout: document.cookie.length}";
    let json = r#"{"timeout": 100}"#;
    assert_eq!(
        html! { <form hx-request={script} DATA-HX-REQUEST={script}></form> },
        "<form hx-request=\"{}\" DATA-HX-REQUEST=\"{}\"></form>"
    );
    assert_eq!(
        html! { <form hx-request={json}></form> },
        "<form hx-request=\"{&quot;timeout&quot;: 100}\"></form>"
    );
    // htmx evaluates the whole of `hx-vars`, with or without a prefix: no
    // replacement could keep a dynamic value working, so it is documented as
    // an attribute for trusted values only and written as given.
    let vars = "count: 1";
    assert_eq!(
        html! { <form hx-vars={vars}></form> },
        "<form hx-vars=\"count: 1\"></form>"
    );
}

#[test]
#[deny(deprecated)]
fn trusted_markup_and_raw_html_pass_context_probes_without_warning() {
    let doc = html::Markup::from_trusted("<p>ok</p>");
    let opt_doc = Some(&doc);
    let none_doc: Option<html::Markup> = None;
    let raw_js = html::RawHtml("console.log(1);".to_string());
    let raw_css = html::Markup::from_trusted("body{margin:0}");
    let dyn_frame = html! { <iframe srcdoc={&doc}></iframe> };
    let opt_frame =
        html! { <iframe srcdoc?={opt_doc}></iframe><iframe srcdoc?={none_doc}></iframe> };
    let out = html! {
        <script>{raw_js}</script>
        <style>{raw_css}</style>
        <style>"body{color:red}"</style>
    };
    assert_eq!(dyn_frame, "<iframe srcdoc=\"<p>ok</p>\"></iframe>");
    assert_eq!(
        opt_frame,
        "<iframe srcdoc=\"<p>ok</p>\"></iframe><iframe></iframe>"
    );
    assert!(out.0.contains("<script>console.log(1);</script>"));
    assert!(out.0.contains("<style>body{margin:0}</style>"));
    assert!(out.0.contains("<style>body{color:red}</style>"));
}
