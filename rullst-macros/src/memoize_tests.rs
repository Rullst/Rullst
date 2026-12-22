use super::expand_memoize;
use proc_macro2::TokenStream;

#[test]
fn memoize_keys_carry_a_per_function_identity() {
    let function: syn::ItemFn =
        syn::parse_str("pub fn sidebar(user_id: i64) -> String { user_id.to_string() }")
            .expect("fn");
    let expanded = expand_memoize(&TokenStream::new(), &function).to_string();

    for identity in [
        "module_path ! ()",
        "stringify ! (sidebar)",
        "file ! ()",
        "line ! ()",
        "column ! ()",
    ] {
        assert!(expanded.contains(identity), "missing {identity}");
    }
    assert!(expanded.contains("pub fn sidebar (user_id : i64) -> String"));
    // The bare-name key that let unrelated functions collide is gone.
    assert!(!expanded.contains("format ! (\"{}:{}\" , stringify ! (sidebar) ,"));
}

#[test]
fn memoize_serializes_arguments_without_panicking_macros() {
    let function: syn::ItemFn =
        syn::parse_str("fn wide(id: u128, label: String) -> String { label }").expect("fn");
    let expanded = expand_memoize(&TokenStream::new(), &function).to_string();

    // `serde_json::json!` expands to `to_value(..).unwrap()`.
    assert!(!expanded.contains("json !"), "{expanded}");
    assert!(!expanded.contains("unwrap ()"), "{expanded}");
    assert!(expanded.contains("serde_json :: to_value (& id) ?"));
    assert!(expanded.contains("serde_json :: to_value (& label) ?"));
}

#[test]
fn memoize_skips_arguments_and_results_json_would_conflate() {
    let function: syn::ItemFn =
        syn::parse_str("fn ratio(a: f64, b: f64) -> Option<f64> { Some(a / b) }").expect("fn");
    let expanded = expand_memoize(&TokenStream::new(), &function).to_string();

    for argument in ["a", "b"] {
        let probe = format!("rullst :: cache :: memory :: is_exact_json (& {argument})");
        assert!(expanded.contains(&probe), "missing {probe}");
    }
    // Results go through `MemoValue`, whose serde impl runs the same probe.
    assert!(expanded.contains("rullst :: cache :: memory :: MemoValue :: to_memo (& result)"));
    assert!(expanded.contains(
        "< Option < f64 > as rullst :: cache :: memory :: MemoValue > :: from_memo (& cached)"
    ));
}

fn expanded(options: &str, source: &str) -> String {
    let function: syn::ItemFn = syn::parse_str(source).expect("fn");
    expand_memoize(&options.parse().expect("options"), &function).to_string()
}

/// The signature in `expanded`: the text up to the body.
fn signature(expanded: &str) -> &str {
    expanded.split(" { ").next().unwrap_or_default()
}

#[test]
fn what_the_body_uses_is_kept_without_a_warning() {
    for (source, expected) in [
        (
            "#[must_use] #[doc = \"d\"] pub(crate) fn f(a: i32) -> i32 { a }",
            "# [must_use] # [doc = \"d\"] pub (crate) fn f (a : i32) -> i32",
        ),
        (
            "fn f<T: Serialize>(a: T) -> i32 where T: Copy { g(a) }",
            "fn f < T : Serialize > (a : T) -> i32 where T : Copy",
        ),
        (
            "fn f<const N: usize>(a: i32) -> i32 { a * N as i32 }",
            "fn f < const N : usize > (a : i32) -> i32",
        ),
        (
            "fn f<'a>(a: &'a str) -> i32 { g(a) }",
            "fn f < 'a > (a : & 'a str) -> i32",
        ),
        (
            "async fn f(a: i32) -> i32 { g(a).await }",
            "async fn f (a : i32) -> i32",
        ),
        (
            "unsafe fn f(mut a: i32) -> i32 { a += 1; a }",
            "unsafe fn f (mut a : i32) -> i32",
        ),
        (
            "fn f((a, _): (i32, i32), b: i32) -> i32 { a + b }",
            "fn f (__rullst_memoized_0 : (i32 , i32) , b : i32) -> i32",
        ),
    ] {
        let expanded = expanded("", source);
        assert_eq!(signature(&expanded), expected, "{source}");
        assert!(!expanded.contains("deprecated"), "{source}: {expanded}");
        assert!(!expanded.contains("compile_error"), "{source}: {expanded}");
    }
}

#[test]
fn destructured_parameters_are_in_the_key_and_bound_before_the_body() {
    let expanded = expanded("", "fn f((a, b): (i32, i32)) -> i32 { a + b }");
    assert!(expanded.contains("to_value (& __rullst_memoized_0) ?"));
    assert!(expanded.contains("let (a , b) = __rullst_memoized_0 ;"));
}

/// Each of these compiled before without the part, and still does.
#[test]
fn a_part_that_nothing_uses_is_left_out_with_one_warning() {
    for (options, source, kept, warning) in [
        (
            "ttl = 60",
            "fn f() -> i32 { 1 }",
            "fn f () -> i32",
            "takes no arguments",
        ),
        (
            "",
            "fn f(&self, a: i32) -> i32 { self::g(a) }",
            "fn f (a : i32) -> i32",
            "remove `self`",
        ),
        (
            "",
            "async fn f() -> i32 { 1 }",
            "fn f () -> i32",
            "remove `async`",
        ),
        (
            "",
            "const fn f() -> i32 { 1 }",
            "fn f () -> i32",
            "remove `const`",
        ),
        (
            "",
            "extern \"C\" fn f() -> i32 { 1 }",
            "fn f () -> i32",
            "the ABI",
        ),
        (
            "",
            "fn f<'a, T, const N: usize>(a: &'a str) -> i32 where T: Copy { 1 }",
            "fn f < 'a > (a : & 'a str) -> i32",
            "generic parameter",
        ),
        (
            "",
            "fn f(_: i32, b: i32) -> i32 { b }",
            "fn f (b : i32) -> i32",
            "unnamed parameter",
        ),
        (
            "",
            "fn f((a, B): (i32, i32)) -> i32 { B }",
            "fn f () -> i32",
            "unnamed parameter",
        ),
    ] {
        let expanded = expanded(options, source);
        assert_eq!(signature(&expanded), kept, "{source}");
        assert_eq!(
            expanded.matches("deprecated").count(),
            1,
            "{source}: {expanded}"
        );
        assert!(expanded.contains(warning), "{source}: {expanded}");
    }
}

#[test]
fn a_method_that_uses_self_is_refused_and_stays_as_written() {
    let expanded = expanded("", "fn f(&self, a: i32) -> i32 { self.rate * a }");
    assert!(expanded.contains("compile_error"), "{expanded}");
    assert!(expanded.contains("cannot cache a method"), "{expanded}");
    assert!(expanded.ends_with("fn f (& self , a : i32) -> i32 { self . rate * a }"));
    assert!(!expanded.contains("cache_key"), "{expanded}");
}

#[test]
fn an_attribute_written_inside_the_body_moves_before_the_function() {
    let expanded = expanded("", "fn f() -> i32 { #![allow(unused)] 1 }");
    assert_eq!(signature(&expanded), "# [allow (unused)] fn f () -> i32");
}
