### Fixed

- The documentation of `HoneypotLayer` did not say that, under `Server` with a
  `static/` directory, unmatched paths such as `/.env` never reach the layers
  of an application without a fallback of its own: the trap answered a plain
  `404` and banned nobody. The examples now set `.fallback(...)` before the
  layer. An application that already mounts `HoneypotLayer` adds that line.
