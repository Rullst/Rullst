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
  `response_write_timeout_seconds` / `response_write_timeout` closes a
  connection whose client has taken none of the bytes being written for
  that long (a stall, not a response's length: a download is not cut while
  the client takes about a third of the socket's send buffer within each
  limit, a slower reader of a large response is cut, and a quiet event
  stream or WebSocket is not timed; a `debug` event names the limit when it
  closes a connection);
  `max_connections` stops accepting at that many open connections, counting
  keep-alive, server-sent event and upgraded WebSocket connections; and
  `shutdown_drain_timeout_seconds` / `shutdown_drain_timeout` gives the
  requests in progress that long after the shutdown signal before their
  connections are closed. With any of them set the server accepts
  connections with its own HTTP/1.1 loop and no longer answers HTTP/2 over
  cleartext with prior knowledge; the development hot-reload server ignores
  them. A timeout of zero or over a day, or a `max_connections` of zero or
  over 1,048,576, stops start-up with `ServerError::Configuration` naming the
  setting; an unknown `[server]` key is named in a start-up warning. The
  limits close connections that make no progress: a client that keeps
  completing requests, reads fast enough or holds a stream keeps its
  place, so limit connections per client address in the reverse proxy. The
  security-layers guide recommends production values; they may
  become defaults in 14.0. `cargo rullst deploy:doctor` knows the new keys.
