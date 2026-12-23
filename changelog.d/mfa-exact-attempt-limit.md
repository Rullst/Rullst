### Security

- The second sign-in step that `cargo rullst make:mfa` generates now enforces
  its five codes in five minutes for each account also when requests arrive in
  parallel on PostgreSQL: a new sign-in changes the live challenge with one
  conditional statement that never writes the attempts. Codes sent to turn the
  factor off, which had no limit for each account, count against the same
  five, and so do those of the new `verify_step_up`, for the application's own
  sensitive actions. A password change or reset and "sign out everywhere" end
  a second step in progress (except with the authentication contract, which has
  no session epoch). Projects that already ran `make:mfa` keep their code: the migration
  guide lists what to change by hand.
