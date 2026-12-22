//! The CommonMark reading of the image check.
//!
//! The text is parsed by `pulldown-cmark`, a CommonMark 0.31 parser, three
//! times: as plain CommonMark, with the GitHub Flavored Markdown extensions
//! (tables, strikethrough, task lists, footnotes, alert block quotes), and
//! with every extension the parser has (math, wikilinks, older footnotes,
//! definition lists, metadata blocks and the others). Each extension changes
//! what is code, a definition or an image, so every reading counts. Every
//! image event is judged by its destination, whatever its link type
//! (inline, reference, collapsed, shortcut or wikilink). The parser has
//! already applied backslash escapes and character references to it.

use pulldown_cmark::{Event, Options, Parser, Tag};
use std::borrow::Cow;

/// The option sets the text is parsed with.
fn readings() -> [Options; 3] {
    [
        Options::empty(),
        [
            Options::ENABLE_TABLES,
            Options::ENABLE_STRIKETHROUGH,
            Options::ENABLE_TASKLISTS,
            Options::ENABLE_FOOTNOTES,
            Options::ENABLE_GFM,
        ]
        .into_iter()
        .collect(),
        Options::all(),
    ]
}

/// Whether a CommonMark or extended reading of `text` holds an image whose
/// destination is not certainly local.
pub(super) fn has_remote_image(text: &str) -> bool {
    if !could_hold_image(text) {
        return false;
    }
    let text = unify_line_endings(text);
    readings()
        .into_iter()
        .any(|options| Parser::new_ext(&text, options).any(|event| remote_image(&event)))
}

/// Whether `text` could hold an image for this reader: an image starts with
/// `!` directly followed by `[` in every reading. [`has_remote_image`] is
/// false for a text where this is false.
pub(super) fn could_hold_image(text: &str) -> bool {
    text.contains("![")
}

/// `text` with every `\r\n` and lone `\r` turned into `\n`. CommonMark reads
/// all three as line endings, but the parser reads a lone `\r` next to a
/// fence differently from other renderers, and in time that grows with the
/// square of the text; with `\n` it is linear.
fn unify_line_endings(text: &str) -> Cow<'_, str> {
    if text.contains('\r') {
        Cow::Owned(text.replace("\r\n", "\n").replace('\r', "\n"))
    } else {
        Cow::Borrowed(text)
    }
}

fn remote_image(event: &Event<'_>) -> bool {
    matches!(
        event,
        Event::Start(Tag::Image { dest_url, .. })
            if !super::markdown_images::without_scheme_or_authority(dest_url)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown_by(text: &str) -> [bool; 3] {
        readings().map(|options| Parser::new_ext(text, options).any(|event| remote_image(&event)))
    }

    #[test]
    fn each_reading_finds_images_only_it_shows() {
        // A table row splits the title, so only plain CommonMark shows it.
        let table = "a | b\n- | -\n![a](//example.invalid/x \"c|d\")";
        assert_eq!(shown_by(table), [true, false, false]);
        // A GitHub footnote holds a paragraph; the older syntax a code block.
        let footnote = "[^1]:\n\n    ![a](//example.invalid/x)";
        assert_eq!(shown_by(footnote), [false, true, false]);
        // Math hides an image in the extended reading only.
        assert_eq!(shown_by("$![a](//example.invalid/x)$"), [true, true, false]);
        // A wikilink image.
        let wikilink = "![[https://example.invalid/x.png]]";
        assert_eq!(shown_by(wikilink), [false, false, true]);
        for text in [table, footnote, wikilink] {
            assert!(has_remote_image(text), "{text:?}");
        }
    }

    #[test]
    fn destinations_are_judged_as_the_parser_decodes_them() {
        for remote in [
            "![a](&#x2F;&#x2F;example.invalid/x)",
            "![a](https&colon;//example.invalid/x)",
            "![a](HTTPS://example.invalid/x)",
            "![a](<//example.invalid/x>)",
            "![a](\\\\\\\\example.invalid/x)",
            "![a](/\\example.invalid/x)",
            "![a][r]\n\n[R]: //example.invalid/x",
            "![a][]\n\n[a]: //example.invalid/x",
            "![a]\n\n[A]: //example.invalid/x",
            "[![a](//example.invalid/x)](local.html)",
        ] {
            assert!(has_remote_image(remote), "{remote:?}");
        }
        for local in [
            "![a](assets/a.png)",
            "![a](%2F%2Fexample.invalid/x)",
            "![a](\\\\example.invalid/x)",
            "![a](</assets/a b.png> \"Title\")",
            "![a]\n\n[a]: /assets/a.png",
            "[a](//example.invalid/x)",
            "<https://example.invalid/x.png>",
            "no image at all",
        ] {
            assert!(!has_remote_image(local), "{local:?}");
        }
    }
}
