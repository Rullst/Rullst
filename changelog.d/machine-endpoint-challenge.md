### Changed

- `rullst-core`: the `401` that a machine endpoint (`Server::with_machine_endpoints`)
  answers to a request it does not authenticate now carries
  `WWW-Authenticate: Bearer`, the same challenge as `MachineCallerRejection`.
