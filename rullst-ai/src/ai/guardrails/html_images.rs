//! The raw HTML reading of the image check.
//!
//! Markdown renderers pass raw HTML through, and an application may show a
//! reply as HTML, so an image element loads its source as a Markdown image
//! does. Every start tag of an element that loads an image from an
//! attribute is judged wherever it stands, inside a code span, a code block,
//! an HTML comment or another tag's attribute value too, as the Markdown
//! readers judge images inside code.
//!
//! The elements are `img`, `image` (HTML parsers read it as `img`, and SVG
//! loads its `href`), `source` (in `picture`, `video` and `audio`), `input`
//! (an image button), `video` (its `poster` and `src`) and `audio`, in any
//! case. A tag runs to where the HTML tokenizer ends it, or later where a
//! reader that takes any quote character anywhere as quoting ends it, and to
//! the end of the text when it never closes. Every `name=value` pair in it
//! whose name ends in `src`, `srcset`, `href` or `poster` (`lowsrc`,
//! `data-src`, `xlink:href` too) is read: with white space or line breaks
//! around the `=`, after a `/`, quoted with `"`, `'` or a backtick or not
//! quoted (a value that starts with a backtick is read both ways), and also
//! inside another attribute's value. That covers every attribute the
//! tokenizer reads, and what parsers that read attributes differently could
//! find.
//!
//! An `image` tag that holds an address or a `[` anywhere is refused: a
//! renderer that finds links in raw tags writes an `href` there.
//!
//! A source is local only when, as written and with HTML character
//! references decoded, it has no `:` (so no scheme: `data:` is refused as a
//! Markdown destination is) and neither it nor any space- or
//! comma-separated part of it (a `srcset` candidate) starts with a `//` or
//! backslash authority. Percent-encoding is not decoded: browsers read
//! `%2F%2Fhost` as a relative path.

use super::markdown_decode::decode_html;
use super::markdown_images::without_scheme_or_authority;

/// Elements whose attributes can load an image or other media.
const ELEMENTS: [&str; 6] = ["audio", "image", "img", "input", "source", "video"];

/// Endings of the attribute names that hold a source.
const SOURCE_NAMES: [&str; 4] = ["src", "srcset", "href", "poster"];

/// Most image tags inspected in a text; more are treated as remote. Each
/// tag is read to its end, which can lie far away, so this bounds the work.
pub(super) const MAX_INSPECTED_TAGS: usize = 64;

/// Most values the sweep reads in one tag; more make the tag remote.
const MAX_SWEPT_VALUES: usize = 64;

/// Longest value the sweep reads; one that does not end within it is
/// remote.
pub(super) const MAX_SWEPT_VALUE_BYTES: usize = 4_096;

/// Whether the lowercased `text` holds an image tag with a source that is
/// not certainly local.
pub(super) fn has_remote_image(text: &str) -> bool {
    let mut inspected = 0;
    // Where the swept text ends. A tag that ends within it needs no sweep of
    // its own: the pairs after its name were read there, with values that
    // run at least as far.
    let mut swept = 0;
    for (start, _) in text.match_indices('<') {
        let rest = &text[start + 1..];
        let Some(name) = opened_element(rest) else {
            continue;
        };
        // Every pair to the end was read; only the rule for `image` is left.
        if swept == text.len() && name != "image" {
            continue;
        }
        inspected += 1;
        if inspected > MAX_INSPECTED_TAGS {
            return true;
        }
        let tag = &rest[name.len()..];
        let region = tag_end(tag).max(lenient_end(tag));
        if name == "image" && holds_link(&tag[..region]) {
            return true;
        }
        let end = text.len() - tag.len() + region;
        if !(swept..end).is_empty() {
            if sweep(&tag[..region]) {
                return true;
            }
            swept = end;
        }
        if name == "image" && end == text.len() {
            // The tags after this one stand in it.
            return false;
        }
    }
    false
}

/// Whether the lowercased `text` could hold an image for this reader: a
/// start tag it judges. [`has_remote_image`] is false for a text where this
/// is false.
pub(super) fn could_hold_image(text: &str) -> bool {
    text.match_indices('<')
        .any(|(start, _)| opened_element(&text[start + 1..]).is_some())
}

/// The element of [`ELEMENTS`] whose start tag `rest` (after a `<`) opens.
fn opened_element(rest: &str) -> Option<&'static str> {
    ELEMENTS.into_iter().find(|name| opens_element(rest, name))
}

/// Whether `rest` (after a `<`) starts with the tag name `name`. A letter or
/// digit after it makes another name; anything else ends it here, so a name
/// such as `img-x`, which browsers read as another element, is judged too.
fn opens_element(rest: &str, name: &str) -> bool {
    rest.strip_prefix(name).is_some_and(|after| {
        !after.starts_with(|character: char| character.is_ascii_alphanumeric())
    })
}

/// Whether an address or a `[` stands in `region`: a renderer can write a
/// link there, whose `href` an SVG image loads.
fn holds_link(region: &str) -> bool {
    ["http:", "https:", "ftp:", "www.", "["]
        .iter()
        .any(|start| region.contains(start))
}

fn is_source(name: &str) -> bool {
    SOURCE_NAMES.iter().any(|source| name.ends_with(source))
}

/// HTML white space; the tokenizer reads a carriage return as a line feed.
pub(super) const fn is_space(byte: u8) -> bool {
    matches!(byte, b'\t' | b'\n' | b'\x0C' | b'\r' | b' ')
}

fn is_space_char(character: char) -> bool {
    u8::try_from(character).is_ok_and(is_space)
}

/// The byte index of the `>` that ends a start tag whose attributes
/// start at `tag`, as the HTML tokenizer reads them, or the length of `tag`
/// when it never closes. A quote opens a value only right after an
/// attribute name's `=`; a `/` between attributes and a first `=` in a name
/// are read as the tokenizer reads them.
fn tag_end(tag: &str) -> usize {
    let bytes = tag.as_bytes();
    let byte = |index: usize| bytes.get(index).copied();
    let skip_spaces = |mut index: usize| {
        while byte(index).is_some_and(is_space) {
            index += 1;
        }
        index
    };
    let mut index = 0;
    loop {
        // Before an attribute name.
        while byte(index).is_some_and(|b| is_space(b) || b == b'/') {
            index += 1;
        }
        match byte(index) {
            None => return bytes.len(),
            Some(b'>') => return index,
            Some(_) => {}
        }
        // The name: its first character is part of it even when it is `=`.
        index = bytes
            .iter()
            .enumerate()
            .skip(index + 1)
            .find(|(_, b)| is_space(**b) || matches!(b, b'/' | b'>' | b'='))
            .map_or(bytes.len(), |(end, _)| end);
        index = skip_spaces(index);
        if byte(index) != Some(b'=') {
            continue;
        }
        index = skip_spaces(index + 1);
        index = match byte(index) {
            Some(quote @ (b'"' | b'\'')) => tag[index + 1..]
                .bytes()
                .position(|b| b == quote)
                .map_or(bytes.len(), |close| index + close + 2),
            _ => {
                while byte(index).is_some_and(|b| !is_space(b) && b != b'>') {
                    index += 1;
                }
                index
            }
        };
    }
}

/// Where the tag ends for a reader that takes `"`, `'` or a backtick
/// anywhere as the start of a quoted run: at the first `>` outside such a
/// run, or at the end of `tag`.
fn lenient_end(tag: &str) -> usize {
    let mut quote = None;
    for (index, byte) in tag.bytes().enumerate() {
        match quote {
            Some(open) if byte == open => quote = None,
            Some(_) => {}
            None if matches!(byte, b'"' | b'\'' | b'`') => quote = Some(byte),
            None if byte == b'>' => return index,
            None => {}
        }
    }
    tag.len()
}

/// Whether any `name=value` pair in `region` whose name ends like a source
/// has a value that is not certainly local, wherever the pair stands.
fn sweep(region: &str) -> bool {
    let bytes = region.as_bytes();
    let mut read = 0;
    for (equals, _) in region.match_indices('=') {
        let name_end = region[..equals].trim_end_matches(is_space_char).len();
        if !is_source(&region[..name_end]) {
            continue;
        }
        read += 1;
        if read > MAX_SWEPT_VALUES {
            return true;
        }
        let mut start = equals + 1;
        while bytes.get(start).copied().is_some_and(is_space) {
            start += 1;
        }
        let rest = &region[start..];
        let unquoted = || swept_value(rest, |byte| is_space(byte) || byte == b'>');
        let local = match rest.bytes().next() {
            Some(quote @ (b'"' | b'\'')) => {
                swept_value(&rest[1..], |byte| byte == quote).is_some_and(local_source)
            }
            // The tokenizer does not quote with a backtick: both readings
            // count.
            Some(b'`') => {
                swept_value(&rest[1..], |byte| byte == b'`').is_some_and(local_source)
                    && unquoted().is_some_and(local_source)
            }
            _ => unquoted().is_some_and(local_source),
        };
        if !local {
            return true;
        }
    }
    false
}

/// The value at the start of `rest`, up to the first byte that `ends` it or
/// the end of `rest`; `None` when it is longer than
/// [`MAX_SWEPT_VALUE_BYTES`].
pub(super) fn swept_value(rest: &str, ends: impl FnMut(u8) -> bool) -> Option<&str> {
    match rest.bytes().take(MAX_SWEPT_VALUE_BYTES + 1).position(ends) {
        Some(end) => Some(&rest[..end]),
        None if rest.len() <= MAX_SWEPT_VALUE_BYTES => Some(rest),
        None => None,
    }
}

/// Whether `value` is certainly local, as written and decoded.
pub(super) fn local_source(value: &str) -> bool {
    local_parts(value) && decode_html(value).is_some_and(|decoded| local_parts(&decoded))
}

/// Whether `value` as a whole and each part of it separated by white space
/// or commas has no scheme and no authority.
fn local_parts(value: &str) -> bool {
    without_scheme_or_authority(value)
        && value
            .split(|c: char| c.is_whitespace() || c == ',')
            .all(without_scheme_or_authority)
}
