//! Compile errors an application gets from Core's traits and macros. The
//! `html!`, i18n and derive errors have their cases in the macro crates.
//!
//! They are here, not in `rullst-core`, because building the case project
//! takes a minute and more, and the mutation gate runs a crate's whole suite
//! for each of its mutants. No case may depend on the Cargo features.

#[test]
#[cfg_attr(miri, ignore)]
fn ui() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/ui/*.rs");
}
