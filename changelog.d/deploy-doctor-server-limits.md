### Fixed

- `cargo rullst deploy:doctor` reports a `[server]` limit out of range as
  `server_configuration` `FAIL`. It printed no finding for one, although the
  application refuses to start with it
  unless a `Server` builder method replaces the value.
