### Fixed

- `rullst-media`: with the S3 adapter, one transient failure of the first
  metadata `PUT` of a create (a timeout, `503 SlowDown`, an R2 `429`) stopped
  the asset for good as `CreationUnconfirmed`; `retry_failed` only searched
  again, so the application had to discard it and create another. The next
  `reconcile`, `retry_failed` or management call after the 45-second lease
  now sends the create again when its metadata object is absent: the key is
  derived from the marker, so it writes the same object. Bunny Stream creates
  are still never sent again. Tested against a loopback protocol fixture only.
