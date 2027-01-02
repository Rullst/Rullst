### Fixed

- **Static files:** when a browser accepts both Brotli and Zstandard, the server
  sends the smaller of the `.br` and `.zst` files that `cargo rullst build`
  wrote. It always sent the `.zst`, which was 13% larger for one measured
  stylesheet of 120 KB and 30% for one of 1 KB. The `q` values of
  `Accept-Encoding` still decide first.
