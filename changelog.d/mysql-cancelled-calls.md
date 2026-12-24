### Fixed

- On MySQL and MariaDB, cancelled calls (a request that timed out, for
  example) no longer use up the pools that `SqlQuotaStore::connect`,
  `SqlWebhookReplayStore::connect` (`rullst-capital`) and
  `SqlChatMemory::connect` (`rullst-ai`) open. SQLx's MySQL driver could wait
  for ever on such a connection; the pools now close it after 5 seconds
  without an answer, as a pool of `Orm::init*` does. For a
  pool of your own, see `from_pool`. `rullst-ai`'s `sql-memory` feature now
  depends on `rullst-orm`, without a database driver feature.
