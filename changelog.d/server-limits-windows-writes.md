### Fixed

- `rullst-core`: with any `[server]` connection or request limit set, each
  write now hands the system at most 256 KiB. Windows takes the whole of a
  non-blocking write of any size while the send buffer is not full, so a
  large response body was taken at once: the response write-stall limit
  never started, and the connection of a client that never read it ended
  and freed its place under `max_connections` while the system still held
  the response. The `request_body_timeout` documentation now says that a
  client still sending when the `408` is written may see a connection reset
  instead.
