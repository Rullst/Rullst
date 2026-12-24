### Fixed

- With a `static/` directory and no `.fallback(...)` of the application's
  own, a request that no route matched had no access-log line. It has one now;
  files under `/static/` still have none.
- In the same case a `HoneypotLayer` never saw the trap paths, and nothing
  said so. `Server` now logs a start-up warning that names the missing
  fallback. Which layers run on such paths has not changed.
