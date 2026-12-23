### Added

- `TelemetryReceiverConfig::with_max_tracked_devices` and
  `max_tracked_devices`: how many devices one `TelemetryReceiver` keeps rate
  state for, from 1 to 100,000. The bound of 10,000 could not be changed, and
  as state lasts one rate window, a fleet with more devices reporting in one
  window (one minute by default) had the rest answered `429 Too Many
  Requests`. The default stays 10,000. A refusal at the bound no longer looks
  at every tracked device while other requests wait, whatever the bound.
