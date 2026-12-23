### Changed

- `cargo-rullst`: the generated security tests, `make:chat`, the billing
  generators, the Nexus access module and `eject` import HTTP types from
  `rullst::body`, `rullst::http`, `rullst::extract` and `rullst::response`
  instead of `rullst::web::axum`, which they keep only for `Router`, `routing`
  and `serve`. The types are the same.
- `rullst-macros`: the `deprecated` warning for a `{…}` value in a `<script>`
  or `<style>` body now names `rullst::html::Markup::from_trusted(…)` beside
  `rullst::html::RawHtml`, the fix the migration guide gives.
