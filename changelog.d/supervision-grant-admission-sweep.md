### Fixed

- `rullst-supervision`: `SqliteSupervision::provision_authority` refused a new
  grant with `Capacity` while the store-wide grant limit was taken by grants
  that had already expired, and only the owning tenant's `purge_expired`
  removed those, so one tenant's expired grants blocked every other tenant. A
  new grant at the limit now first removes a bounded batch of expired grants
  in any tenant, as session and event admission already did; `authority`
  then returns `None` for a removed grant. Present since 13.0.0.
