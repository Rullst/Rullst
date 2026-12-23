### Security

- The second sign-in step that `cargo rullst make:mfa` generates now enforces
  its five codes in five minutes for each account also when requests arrive in
  parallel on PostgreSQL: a new sign-in changes the live challenge with one
  conditional statement that never writes the attempts. Codes sent to turn the
  factor off, which had no limit for each account, count against the same
  five, and so do those of the new `verify_step_up`, for the application's own
  sensitive actions. A password change or reset and "sign out everywhere" end
  a second step in progress, also when they happen between the check of the
  old password and the start of the second step: the generated sign-ins call
  the new `second_step_at` with the session epoch of the checked account
  (except with the authentication contract, which has no session epoch). A
  statement that the database undoes to end a deadlock is tried once more
  instead of answering `503`. Projects that already ran `make:mfa` keep their
  code: `cargo rullst upgrade` reports it (`V13-MFA-ATTEMPT-LIMIT`), and the
  migration guide lists what to change by hand.
