### Fixed

- `PostgresSessionRegistry` and `MySqlSessionRegistry`: several sign-ins of
  one account at the same moment could sign out more of its oldest sessions
  than the limit of 50 asks for, up to six too many in a test on PostgreSQL. The
  sign-in now reads which sessions to remove in one statement. A sign-in on a
  full account still signs out the least recently used one.
