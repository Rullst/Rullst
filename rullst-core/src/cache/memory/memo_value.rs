//! How `#[memoize]` stores a function's result in the memory cache.

use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use std::sync::Arc;

use super::is_exact_json;
use super::readable_floats::ReadableFloats;
use crate::html::Markup;

/// A stored result. Support for the `#[memoize]` expansion only.
// Used by `#[memoize]`.
#[doc(hidden)]
#[derive(Clone, Debug, PartialEq)]
pub enum Memo {
    /// JSON, or the HTML of a [`Markup`].
    Text(Arc<str>),
    /// A result with a float that no JSON text gives back.
    Value(Arc<Value>),
}

impl Memo {
    /// The bytes counted against the store's limits.
    pub(super) fn bytes(&self) -> usize {
        match self {
            Self::Text(text) => text.len(),
            Self::Value(value) => value_bytes(value),
        }
    }
}

/// About how much memory `value` takes.
fn value_bytes(value: &Value) -> usize {
    let inside = match value {
        Value::String(text) => text.len(),
        Value::Array(values) => values.iter().map(value_bytes).sum(),
        Value::Object(fields) => fields
            .iter()
            .map(|(name, value)| size_of::<String>() + name.len() + value_bytes(value))
            .sum(),
        Value::Null | Value::Bool(_) | Value::Number(_) => 0,
    };
    size_of::<Value>() + inside
}

/// A result type that `#[memoize]` can cache. Support for the `#[memoize]`
/// expansion only.
///
/// Serde types are stored as JSON, unless reading them back would change
/// them (see [`is_exact_json`]). [`Markup`] is stored as its HTML and read
/// back as the same `Markup`, so memoized views can return `html!` output.
// Used by `#[memoize]`.
#[doc(hidden)]
pub trait MemoValue: Sized {
    /// The cached form of `self`, or `None` when it must not be cached.
    fn to_memo(&self) -> Option<Memo>;
    /// Reads a value written by [`MemoValue::to_memo`] for the same type.
    fn from_memo(memo: &Memo) -> Option<Self>;
}

impl<T: Serialize + DeserializeOwned> MemoValue for T {
    fn to_memo(&self) -> Option<Memo> {
        if !is_exact_json(self) {
            return None;
        }
        let mut text = Vec::with_capacity(128);
        let mut serializer = serde_json::Serializer::with_formatter(&mut text, ReadableFloats);
        if self.serialize(&mut serializer).is_ok() {
            return Some(Memo::Text(String::from_utf8(text).ok()?.into()));
        }
        // A `Value` holds the float itself, but sorts the keys of a map that
        // may keep them in another order.
        let value = serde_json::to_value(self).ok()?;
        let read = T::deserialize(&value).ok()?;
        let unchanged = serde_json::to_string(&read).ok()? == serde_json::to_string(self).ok()?;
        unchanged.then(|| Memo::Value(value.into()))
    }

    fn from_memo(memo: &Memo) -> Option<Self> {
        match memo {
            Memo::Text(text) => serde_json::from_str(text).ok(),
            Memo::Value(value) => T::deserialize(&**value).ok(),
        }
    }
}

impl MemoValue for Markup {
    fn to_memo(&self) -> Option<Memo> {
        Some(Memo::Text(self.as_str().into()))
    }

    // Only the memoized function that wrote the entry reads it back, and it
    // wrote the HTML of a `Markup`.
    fn from_memo(memo: &Memo) -> Option<Self> {
        match memo {
            Memo::Text(html) => Some(Markup::from_trusted(&**html)),
            Memo::Value(_) => None,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn text(text: &str) -> Memo {
        Memo::Text(text.into())
    }

    #[test]
    fn serde_results_round_trip_unless_json_would_change_them() {
        assert_eq!(Some(2.5_f64).to_memo(), Some(text("2.5")));
        assert_eq!(Some(f64::NAN).to_memo(), None);
        assert_eq!(<Option<f64>>::from_memo(&text("2.5")), Some(Some(2.5)));
        assert_eq!(<u8 as MemoValue>::from_memo(&text("not json")), None);
    }

    #[test]
    fn a_large_result_with_any_float_comes_back_unchanged() {
        let mut bits = 1_u64;
        let values: Vec<f64> = std::iter::repeat_with(|| {
            bits = bits.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            f64::from_bits(bits)
        })
        .filter(|value| value.is_finite())
        .take(20_000)
        .collect();
        let memo = values.to_memo().expect("stored");
        let read = <Vec<f64>>::from_memo(&memo).unwrap();
        assert!(
            read.iter()
                .map(|value| value.to_bits())
                .eq(values.iter().map(|value| value.to_bits()))
        );
    }

    #[test]
    fn a_value_counts_its_nodes_names_and_text() {
        let node = size_of::<Value>();
        let value = serde_json::json!({"ab": [1.5, null], "c": "xyz"});
        assert_eq!(
            Memo::Value(value.into()).bytes(),
            5 * node + 2 * size_of::<String>() + "ab".len() + "c".len() + "xyz".len()
        );
        assert_eq!(text("xyz").bytes(), 3);
    }

    #[test]
    fn markup_is_stored_as_its_html() {
        let markup = Markup::from_trusted("<b>&lt;x&gt;</b>");
        assert_eq!(markup.to_memo(), Some(text("<b>&lt;x&gt;</b>")));
        assert_eq!(
            Markup::from_memo(&text("<i>y</i>")),
            Some(Markup::from_trusted("<i>y</i>"))
        );
        let value = Memo::Value(Value::Null.into());
        assert_eq!(<Markup as MemoValue>::from_memo(&value), None);
    }
}
