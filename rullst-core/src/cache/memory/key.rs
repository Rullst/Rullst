//! What an entry of the memory cache is stored under.

use std::any::TypeId;
use std::borrow::Cow;

/// A key: a name for `get` and `set`, or a memoized call.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(super) struct Key<'a> {
    /// The memoized function's instance, which no name can equal.
    instance: Option<TypeId>,
    /// The name, or the call's arguments as JSON.
    text: Cow<'a, str>,
}

impl<'a> Key<'a> {
    pub(super) fn named(name: &'a str) -> Self {
        Self {
            instance: None,
            text: Cow::Borrowed(name),
        }
    }

    pub(super) fn into_owned(self) -> Key<'static> {
        Key {
            instance: self.instance,
            text: Cow::Owned(self.text.into_owned()),
        }
    }

    /// The bytes counted against the store's limits.
    pub(super) fn bytes(&self) -> usize {
        let instance = self.instance.map_or(0, |id| size_of_val(&id));
        instance.saturating_add(self.text.len())
    }
}

/// The key of one memoized call. Support for the `#[memoize]` expansion only.
// Used by `#[memoize]`.
#[doc(hidden)]
pub struct MemoKey(pub(super) Key<'static>);

impl MemoKey {
    /// The key for `arguments` of the function that `marker`, a closure
    /// written in it, belongs to. Every closure has a type of its own, which
    /// includes the generic parameters of the function and `impl` around it,
    /// so neither two functions nor two instances of one share a key.
    /// Lifetimes do not count, because code cannot depend on them.
    pub fn new<F: Fn()>(_marker: &F, arguments: &serde_json::Value) -> Self {
        Self(Key {
            instance: Some(typeid::of::<F>()),
            text: Cow::Owned(arguments.to_string()),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key<T, const N: usize>(_value: &T) -> Key<'static> {
        MemoKey::new(&|| {}, &serde_json::json!([1])).0
    }

    #[test]
    fn every_function_and_instance_has_its_own_key() {
        assert!(key::<_, 1>(&1_u8) == key::<_, 1>(&2_u8));
        assert!(key::<_, 1>(&1_u8) != key::<_, 2>(&1_u8));
        assert!(key::<_, 1>(&1_u8) != key::<_, 1>(&1_i8));
        // Two types with the same name, one of them borrowed.
        let first = {
            #[allow(dead_code)]
            struct Local<'a>(&'a str);
            key::<_, 1>(&Local(&String::from("a")))
        };
        let second = {
            #[allow(dead_code)]
            struct Local<'a>(&'a str);
            key::<_, 1>(&Local(&String::from("a")))
        };
        assert!(first != second);
        // Two functions at one place, as a macro can write them.
        macro_rules! call {
            () => {
                MemoKey::new(&|| {}, &serde_json::json!([1])).0
            };
        }
        let (left, right) = (call!(), call!());
        assert!(left != right);
    }

    #[test]
    fn a_name_never_equals_a_call_and_both_count_their_bytes() {
        let call = key::<_, 1>(&1_u8);
        assert!(Key::named("[1]") != call);
        assert_eq!(Key::named("[1]").bytes(), 3);
        assert_eq!(call.bytes(), 3 + 16);
    }
}
