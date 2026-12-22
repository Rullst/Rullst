### Fixed

- **A flood of one type of security event no longer empties the live event
  feed of the others.** When the 50 places are taken, a new event replaces one
  of the type that holds the most places, and of its events the oldest from
  the address that has the most, instead of the oldest event of all. One type
  caused at will does not push the events of other types out of Studio and
  Nexus, and one address does not push out events of the same type from other
  addresses; a flood of one type from many addresses still replaces older
  events of that type. The counters are unchanged.
