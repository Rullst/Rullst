### Changed

- `rullst-ai`'s durable audit trails (`DurableRagAuditTrail`,
  `DurableToolAuditTrail`) still return from an append only after the file was
  flushed (`sync_data`) through its record, but appends that run at the same
  time now share one flush instead of each waiting for its own.
  `RagPipeline::answer` now records through the new
  `RagAuditSink::record_async`, whose default calls `record`;
  `DurableRagAuditTrail` overrides it to write and flush on Tokio's blocking
  pool, so concurrent answers no longer hold every runtime worker while
  flushes run one after another. `ToolRegistry::execute` and the trails'
  `entries` stay synchronous: call them from async code through
  `tokio::task::spawn_blocking`. `DurableAuditError::AppendInterrupted` reports
  an append whose blocking task did not report back.
