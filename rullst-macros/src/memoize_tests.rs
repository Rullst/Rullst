use super::expand_memoize;

#[test]
fn memoize_keys_carry_a_per_function_identity() {
    let function: syn::ItemFn =
        syn::parse_str("pub fn sidebar(user_id: i64) -> String { user_id.to_string() }")
            .expect("fn");
    let expanded = expand_memoize(&function).to_string();

    // A closure's type is the function's own.
    assert!(expanded.contains("MemoKey :: new (& || { } , & arguments)"));
    assert!(expanded.contains("pub fn sidebar (user_id : i64) -> String"));
}

#[test]
fn memoize_serializes_arguments_without_panicking_macros() {
    let function: syn::ItemFn =
        syn::parse_str("fn wide(id: u128, label: String) -> String { label }").expect("fn");
    let expanded = expand_memoize(&function).to_string();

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
    let expanded = expand_memoize(&function).to_string();

    for argument in ["a", "b"] {
        let probe = format!("rullst :: cache :: memory :: is_exact_json (& {argument})");
        assert!(expanded.contains(&probe), "missing {probe}");
    }
    // Results go through `MemoValue`, whose serde impl runs the same probe.
    assert!(expanded.contains("rullst :: cache :: memory :: remember (cache_key , & result)"));
    assert!(
        expanded.contains("rullst :: cache :: memory :: recall :: < Option < f64 > > (cache_key)")
    );
}

fn expanded(source: &str) -> String {
    let function: syn::ItemFn = syn::parse_str(source).expect("fn");
    expand_memoize(&function).to_string()
}

/// The signature in `expanded`: the text up to the body.
fn signature(expanded: &str) -> &str {
    expanded.split(" { ").next().unwrap_or_default()
}

#[test]
fn what_the_body_uses_is_kept() {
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
        (
            "fn f((a, b): (i32, i32)) -> String { format!(\"{a}-{b}\") }",
            "fn f (__rullst_memoized_0 : (i32 , i32)) -> String",
        ),
        (
            "fn f<const N: usize>(a: i32) -> String { format!(\"{a}-{N}\") }",
            "fn f < const N : usize > (a : i32) -> String",
        ),
        (
            "#[target_feature(enable = \"avx2\")] unsafe fn f(a: i32) -> i32 { a }",
            "# [target_feature (enable = \"avx2\")] unsafe fn f (a : i32) -> i32",
        ),
        (
            "#[unsafe(no_mangle)] fn f(a: i32) -> i32 { a }",
            "# [unsafe (no_mangle)] fn f (a : i32) -> i32",
        ),
    ] {
        let expanded = expanded(source);
        assert_eq!(signature(&expanded), expected, "{source}");
        assert!(!expanded.contains("compile_error"), "{source}: {expanded}");
    }
}

#[test]
fn destructured_parameters_are_in_the_key_and_bound_before_the_body() {
    let expanded = expanded("fn f((a, b): (i32, i32)) -> i32 { a + b }");
    assert!(expanded.contains("to_value (& __rullst_memoized_0) ?"));
    assert!(expanded.contains("let (a , b) = __rullst_memoized_0 ;"));
}

/// Each of these compiled before without the part, and still does.
#[test]
fn a_part_that_nothing_uses_is_left_out() {
    for (source, kept) in [
        (
            "fn f(&self, a: i32) -> i32 { self::g(a) }",
            "fn f (a : i32) -> i32",
        ),
        ("async fn f() -> i32 { 1 }", "fn f () -> i32"),
        ("const fn f() -> i32 { 1 }", "fn f () -> i32"),
        (
            "#[inline] #[unsafe(no_mangle)] extern \"C\" fn f() -> i32 { 1 }",
            "# [inline] fn f () -> i32",
        ),
        (
            "#[export_name = \"g\"] extern \"C\" fn f() -> i32 { 1 }",
            "fn f () -> i32",
        ),
        (
            "#[target_feature(enable = \"avx2\")] fn f() -> i32 { 1 }",
            "fn f () -> i32",
        ),
        (
            "fn f<'a, T, const N: usize>(a: &'a str) -> i32 where T: Copy { 1 }",
            "fn f < 'a > (a : & 'a str) -> i32",
        ),
        (
            "fn f<T>(a: i32) -> i32 { fn g<T>(a: T) -> T { a } g(a) }",
            "fn f (a : i32) -> i32",
        ),
        (
            "fn f<const N: i32>(a: i32) -> i32 { const N: i32 = 3; N + a }",
            "fn f (a : i32) -> i32",
        ),
        (
            "fn f<const N: i32>(a: i32) -> i32 { { N + a } const r#N: i32 = 3; }",
            "fn f (a : i32) -> i32",
        ),
        ("fn f(_: i32, b: i32) -> i32 { b }", "fn f (b : i32) -> i32"),
        ("fn f((a, B): (i32, i32)) -> i32 { B }", "fn f () -> i32"),
    ] {
        let expanded = expanded(source);
        assert_eq!(signature(&expanded), kept, "{source}");
        assert!(!expanded.contains("compile_error"), "{source}: {expanded}");
        assert!(!expanded.contains("deprecated"), "{source}: {expanded}");
    }
}

/// The parameter is in the key, so it must stay wherever it may be meant.
#[test]
fn a_const_parameter_stays_unless_a_const_of_the_whole_body_hides_it() {
    for (parameter, body) in [
        ("const N: i32", "{ const N: i32 = 3; } N + a"),
        ("const N: i32", "#[cfg(any())] const N: i32 = 3; N + a"),
        ("const N: i32", "const M: i32 = 3; N + a"),
        ("const N: i32", "static N: i32 = 3; N + a"),
        ("const N: i32, const M: i32", "const N: i32 = 3; N + M"),
        // A type and a constant of one name are two things.
        ("T", "const T: i32 = 3; size_of::<T>() as i32 + a"),
    ] {
        let expanded = expanded(&format!("fn f<{parameter}>(a: i32) -> i32 {{ {body} }}"));
        let kept = signature(&expanded);
        assert!(kept.starts_with("fn f < "), "{body}: {kept}");
    }
    let expanded = expanded("fn f<const N: usize>(a: [i32; N]) -> i32 { const N: i32 = 3; N }");
    assert!(signature(&expanded).starts_with("fn f < const N"));
}

#[test]
fn a_method_that_uses_self_is_refused_and_stays_as_written() {
    let inline = expanded("fn f(&self) -> String { format!(\"{self}\") }");
    assert!(inline.contains("cannot cache a method"), "{inline}");
    let expanded = expanded("fn f(&self, a: i32) -> i32 { self.rate * a }");
    assert!(expanded.contains("compile_error"), "{expanded}");
    assert!(expanded.contains("cannot cache a method"), "{expanded}");
    assert!(expanded.ends_with("fn f (& self , a : i32) -> i32 { self . rate * a }"));
    assert!(!expanded.contains("cache_key"), "{expanded}");
}

#[test]
fn an_attribute_written_inside_the_body_moves_before_the_function() {
    let expanded = expanded("fn f() -> i32 { #![allow(unused)] 1 }");
    assert_eq!(signature(&expanded), "# [allow (unused)] fn f () -> i32");
}
