//! Tells the instances of a generic memoized function apart.

/// The identity of the function instance that `marker`, a closure written in
/// it, belongs to. A closure's type includes the generic parameters of the
/// function and `impl` around it, so two instances never share an identity.
/// Lifetimes do not count, because code cannot depend on them. Support for
/// the `#[memoize]` expansion only; it is valid in this process only.
pub fn instance_id<F: Fn()>(_marker: &F) -> String {
    // The `Debug` form is the whole 128-bit value; see the test below.
    format!("{:?}", typeid::of::<F>())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance<T, const N: usize>(_value: &T) -> String {
        instance_id(&|| {})
    }

    #[test]
    fn every_instance_has_its_own_identity() {
        assert_eq!(instance::<_, 1>(&1_u8), instance::<_, 1>(&2_u8));
        assert_ne!(instance::<_, 1>(&1_u8), instance::<_, 2>(&1_u8));
        assert_ne!(instance::<_, 1>(&1_u8), instance::<_, 1>(&1_i8));
        // Two types with the same name, one of them borrowed.
        let first = {
            #[allow(dead_code)]
            struct Local<'a>(&'a str);
            instance::<_, 1>(&Local(&String::from("a")))
        };
        let second = {
            #[allow(dead_code)]
            struct Local<'a>(&'a str);
            instance::<_, 1>(&Local(&String::from("a")))
        };
        assert_ne!(first, second);
    }

    #[test]
    fn the_identity_holds_the_whole_type_id() {
        let identity = instance_id(&|| {});
        let digits = identity.chars().filter(char::is_ascii_hexdigit).count();
        assert!(digits >= 32, "{identity}");
    }
}
