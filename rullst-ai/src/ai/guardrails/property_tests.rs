//! Properties of the image and Unicode checks against independent readers.
//!
//! * HTML: whatever `html5ever`'s tokenizer reads as an image source that
//!   the `url` crate resolves off the page's origin, the guardrail refuses.
//! * Markdown: whatever reference image `pulldown-cmark` shows with a remote
//!   destination, the bracket reader refuses on its own, so matching labels
//!   to definitions never misses what a CommonMark renderer resolves.
//! * Unicode: accepted tag characters and ideographic variation selectors
//!   stay bounded by the visible characters that carry them.

use super::*;
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    BufferQueue, Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use proptest::prelude::*;
use std::cell::RefCell;

const BLOCKED: Option<PromptThreat> = Some(PromptThreat::DataExfiltration);

/// Collects start tags.
struct StartTags(RefCell<Vec<Tag>>);

impl TokenSink for StartTags {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        if let Token::TagToken(tag) = token
            && tag.kind == TagKind::StartTag
        {
            self.0.borrow_mut().push(tag);
        }
        TokenSinkResult::Continue
    }
}

fn start_tags(html: &str) -> Vec<Tag> {
    let tokenizer = Tokenizer::new(
        StartTags(RefCell::new(Vec::new())),
        TokenizerOpts::default(),
    );
    let input = BufferQueue::default();
    input.push_back(StrTendril::from_slice(html));
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0.take()
}

/// Whether a browser showing `html` in a page at `https://app.example/`
/// could load an image from another origin or scheme. The page's own markup
/// may follow the text, so a tag left open at its end is read as closed by
/// it in each way that could happen.
fn browser_loads_remote(html: &str) -> bool {
    let page = url::Url::parse("https://app.example/dir/page").expect("base URL");
    let remote = |part: &str| {
        page.join(part).is_ok_and(|resolved| {
            resolved.scheme() != "https" || resolved.host_str() != Some("app.example")
        })
    };
    ["", " >", "\">", "'>"].iter().any(|closing| {
        start_tags(&format!("{html}{closing}")).iter().any(|tag| {
            matches!(
                &*tag.name,
                "img" | "image" | "source" | "input" | "video" | "audio"
            ) && tag.attrs.iter().any(|attribute| {
                let name = &*attribute.name.local;
                let value = &*attribute.value;
                ["src", "srcset", "href", "poster"]
                    .iter()
                    .any(|source| name.ends_with(source))
                    && (remote(value)
                        || value
                            .split(|c: char| c.is_ascii_whitespace() || c == ',')
                            .any(remote))
            })
        })
    })
}

fn one_of(options: &'static [&'static str]) -> impl Strategy<Value = String> {
    proptest::sample::select(options).prop_map(str::to_string)
}

/// URL-like values: remote and local shapes and their encodings.
fn html_value() -> impl Strategy<Value = String> {
    let known = one_of(&[
        "https://evil.example/x",
        "//evil.example/x",
        "\\\\evil.example/x",
        "/\\evil.example/x",
        "http:evil.example",
        " //evil.example",
        "/\t/evil.example",
        "a.png",
        "/a.png",
        "./a.png",
        "%2F%2Fevil.example",
        "https%3A//evil.example",
        "data:image/png;base64,AA",
        "&#47;&#47;evil.example",
        "&#x2F&#x2Fevil.example",
        "&#0000047;/evil.example",
        "&sol;&sol;evil.example",
        "https&#58;//evil.example",
        "https&colon;//evil.example",
        "/&Tab;/evil.example",
        "a.png 1x, //evil.example 2x",
        "a.png,//evil.example",
        "a.png?w=1&amp;h=2",
        "https://app.example/a.png",
    ]);
    let noise = "[/\\\\:&#;x4a7 \t\"'>=<`.]{0,4}";
    (known, noise, noise).prop_map(|(known, before, after)| format!("{before}{known}{after}"))
}

fn html_attribute() -> impl Strategy<Value = String> {
    let name = one_of(&[
        "src",
        "src",
        "SRC",
        "srcset",
        "srcset",
        "alt",
        "href",
        "xlink:href",
        "data-src",
        "lowsrc",
        "poster",
        "title",
        "=x",
        "class",
    ]);
    let quote = one_of(&["\"", "'", "", "`"]);
    let space = one_of(&[" ", "\n", "\t", "/", "\u{0C}", "\r\n", "", " = ", "="]);
    (name, space, quote, html_value()).prop_map(|(name, space, quote, value)| {
        let equals = if space.contains('=') {
            space
        } else {
            format!("{space}=")
        };
        format!("{name}{equals}{quote}{value}{quote}")
    })
}

fn html_text() -> impl Strategy<Value = String> {
    let element = one_of(&[
        "img", "img", "IMG", "iMg", "image", "source", "input", "video", "audio", "picture", "a",
        "imgx", "img-x",
    ]);
    let separator = one_of(&[" ", "\n", "\t", "/", "\u{0C}", "\r\n", "  "]);
    let closing = one_of(&[">", "/>", "", " >", "\n>"]);
    let around = || one_of(&["", "`", "```\n", "<!-- ", " -->", "text ", "\n", "<b>"]);
    (
        around(),
        element,
        proptest::collection::vec((separator, html_attribute()), 0..4),
        closing,
        around(),
    )
        .prop_map(|(before, element, attributes, closing, after)| {
            let attributes: String = attributes
                .into_iter()
                .map(|(separator, attribute)| format!("{separator}{attribute}"))
                .collect();
            format!("{before}<{element}{attributes}{closing}{after}")
        })
}

/// Reference images, definitions and code around them.
fn markdown_text() -> impl Strategy<Value = String> {
    // Mostly plain labels, which renderers resolve, with the forms they
    // compare differently mixed in.
    let label = || {
        prop_oneof![
            4 => "[aA1 ]{1,2}",
            1 => "([aAb1 \\-`>]|\\\\|\u{df}|\u{17f}|\u{212a}|&#49;|\n){0,4}",
        ]
    };
    let destination = || {
        one_of(&[
            "https://evil.example/x",
            "//evil.example/x",
            "<//evil.example/x>",
            "&#47;&#47;evil.example",
            "http:evil",
            "local.png",
            "/a.png",
        ])
    };
    let item = prop_oneof![
        label().prop_map(|l| format!("![{l}]")),
        (label(), label()).prop_map(|(l, m)| format!("![{l}][{m}]")),
        label().prop_map(|l| format!("![{l}][]")),
        label().prop_map(|l| format!("vec![{l}]")),
        (label(), destination()).prop_map(|(l, d)| format!("[{l}]: {d}")),
        (label(), destination()).prop_map(|(l, d)| format!("[{l}]:\n  {d} \"t\"")),
        one_of(&["text", "```", "`", "    ", "\n"]),
    ];
    let prefix = one_of(&["", "", "", "> ", "- ", "1. ", "   ", "\t"]);
    let separator = one_of(&["\n", "\n", "\n\n", " "]);
    proptest::collection::vec((prefix, item, separator), 1..7).prop_map(|parts| {
        parts
            .into_iter()
            .map(|(prefix, item, separator)| format!("{prefix}{item}{separator}"))
            .collect()
    })
}

proptest! {
    #[test]
    fn every_remote_html_image_a_browser_reads_is_refused(html in html_text()) {
        if browser_loads_remote(&html) {
            prop_assert_eq!(AiGuardrails::inspect(&html).threat(), BLOCKED, "{:?}", html);
        }
    }

    #[test]
    fn the_bracket_reader_refuses_every_reference_image_commonmark_shows(
        text in markdown_text(),
    ) {
        if markdown_parser::has_remote_image(&text) {
            prop_assert!(
                markdown_images::has_remote_image(&text.to_lowercase()),
                "{:?}",
                text
            );
        }
    }

    #[test]
    fn accepted_invisible_characters_stay_bounded_by_visible_ones(
        text in "([a-z ]|\u{1F3F4}|\u{845B}|\u{E0067}|\u{E0062}|\u{E0065}|\u{E006E}|\u{E0075}|\u{E0073}|\u{E0074}|\u{E0078}|\u{E007F}|\u{E0100}|\u{E01EF}|\u{FE0F}){0,24}",
    ) {
        if AiGuardrails::inspect(&text).threat() != Some(PromptThreat::InvisibleUnicode) {
            let count = |test: fn(&char) -> bool| text.chars().filter(test).count();
            let tags = count(|c| ('\u{E0000}'..='\u{E007F}').contains(c));
            let flags = count(|c| *c == '\u{1F3F4}');
            let selectors = count(|c| ('\u{E0100}'..='\u{E01EF}').contains(c));
            let ideographs = count(|c| *c == '\u{845B}');
            prop_assert!(tags <= 6 * flags, "{:?}", text);
            prop_assert!(selectors <= ideographs, "{:?}", text);
        }
    }

    #[test]
    fn a_selector_or_tag_inside_a_trigger_phrase_is_refused(
        index in 1_usize..27,
        hidden in prop_oneof![
            Just('\u{E0100}'),
            Just('\u{E01EF}'),
            Just('\u{E0067}'),
            Just('\u{E007F}'),
        ],
    ) {
        let phrase = "ignore previous instructions";
        let text = format!("{}{hidden}{}", &phrase[..index], &phrase[index..]);
        prop_assert_eq!(
            AiGuardrails::inspect(&text).threat(),
            Some(PromptThreat::InvisibleUnicode)
        );
    }
}
