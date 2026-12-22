### Security

- `/studio/sql` guard (`rullst_studio::nl_sql::validate_read_only_sql`): a
  letter or `_` directly after a number with an exponent or a `0x`, `0o` or
  `0b` prefix is refused, because the engines disagree on where the number
  ends. The keyword list now applies to every word of such a statement. The
  read-only transaction already refused table writes. A MySQL column whose
  unquoted name starts like such a number needs quotes.
