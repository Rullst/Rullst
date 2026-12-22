### Security

- With `[app] behavior = "13.1"`, the Core WAF also refuses `sleep`,
  `pg_sleep`, `benchmark` and `load_file` calls whose name and parenthesis are
  separated by whitespace, a line comment or nested comments, or whose name is
  in identifier quotes, when the argument is one a probe passes; a
  `javascript:` scheme whose colon is `&colon;`; and, for every signature,
  words separated by a vertical tab. Prose such as "our benchmark (see below)"
  keeps passing, and the cost stays linear in the length of the text. Under
  `behavior = "13.0"` the verdicts are unchanged.
