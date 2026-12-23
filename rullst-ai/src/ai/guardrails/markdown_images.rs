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
//! character references decoded. A reference image is matched to the
//! definitions with a remote destination by a key that any renderer's label
//! comparison preserves (see `markdown_labels.rs`): an image whose label, or
//! the label after it, could name one is refused, and a label that cannot be
//! reduced to such a key could name any of them. A label is followed to its
//! closing bracket only while nothing in it could hold a bracket of its own
//! (code, raw HTML, an autolink, math, a nested link, an escaped bracket).
//! Otherwise the image is judged by the whole text: any destination or
//! definition that is not certainly local refuses it.
//!
//! An image whose own destination, if any, is local is also judged by what
//! follows a later `]` its label could run on to (see `markdown_run_on.rs`).
//! The text is also read with the definitions and list ends that some
//! renderers remove taken out (see `markdown_blocks.rs`), with the
//! definitions of the whole text.

#[path = "markdown_blocks.rs"]
mod blocks;
#[path = "markdown_inline.rs"]
mod inline;
#[path = "markdown_labels.rs"]
mod labels;
#[path = "markdown_run_on.rs"]
mod run_on;

use super::markdown_decode::{decode, decode_lenient};
use inline::{LabelEnd, label_end};
use labels::{Key, RemoteDefinitions, definition_key, label_key};
use run_on::{Target, has_run_on_target, is_gap};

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

/// Most bytes one call judges, the text and its readings together: four
/// readings of a text of
/// [`MAX_READ_BYTES`](super::remote_images::MAX_READ_BYTES). A text whose
/// readings would take more is refused without being judged, so that the
/// time a text takes stays bounded however many readings its definitions
/// and lists make.
const MAX_JUDGED_BYTES: usize = 4 * super::remote_images::MAX_READ_BYTES;

/// Whether `text`, in its written case or lowercased, contains a Markdown
/// image that may load a remote resource, or one this check cannot
/// classify. Code is not exempt. The images are read in the lowercased
/// text; the renderers' definition steps run on the written text, as their
/// expressions are case-sensitive.
///
/// An image is refused when its label, or a label right after it, could
/// name a link reference definition, or text shaped like one, whose
/// destination is not certainly local. Otherwise a reference image cannot
/// load anything remote, and an inline image is judged by its destination.
/// A label that never closes, and an unclear label, are remote when the text
/// holds such a definition or names a remote destination; an unclear label
/// is also remote when any `](` destination in the text is not certainly
/// local. A text whose readings cannot be made within their bounds, or
/// would make the bytes judged with the text more than
/// [`MAX_JUDGED_BYTES`], is refused.
pub(super) fn has_remote_image(text: &str) -> bool {
    if !could_hold_image(text) {
        return false;
    }
    let images = text.contains("![");
    let Ok(readings) = blocks::joined_readings(text) else {
        return true;
    };
    if !images && !readings.iter().any(|reading| reading.contains("![")) {
        return false;
    }
    if too_long_to_judge(images.then_some(text), &readings) {
        return true;
    }
    let text = text.to_lowercase();
    let definitions = remote_definitions(&text);
    (images && has_remote_image_in(&text, &text, &definitions))
        || readings
            .iter()
            .any(|reading| has_remote_image_in(reading, &text, &definitions))
}

/// Whether `text`, when it is judged, and `readings` hold more than
/// [`MAX_JUDGED_BYTES`] together.
fn too_long_to_judge(text: Option<&str>, readings: &[String]) -> bool {
    readings
        .iter()
        .map(String::as_str)
        .chain(text)
        .map(str::len)
        .fold(0, usize::saturating_add)
        > MAX_JUDGED_BYTES
}

/// Whether `text` could hold an image for this reader: an image starts at
/// a `![`, or at a `!` that a title given back on its own line joins to a
/// `[`. [`has_remote_image`] is false for a text where this is false.
pub(super) fn could_hold_image(text: &str) -> bool {
    text.contains("![") || blocks::may_return_image(text)
}

/// The images of `reading` judged with the `definitions` of `text`, which
/// also decides an unclear or unclosed label.
fn has_remote_image_in(reading: &str, text: &str, definitions: &RemoteDefinitions) -> bool {
    let mut unresolved = false;
    let mut remote_inline = None;
    let mut budget = MAX_INLINE_CHECKS;
    let mut candidates = Vec::new();
    for (index, (start, _)) in reading.match_indices("![").enumerate() {
        if index >= MAX_INSPECTED_IMAGES {
            return true;
        }
        match classify(&reading[start + 2..], &mut budget, definitions) {
            Image::Remote => return true,
            Image::Unclear => {
                if !definitions.is_empty()
                    || *remote_inline.get_or_insert_with(|| any_remote_inline(text))
                {
                    return true;
                }
                unresolved = true;
            }
            Image::Unresolved if !definitions.is_empty() => return true,
            Image::Unresolved => unresolved = true,
            Image::Closed(end) => candidates.push((start, start + 2 + end)),
        }
    }
    // Nested images are found outer first; the scan needs label ends in
    // order.
    candidates.sort_unstable_by_key(|(_, end)| *end);
    let mut judged = 0;
    has_run_on_target(reading, &candidates, |target| {
        judged += 1;
        judged > MAX_SWEPT_DESTINATIONS
            || match target {
                Target::Destination(rest) => remote_destination_at(rest),
                Target::Label(label) => remote_reference(label, definitions),
            }
    }) || unresolved && mentions_remote_url(text)
}

/// Whether the destination at the start of `rest` (after its `(`) is not
/// certainly local, or does not close within [`MAX_SWEPT_DESTINATION_BYTES`].
fn remote_destination_at(rest: &str) -> bool {
    !rest
        .bytes()
        .take(MAX_SWEPT_DESTINATION_BYTES)
        .position(|byte| byte == b')')
        .is_some_and(|close| local_destination(&rest[..close]))
}

/// Whether the reference label at the start of `label` (from its `[`) could
/// name a remote definition. An empty label stands for the label before it,
/// which held a `]`, so it could name any.
fn remote_reference(label: &str, definitions: &RemoteDefinitions) -> bool {
    let key = if label.starts_with("[]") {
        Some(Key::Any)
    } else {
        following_label(label)
    };
    key.is_some_and(|key| definitions.could_match(&key))
}

/// Whether any `](` in `text` opens a destination that is not certainly
/// local: one with a scheme or an authority, one that does not close within
/// [`MAX_SWEPT_DESTINATION_BYTES`], or one past [`MAX_SWEPT_DESTINATIONS`].
fn any_remote_inline(text: &str) -> bool {
    text.match_indices("](")
        .enumerate()
        .any(|(count, (index, _))| {
            count >= MAX_SWEPT_DESTINATIONS || remote_destination_at(&text[index + 2..])
        })
}

enum Image {
    /// An image whose labels can name no remote definition. Its label closes
    /// at this index; its own destination and those its label could run on
    /// to are judged by `markdown_run_on.rs`.
    Closed(usize),
    Remote,
    /// A label in which something could hold a bracket, so where it closes
    /// is not known: the whole text decides.
    Unclear,
    /// A label that never closes.
    Unresolved,
}

/// Classifies the image whose label starts at `label`.
///
/// Its own label is compared with the remote definitions even when an
/// inline destination follows, because a renderer that finds the inline
/// syntax invalid falls back to a shortcut reference. So is the label that
/// follows it after optional white space (`![a][r]`, `![a] [r]`), which
/// CommonMark reads as a full reference only without the white space.
fn classify(label: &str, budget: &mut usize, definitions: &RemoteDefinitions) -> Image {
    let end = match label_end(label, budget) {
        LabelEnd::At(end) => end,
        LabelEnd::Open => return Image::Unresolved,
        LabelEnd::Unclear => return Image::Unclear,
    };
    let after = &label[end + 1..];
    if definitions.could_match(&label_key(&label[..end]))
        || following_label(after).is_some_and(|key| definitions.could_match(&key))
    {
        return Image::Remote;
    }
    // Its own destination, which a `(` right after the label opens, is
    // judged by the run-on readings with the targets after it.
    Image::Closed(end)
}

/// The key of the label that `after` opens after optional white space and
/// block quote markers, if one does. A label that does not close before
/// another `[` could match anything.
fn following_label(after: &str) -> Option<Key> {
    let label = after.trim_start_matches(is_gap).strip_prefix('[')?;
    Some(match label.find(['[', ']']) {
        Some(close) if label[close..].starts_with(']') => label_key(&label[..close]),
        _ => Key::Any,
    })
}

/// The keys of the definitions in `text`, wherever they stand (inside a
/// quote, a list item or code too), whose destination is not certainly
/// local.
///
/// Each destination ends at its first `:` at the latest (see
/// [`definition_destination`]), so it ends before the next `]:` begins and
/// every byte is read for one destination at most: the pass is linear.
/// Each label is read back to the nearest bracket, which lies after the
/// previous `]:`.
fn remote_definitions(text: &str) -> RemoteDefinitions {
    let mut definitions = RemoteDefinitions::default();
    for (colon, _) in text.match_indices("]:") {
        if !local_destination(definition_destination(&text[colon + 2..])) {
            definitions.add(definition_key(&text[..colon], is_line_prefix));
        }
    }
    definitions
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
/// a run without white space. Either ends at a `:`, which it keeps: a
/// destination that holds one is not local whatever follows it.
fn definition_destination(text: &str) -> &str {
    let text = text.trim_start_matches(is_line_prefix);
    let end = if text.starts_with('<') {
        text.find(['>', '\n', ':'])
            .map_or(text.len(), |end| end + 1)
    } else {
        text.find(|character: char| character.is_whitespace() || character == ':')
            .map_or(text.len(), |end| {
                end + usize::from(text[end..].starts_with(':'))
            })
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
            && second_slash(&decoded[index + 1..]).is_some_and(names_host)
        {
            return true;
        }
        previous = character;
    }
    false
}

/// The text after a second slash at the start of `text`, which URL parsers
/// also find past white space and controls, as they drop them.
fn second_slash(text: &str) -> Option<&str> {
    let mut characters = text.char_indices();
    characters
        .find(|(_, character)| !character.is_whitespace() && !character.is_control())
        .filter(|(_, character)| is_slash(*character))
        .map(|(index, character)| &text[index + character.len_utf8()..])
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

#[cfg(test)]
mod tests {
    use super::{MAX_JUDGED_BYTES, definition_destination, too_long_to_judge};

    #[test]
    fn the_text_and_its_readings_are_judged_up_to_their_bound() {
        assert_eq!(MAX_JUDGED_BYTES, 262_144);
        let half = "a".repeat(MAX_JUDGED_BYTES / 2);
        let readings = vec![half.clone(), half.clone()];
        assert!(!too_long_to_judge(None, &readings));
        assert!(!too_long_to_judge(Some(""), &readings));
        assert!(too_long_to_judge(Some("a"), &readings));
        assert!(too_long_to_judge(None, &[half.clone(), format!("{half}a")]));
        assert!(!too_long_to_judge(Some(&half), std::slice::from_ref(&half)));
        assert!(!too_long_to_judge(None, &[]));
    }

    #[test]
    fn a_definition_destination_ends_at_its_first_colon() {
        // The `:` is kept: a destination holding one is not local.
        assert_eq!(definition_destination(" &#x]:&#x]:x"), "&#x]:");
        assert_eq!(
            definition_destination("https://example.invalid/x y"),
            "https:"
        );
        assert_eq!(definition_destination("<a:b> c"), "<a:");
        // Without one, a destination runs to white space or its `>`.
        assert_eq!(definition_destination("\n> /local.png \"t\""), "/local.png");
        assert_eq!(definition_destination("<a b>c"), "<a b>");
        assert_eq!(definition_destination("<a b\nc>"), "<a b\n");
        assert_eq!(definition_destination("x"), "x");
        assert_eq!(definition_destination("<x"), "<x");
    }
}
