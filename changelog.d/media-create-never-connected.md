### Fixed

- `rullst-media`: a create whose connection to Bunny Stream never opened
  (refused, name not resolved, TLS failure or connect timeout) was treated as
  one that may have been received: after its 45-second lease it was only
  searched for, never sent, and stopped as `CreationUnconfirmed`. Such a create
  is now sent by the next `create` or `reconcile`, without waiting for the
  lease. A create that may have reached the provider is still never sent
  again. `VideoProvider::create_reporting_unsent` (defaulted) and
  `CreateFailure` carry the difference; a provider that does not implement the
  method, or a wrapper that does not forward it, keeps the earlier rule.
