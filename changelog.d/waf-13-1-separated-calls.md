### Security

- With `[app] behavior = "13.1"`, the Core WAF also refuses `sleep`,
  `benchmark` and `load_file` calls whose name and parenthesis are separated
  by whitespace or comments or whose name is in identifier quotes, unless the
  argument reads as prose ("our benchmark (see below)", "sleep (7 to 9
  hours)"); PostgreSQL's `pg_sleep` functions in the same forms with any
  argument, and an identifier with Unicode escapes before a parenthesis; the
  SQL word pairs it knows with a line or nested comment between them; a
  `javascript:` scheme whose colon is `&colon;`; and, for every signature,
  words separated by a vertical tab or a character reference to whitespace.
  "sleep (1/2)", "sleep (6-8)" and a comment line between two SQL statements
  are now refused under that setting. The cost stays linear in the length of
  the text. Under `behavior = "13.0"` the verdicts are unchanged.
