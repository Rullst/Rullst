//! Text one renderer sets aside before it looks for link reference
//! definitions, for `markdown_definitions.rs`.
//!
//! That renderer first replaces fenced code, HTML blocks and comments, each
//! by a token between blank lines, and then each `<code>` element by a token
//! without white space. The tokens can make a definition the text as
//! written does not show: an element holding white space or line breaks
//! becomes part of a destination, label or title, and a definition after a
//! block on its last line starts a line.

use super::Unclear;
use regex::Regex;
use std::sync::LazyLock;

/// The HTML elements the renderer sets aside as blocks.
const BLOCKS: &str = "pre|div|h[1-6]|blockquote|table|dl|ol|ul|script|noscript|form|fieldset|iframe|math|style|section|header|footer|nav|article|aside|address|audio|canvas|figure|hgroup|output|video|p";

/// What stands for a `<code>` element. The renderer writes every `¨` of the
/// text otherwise, so a definition is only ever read differently with it.
pub(super) const TOKEN: &str = "\u{a8}C\u{a8}";

static CODE_TAG: LazyLock<Option<Regex>> =
    LazyLock::new(|| Regex::new(r"(?i)<code(?-u:\b)[^>]*>|</code>").ok());

/// A tag of a block, an end of a comment or a code fence.
static BLOCK_EDGE: LazyLock<Option<Regex>> = LazyLock::new(|| {
    Regex::new(&format!(
        r"(?im)</?(?:{BLOCKS})(?-u:\b)|<!--|-->|^ {{0,3}}(?:```|~~~)"
    ))
    .ok()
});

/// A pattern for what may end just before a definition that starts a line
/// once it is set aside: a tag of a block (an opening one too, as the
/// content of a block can be read as Markdown of its own), a comment or a
/// code fence.
pub(super) fn block_end() -> String {
    format!(r"(?i:</?(?:{BLOCKS})(?-u:\b)[^>]*>)|-->|```|~~~")
}

/// `text` with each outermost `<code>` element replaced by [`TOKEN`], or
/// `None` without one. An element is closed by the end tag that balances
/// it, and an opening tag nothing closes is text. Unclear when an element
/// holds an edge of a block: the renderer sets the block aside first, with
/// the `<code>` tags in it, so other tags may pair.
pub(in super::super) fn without_code(text: &str) -> Result<Option<String>, Unclear> {
    let (Some(tag), Some(edge)) = (CODE_TAG.as_ref(), BLOCK_EDGE.as_ref()) else {
        return Err(Unclear);
    };
    // Where each open tag starts, and the elements that ended before it.
    let mut open = Vec::new();
    let mut elements: Vec<std::ops::Range<usize>> = Vec::new();
    for found in tag.find_iter(text) {
        if !found.as_str().starts_with("</") {
            open.push((found.start(), elements.len()));
        } else if let Some((start, before)) = open.pop() {
            elements.truncate(before);
            elements.push(start..found.end());
        }
    }
    if elements.is_empty() {
        return Ok(None);
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    for element in elements {
        if edge.is_match(&text[element.clone()]) {
            return Err(Unclear);
        }
        out.push_str(&text[copied..element.start]);
        out.push_str(TOKEN);
        copied = element.end;
    }
    out.push_str(&text[copied..]);
    Ok(Some(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn balanced_code_elements_become_one_token() {
        let read = |text: &str| without_code(text).map(|text| text.unwrap_or_default());
        let token = |text: &str| Ok(text.replace('#', TOKEN));
        assert_eq!(read("a <code>b\n\nc</code> d"), token("a # d"));
        assert_eq!(read("<CODE x=\"y\">b</Code><code></code>"), token("##"));
        assert_eq!(read("<code>a<code>b</code>c</code>d"), token("#d"));
        // Tags that nothing pairs with are text.
        assert_eq!(read("<code>a<code>b</code>c"), token("<code>a#c"));
        assert_eq!(
            read("</code>a<code>b</code></code>"),
            token("</code>a#</code>")
        );
        assert_eq!(read("<code>a <coder>b</coder>"), token(""));
        assert_eq!(read("`code`"), token(""));
    }

    #[test]
    fn a_block_edge_inside_a_code_element_is_unclear() {
        for text in [
            "<code>\n<div></code></div>\n</code>",
            "<code>\n<div><code></div> y</code>",
            "<code>\n```\n</code>\n```\n</code>",
            "<code>\n  ~~~\n</code>",
            "<code><!-- </code>",
            "<code>--></code>",
        ] {
            assert_eq!(without_code(text), Err(Unclear), "{text:?}");
        }
        assert!(without_code("<code>a ``` <divx></code><div>").is_ok());
    }
}
