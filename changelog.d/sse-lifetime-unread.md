### Fixed

- A server-sent event stream (`RealtimeSse`) whose client stopped reading
  outlived its `max_lifetime`, and kept its place among `max_connections` and
  its socket for as long as the client stayed connected, unless `[server]
  response_write_timeout_seconds` was set. `Server` now closes the connection
  when the stream's lifetime ends while the client is not reading. This
  applies over HTTP/1.1, not in the development hot-reload server; a stream
  that is read ends as before.
