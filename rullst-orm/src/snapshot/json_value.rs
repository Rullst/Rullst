//! The fingerprint of a `serde_json::Value` column, taken from the value
//! itself.
//!
//! [`super::fingerprint_json`] serializes any column into a new
//! `serde_json::Value`, sorts its object keys and fingerprints that copy. For
//! a column that already is a `serde_json::Value` (also inside `Option` or
//! `Json`), the copy equals the column, so [`FingerprintJsonValue`]
//! serializes the column with its object keys in sorted order instead: the
//! same bytes, hence the same fingerprint, without building the copy.
//!
//! `#[derive(Orm)]` picks the implementation by method resolution: it calls
//! `(&JsonColumn(&column)).fingerprint_json()`, which resolves to
//! [`FingerprintJsonValue`] for those types and to
//! [`FingerprintJsonSerialize`] for every other `Serialize` type.

use serde::{Serialize, Serializer};
use serde_json::Value;

use crate::types::Json;

/// A JSON document column, borrowed for its fingerprint.
// Used by `#[derive(Orm)]`.
#[doc(hidden)]
pub struct JsonColumn<'a, T: ?Sized>(pub &'a T);

/// The fingerprint of a `serde_json::Value` column, taken from the value.
// Used by `#[derive(Orm)]`.
#[doc(hidden)]
pub trait FingerprintJsonValue {
    fn fingerprint_json(&self) -> u64;
}

/// The fingerprint of any other JSON document column:
/// [`super::fingerprint_json`].
// Used by `#[derive(Orm)]`.
#[doc(hidden)]
pub trait FingerprintJsonSerialize {
    fn fingerprint_json(&self) -> u64;
}

impl FingerprintJsonValue for JsonColumn<'_, Value> {
    fn fingerprint_json(&self) -> u64 {
        value_fingerprint(Some(self.0))
    }
}

impl FingerprintJsonValue for JsonColumn<'_, Option<Value>> {
    fn fingerprint_json(&self) -> u64 {
        value_fingerprint(self.0.as_ref())
    }
}

impl FingerprintJsonValue for JsonColumn<'_, Json<Value>> {
    fn fingerprint_json(&self) -> u64 {
        value_fingerprint(Some(&self.0.0))
    }
}

impl FingerprintJsonValue for JsonColumn<'_, Option<Json<Value>>> {
    fn fingerprint_json(&self) -> u64 {
        value_fingerprint(self.0.as_ref().map(|json| &json.0))
    }
}

impl<T: Serialize + ?Sized> FingerprintJsonSerialize for &JsonColumn<'_, T> {
    fn fingerprint_json(&self) -> u64 {
        super::fingerprint_json(self.0)
    }
}

/// `None` serializes as `null`, as the `Value::Null` that
/// [`super::fingerprint_json`] builds for it does.
fn value_fingerprint(value: Option<&Value>) -> u64 {
    super::fingerprint(&value.map(Canonical))
}

/// A `Value` that serializes its objects with their keys in sorted order, at
/// every level.
struct Canonical<'a>(&'a Value);

impl Serialize for Canonical<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self.0 {
            Value::Object(map) => serialize_sorted(map.iter().collect(), serializer),
            Value::Array(items) => serializer.collect_seq(items.iter().map(Canonical)),
            scalar => scalar.serialize(serializer),
        }
    }
}

/// Serializes the entries of one object in key order. `serde_json` keeps a
/// `Map` sorted unless its `preserve_order` feature is on, which any crate in
/// an application can turn on.
fn serialize_sorted<S: Serializer>(
    mut entries: Vec<(&String, &Value)>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    entries.sort_unstable_by(|left, right| left.0.cmp(right.0));
    serializer.collect_map(
        entries
            .into_iter()
            .map(|(key, value)| (key, Canonical(value))),
    )
}

#[cfg(test)]
#[path = "json_value_tests.rs"]
mod tests;
