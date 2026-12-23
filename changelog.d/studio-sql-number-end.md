### Security

- `/studio/sql` guard (`rullst_studio::nl_sql::validate_read_only_sql`): a
  letter, `_` or `.` directly after a number with an exponent or a `0x`, `0o`
  or `0b` prefix is refused, because the engines disagree on where the number
  ends and could read a word there that the guard did not. The read-only
  transaction already refused table writes. A MySQL name that starts like such
  a number (`4e10s`) needs quotes.
