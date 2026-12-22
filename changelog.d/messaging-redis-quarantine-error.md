### Fixed

- `rullst-messaging`'s Redis broker reports `CorruptStorage` from the call that
  quarantines the namespace, or that finds its state corrupt inside a script,
  and logs it once at `error`. Before, that first call returned
  `StorageUnavailable`, which reads as a passing outage, and only the next call
  told the truth. Lost connections, timeouts, conditions of the server itself
  (`OOM`, `READONLY`, `LOADING`) and a command the user may not run, when
  nothing was changed yet, still return `StorageUnavailable`.
