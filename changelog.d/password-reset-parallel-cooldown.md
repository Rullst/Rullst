### Fixed

- The generated password reset (`cargo rullst auth`, the SaaS starter) issues
  one token for each account in its 60-second cooldown also when requests
  arrive in parallel on MySQL and MariaDB. Existing projects copy `issue` of
  `src/models/password_reset.rs` by hand; `cargo rullst upgrade` reports them
  (`V13-PASSWORD-RESET-COOLDOWN`).
