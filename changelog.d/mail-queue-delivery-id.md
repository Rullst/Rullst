### Fixed

- Queued mail no longer sends a second copy through Resend when a job is
  repeated after a lost response or a stopped worker. Each `rullst_mail_send`
  job now carries a random delivery ID that every attempt passes to the driver,
  and Resend deduplicates by it for 24 hours. Other providers have no such key
  and stay at-least-once. Jobs of 13.0 and 13.1 can share a queue. A driver
  that implements `send_with_delivery_id` now receives queued mail through it.
