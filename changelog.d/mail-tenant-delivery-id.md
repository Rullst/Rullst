### Added

- `rullst-mail`: `MailDriver::send_for_tenant_with_delivery_id`, which keeps
  both the tenant and the delivery ID (the default calls `send_for_tenant`),
  and `PaidInvoiceDelivery::deduplicated`, which passes the invoice's
  `delivery_key` to the provider so that Resend delivers it once in 24 hours.
