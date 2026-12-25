### Security

- The second sign-in step that `cargo rullst make:mfa` generates keeps at least
  three of an account's five codes in five minutes for its sign-in. The form
  that turns the factor off, and the application's own `verify_step_up`
  checks, may use the first two only and answer `429` from then on; before,
  wrong codes sent from a session could use up all five, and the owner had to
  wait up to five minutes to sign in. The total stays five for each account. A
  new sign-in now also gets its full five minutes for the code. A valid
  step-up code gives its attempt back only to the challenge that counted it,
  removing the factor (from the account page or with `admin:mfa-reset`) also
  clears the codes counted against it, and a code whose challenge was replaced
  by a newer sign-in is answered with "sign in again" instead of "too many
  wrong codes". Someone who knows the account's password can still use up the codes until the password
  is changed. Projects that already ran `make:mfa` keep their code: `cargo
  rullst upgrade` reports it (`V13-MFA-STEP-UP-SHARE` for the CLI of
  13.1.0-rc.2, `V13-MFA-ATTEMPT-LIMIT` for earlier ones), and the migration
  guide lists what to change by hand.
- With the authentication contract, the second step that `make:mfa` generates
  can now end at a password change: its `sign_in_cookie` compares the epoch of
  the account. The application commits the new epoch before it ends the
  sessions. The contract still has none by default; the CLI reference shows
  the two lines that add yours, and the function to copy into a project whose
  `make:mfa` ran earlier.
