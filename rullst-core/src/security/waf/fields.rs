//! The body fields that `[security] waf_body_exempt_fields` takes out of the
//! body signatures, for each body the WAF inspects.
//!
//! The request chooses its body, so an exemption must cover only what the
//! application reads as that field. It applies to a field the body names
//! once, spelled exactly as configured, in a body whose shape leaves no doubt
//! about where the field's value ends; in every other case nothing is
//! exempt and the whole body is inspected, as without the setting.

use super::{MultipartFieldInspection, text::url_decode};
use serde::de::{Deserializer, MapAccess, Visitor};
use std::borrow::Cow;

/// The `exempt` fields that `keys`, the field names of one body, hold
/// exactly once. A name sent twice is left out: the application may read
/// either value.
fn sent_once(exempt: &[String], keys: impl Iterator<Item = impl AsRef<str>>) -> Vec<&str> {
    let mut sent = vec![0_usize; exempt.len()];
    for key in keys {
        for (count, name) in sent.iter_mut().zip(exempt) {
            if name.as_str() == key.as_ref() {
                *count += 1;
            }
        }
    }
    exempt
        .iter()
        .zip(sent)
        .filter(|(_, count)| *count == 1)
        .map(|(name, _)| name.as_str())
        .collect()
}

/// Whether `body` holds only the bytes a form serializer writes: ASCII
/// letters and digits, `-_.!~*'()`, `+` and `%` escapes, and the `&` and `=`
/// that separate pairs. Any other byte (a raw `;`, which some parsers read
/// as a separator, the `{` and `"` of a JSON document, a space) means the
/// body may not be the form it claims to be.
fn is_encoded_form(body: &str) -> bool {
    body.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-_.!~*'()+%&=".contains(&byte))
}

/// The name of a form pair as it was sent.
fn pair_name(pair: &str) -> &str {
    pair.split_once('=').map_or(pair, |(name, _)| name)
}

/// The URL-encoded form `body` as the body signatures read it: without the
/// values of the `exempt` fields.
///
/// A pair is `name=value` between two `&`, as `Form` reads it. The value is
/// dropped only when the name is written as configured (`bio`, not `b%69o`
/// or `Bio`) and no other pair decodes to it. A body with a byte outside
/// [`is_encoded_form`] is returned whole.
pub(super) fn form_without_exempt_values<'a>(body: &'a str, exempt: &[String]) -> Cow<'a, str> {
    if !is_encoded_form(body) {
        return Cow::Borrowed(body);
    }
    // Only an escape can make another spelling decode to a listed name.
    let decoded = |name: &'a str| {
        if name.contains('%') {
            Cow::Owned(url_decode(name))
        } else {
            Cow::Borrowed(name)
        }
    };
    let once = sent_once(exempt, body.split('&').map(pair_name).map(decoded));
    let inspected: Vec<&str> = body
        .split('&')
        .map(|pair| match pair.split_once('=') {
            // `name=` without the value.
            Some((name, _)) if once.contains(&name) => pair.get(..=name.len()).unwrap_or(pair),
            _ => pair,
        })
        .collect();
    Cow::Owned(inspected.join("&"))
}

/// The fields of a JSON object in document order, a repeated key included.
struct Entries(Vec<(String, serde_json::Value)>);

impl<'de> serde::Deserialize<'de> for Entries {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ObjectVisitor;
        impl<'de> Visitor<'de> for ObjectVisitor {
            type Value = Entries;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a JSON object")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut object: A) -> Result<Entries, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = object.next_entry()? {
                    entries.push(entry);
                }
                Ok(Entries(entries))
            }
        }
        deserializer.deserialize_map(ObjectVisitor)
    }
}

/// The top-level fields of the JSON object `payload` as the body signatures
/// read them: every key, and every value but the string of an `exempt` field
/// that the object holds once. `None` when no field is exempt or `payload`
/// is not one JSON object, and the body is then inspected as a whole.
///
/// Only a string is skipped: an object or an array under an exempt key is
/// inspected, and so is each value of a key written twice.
pub(super) fn inspected_json_fields(
    payload: &str,
    exempt: &[String],
) -> Option<Vec<(String, Option<serde_json::Value>)>> {
    if exempt.is_empty() {
        return None;
    }
    let Entries(entries) = serde_json::from_str::<Entries>(payload).ok()?;
    let once = sent_once(exempt, entries.iter().map(|(key, _)| key));
    Some(
        entries
            .into_iter()
            .map(|(key, value)| {
                let skipped = value.is_string() && once.contains(&key.as_str());
                (key, (!skipped).then_some(value))
            })
            .collect(),
    )
}

/// The text fields of a `multipart/form-data` request that skip the
/// signatures, which the WAF hands to [`crate::uploads::Multipart`] with the
/// [`MultipartFieldInspection`] of the request.
#[derive(Clone, Debug, Default)]
pub(crate) struct MultipartExemptFields(std::sync::Arc<[String]>);

impl MultipartExemptFields {
    /// The exempt `fields` of one request.
    pub(crate) fn of(fields: &[String]) -> Self {
        Self(fields.into())
    }
}

impl MultipartFieldInspection {
    /// [`Self::refuses`] for a request with `exempt` fields: the value of a
    /// field they name is not inspected, its name is. When `earlier`, the
    /// text fields read before, already holds that name, the field was sent
    /// twice, and both its first value and this one are inspected.
    pub(crate) fn refuses_field(
        self,
        path: &str,
        exempt: &MultipartExemptFields,
        earlier: &[(String, String)],
        name: &str,
        value: &str,
    ) -> bool {
        if !exempt.0.iter().any(|field| field.as_str() == name) {
            return self.refuses(path, name, value);
        }
        match earlier.iter().find(|(seen, _)| seen.as_str() == name) {
            Some((_, first)) => self.refuses(path, name, first) || self.refuses(path, name, value),
            None => self.refuses(path, name, ""),
        }
    }
}

#[cfg(test)]
#[path = "fields_tests.rs"]
mod tests;
