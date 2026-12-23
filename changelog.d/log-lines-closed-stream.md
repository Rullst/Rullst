### Fixed

- The Mail log driver and the telemetry auditor no longer panic when standard
  output or standard error is closed. Their terminal line is dropped; the log
  driver still writes its file. These lines are written directly to the
  stream, so `cargo test` no longer hides them in passing tests.
