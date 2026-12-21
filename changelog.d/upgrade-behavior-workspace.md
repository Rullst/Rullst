### Fixed

- The `[app] behavior` section of `cargo rullst upgrade` read only the
  workspace root's `Rullst.toml` and disappeared without a word when that
  file could not be read. It now reads `Rullst.toml` in every package of the
  workspace too (a virtual workspace whose application member holds it),
  names the file when it is not the root's own, and prints which
  `Rullst.toml` it could not read and why, next to the files the version it
  shows comes from (not valid, larger than 1 MiB, not
  UTF-8, not a regular file). The JSON `behavior_version` adds `sources` and
  `unreadable`, and its `current` is `null` when no `Rullst.toml` could be
  read.
