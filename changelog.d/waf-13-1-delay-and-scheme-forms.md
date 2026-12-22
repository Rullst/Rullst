### Security

- With `[app] behavior = "13.1"`, the Core WAF also refuses `sleep` and
  `pg_sleep` called with whitespace or a closed comment before the
  parenthesis (for `sleep`, when the argument is a number, simple arithmetic
  on one, a nested expression or a `case when` expression), PostgreSQL's
  `pg_sleep_for` and `pg_sleep_until`, and a `javascript:` scheme with tabs
  or line breaks between its characters (raw or as character references),
  which a browser removes from a URL. Prose such as "enough sleep (7 to 9
  hours)" and a sentence that names the language keep passing. Under
  `behavior = "13.0"` the verdicts are unchanged.
