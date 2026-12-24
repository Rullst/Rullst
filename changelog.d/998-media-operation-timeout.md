### Added

- `rullst-media` (`sqlite`): `MediaService::with_operation_timeout` sets the
  total time of each public operation from 5 to 120 seconds, and
  `MediaService::operation_timeout` reads it. The default stays 20 seconds, so
  nothing changes for an application that sets nothing. This removes the
  13.1.0-rc.1 known limitation that the fixed 20-second bound could end one
  slow Bunny Stream metadata update (a read, a write and a verifying read,
  each request still limited to 8 seconds by the adapter). Another value
  returns the new `MediaError::OperationTimeoutOutOfRange`. The timeout covers
  authorization, SQLite and the provider requests of the call, never upload
  bodies, which the browser sends to the provider. The lease of a claimed
  intent stays 45 seconds up to a 20-second timeout and is the timeout plus 25
  seconds above it, so it outlives the call that holds it.
- `rullst-media`: the `bunny_live_check` example, a manual check of the Bunny
  Stream adapter against a dedicated test library (listing, create, TUS upload
  of a clip generated with `ffmpeg`, processing, publication, signed and
  tampered playback URLs, the operation timeout on a held-back metadata
  update, and deletion, attempted again when a step fails). It refuses to
  start without `RULLST_BUNNY_LIVE_TEST=1` and its credentials, never prints a
  key or account identifier, and writes a Markdown report. CI only compiles
  it; no automated test runs against a live Bunny Stream account. It passed
  against a real test library on 21 December 2026.
