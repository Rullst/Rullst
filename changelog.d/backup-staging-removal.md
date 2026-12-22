### Fixed

- `rullst-core` (SQLite backups, also in 13.1.0-rc.1): a backup cancelled while SQLite was still
  writing its staging copy could leave that copy, or part of it, in the
  staging directory until a run a day later. A removal that fails is now
  repeated in the background until it succeeds, for up to about an hour.
