### Fixed

- `cargo rullst make:worker` printed start-up steps that kept the
  `WorkerHandle` for the application's lifetime and never shut it down, so
  every restart aborted the jobs in flight, which stayed `processing` until
  their lease stalled (10 minutes by default) and counted toward the five
  stalls that fail a job. It now prints `worker_handle.shutdown().await?`
  after `Server::run` returns.
- The comments that `make:controller --api` and the API starter generate, and
  the CLI reference, said JSON clients reach write routes only through
  `machine_endpoints()`. A write route left out of it is guarded only by the
  browser CSRF check, which is not authentication; the texts now say to
  register every write route or authenticate it in its handler.
- Documentation stated guarantees the code does not give, now corrected: an
  outbox relay's broker replay is exact only while the broker retains the
  first publication (`rullst-messaging`); broker limits count messages, not
  bytes, and consumer groups cannot be removed; a Labs lease can end 6
  seconds after the wall limit, not 15; the SMTP driver opens one connection
  per message; `PaidInvoiceDelivery::from` no longer says a driver falls back
  to a placeholder sender; `FallbackProvider::chat_with_usage` falls back
  after any error; and an Ollama host is a server-side request target, not
  an end-user input.
