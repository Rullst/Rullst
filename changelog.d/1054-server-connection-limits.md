### Added

- `rullst-core`: opt-in connection and request limits for `Server`, none set
  by default, so nothing changes for an application that sets nothing. The
  new `[server]` table of `Rullst.toml` (`config::ServerConfig`) or the
  `Server` methods that replace it set them:
  `request_head_timeout_seconds` / `request_head_timeout` closes, without a
  response, a connection that has not sent a complete request head in time
  (also the keep-alive idle limit); `request_body_timeout_seconds` /
  `request_body_timeout` answers `408` with `Connection: close` when a
  request body is not complete in time after its head (the access log writes
  `refused by body-timeout`), so a client that sends part of a body and
  stops no longer holds that memory until a proxy gives up;
  `max_connections` stops accepting at that many open connections, counting
  keep-alive, server-sent event and upgraded WebSocket connections; and
  `shutdown_drain_timeout_seconds` / `shutdown_drain_timeout` gives the
  requests in progress that long after the shutdown signal before their
  connections are closed. With any of them set the server accepts
  connections with its own HTTP/1.1 loop and no longer answers HTTP/2 over
  cleartext with prior knowledge; the development hot-reload server ignores
  them. A timeout of zero or over a day, or a `max_connections` of zero or
  over 1,048,576, stops start-up with `ServerError::Configuration` naming the
  setting. The security-layers guide recommends production values; they may
  become defaults in 14.0. `cargo rullst deploy:doctor` knows the new keys.
