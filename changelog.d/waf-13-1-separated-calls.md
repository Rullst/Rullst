### Security

- With `[app] behavior = "13.1"`, the Core WAF also refuses `sleep`,
  `benchmark` and `load_file` calls whose name and parenthesis are separated
  by whitespace or comments or whose name is in identifier quotes, unless the
  argument reads as prose ("our benchmark (see below)", "sleep (7 to 9
  hours)", "sleep (6-8)"); PostgreSQL's `pg_sleep` functions in the same forms
  with any argument, and an identifier with Unicode escapes before a
  parenthesis; the SQL word pairs it knows with a line or nested comment
  between them, also when a comment that MySQL or MariaDB may execute holds
  one of them; `union` glued to a number and a chained `truncate` without the
  word `table`; chained `insert`, `replace`, `update`, `delete`, `select`,
  `with`, `drop`, `create` and `alter` statements with the optional words that
  MySQL, MariaDB, PostgreSQL or SQLite allow behind the verb, such as `create
  temporary table`, and chained `merge`, `do` block, `copy` with a program and
  `values row`; a `javascript:` scheme whose colon is `&colon;`; and, for every
  signature, words separated by a vertical tab or a character reference to
  whitespace. MariaDB's `/*M! … */` comments are read like MySQL's `/*! … */`.
  "sleep (1/2)", "sleep (7/10)", "; replace missing values (null) with zero"
  and a comment line between two SQL statements are now refused under that
  setting. What these rules read is paid from one budget of steps in
  proportion to the length of the text, and a text that spends it is refused.
  Because `&tab;` is now decoded, its `;` no longer counts as the start of a
  chained statement when a numeric character reference follows it; such a
  text is no SQL as sent or decoded. Under `behavior = "13.0"` the verdicts are unchanged.
