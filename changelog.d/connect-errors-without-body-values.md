### Security

- `rullst-connect` no longer puts a response body in an error. A `4xx` or
  `5xx` answer without `error_description` or a `message` is described by the
  names of its JSON fields, or by its kind and size, and a successful answer of
  the wrong shape by the missing field or the expected type. Before, such a
  body, which can hold an access token, was copied into `ConnectError` (up to
  512 bytes for an error status). Plain-text error bodies are described by
  their size only, and an unknown `alg` in an ID token header is no longer
  quoted.
