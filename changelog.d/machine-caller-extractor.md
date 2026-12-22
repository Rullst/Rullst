### Added

- `rullst-core`: `security::MachineCaller`, a handler argument that requires
  the request to have been authenticated by a machine endpoint registered
  with `Server::with_machine_endpoints`, and its rejection
  `MachineCallerRejection` (`401` with `WWW-Authenticate: Bearer`,
  `Cache-Control: no-store` and a fixed body; the access log writes
  `refused by machine-caller`). A JSON write route left out of
  `machine_endpoints()` is guarded only by the browser CSRF check, which any
  client passes with a cookie and header it chooses; with this argument such
  a route refuses every request, in every environment. The extractor reads
  the proof the machine layer attaches after verifying the credential and
  never sees the credential. The Blank JSON API starter's example handler and
  the write handlers that `cargo rullst make:controller --api` writes take
  it (new code only).
