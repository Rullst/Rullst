### Fixed

- `Server` prints the environment it resolved and the setting that decided it,
  such as `Rullst environment: staging (from RULLST_ENV in the process
  environment)`. The start-up output did not show which environment was active
  (#898).
