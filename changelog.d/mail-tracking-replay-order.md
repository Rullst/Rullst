### Fixed

- `rullst-mail`'s `TrackingVerifier` no longer walks every remembered token
  under its lock on each open or click; it removes expired tokens in expiry
  order. It still refuses new tokens while `max_entries` live ones are
  remembered; the documentation now says how to size it and how a click
  endpoint can redirect without counting the click.
