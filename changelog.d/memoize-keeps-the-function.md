### Fixed

- `#[memoize]` no longer returns the result of another instance of a generic
  function: a function with an `impl Trait` parameter, in a generic `impl` or in
  a trait shared one entry between types when the arguments were equal.
- `#[memoize]` returns the floats that the function computed. A cached `f64`
  could differ from it in the last digit, because it was stored as text that
  `serde_json` does not always read back as the same number.
- `#[memoize]` keeps the function's attributes, doc comments, `unsafe`, `where`
  clause, generic parameters and destructured parameters, and works on `async`
  functions. It dropped all of them without a word, so an `unsafe fn` could be
  called without `unsafe`, and `#[must_use]` or `#[allow(..)]` had no effect.
  Calling such an `unsafe fn` now needs `unsafe`, and a call must meet the
  `where` clause.
- A method that uses `self` gets one compile error at `self` that says why it
  cannot be cached. A part that the function does not use (such as `async`
  without an `.await`) is still left out; the documentation lists them.
