### Fixed

- `hash_password_async`, `verify_password_async` and the attachment scan of
  `LocalAttachmentInspector` lift a 13.1.0-rc.2 known limitation: a program
  that held several of these calls without polling them, as `buffer_unordered`
  and `select!` do, while it awaited one more could stop for good, and with it
  every later call in the process. A call that waits no longer owns a place.
  The number that runs at once, the arrival order and the effect of dropping a
  call are the same. Password hashing now runs on threads of its own instead
  of Tokio's blocking pool, and an attachment scan that waits holds its copy
  of the content.
