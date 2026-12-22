//! Which readings of a text the image readers judge.

use super::{html_images, markdown_images, markdown_parser};

/// Whether a Markdown renderer or a browser could show an image loaded from
/// a remote address.
///
/// The CommonMark parser reads the text as written, which is what a
/// renderer receives, and, when it differs, with the ignorable format
/// characters removed; the bracket reader reads the normalized text and,
/// when it differs, the text as written (it lowercases them itself, after
/// the renderers' case-sensitive definition steps), and the HTML reader the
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
    markdown_parser::has_remote_image(text)
        || (normalized != text && markdown_parser::has_remote_image(normalized))
        || markdown_images::has_remote_image(normalized)
        || (normalized != text && markdown_images::has_remote_image(text))
        || html_images::has_remote_image(lowercase)
        || written.is_some_and(html_images::has_remote_image)
        || without_controls.is_some_and(|text| {
            let lowercase = text.to_lowercase();
            markdown_parser::has_remote_image(&text)
                || markdown_images::has_remote_image(&text)
                || html_images::has_remote_image(&lowercase)
        })
}

/// A C0 control other than a tab or a line feed: a character some renderers
/// delete before parsing (a carriage return is also read as a line break
/// where it stands).
const fn is_deleted_control(character: char) -> bool {
    matches!(character, '\u{0}'..='\u{8}' | '\u{b}'..='\u{1f}')
}
