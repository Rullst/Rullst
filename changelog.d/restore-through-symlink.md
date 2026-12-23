### Fixed

- `rullst-core` (SQLite backups): a restore whose target is a symbolic link
  replaces the database the link leads to and keeps the link. 13.1.0-rc.1
  replaced the link with a regular file and left the real database as it was,
  so an application that links to a shared database from each release went back
  to the old data on its next release.
- `rullst-core` (SQLite backups): the `.pre-restore-….bak` copy gets its name
  only once it is complete and synced. A process killed while copying leaves a
  `.bak.partial` file instead.
