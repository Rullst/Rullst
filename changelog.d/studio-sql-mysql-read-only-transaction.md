### Fixed

- `rullst-studio`: on MySQL and MariaDB every statement approved on
  `/studio/sql` failed with "Database rejected the read-only query". Studio
  sent `SET TRANSACTION READ ONLY` after `BEGIN`, which both servers refuse
  (error 1568). The transaction now starts with
  `START TRANSACTION READ ONLY`, and with `BEGIN READ ONLY` on PostgreSQL.
