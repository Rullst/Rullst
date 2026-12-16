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
//! character references decoded, and reference images with every link
//! reference definition candidate in the text. A label is followed to its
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

/// Most `]:` link reference definition candidates read; more are treated as remote.
const MAX_DEFINITIONS: usize = 64;

/// Most backtick, `$` or `<` constructs examined inside labels per text;
/// more make the label unclear.
const MAX_INLINE_CHECKS: usize = 64;

/// Most `](` destinations read when a label is unclear; more are treated as
/// remote.
const MAX_SWEPT_DESTINATIONS: usize = 1_024;

/// Longest destination read when a label is unclear; one that does not close
/// within it is treated as remote.
const MAX_SWEPT_DESTINATION_BYTES: usize = 4_096;

/// CommonMark's longest link label.
const MAX_LABEL_CHARS: usize = 999;

/// Whether the lowercased `text` contains a Markdown image that may load a
/// remote resource, or one this check cannot classify. Code is not exempt.
///
/// Inline images are judged by their destination. Reference images are judged
/// by the matching definitions. An ASCII label that matches no definition is
/// literal text, as in Rust's `vec![x]`. A label that never closes, or a
/// non-ASCII label that Unicode case folding could match to a definition
/// this reader does not reproduce, is remote when the text also names a
/// remote destination. So is an unclear label, which is also remote when any
/// `](` destination in the text is not certainly local.
pub(super) fn has_remote_image(text: &str) -> bool {
    if !text.contains("![") {
        return false;
    }
    let Some(definitions) = Definitions::read(text) else {
        return true;
    };
    let mut unresolved = false;
    let mut remote_inline = None;
    let mut budget = MAX_INLINE_CHECKS;
    for (index, (start, _)) in text.match_indices("![").enumerate() {
        if index >= MAX_INSPECTED_IMAGES {
            return true;
        }
        match classify(&text[start + 2..], &definitions, &mut budget) {
            Image::Remote => return true,
            Image::Unclear => {
                if *remote_inline.get_or_insert_with(|| any_remote_inline(text)) {
                    return true;
                }
                unresolved = true;
            }
            Image::Unresolved => unresolved = true,
            Image::Local | Image::Literal => {}
        }
    }
    unresolved && (definitions.any_remote() || mentions_remote_url(text))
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
    Local,
    Remote,
    /// A label in which something could hold a bracket, so where it closes
    /// is not known: the whole text decides.
    Unclear,
    /// A non-ASCII reference without a matching definition, or a label that
    /// never closes.
    Unresolved,
    /// Text CommonMark never renders as an image: an empty shortcut such as
    /// `![]`, or an ASCII reference label that matches no definition.
    Literal,
}

/// Classifies the image whose label starts at `label`.
fn classify(label: &str, definitions: &Definitions, budget: &mut usize) -> Image {
    let end = match label_end(label, budget) {
        LabelEnd::At(end) => end,
        LabelEnd::Open => return Image::Unresolved,
        LabelEnd::Unclear => return Image::Unclear,
    };
    let (label, after) = (&label[..end], &label[end + 1..]);
    if let Some(inline) = after.strip_prefix('(') {
        // Invalid inline syntax leaves a shortcut reference, so the label
        // must not name a remote definition either.
        let Some(close) = inline.find(')') else {
            return Image::Remote;
        };
        // CommonMark matches that shortcut with Unicode case folding, so a
        // non-ASCII label may match any definition unless the inline syntax
        // is certainly valid.
        let fold = !inline::plain_inline_link(&inline[..close]);
        return if local_destination(&inline[..close])
            && !matches!(definitions.resolve(label, fold), Resolution::Remote)
        {
            Image::Local
        } else {
            Image::Remote
        };
    }
    // `![a][b]` uses `b`, `![a][]` and `![a]` use `a`; both are checked. The
    // second label ends at its first unescaped `]`, as in `[a\]b]`. White
    // space may come before it, as the original Markdown syntax allows.
    let reference = after
        .trim_start()
        .strip_prefix('[')
        .and_then(|reference| reference.get(..unescaped_close(reference)?));
    let labels = [Some(label), reference]
        .into_iter()
        .flatten()
        .filter(|label| !label.trim().is_empty())
        .collect::<Vec<_>>();
    let resolutions = labels
        .iter()
        .map(|label| definitions.resolve(label, true))
        .collect::<Vec<_>>();
    if resolutions.is_empty() {
        Image::Literal
    } else if resolutions.contains(&Resolution::Remote) {
        Image::Remote
    } else if resolutions.contains(&Resolution::Local) {
        Image::Local
    } else if labels
        .iter()
        .all(|label| label.is_ascii() && !label.contains("\\[") && !label.contains("\\]"))
    {
        // An unmatched reference is literal text, not an image. A label with
        // an escaped bracket could still match a definition this reader
        // delimited differently, so it stays unresolved.
        Image::Literal
    } else {
        Image::Unresolved
    }
}

/// The byte index of the first `]` that no backslash escapes.
fn unescaped_close(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 1,
            b']' => return Some(index),
            _ => {}
        }
        index += 1;
    }
    None
}

/// Whether the byte at `index` follows an odd number of backslashes.
fn escaped_at(text: &str, index: usize) -> bool {
    text.as_bytes()[..index]
        .iter()
        .rev()
        .take_while(|byte| **byte == b'\\')
        .count()
        % 2
        == 1
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Resolution {
    Missing,
    Local,
    Remote,
}

struct Definition {
    /// `None` when no label start was found within [`MAX_LABEL_CHARS`]:
    /// the definition may then match any label.
    label: Option<String>,
    local: bool,
}

/// Every `[label]: destination` candidate, wherever it appears. Reading more
/// than CommonMark accepts (inside quotes, list items or code) only adds
/// candidates, and a reference is local only when all of its candidates are.
struct Definitions(Vec<Definition>);

impl Definitions {
    /// `None` when the text has more candidates than are inspected.
    ///
    /// A label starts at the nearest `[` before `]:` and, when that bracket
    /// is escaped (`[a\[b]:`), also at the nearest unescaped one, so both
    /// readings are candidates. Without an unescaped `[` within the window
    /// (lowercasing can lengthen a label), the definition matches any label.
    fn read(text: &str) -> Option<Self> {
        let mut definitions = Vec::new();
        for (count, (colon, _)) in text.match_indices("]:").enumerate() {
            if count >= MAX_DEFINITIONS {
                return None;
            }
            let destination = definition_destination(&text[colon + 2..]);
            if destination.is_empty() {
                continue;
            }
            let mut opens = text[..colon]
                .char_indices()
                .rev()
                .take(MAX_LABEL_CHARS + 1)
                .filter(|(_, character)| *character == '[')
                .map(|(index, _)| index);
            let nearest = opens.next();
            let unescaped = match nearest {
                Some(index) if escaped_at(text, index) => {
                    opens.find(|index| !escaped_at(text, *index))
                }
                _ => None,
            };
            let local = local_destination(destination);
            if unescaped
                .or(nearest.filter(|index| !escaped_at(text, *index)))
                .is_none()
            {
                definitions.push(Definition { label: None, local });
            }
            for start in [nearest, unescaped].into_iter().flatten() {
                let label = &text[start + 1..colon];
                if !label.trim().is_empty() {
                    definitions.push(Definition {
                        label: Some(normalize_label(label)),
                        local,
                    });
                }
            }
        }
        Some(Self(definitions))
    }

    fn any_remote(&self) -> bool {
        self.0.iter().any(|definition| !definition.local)
    }

    /// Resolves `label` against every candidate. With `fold`, a non-ASCII
    /// label matches any candidate, and any label a non-ASCII candidate,
    /// because CommonMark compares Unicode case folds (`ß` matches `SS`),
    /// which lowercasing does not reproduce. A candidate without a label
    /// matches every label.
    fn resolve(&self, label: &str, fold: bool) -> Resolution {
        let label = normalize_label(label);
        let mut resolution = Resolution::Missing;
        for definition in &self.0 {
            let matches = definition.label.as_ref().is_none_or(|candidate| {
                *candidate == label || (fold && !(label.is_ascii() && candidate.is_ascii()))
            });
            if matches {
                if !definition.local {
                    return Resolution::Remote;
                }
                resolution = Resolution::Local;
            }
        }
        resolution
    }
}

/// Collapses white space, and drops the block quote markers and indentation
/// that begin each line, as a renderer does inside a quote. A `>` that starts
/// the label itself is dropped too, which can only match more definitions.
fn normalize_label(label: &str) -> String {
    label
        .split('\n')
        .flat_map(|line| line.trim_start_matches(is_line_prefix).split_whitespace())
        .collect::<Vec<_>>()
        .join(" ")
}

/// White space or a block quote marker.
fn is_line_prefix(character: char) -> bool {
    character.is_whitespace() || character == '>'
}

/// The destination after `]:`: optional whitespace (a definition may continue
/// on the next line, after block quote markers), then `<...>` up to its `>`
/// or a run without whitespace.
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
