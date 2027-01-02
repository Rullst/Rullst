### Fixed

- **`make:jwt`:** the command, the CLI reference and tutorial 12 now say that a
  `POST`, `PUT`, `PATCH` or `DELETE` route needs
  `MachineEndpoint::verified_bearer` besides the middleware, with a verifier to
  copy. Without it the server answers `403` to a request with a valid token. The
  command also names the variables to set.
