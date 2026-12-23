### Changed
- The ORM documentation gives the form of an absolute Windows path in a SQLite
  URL: `sqlite:C:/data/app.db`. In `sqlite://C:/data/app.db` the drive letter is
  read as a host name, and connecting fails.
