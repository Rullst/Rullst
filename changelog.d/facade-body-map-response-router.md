### Added

- `rullst-core` (re-exported by `rullst`): `rullst::body` (`Body`, `Bytes`
  and `to_bytes`, to read a whole body in middleware or tests),
  `map_response` and `map_response_with_state` in `rullst::middleware`, and
  `rullst::routing::AxumRouter`, the `axum::Router` type that
  `Router::nest_axum`, `merge_axum` and `into_axum` take or return. An
  application no longer needs its own `axum` dependency for these (#1018).
