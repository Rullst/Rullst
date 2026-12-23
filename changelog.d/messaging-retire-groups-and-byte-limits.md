### Added

- `rullst-messaging`: `MessageAdmin::retire_group` removes one consumer group
  of a topic (`RetireGroupRequest`, `RetireGroupReceipt`) from the in-memory,
  SQLite and Redis Streams brokers. Until now a group could never be removed,
  so one that no consumer read any more kept its topic from being purged and,
  once the namespace's retained-message limit was reached, made every
  `publish` fail with `CapacityExceeded`. Retiring drops the group's pending,
  in-flight and dead-letter state, revokes its outstanding acknowledgement
  tokens (`LeaseNotFound`) and frees its subscription slot; `purge_terminal`
  can then remove the messages it held back, once the topic has another group
  (if the retired group was its last, register one that starts at the latest
  message first). Retiring an unknown group changes nothing. The method has a default body returning the new
  `MessagingError::Unsupported`, so other implementations still compile.
- `rullst-messaging`: opt-in byte ceilings,
  `BrokerConfig::with_retained_byte_limit` (a publication that would exceed it
  fails with `CapacityExceeded`) and `with_receive_byte_limit` (a `receive`
  batch stops before the message that would exceed it and always carries at
  least one), enforced by the in-memory and SQLite brokers. Without them the
  limits count messages only, as before. With encrypted SQLite storage
  `connect_encrypted` refuses a retained ceiling that cannot hold one record
  of the payload limit with its headers and encryption overhead (at most
  16,650 bytes beyond the payload). `RedisBrokerConfig::try_new` refuses
  them, because the live Redis adapter has fixed ceilings of its own; its
  `mock_*` broker applies no byte budget.
