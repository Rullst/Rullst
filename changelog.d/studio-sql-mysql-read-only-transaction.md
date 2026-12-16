### Fixed

- `rullst-studio` (`/studio/sql`, new in 13.1, never released): on MySQL and
  MariaDB every statement approved there failed with "Database rejected the
  read-only query". Studio sent `SET TRANSACTION READ ONLY` after `BEGIN`,
  which both servers refuse (error 1568). The transaction now starts with
  `START TRANSACTION READ ONLY`, and with `BEGIN READ ONLY` on PostgreSQL.
