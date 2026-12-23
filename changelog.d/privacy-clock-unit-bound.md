### Fixed

- **The replay and consent stores of `rullst-privacy` refuse a time past the
  year 9999**, which a custom clock that reports milliseconds passes, before
  they store it. Such a time used to become the store's persisted clock, and
  every correct time after it failed until an operator edited the database.
  The replay stores answer `AgeError::InvalidChallenge` and the consent stores
  `ConsentError::ClockRollback`. An application whose custom clock always
  reported milliseconds, which the consent stores accepted before, gets that
  error on every call until the clock reports seconds. The README describes the
  repair of a store that already kept such a time, or another wrong one.
