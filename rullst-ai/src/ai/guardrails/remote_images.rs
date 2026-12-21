//! Which readings of a text the image readers judge.

use super::{html_images, markdown_images, markdown_parser};

/// Longest text, in bytes, whose images are read one by one. Reading them
/// takes time in proportion to the text, and more than 1 s per MiB for
/// text written to be slow, so a longer text that holds an image in any
/// reading is refused without reading its images, as a reader refuses an
/// image it cannot classify. 64 KiB, the most a reply stored for replay
/// holds, takes at most about 0.1 s.
pub(super) const MAX_READ_BYTES: usize = 64 * 1024;

/// Whether a Markdown renderer or a browser could show an image loaded from
/// a remote address.
///
/// The CommonMark parser reads the text as written, which is what a
/// renderer receives, and, when it differs, with the ignorable format
/// characters removed; the bracket reader and the HTML reader read the
/// lowercased normalized text and, when it differs, the lowercased text as
/// written. Some renderers delete control characters before parsing, which
/// can join an image's `!`, brackets and destination, so when the text holds
/// one the three readers also read it without them. Any of them refuses.
pub(super) fn has_remote_image(text: &str, normalized: &str, lowercase: &str) -> bool {
    let written = (normalized != text).then(|| text.to_lowercase());
    let written = written.as_deref();
    let without_controls = text
        .contains(is_deleted_control)
        .then(|| text.replace(is_deleted_control, ""));
    if text.len() > MAX_READ_BYTES {
        return holds_image(normalized, lowercase, written, without_controls.as_deref());
    }
    markdown_parser::has_remote_image(text)
        || (normalized != text && markdown_parser::has_remote_image(normalized))
        || markdown_images::has_remote_image(lowercase)
        || written.is_some_and(markdown_images::has_remote_image)
        || html_images::has_remote_image(lowercase)
        || written.is_some_and(html_images::has_remote_image)
        || without_controls.is_some_and(|text| {
            let lowercase = text.to_lowercase();
            markdown_parser::has_remote_image(&text)
                || markdown_images::has_remote_image(&lowercase)
                || html_images::has_remote_image(&lowercase)
        })
}

/// Whether a reader would judge an image in any of the readings: a `![` in
/// a reading of the Markdown readers or an image start tag in a reading of
/// the HTML reader. Each reader holds no remote image in a reading without
/// one, so a text where this is false is accepted by the full check too.
/// Removing characters keeps a `![` and lowercasing changes neither
/// character, so the normalized text holds every `![` of the text as
/// written and of the lowercased readings.
fn holds_image(
    normalized: &str,
    lowercase: &str,
    written: Option<&str>,
    without_controls: Option<&str>,
) -> bool {
    let without_controls_lowercase = without_controls.map(str::to_lowercase);
    [Some(normalized), without_controls]
        .into_iter()
        .flatten()
        .any(|reading| reading.contains("!["))
        || [
            Some(lowercase),
            written,
            without_controls_lowercase.as_deref(),
        ]
        .into_iter()
        .flatten()
        .any(html_images::holds_image_tag)
}

/// A C0 control other than a tab or a line feed: a character some renderers
/// delete before parsing (a carriage return is also read as a line break
/// where it stands).
const fn is_deleted_control(character: char) -> bool {
    matches!(character, '\u{0}'..='\u{8}' | '\u{b}'..='\u{1f}')
}
