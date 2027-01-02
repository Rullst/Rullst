### Fixed

- **PDF invoices:** a description in Japanese, Chinese or Korean wraps before the
  edge of the page. A line of 54 or more of these characters ran off it together
  with the amount of the item. A long invoice ID or e-mail address wraps too.
- The documentation says that Stripe takes ISK and UGX multiplied by 100, that
  local database backups need a private directory on a shared machine, that a
  scheduler timeout does not stop `spawn_blocking` work, and how to recognise a
  second InfinitePay payment for one order.
