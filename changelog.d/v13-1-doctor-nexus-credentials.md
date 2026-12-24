### Fixed

- **`cargo rullst doctor`:** right after `cargo rullst add nexus`, the unset `NEXUS_ADMIN_USERNAME` and `NEXUS_ADMIN_PASSWORD` are a note instead of a warning when the project's environment is set to development or test, where a debug build opens Nexus to loopback without them. They stay a warning in staging and production, when no environment is set and when only one of the two is set.
