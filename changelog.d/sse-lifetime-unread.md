### Fixed

- A server-sent event stream (`RealtimeSse`) whose client stopped reading
  outlived its `max_lifetime`, and kept its place among `max_connections` and
  its socket for as long as the client stayed connected, unless `[server]
  response_write_timeout_seconds` was set. `Server` now closes a connection
  that is still waiting to write when the stream's lifetime ends: the client
  stopped reading, or reads slower than the stream sends. It then sees the
  connection close without the stream's last bytes and final chunk; a client
  that keeps up gets the same end as before. This applies over HTTP/1.1, not
  in the development hot-reload server.
