### Fixed

- **The security event feed keeps rare events during a flood.** When its 50
  places are taken, a new event replaces the oldest one of the type that holds
  the most places, not the oldest of all, so a client that causes one type of
  event at will no longer pushes a lockout or a honeypot hit out of Studio and
  Nexus. The counters are unchanged.
