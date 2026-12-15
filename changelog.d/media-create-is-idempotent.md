### Added

- `rullst-media`: `VideoProvider::create_is_idempotent`, a defaulted trait
  method. A provider returns `true` when sending `create` again with the same
  marker can never make a second video; the S3 adapter does, Bunny Stream and
  every existing application-owned provider keep the default `false` and the
  13.0 rule that an unconfirmed create is never sent again. The conformance
  kit's `lifecycle.create_get_update_delete` case checks that such a provider
  returns the same video for a second create with the same marker.
