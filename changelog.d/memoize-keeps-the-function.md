### Fixed

- `#[memoize]` no longer returns the result of another instance of a generic
  function: a function with an `impl Trait` parameter, in a generic `impl` or in
  a trait shared one entry between types when the arguments were equal.
- `#[memoize]` keeps the function's attributes, doc comments, `unsafe`, `where`
  clause, generic parameters and destructured parameters, and works on `async`
  functions. It dropped all of them without a word, so an `unsafe fn` could be
  called without `unsafe`, and `#[must_use]` or `#[allow(..)]` had no effect.
- A method that uses `self` gets one compile error at `self` that says why it
  cannot be cached. A part that the function does not use, and that was dropped
  silently, still is, now with a `deprecated` warning at its place.
