### Added

- **Server limits:** a server with one of the `[server]` limits logs a warning
  when it closes a connection that opened with HTTP/2 over cleartext, which it
  does not speak. A platform or proxy set to HTTP/2 failed without a message in
  the application's log. Only the first such connection of a start is logged.
