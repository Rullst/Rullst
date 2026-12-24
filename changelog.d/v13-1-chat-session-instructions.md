### Fixed

- **`make:chat-session`:** a `system` row that the application stores in a conversation stays in the request after 100 newer rows exist. The generated `ChatSession::history` now returns the newest 100 rows and, before them, those of the newest 10 `system` rows that are older. A service generated earlier is the application's code and does not change; the 13.1 migration guide says what to copy.
