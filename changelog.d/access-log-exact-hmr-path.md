### Fixed

- The access log (and the development telemetry feed) skipped every request
  whose path began with `/_rullst_hmr`, in every environment, although only
  the exact path `/_rullst_hmr` is the development reload channel. A request
  to another path with that prefix, such as an application route or a `404`,
  is now logged like any other.
