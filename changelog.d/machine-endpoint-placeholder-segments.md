### Security

- A machine endpoint whose path has a `{name}` placeholder
  (`MachineEndpoint::bearer`, `verified_bearer`, `signed_webhook`,
  `address_token` or `mutual_tls`, for example on `/api/{tenant}/posts/{id}`)
  did not authenticate a request that put `.` or `..` in the placeholder's
  place, or an empty segment where another segment follows
  (`/api/./posts/7`, `/api/posts/..`, `/api//posts/7`). The policy treated
  such a request as an ordinary one, checked only for the browser CSRF token,
  which a client that is not a browser sets itself, while the router still
  dispatched it to the route's handler: the handler ran without the bearer
  token, webhook signature, address token or transport identity. 13.0.0 is
  affected, in every environment. A placeholder now matches exactly the
  segments the router binds to it, so these requests answer `401` without the
  credential. Routes without a placeholder were not affected. An application
  with a placeholder in a machine route should upgrade and review what those
  handlers accept: a handler that parses every placeholder (`Path<i32>`) or
  looks it up before acting refused such requests by itself; one where a
  placeholder only labels the request (a tenant, version or provider beside
  the real identifier, or the key of an upsert) could be called without its
  credential.
