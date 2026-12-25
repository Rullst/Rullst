### Fixed

- `hash_password_async`, `verify_password_async` and the attachment scan of
  `LocalAttachmentInspector` lift a 13.1.0-rc.2 known limitation: a program
  that held several of these calls without polling them, as `buffer_unordered`
  and `select!` do, while it awaited one more could stop for good, and with it
  every later call in the process. A call that waits no longer owns a place.
  The number that runs at once, the arrival order and the effect of dropping a
  call are the same. Password hashing now runs on threads of its own instead
  of Tokio's blocking pool, and an attachment scan that waits holds its copy
  of the content. Tokio does not see these threads: in a test with a paused
  clock, the clock runs ahead while a password call, an AI call with over
  2 KiB of text or the scan of an attachment of 64 KiB or more is awaited, so
  every pending timer of the runtime can fire: a timeout around the call, and
  the sleeps and intervals of other tasks. Call `tokio::time::resume()` before
  such a call. The limitation remains for an application that calls its own
  router with many bodies over 64 KiB and stops polling them.
