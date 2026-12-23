//! Which readings of a text the image readers judge.

use super::markdown_decode::decoded_output;
use super::{html_images, markdown_attributes, markdown_images, markdown_parser};

/// Longest text, in bytes, whose images are read one by one. Reading them
/// takes time in proportion to the text, so a longer text that could hold
/// an image in any reading is refused without reading its images, as a
/// reader refuses an image it cannot classify. 64 KiB, the most a reply
/// stored for replay holds, takes about 0.15 s in a release build for the
/// slowest text found among 1,812 generated shapes; the readings judged
/// for one text are bounded too (`MAX_JUDGED_BYTES` in `markdown_images`).
pub(crate) const MAX_READ_BYTES: usize = 64 * 1024;

/// One of the image readers.
#[derive(Clone, Copy, Debug)]
enum Reader {
    /// The CommonMark parser (`markdown_parser.rs`).
    Parser,
    /// The bracket reader (`markdown_images.rs`).
    Brackets,
    /// The raw HTML reader (`html_images.rs`).
    Html,
    /// The reader of attributes a renderer writes from Markdown
    /// (`markdown_attributes.rs`).
    Attributes,
}

impl Reader {
    fn has_remote_image(self, reading: &str) -> bool {
        match self {
            Self::Parser => markdown_parser::has_remote_image(reading),
            Self::Brackets => markdown_images::has_remote_image(reading),
            Self::Html => html_images::has_remote_image(reading),
            Self::Attributes => markdown_attributes::has_remote_attribute(reading),
        }
    }

    /// The reader's own test for a reading it could find an image in; its
    /// `has_remote_image` is false wherever this is false.
    fn could_hold_image(self, reading: &str) -> bool {
        match self {
            Self::Parser => markdown_parser::could_hold_image(reading),
            Self::Brackets => markdown_images::could_hold_image(reading),
            Self::Html => html_images::could_hold_image(reading),
            // It reads each byte a bounded number of times, so it judges a
            // text of any length.
            Self::Attributes => markdown_attributes::has_remote_attribute(reading),
        }
    }
}

/// The readings of a text and the reader that judges each.
///
/// The CommonMark parser reads the text as written, which is what a
/// renderer receives, and, when it differs, with the ignorable format
/// characters removed; the bracket reader reads the normalized text and,
/// when it differs, the text as written (it lowercases them itself, after
/// the renderers' case-sensitive definition steps), and the HTML reader the
/// lowercased normalized text and, when it differs, the lowercased text as
/// written. Some renderers delete control characters before parsing, which
/// can join an image's `!`, brackets and destination, so when the text holds
/// one the readers also read it without them. One renderer drops
/// backslashes and decodes decimal references in the HTML it writes, which
/// can make a tag, so the HTML reader also reads the text, with and without
/// those control characters, that way; the attribute reader does so for each
/// of its readings itself.
pub(super) struct Readings {
    written_lowercase: Option<String>,
    without_controls: Option<(String, String)>,
    decoded_lowercase: Option<String>,
    decoded_without_controls: Option<String>,
}

impl Readings {
    pub(super) fn new(text: &str, normalized: &str) -> Self {
        let written_lowercase = (normalized != text).then(|| text.to_lowercase());
        let without_controls = text.contains(is_deleted_control).then(|| {
            let without = text.replace(is_deleted_control, "");
            let lowercase = without.to_lowercase();
            (without, lowercase)
        });
        // Lowercased after decoding: a reference can give a capital.
        let decoded = |text: &str| decoded_output(text).map(|decoded| decoded.to_lowercase());
        let decoded_without_controls = without_controls
            .as_ref()
            .and_then(|(without, _)| decoded(without));
        Self {
            written_lowercase,
            without_controls,
            decoded_lowercase: decoded(text),
            decoded_without_controls,
        }
    }

    /// Every (reader, reading) pair the check judges. The full check and the
    /// size bound both read this list, so a reading added here is covered by
    /// both.
    fn pairs<'a>(
        &'a self,
        text: &'a str,
        normalized: &'a str,
        lowercase: &'a str,
    ) -> impl Iterator<Item = (Reader, &'a str)> + 'a {
        let differs = normalized != text;
        let written = self.written_lowercase.as_deref();
        let (without, without_lowercase) = match &self.without_controls {
            Some((without, lowercase)) => (Some(without.as_str()), Some(lowercase.as_str())),
            None => (None, None),
        };
        [
            (Reader::Parser, Some(text)),
            (Reader::Parser, differs.then_some(normalized)),
            (Reader::Brackets, Some(normalized)),
            (Reader::Brackets, differs.then_some(text)),
            (Reader::Html, Some(lowercase)),
            (Reader::Html, written),
            (Reader::Parser, without),
            (Reader::Brackets, without),
            (Reader::Html, without_lowercase),
            (Reader::Html, self.decoded_lowercase.as_deref()),
            (Reader::Html, self.decoded_without_controls.as_deref()),
            (Reader::Attributes, Some(lowercase)),
            (Reader::Attributes, written),
            (Reader::Attributes, without_lowercase),
        ]
        .into_iter()
        .filter_map(|(reader, reading)| reading.map(|reading| (reader, reading)))
    }
}

/// Whether a Markdown renderer or a browser could show an image loaded from
/// a remote address: any reader refuses one of its readings. A text longer
/// than [`MAX_READ_BYTES`] is refused instead when any reader could find an
/// image, or the attribute reader finds an attribute, in one of its readings,
/// and accepted otherwise, which is the full check's verdict for it.
pub(super) fn has_remote_image(text: &str, normalized: &str, lowercase: &str) -> bool {
    let readings = Readings::new(text, normalized);
    if text.len() > MAX_READ_BYTES {
        could_hold_image(&readings, text, normalized, lowercase)
    } else {
        reads_remote_image(&readings, text, normalized, lowercase)
    }
}

/// The full check: every reader reads its readings.
pub(super) fn reads_remote_image(
    readings: &Readings,
    text: &str,
    normalized: &str,
    lowercase: &str,
) -> bool {
    readings
        .pairs(text, normalized, lowercase)
        .any(|(reader, reading)| reader.has_remote_image(reading))
}

/// The size bound's test: whether any reader could find an image in one of
/// its readings.
pub(super) fn could_hold_image(
    readings: &Readings,
    text: &str,
    normalized: &str,
    lowercase: &str,
) -> bool {
    readings
        .pairs(text, normalized, lowercase)
        .any(|(reader, reading)| reader.could_hold_image(reading))
}

/// A C0 control other than a tab or a line feed, a character some renderers
/// delete before parsing (a carriage return is also read as a line break
/// where it stands), or U+F8FF, which one renderer reads as a space.
const fn is_deleted_control(character: char) -> bool {
    matches!(character, '\u{0}'..='\u{8}' | '\u{b}'..='\u{1f}' | '\u{f8ff}')
}
