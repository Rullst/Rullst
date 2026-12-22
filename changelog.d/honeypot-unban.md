### Added

- `rullst-security`: `HoneypotState::unban_ip` lifts a honeypot ban without a
  restart. It covers the same range as the ban (an IPv4 address or an IPv6
  /64), acts on every clone of the state in the process, and removes the
  matching records that Studio and Nexus list, through the new
  `SecurityStore::forget_ban` of `rullst-core`.
