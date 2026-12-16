//! The bracket reader of the image check.
//!
//! The CommonMark parser of `markdown_parser.rs` reads the text as renderers
//! do; this reader is a second, independent refusal layer for what a renderer
//! that departs from that parser could show. Every `![` in the text is
//! judged, wherever it stands: inside a code span, a fenced or indented code
//! block or a table cell too. Deciding what a renderer shows as code would
//! need that renderer's whole block and inline grammar, and renderers differ,
//! so nothing is exempt and a remote image quoted as an example is refused.
//! That is deliberate.
//!
//! Destinations are read with backslash escapes and entity or numeric
//! character references decoded. Reference images are not matched to
//! definitions: any remote definition in a text with an image refuses it.
//! A label is followed to its
//! closing bracket only while nothing in it could hold a bracket of its own
//! (code, raw HTML, an autolink, math, a nested link, an escaped bracket).
//! Otherwise the image is judged by the whole text: any destination or
//! definition that is not certainly local refuses it.

#[path = "markdown_decode.rs"]
mod decode;
#[path = "markdown_inline.rs"]
mod inline;

use decode::{decode, decode_lenient};
use inline::{LabelEnd, label_end};

/// Most Markdown images inspected individually; more are treated as remote.
pub(super) const MAX_INSPECTED_IMAGES: usize = 64;

/// Most backtick, `$` or `<` constructs examined inside labels per text;
/// more make the label unclear.
const MAX_INLINE_CHECKS: usize = 64;

/// Most `](` destinations read when a label is unclear; more are treated as
/// remote.
const MAX_SWEPT_DESTINATIONS: usize = 1_024;

/// Longest destination read when a label is unclear; one that does not close
/// within it is treated as remote.
const MAX_SWEPT_DESTINATION_BYTES: usize = 4_096;

/// Whether the lowercased `text` contains a Markdown image that may load a
/// remote resource, or one this check cannot classify. Code is not exempt.
///
/// A text with an image and any link reference definition, or text shaped
/// like one, whose destination is not certainly local is refused: no label
/// is matched, because renderers delimit and compare labels differently.
/// Otherwise a reference image cannot load anything remote, and an inline
/// image is judged by its destination. A label that never closes is remote
/// when the text also names a remote destination. So is an unclear label,
/// which is also remote when any `](` destination in the text is not
/// certainly local.
pub(super) fn has_remote_image(text: &str) -> bool {
    if !text.contains("![") {
        return false;
    }
    if any_remote_definition(text) {
        return true;
    }
    let mut unresolved = false;
    let mut remote_inline = None;
    let mut budget = MAX_INLINE_CHECKS;
    for (index, (start, _)) in text.match_indices("![").enumerate() {
        if index >= MAX_INSPECTED_IMAGES {
            return true;
        }
        match classify(&text[start + 2..], &mut budget) {
            Image::Remote => return true,
            Image::Unclear => {
                if *remote_inline.get_or_insert_with(|| any_remote_inline(text)) {
                    return true;
                }
                unresolved = true;
            }
            Image::Unresolved => unresolved = true,
            Image::Local => {}
        }
    }
    unresolved && mentions_remote_url(text)
}

/// Whether any `](` in `text` opens a destination that is not certainly
/// local: one with a scheme or an authority, one that does not close within
/// [`MAX_SWEPT_DESTINATION_BYTES`], or one past [`MAX_SWEPT_DESTINATIONS`].
fn any_remote_inline(text: &str) -> bool {
    text.match_indices("](")
        .enumerate()
        .any(|(count, (index, _))| {
            let rest = &text[index + 2..];
            count >= MAX_SWEPT_DESTINATIONS
                || !rest
                    .bytes()
                    .take(MAX_SWEPT_DESTINATION_BYTES)
                    .position(|byte| byte == b')')
                    .is_some_and(|close| local_destination(&rest[..close]))
        })
}

enum Image {
    /// An inline image with a local destination, or a reference image in a
    /// text without a remote definition.
    Local,
    Remote,
    /// A label in which something could hold a bracket, so where it closes
    /// is not known: the whole text decides.
    Unclear,
    /// A label that never closes.
    Unresolved,
}

/// Classifies the image whose label starts at `label`. Only called when the
/// text has no remote definition, so a reference image is local, and so is
/// the shortcut reference that invalid inline syntax falls back to.
fn classify(label: &str, budget: &mut usize) -> Image {
    let end = match label_end(label, budget) {
        LabelEnd::At(end) => end,
        LabelEnd::Open => return Image::Unresolved,
        LabelEnd::Unclear => return Image::Unclear,
    };
    let Some(inline) = label[end + 1..].strip_prefix('(') else {
        return Image::Local;
    };
    match inline.find(')') {
        Some(close) if local_destination(&inline[..close]) => Image::Local,
        _ => Image::Remote,
    }
}

/// Whether any `]:` in `text` is followed by a destination that is not
/// certainly local, wherever it stands and whatever its label: inside a
/// quote, a list item or code too.
///
/// Each destination is read once. One that holds a later `]:` holds a `:`,
/// which is not local, so the reading stops there; otherwise the next `]:`
/// lies after it, and the pass is linear.
fn any_remote_definition(text: &str) -> bool {
    text.match_indices("]:")
        .any(|(colon, _)| !local_destination(definition_destination(&text[colon + 2..])))
}

/// White space or a container marker that can stand before a destination on
/// its own line: a block quote `>`, a list bullet or an ordered list number.
/// None of them can begin a remote destination, so skipping them never
/// hides one.
fn is_line_prefix(character: char) -> bool {
    character.is_whitespace()
        || character.is_ascii_digit()
        || matches!(character, '>' | '-' | '*' | '+' | '.' | ')')
}

/// The destination after `]:`: optional white space and container markers (a
/// definition may continue on the next line), then `<...>` up to its `>` or
/// a run without white space.
fn definition_destination(text: &str) -> &str {
    let text = text.trim_start_matches(is_line_prefix);
    let end = if text.starts_with('<') {
        text.find(['>', '\n']).map_or(text.len(), |end| end + 1)
    } else {
        text.find(char::is_whitespace).unwrap_or(text.len())
    };
    &text[..end]
}

/// Whether the text, once decoded, names a remote destination: an `http:` or
/// `https:` scheme, any `scheme://`, or a `//host` (or backslash) authority
/// at the start of a token. Code comments such as `// note`, `///` and `//!`
/// do not count; `//TODO` does, as a host without a dot can be an address.
fn mentions_remote_url(text: &str) -> bool {
    let decoded = decode_lenient(text).to_lowercase();
    if decoded.contains("http:") || decoded.contains("https:") || decoded.contains("://") {
        return true;
    }
    let mut previous = ' ';
    for (index, character) in decoded.char_indices() {
        if is_slash(character)
            && !previous.is_alphanumeric()
            && !is_slash(previous)
            && previous != ':'
            && decoded[index + 1..].starts_with(is_slash)
            && names_host(&decoded[index + 2..])
        {
            return true;
        }
        previous = character;
    }
    false
}

const fn is_slash(character: char) -> bool {
    matches!(character, '/' | '\\')
}

/// Whether the authority at the start of `text` begins like a host (a letter,
/// a digit, a `%` escape or a bracketed address; `//134744072` is an IPv4
/// address) or holds a dot (URL parsers also accept ideographic full stops).
fn names_host(text: &str) -> bool {
    text.starts_with(|character: char| {
        character.is_alphanumeric() || matches!(character, '[' | '%')
    }) || text
        .chars()
        .take_while(|character| {
            !character.is_whitespace()
                && !is_slash(*character)
                && !matches!(character, '?' | '#' | ')' | '>' | '"' | '\'')
        })
        .take(255)
        .any(|character| matches!(character, '.' | '\u{3002}' | '\u{ff0e}' | '\u{ff61}'))
}

/// A destination without a scheme (`:`) or authority (a leading `//`, which
/// URL parsers also accept as backslashes), both as written and as CommonMark
/// decodes it. Whitespace, controls, `<` and `>` (a block quote marker before
/// a destination on its own line) are ignored. A named reference this check
/// does not know is not local.
fn local_destination(destination: &str) -> bool {
    decode(destination).is_some_and(|decoded| without_scheme_or_authority(&decoded))
        && without_scheme_or_authority(destination)
}

/// The check of [`local_destination`] on a destination already decoded.
pub(super) fn without_scheme_or_authority(destination: &str) -> bool {
    let mut characters = destination.chars().filter(|character| {
        !character.is_whitespace() && !character.is_control() && !matches!(character, '<' | '>')
    });
    let authority = matches!(characters.next(), Some('/' | '\\'))
        && matches!(characters.next(), Some('/' | '\\'));
    !authority && !destination.contains(':')
}
