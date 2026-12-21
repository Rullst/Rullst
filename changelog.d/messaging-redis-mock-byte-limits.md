### Fixed

- `rullst-messaging`: a `RedisBroker` built with `mock_*` credentials had no
  byte limits, while the live adapter stops at 64 MiB of retained envelopes
  and 4 MiB per response, so a test or development run could hold far more
  than production accepts. The mock now applies the same two ceilings,
  counted in payload bytes.
