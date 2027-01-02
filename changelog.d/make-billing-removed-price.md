### Fixed

- **`make:billing` and the SaaS starter:** a price removed from
  `BILLING_ALLOWED_PLAN_IDS` no longer stops its existing subscriptions from
  being reconciled. The webhook answered `503`, so a cancellation was never
  recorded, the row in `subscriptions` stayed `active` and the customer could not
  buy another plan. New checkouts still accept only the allowlist. For code
  generated earlier, keep each price in the list while someone subscribes to it,
  or copy `known_prices` from a new `src/controllers/billing_live.rs`. The
  generated billing guide says what else to change when a price is removed.
