//! Compile errors an application gets from Core's traits and macros. The
//! `html!`, i18n and derive errors have their cases in the macro crates.

#[test]
#[cfg_attr(miri, ignore)]
fn ui() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/*.rs");
}
